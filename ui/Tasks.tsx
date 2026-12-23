import { useState, useEffect, useLayoutEffect } from 'react';
import { editorMemory, empty, type Draft } from './editorMemory';
import { listDirectory, name, type Conversation } from './directory';
import { api, plansApi, type Snapshot, type Task, type Plan } from './ipc';
import { type Rule } from './guards';
import { fixture, type Report, type When } from './fixture';
import { Select } from './Select';
import { DateTimePicker } from './DateTimePicker';

const status: Record<string, string> = {
  QuotaReview: '额度耗尽后暂停 · 需手动恢复',
  Unknown: '送达待确认',
  Failed: '已明确拒收',
  ConfirmMissed: '已过期 · 需确认',
  ConfirmReset: '重置时间待确认',
  Reconcile: '同一对话有待核对任务',
  RefreshReset: '等待重置证据',
  NotDue: '已安排',
  Ready: '已到期',
  Paused: '已暂停',
  WaitForIdle: '等待对话空闲',
  WaitForEarlier: '等待同一对话中更早的任务',
  WaitQuota: '等待额度',
  WaitGuard: '受保护规则暂停',
  WaitEnvironment: '等待重新连接',
  TargetUnverified: '目标待核实',
  Delivered: '模拟已送达',
};

const causes: Record<string, string> = {
  Offline: '环境离线',
  ManualPause: '已手动暂停',
  QuotaReview: '额度恢复后需人工确认',
  UnknownReceipt: '接收结果未知，请先核对原对话',
  TargetReceiptPending: '同一目标另有待核对回执',
  ExplicitRejection: '模拟接收方明确拒绝入队，未接收',
  UnknownTarget: '无法核实固定目标，请重新选择',
  Busy: '对话忙碌，恢复时间未知',
  StaleQuota: '额度数据失效',
  FiveEmpty: '5 小时额度耗尽',
  WeekEmpty: '周额度耗尽',
  RuleGuard: '保护规则阻断',
  ResetUnproven: '重置未获证实',
  Missed: '环境中断超过 1 小时',
  Earlier: '同一目标有更早任务',
};

const stateTone = (state: string | undefined, paused: boolean, unresolved: boolean) => {
  if (unresolved || state === 'Failed' || state === 'ConfirmMissed' || state === 'TargetUnverified')
    return 'badge danger';
  if (
    state === 'QuotaReview' ||
    state === 'WaitQuota' ||
    state === 'WaitGuard' ||
    state === 'WaitEnvironment' ||
    state === 'ConfirmReset' ||
    state === 'Reconcile' ||
    state === 'RefreshReset'
  )
    return 'badge warn';
  if (paused) return 'badge';
  if (state === 'Delivered') return 'badge success';
  return 'badge info';
};

type Props = {
  rules: Rule[];
  s: Snapshot;
  plans: Plan[];
  report: Report | null;
  run: (f: () => Promise<void>) => void;
  disabled: boolean;
};

