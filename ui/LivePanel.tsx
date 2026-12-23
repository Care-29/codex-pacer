import { useLayoutEffect, useEffect, useState, useRef, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, plansApi, type Plan, type Snapshot, type Task, type UsageSample } from './ipc';
import type { Rule } from './guards';
import { CapsuleControls } from './CapsuleControls';

type Thread = { id: string; title: string; project: string; updated: number };
export type LiveView = {
  quota: UsageSample | null;
  threads: Thread[];
  received: boolean;
  status: string;
  pending: string | null;
  reasons: Record<string, string>;
  rules: Rule[];
  revision: number;
};
type Message = {
  id: string;
  version: number | null;
  target: string;
  body: string;
  when: { kind: 'after'; seconds: number } | { kind: 'at'; at: number };
  accept_queue: boolean;
};
export const live = {
  view: (epoch: string) => invoke<LiveView>('live_view', { epoch }),
  refresh: () => invoke<void>('live_refresh'),
  save: (epoch: string, message: Message) => invoke<void>('live_save', { epoch, message }),
  ack: (epoch: string, id: string) => invoke<void>('live_ack', { epoch, id }),
  limits: (epoch: string, revision: number, five: number, week: number) =>
    invoke<void>('live_limits', { epoch, revision, five, week }),
};
const reasons: Record<string, string> = {
  target: '目标无法核实',
  verify: '同一对话有未决消息',
  scheduled: '已安排',
  paused: '已暂停',
  earlier: '等待前一条',
  due: '到点待检查',
  quota: '等待额度恢复',
  guard: '额度保护暂停中',
  missed: '已过期，请重新安排',
};
const errors: Record<string, string> = {
  desktop_index: '暂时无法读取桌面索引',
  workspace: '无法确认唯一的桌面工作区',
  login: '请确认 Codex 已登录',
  identity_unavailable: '桌面身份核验失败',
  changed: '正在重新核验账号',
  desktop_unavailable: '请确认只运行了一个受支持的 Codex 实例',
  read_failed: '读取失败，稍后自动重试',
  read_timeout: '读取超时，稍后自动重试',
  quota: '等待可用额度',
  target: '未确认目标，暂缓入队',
  unknown: '请核对原对话，系统不会重发',
  quota_unavailable: '额度不可用，稍后自动重试',
};
const time = (s: number) =>
  new Date(s * 1000).toLocaleString('zh-CN', {
    month: 'numeric',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  });
const localInput = (s: number) => {
  const t = new Date(s * 1000);
  return new Date(t.getTime() - t.getTimezoneOffset() * 60000).toISOString().slice(0, 19);
};
const short = (c: Thread) => c.title + ' · ' + c.id.slice(-8);
function Quota({ label, n, reset }: { label: string; n: number; reset: number }) {
  return (
    <div className="balance">
      <div>
        <span>{label}剩余</span>
        <b>{Math.round(n * 10) / 10}%</b>
      </div>
      <meter aria-label={label + '剩余'} min={0} max={100} value={n} low={11} high={21} optimum={100} />
      <small>预计 {time(reset)} 重置</small>
    </div>
  );
}
type Props = { s: Snapshot; plans: Plan[]; v: LiveView; reload: () => void; power: ReactNode };
type Draft = {
  id: string;
  version: number | null;
  target: string;
  body: string;
  fixed: boolean;
  date: string;
  minutes: string;
  unit: number;
};
const blank = (): Draft => ({
  id: crypto.randomUUID(),
  version: null,
  target: '',
  body: '',
  fixed: false,
  date: '',
  minutes: '15',
  unit: 60,
});
function Limits({ v, epoch, done }: { v: LiveView; epoch: string; done: () => void }) {
  const level = (w: string) => v.rules[0]?.levels.find((l) => l.window === w)?.threshold ?? 0;
  const [five, F] = useState(level('FiveHours')),
    [week, W] = useState(level('Week')),
    [msg, M] = useState('');
  return (
    <details>
      <summary>额度保护</summary>
      <p>任一窗口剩余比例达到或低于设定值时，全天暂停新消息。已入队的消息和正在执行的工作不受影响。</p>
      <div className="row">
        <label>
          5 小时{' '}
          <input type="number" min="0" max="100" value={five} onChange={(e) => F(Number(e.target.value))} />%
        </label>
        <label>
          每周{' '}
          <input type="number" min="0" max="100" value={week} onChange={(e) => W(Number(e.target.value))} />%
        </label>
        <button
          onClick={() =>
            live
              .limits(epoch, v.revision, five, week)
              .then(() => {
                M('已保存');
                done();
              })
              .catch(() => M('请检查 0 到 100 的整数值并重试'))
          }
        >
          保存保护
        </button>
      </div>
      <small>{msg}</small>
    </details>
  );
}
export function LivePanel({ s, plans, v, reload, power }: Props) {
  const [draft, D] = useState<Draft | null>(null),
    [review, R] = useState<Message | null>(null),
    [busy, B] = useState(false),
    [note, N] = useState('');
  const [project, P] = useState(''),
    [action, A] = useState<{ t: Task; ack?: string } | null>(null);
  const textarea = useRef<HTMLTextAreaElement>(null);
  const ready = s.mode === 'Ready' && !!v.quota;
  const [focusRequest, focusEditor] = useState(0);
  useLayoutEffect(() => {
    if (!focusRequest) return;
    textarea.current?.focus();
    textarea.current?.scrollIntoView({ block: 'nearest' });
  }, [focusRequest]);
  const open = (quick = false) => {
    if (!ready) return;
    D((prev) => prev ?? { ...blank(), body: quick ? '继续' : '' });
    N('');
    A(null);
    R(null);
    focusEditor((n) => n + 1);
  };
  useEffect(() => {
    const listener = (e: Event) => open((e as CustomEvent<boolean>).detail);
    window.addEventListener('pacer-new-draft', listener);
    return () => window.removeEventListener('pacer-new-draft', listener);
  }, [ready]);
  const patch = (x: Partial<Draft>) => {
    if (draft) D({ ...draft, ...x });
    N('');
  };
  const dirs = Array.from(new Set(v.threads.map((t) => t.project)));
  const target = v.threads.find((c) => c.id === draft?.target);
  const close = () => {
    D(null);
    R(null);
    P('');
    N('');
  };
  const run = async (f: () => Promise<void>, msg: string) => {
    if (busy) return;
    B(true);
    N('');
    try {
      await f();
      N(msg);
      reload();
    } catch {
      N('未完成，请核对目标、任务状态与时间后重试。');
      R(null);
    } finally {
      B(false);
    }
  };
  const prepare = () => {
    if (!draft || !target || !draft.body.trim()) return;
    const seconds = Number(draft.minutes) * draft.unit,
      at = Date.parse(draft.date) / 1000;
    if (
      draft.fixed
        ? !Number.isSafeInteger(at) ||
          at <= Date.now() / 1000 ||
          localInput(at).slice(0, 16) !== draft.date.slice(0, 16)
        : !Number.isSafeInteger(seconds) || seconds < 1 || Date.now() + seconds * 1000 > 8.64e15
    ) {
      N('请选择有效的未来时间或至少 1 秒的延迟。');
      return;
    }
    R({
      id: draft.id,
      version: draft.version,
      target: draft.target,
      body: draft.body,
      when: draft.fixed ? { kind: 'at', at } : { kind: 'after', seconds },
      accept_queue: false,
    });
    N('');
  };
  const q = v.quota;
  const checking = useRef(false);
  useEffect(() => {
    if (!ready || checking.current) return;
    checking.current = true;
    void invoke<boolean>('panel_check').then(async (active) => {
      if (!active) return;
      try {
        const { checkPanel } = await import('./panelCheck');
        await checkPanel();
        await invoke('finish_panel_check', { ok: true });
      } catch (error) {
        await invoke('finish_panel_check', {
          ok: false,
          stage: error instanceof Error ? error.message : 'exception',
        });
      }
    });
  }, [ready]);
  const exhausted = q && Math.min(q.five, q.week) <= 0;
  const blocked =
    q && v.rules.some((r) => r.levels.some((l) => (l.window === 'Week' ? q.week : q.five) <= l.threshold));
  useEffect(() => {
    if (!v.received) return;
    N('');
  }, [v.received]);
  const status =
    s.mode === 'Standby'
      ? '请先打开 Codex'
      : ready
        ? '已连接 Codex'
        : (errors[v.status] ?? '正在核验当前账号…');
  return (
    <main className="live">
      <header>
        <div className="brand">
          <svg
            viewBox="0 0 32 32"
            width="27"
            height="27"
            fill="none"
            stroke="currentColor"
            strokeWidth="2.5"
            strokeLinecap="round"
            aria-hidden="true"
          >
            <path d="M5 12a12 12 0 1 1 3 13M16 8v8l5 3M2 16h7M4 20h4" />
          </svg>{' '}
          Pacer
        </div>
        <span className={ready ? 'connected' : ''}>{status}</span>
        <button
          className="refresh"
          disabled={busy || s.mode === 'Standby'}
          onClick={() => void run(live.refresh, '已请求刷新')}
        >
          ↻ 刷新
        </button>
      </header>
      {q && (
        <div className="balances">
          <Quota label="5 小时" n={q.five} reset={q.five_reset} />
          <Quota label="本周" n={q.week} reset={q.week_reset} />
        </div>
      )}
      {!ready && <p className="hint">登录状态和额度核验通过后即可选择对话。等待期间不会发送消息。</p>}
      {exhausted && (
        <p className="hint">
          {q!.week <= 0 ? '每周' : '5 小时'}额度已耗尽，仍可安排消息。到点后会等待额度恢复。
        </p>
      )}
      {!exhausted && blocked && (
        <p className="hint">已达到保护阈值，暂停入队。可在下方「额度保护」查看设置。</p>
      )}
      {ready && errors[v.status] && <p className="hint">{errors[v.status]}</p>}
      {v.received && (
        <p className="success" role="status">
          已确认 Codex 原生队列接收。是否开始执行请查看原对话。
        </p>
      )}
      <div className="row heading">
        <h1>
          {draft ? (review ? '确认定时消息' : draft.version ? '重新安排' : '新建定时消息') : '定时消息'}
        </h1>
        {!draft && (
          <button className="primary" disabled={!ready} onClick={() => open()}>
            ＋ 新建定时消息
          </button>
        )}
        {draft && (
          <button disabled={busy} onClick={review ? () => R(null) : close}>
            {review ? '返回编辑' : '取消编辑'}
          </button>
        )}
      </div>
      {note && <p role="status">{note}</p>}
      {draft && !review && (
        <fieldset disabled={busy} className="compose">
          <label>
            项目
            <select
              value={project}
              onChange={(e) => {
                P(e.target.value);
                patch({ target: '' });
              }}
            >
              <option value="">全部项目</option>
              {dirs.map((d) => (
                <option key={d} value={d}>
                  {d}
                </option>
              ))}
            </select>
          </label>
          <label>
            目标对话
            <select value={draft.target} onChange={(e) => patch({ target: e.target.value })}>
              <option value="">选择已有对话</option>
              {dirs
                .filter((p) => !project || p === project)
                .map((p) => (
                  <optgroup key={p} label={p}>
                    {v.threads
                      .filter((t) => t.project === p)
                      .map((t) => (
                        <option key={t.id} value={t.id}>
                          {short(t)}
                        </option>
                      ))}
                  </optgroup>
                ))}
            </select>
          </label>
          <label>
            消息内容
            <textarea
              ref={textarea}
              rows={4}
              value={draft.body}
              placeholder="输入要定时发送给 Codex 的消息"
              onChange={(e) => patch({ body: e.target.value })}
            />
          </label>
          <div className="row segments">
            {[15, 30, 60].map((m) => (
              <button
                key={m}
                aria-pressed={!draft.fixed && draft.unit === 60 && draft.minutes === String(m)}
                onClick={() => patch({ fixed: false, minutes: String(m), unit: 60 })}
              >
                {m === 60 ? '1 小时' : m + ' 分钟'}
              </button>
            ))}
            <button aria-pressed={draft.fixed} onClick={() => patch({ fixed: true })}>
              指定时间
            </button>
          </div>
          {draft.fixed ? (
            <label>
              本地时间 · {Intl.DateTimeFormat().resolvedOptions().timeZone}
              <input
                type="datetime-local"
                step="1"
                value={draft.date}
                onChange={(e) => patch({ date: e.target.value })}
              />
            </label>
          ) : (
            <div className="row duration">
              延后
              <input
                aria-label="自定义时长"
                type="number"
                min="1"
                value={draft.minutes}
                onChange={(e) => patch({ minutes: e.target.value })}
              />
              <select
                aria-label="时长单位"
                value={draft.unit}
                onChange={(e) => patch({ unit: Number(e.target.value) })}
              >
                <option value={60}>分钟</option>
                <option value={1}>秒</option>
                <option value={3600}>小时</option>
              </select>
            </div>
          )}
          <small>暂不能核实 5 小时和每周额度的实际重置，重置触发不可用。</small>
          <button className="primary wide" disabled={!target || !draft.body.trim()} onClick={prepare}>
            核对定时消息
          </button>
        </fieldset>
      )}
      {review && (
        <div className="review">
          <strong>{target ? short(target) : '目标已失效'}</strong>
          <small>{target?.project}</small>
          <p>
            {review.when.kind === 'at'
              ? new Date(review.when.at * 1000).toLocaleString() +
                ' · ' +
                Intl.DateTimeFormat().resolvedOptions().timeZone
              : '确认后 ' +
                draft!.minutes +
                ({ 1: ' 秒', 60: ' 分钟', 3600: ' 小时' } as Record<number, string>)[draft!.unit]}{' '}
            入队
          </p>
          <pre className="preview-body">{review.body}</pre>
          <label>
            <input
              type="checkbox"
              checked={review.accept_queue}
              onChange={(e) => R({ ...review, accept_queue: e.target.checked })}
            />{' '}
            到点加入 Codex 原生队列，忙碌时也可排队。接收后可能无法撤回。
          </label>
          <p className="hint">
            保持 Pacer 和 Codex 运行。未加载的对话可能需要打开后才执行。额度不足时等待恢复。
          </p>
          <button
            className="primary wide"
            disabled={!target || busy || !review.accept_queue}
            onClick={() =>
              void run(async () => {
                await live.save(s.epoch, review);
                close();
              }, '已安排，关掉面板后仍会计时。')
            }
          >
            确认定时发送
          </button>
        </div>
      )}
      {!draft && ready && !s.tasks.length && (
        <div className="empty">
          <span>没有待发消息</span>
          <small>选择对话，写好消息，再设定发送时间。</small>
        </div>
      )}
      {!draft &&
        s.tasks.map((t) => {
          const p = plans.find((p) => p.id === t.id),
            c = v.threads.find((c) => c.id === t.target),
            a = s.unresolved.find((a) => a.task === t.id),
            sending = v.pending === t.id;
          return (
            <article key={t.id}>
              <div className="row">
                <strong>{p ? time(p.due) : '草稿'}</strong>
                <span>
                  {sending
                    ? '正在核对并入队'
                    : a
                      ? '送达待确认'
                      : p?.paused
                        ? '已暂停'
                        : (reasons[v.reasons[t.id]] ?? '正在检查')}
                </span>
              </div>
              <small>{c ? short(c) + ' · ' + c.project : '目标待核实'}</small>
              <p>{t.preview}</p>
              {a && !sending && <p>可能已经发出，请先核对原对话。不会自动重发。</p>}
              {action?.t.id === t.id ? (
                <div role="alert">
                  {action.ack ? '确认已收到并清除本地任务？' : '确认删除这条定时消息？'}
                  <button
                    disabled={busy || sending}
                    onClick={() =>
                      void run(async () => {
                        if (action.ack) await live.ack(s.epoch, action.ack);
                        else await api.remove(s.epoch, action.t);
                        A(null);
                      }, '已移除')
                    }
                  >
                    确认
                  </button>
                  <button onClick={() => A(null)}>返回</button>
                </div>
              ) : (
                !sending && (
                  <div>
                    {a ? (
                      <button disabled={busy} onClick={() => A({ t, ack: a.id })}>
                        已收到，移除
                      </button>
                    ) : (
                      <>
                        <button
                          disabled={busy}
                          onClick={() =>
                            void run(async () => {
                              const body = await api.body(s.epoch, t.id);
                              D({
                                ...blank(),
                                id: t.id,
                                version: t.version,
                                target: t.target,
                                body,
                                fixed: true,
                                date: p ? localInput(p.due) : '',
                              });
                            }, '')
                          }
                        >
                          编辑时间或内容
                        </button>
                        {p && (
                          <button
                            disabled={busy}
                            onClick={() =>
                              void run(
                                () => plansApi.pause(s.epoch, t, !p.paused),
                                p.paused ? '已恢复' : '已暂停',
                              )
                            }
                          >
                            {p.paused ? '恢复' : '暂停'}
                          </button>
                        )}
                        <button disabled={busy} onClick={() => A({ t })}>
                          取消任务
                        </button>
                      </>
                    )}
                  </div>
                )
              )}
            </article>
          );
        })}
      {!draft && (
        <footer>
          {q && <small>额度更新于 {time(q.at)} · 仅保护 Pacer 新发送的消息</small>}
          {ready && <Limits key={v.revision} v={v} epoch={s.epoch} done={reload} />}
          <div className="power">{power}</div>
        </footer>
      )}
      <CapsuleControls />
    </main>
  );
}