export function Tasks({ s, plans, report, run, disabled, rules }: Props) {
  const [d, setD] = useState<Draft>(() => editorMemory.enter(s.epoch));
  const patch = (v: Partial<Draft>) => setD((old) => ({ ...old, ...v }));
  useLayoutEffect(() => {
    editorMemory.put(s.epoch, d);
  }, [s.epoch, d]);
  const [dir, setDir] = useState<Conversation[]>([]),
    [msg, notify] = useState('');
  const [check, review] = useState<{ id: string; when: When; summary: string; reset?: number } | null>(null);
  const [pending, confirm] = useState<{ t: Task; kind: string; attempt?: string } | null>(null);
  const { id, version, body, target, kind, queued, quotaReview, project, sec, date } = d;
  useEffect(() => {
    let live = true;
    listDirectory(s.epoch)
      .then((rows) => {
        if (live) setDir(rows);
      })
      .catch(() => {
        if (live) setDir([]);
      });
    return () => {
      live = false;
    };
  }, [s.epoch]);
  const projects = Array.from(new Map(dir.map((c) => [c.project_id, c.project])).entries()),
    chosen = dir.find((c) => c.id === target);
  const clear = () => {
    setD(empty());
    review(null);
    notify('');
  };
  const pendingTarget = dir.find((c) => c.id === pending?.t.target);
  useEffect(() => {
    const open = (e: Event) => {
      if (body || id || check) {
        notify('当前编辑内容已保留。');
      } else {
        const quick = (e as CustomEvent<boolean>).detail;
        setD({ ...empty(), body: quick ? '继续' : '', kind: quick ? 'five' : 'after' });
        notify('');
      }
      requestAnimationFrame(() => document.querySelector('textarea')?.focus());
    };
    window.addEventListener('pacer-new-draft', open);
    return () => window.removeEventListener('pacer-new-draft', open);
  }, [body, id, check]);
  const edit = (t: Task, p: Plan | undefined) => {
    if (body || id || check) {
      notify('请先保存或放弃当前编辑。');
      return;
    }
    run(async () => {
      const text = await api.body(s.epoch, t.id);
      setD({
        ...empty(),
        id: t.id,
        version: t.version,
        body: text,
        target: t.target,
        project: dir.find((c) => c.id === t.target)?.project_id ?? '',
        quotaReview: t.quota_review,
        queued: p?.queued ?? false,
        kind: p ? 'keep' : 'draft',
      });
      review(null);
      notify('');
    });
  };
  const prepare = () => {
    if (!chosen || !body.trim()) return;
    try {
      let when: When, summary: string, reset: number | undefined;
      if (kind === 'after') {
        const n = Number(sec);
        if (!/^\d+$/.test(sec) || !Number.isSafeInteger(n)) throw Error();
        when = { kind, seconds: n };
        summary = '确认后 ' + n + ' 秒';
      } else if (kind === 'at') {
        const at = Math.floor(Date.parse(date) / 1000);
        if (!Number.isFinite(at) || at <= Date.now() / 1000) {
          notify('请选择未来的日期和时间。');
          return;
        }
        when = { kind, at };
        summary =
          new Date(at * 1000).toLocaleString() +
          ' · ' +
          Intl.DateTimeFormat().resolvedOptions().timeZone;
      } else if (kind === 'week' || kind === 'five') {
        const q = report?.quota;
        reset = (kind === 'week' ? q?.week_reset : q?.five_reset) ?? undefined;
        if (!q?.usable || !reset) throw Error();
        when = { kind };
        summary = (kind === 'week' ? '周' : '5 小时') + '额度下一次重置 · 预计 ' + new Date(reset * 1000).toLocaleString();
      } else if (kind === 'keep') {
        const p = plans.find((p) => p.id === id);
        if (!p) throw Error();
        when = { kind };
        summary = '保留原安排 · ' + new Date(p.due * 1000).toLocaleString();
      } else {
        when = { kind: 'draft' };
        summary = '只存草稿，不安排发送';
      }
      review({ id: id ?? crypto.randomUUID(), when, summary, reset });
      notify('');
    } catch {
      notify('触发时间不明确或额度数据已失效，请重新选择。');
    }
  };
  const save = () => {
    if (!check || !chosen) return;
    if (check.when.kind === 'at' && check.when.at <= Date.now() / 1000) {
      review(null);
      notify('原定时间已过，请重新选择。');
      return;
    }
    run(async () => {
      try {
        await fixture.save(
          s.epoch,
          check.id,
          version,
          target,
          body,
          check.when,
          queued,
          quotaReview,
          check.reset,
        );
        clear();
        notify(kind === 'draft' ? '草稿已保存。' : '已安排。');
      } catch (e) {
        review(null);
        notify('未保存，编辑内容已保留。请重新核对目标和触发时间。');
        throw e;
      }
    });
  };
  return (
    <section>
      <div className="heading">
        <h2>任务管理</h2>
        <span className="badge">{s.tasks.length} 条待处理</span>
      </div>

      <fieldset className="compose-card" disabled={disabled || !!check}>
        <legend>{id ? '编辑任务' : '新建任务'}</legend>
        <div className="compose-grid">
          <label className="field-label">
            项目
            <Select
              aria-label="项目筛选"
              value={project}
              onChange={(e) => patch({ project: e.target.value, target: '' })}
            >
              <option value="">全部项目</option>
              {projects.map(([p, label]) => (
                <option value={p} key={p}>
                  {label}
                </option>
              ))}
            </Select>
          </label>
          <label className="field-label">
            固定目标
            <Select
              aria-label="固定目标"
              value={target}
              onChange={(e) => patch({ target: e.target.value })}
            >
              <option value="">请选择对话</option>
              {projects
                .filter(([p]) => !project || p === project)
                .map(([p, label]) => (
                  <optgroup label={label} key={p}>
                    {dir
                      .filter((c) => c.project_id === p)
                      .map((c) => (
                        <option value={c.id} key={c.id}>
                          {c.title} · {c.short_id} · {new Date(c.last_active * 1000).toLocaleDateString()}
                        </option>
                      ))}
                  </optgroup>
                ))}
            </Select>
          </label>
        </div>
        <small>当前窗口的对话未核实，请手选。固定目标不会跟随窗口改变。</small>

        <label className="field-label mt-3">
          任务正文
          <textarea
            rows={3}
            placeholder="输入要安排的提示词或任务消息"
            value={body}
            onChange={(e) => patch({ body: e.target.value })}
          />
        </label>

        <div className="compose-grid">
          <label className="field-label">
            触发条件
            <Select value={kind} onChange={(e) => patch({ kind: e.target.value })}>
              {id && plans.some((p) => p.id === id) && <option value="keep">保留原定时间</option>}
              <option value="draft">只存草稿</option>
              <option value="after">相对时长</option>
              <option value="at">指定本地日期时间</option>
              <option disabled={!report?.quota.usable} value="five">
                下次模拟 5 小时额度重置
              </option>
              <option disabled={!report?.quota.usable} value="week">
                下次模拟周额度重置
              </option>
            </Select>
          </label>
          <label className="field-label">
            额度耗尽时
            <Select
              value={quotaReview ? 'review' : 'wait'}
              onChange={(e) => patch({ quotaReview: e.target.value === 'review' })}
            >
              <option value="wait">等额度恢复后自动重检（默认）</option>
              <option value="review">暂停此任务，恢复额度后由我确认</option>
            </Select>
          </label>
        </div>

        {kind === 'after' && (
          <div>
            <div className="segments">
              {[15, 30, 60].map((m) => (
                <button
                  key={m}
                  aria-pressed={sec === String(m * 60)}
                  onClick={() => patch({ sec: String(m * 60) })}
                >
                  {m + ' 分钟'}
                </button>
              ))}
            </div>
            <label className="inline-field">
              自定义延后秒数
              <input
                type="number"
                min="0"
                value={sec}
                onChange={(e) => patch({ sec: e.target.value })}
              />
            </label>
          </div>
        )}

        {kind === 'at' && (
          <label className="field-label">
            日期时间（{Intl.DateTimeFormat().resolvedOptions().timeZone}）
            <DateTimePicker
              aria-label="选择发送时间"
              value={date}
              onChange={(e) => patch({ date: e.target.value })}
            />
          </label>
        )}

        {!report?.quota.usable && <small>没有有效额度快照，暂不能绑定下次重置。</small>}

        <label className="check-row mt-2">
          <input type="checkbox" checked={queued} onChange={(e) => patch({ queued: e.target.checked })} />
          <span>模拟原生入队（默认等空闲，实际队列一旦接收可能无法撤回）</span>
        </label>

        <div className="row mt-3">
          <button className="primary" disabled={!body.trim() || !chosen} onClick={prepare}>
            {kind === 'draft' ? '保存草稿' : '保存安排'}
          </button>
          {(id || body) && <button onClick={clear}>放弃编辑</button>}
        </div>
      </fieldset>

      {check && (
        <aside aria-label="保存前确认">
          <h3>请核对这条任务</h3>
          <p>固定目标：{chosen ? name(chosen) : '待核实'}</p>
          <p>触发：{check.summary}</p>
          {check.when.kind !== 'draft' && (
            <p>
              {queued ? '允许加入原生队列，接收后可能无法撤回' : '等待对话空闲'} ·{' '}
              {quotaReview ? '额度耗尽后手动恢复' : '额度恢复后自动重检'}
            </p>
          )}
          <pre className="preview-body">{body}</pre>
          <div className="row">
            <button className="primary" disabled={disabled || !chosen} onClick={save}>
              确认保存
            </button>
            <button disabled={disabled} onClick={() => review(null)}>
              返回编辑
            </button>
          </div>
        </aside>
      )}

      {msg && <p role="status">{msg}</p>}

      <h3>待处理任务 · {s.tasks.length}</h3>
      {s.tasks.length === 0 ? (
        <div className="empty">
          <span>暂无待处理任务</span>
          <small>在上方选择目标对话和触发条件即可添加。</small>
        </div>
      ) : (
        <ul className="task-list">
        {s.tasks.map((t) => {
          const p = plans.find((x) => x.id === t.id),
            a = s.unresolved.find((x) => x.task === t.id),
            row = report?.rows.find((x) => x.id === t.id),
            r = row?.state;
          const state = a ? 'Unknown' : r === 'Unknown' ? 'Ready' : p?.paused ? 'Paused' : r;
          const act = (kind: string) =>
            run(() => fixture.action(s.epoch, t, { kind, ...(kind === 'copy' ? { new_id: crypto.randomUUID() } : {}) }));
          const targetObj = dir.find((c) => c.id === t.target);
          return (
            <li key={t.id} className="task-card">
              <div className="task-head">
                <strong className="task-time">{p ? new Date(p.due * 1000).toLocaleString() : '草稿'}</strong>
                <span className={stateTone(state, !!p?.paused, !!a)}>
                  {p ? (status[state ?? 'NotDue'] ?? state) : '未排程'}
                </span>
              </div>
              <div className="task-meta">
                <span>{targetObj ? name(targetObj) : '目标待核实'}</span>
                <span className="mono-id">{t.id.slice(0, 8)}</span>
              </div>
              <p className="task-preview">{t.preview}</p>
              {!!row?.causes.length && (
                <details>
                  <summary>等待或异常原因（{row.causes.length}）</summary>
                  <p>{row.causes.map((c) => causes[c] ?? c).join('；')}</p>
                  {row.blocking_keys.map((k) => {
                    const idx = rules.findIndex((x) => x.revision === k.rule);
                    const level = rules[idx]?.levels.find((x) => x.window === k.window && x.id === k.threshold);
                    return (
                      <small key={[k.rule, k.window, k.threshold].join('/')}>
                        规则 {idx < 0 ? '待刷新' : idx + 1} · {k.window === 'Week' ? '周' : '5 小时'}剩余 ≤{' '}
                        {level?.threshold ?? '?'}%
                      </small>
                    );
                  })}
                  {row.recovery_estimate != null && (
                    <small>
                      预计额度重置：{new Date(row.recovery_estimate * 1000).toLocaleString()}。届时仍需读取确认，不保证即刻发送。
                    </small>
                  )}
                </details>
              )}
              {a ? (
                <div className="task-actions">
                  <small>可能已经模拟送达，请先核对；重发可能产生重复。</small>
                  <button className="primary" onClick={() => confirm({ t, kind: 'received', attempt: a.id })}>
                    已收到，移除
                  </button>
                  <button onClick={() => confirm({ t, kind: 'not_received', attempt: a.id })}>
                    确认未收到，重新发送
                  </button>
                </div>
              ) : (
                <div className="task-actions">
                  <button onClick={() => edit(t, p)}>编辑</button>
                  <button onClick={() => act('copy')}>复制为草稿</button>
                  {p && (
                    <button onClick={() => run(() => plansApi.pause(s.epoch, t, !p.paused))}>
                      {p.paused ? '恢复' : '暂停'}
                    </button>
                  )}
                  {state === 'QuotaReview' && (
                    <button
                      className="primary"
                      disabled={!report?.quota.usable || report.guard.exhausted}
                      onClick={() => act('resume_quota')}
                    >
                      额度已恢复，重新检查此任务
                    </button>
                  )}
                  {p && !p.paused && state !== 'QuotaReview' && state !== 'Failed' && state !== 'ConfirmMissed' && (
                    <button onClick={() => confirm({ t, kind: 'now' })}>立即模拟发送</button>
                  )}
                  {state === 'Failed' && <button onClick={() => act('retry_failed')}>重试明确失败任务</button>}
                  {state === 'ConfirmMissed' && (
                    <button className="primary" onClick={() => confirm({ t, kind: 'confirm_missed' })}>
                      确认补发
                    </button>
                  )}
                  <button className="btn-ghost btn-danger" onClick={() => confirm({ t, kind: 'remove' })}>
                    取消并删除
                  </button>
                </div>
              )}
            </li>
          );
        })}
        </ul>
      )}

      {pending && (
        <div role="alert">
          <strong>
            {pendingTarget ? name(pendingTarget) : '待核对目标'} · {pending.t.id.slice(0, 8)}
          </strong>
          <p>{pending.t.preview}</p>
          <p>
            {pending.kind === 'not_received'
              ? '仅在能确认未收到时重发。'
              : pending.kind === 'remove'
                ? '删除后无法恢复。'
                : pending.kind === 'now'
                  ? '现在重新检查条件并模拟发送。'
                  : pending.kind === 'received'
                    ? '确认已经收到，清除此任务。'
                    : '确认补发已过期的任务。'}
          </p>
          <div className="row">
            <button
              className="primary"
              onClick={() => {
                const a = pending;
                confirm(null);
                run(() =>
                  a.kind === 'remove'
                    ? api.remove(s.epoch, a.t)
                    : fixture.action(s.epoch, a.t, { kind: a.kind, attempt: a.attempt }),
                );
              }}
            >
              确认
            </button>
            <button onClick={() => confirm(null)}>返回</button>
          </div>
        </div>
      )}
    </section>
  );
}
