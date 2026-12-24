import { useState, useEffect } from 'react';
import type { Report } from './fixture';
import { guards, type Inputs, type Level, type Rule, type Settings, type Overlap } from './guards';
import { Select } from './Select';
import { QuotaBar } from './QuotaBar';
import { useTheme } from './themes';

type Props = { epoch: string; s: Settings; r: Report | null; run: (f: () => Promise<void>) => void };
const actions = { Notify: '系统通知', Alert: '面板提醒', Countdown: '倒计时暂停', Stop: '立即暂停' };
const wlabel = (w: Level['window']) => (w === 'FiveHours' ? '5 小时' : '每周');
const fmt = (m: number) => [Math.floor(m / 60), m % 60].map((n) => String(n).padStart(2, '0')).join(':');
const min = (v: string) => {
  const [h, m] = v.split(':').map(Number);
  return h * 60 + m;
};
const time = (t: number) => (Number.isFinite(t) && t > 0 ? new Date(t * 1000).toLocaleString() : '暂不可用');
const newId = () => crypto.getRandomValues(new Uint32Array(1))[0];
const newRule = (): Rule => ({
  revision: newId(),
  days: 127,
  all_day: true,
  start: 540,
  end: 1080,
  levels: [
    { id: 1, window: 'FiveHours', threshold: 20, action: 'Countdown' },
    { id: 2, window: 'Week', threshold: 10, action: 'Alert' },
  ],
});

export function GuardDesk({ epoch, s, r, run }: Props) {
  const [theme] = useTheme();
  const [draft, edit] = useState<Rule[] | null>(null),
    [base, setBase] = useState(0),
    [inputs, setInputs] = useState<Inputs | null>(null),
    [used, setUsed] = useState(false);
  const [check, setCheck] = useState<{ rules: Rule[]; conflict: Overlap | null; invalid: boolean } | null>(null);
  useEffect(() => {
    if (!draft) {
      setCheck(null);
      return;
    }
    let live = true;
    guards
      .inspect(epoch, draft)
      .then((conflict) => {
        if (live) setCheck({ rules: draft, conflict, invalid: false });
      })
      .catch(() => {
        if (live) setCheck({ rules: draft, conflict: null, invalid: true });
      });
    return () => {
      live = false;
    };
  }, [draft, epoch]);
  const rows = draft ?? s.rules,
    cfg = inputs ?? s.inputs;
  const set = (n: number, x: Rule) => edit(rows.map((r, i) => (i === n ? x : r)));
  const change = (p: Partial<Inputs>) => setInputs({ ...cfg, ...p });
  const q = r?.quota;
  const reading = (p: number | null | undefined) => (p != null && q?.usable ? (used ? 100 - p : p) + '%' : '暂不可用');
  const pctValue = (p: number | null | undefined) => (p != null && q?.usable ? (used ? 100 - p : p) : 0);
  const [signal, setSignal] = useState('');
  const act = r?.guard;
  const rule = s.rules.find((rule) => rule.revision === act?.current_rule);
  const activeRule = rule
    ? '规则 ' + (s.rules.indexOf(rule) + 1) + ' · ' + (rule.all_day ? '全天' : fmt(rule.start) + '–' + fmt(rule.end))
    : '无生效规则';

  return (
    <section aria-label="额度保护">
      <div className="heading">
        <h2>额度与保护</h2>
        <button onClick={() => run(() => guards.refresh(epoch))}>重新读取额度</button>
      </div>

      <div className="quota">
        <div>
          <div className="quota-top">
            <span>5 小时{used ? '已用' : '剩余'}</span>
            <strong>{reading(q?.five)}</strong>
          </div>
          <QuotaBar value={pctValue(q?.five)} barStyle={theme.barStyle} />
          <small>模拟重置 {q?.five_reset ? time(q.five_reset) : '暂不可用'}</small>
        </div>
        <div>
          <div className="quota-top">
            <span>每周{used ? '已用' : '剩余'}</span>
            <strong>{reading(q?.week)}</strong>
          </div>
          <QuotaBar value={pctValue(q?.week)} secondary barStyle={theme.barStyle} />
          <small>模拟重置 {q?.week_reset ? time(q.week_reset) : '暂不可用'}</small>
        </div>
      </div>

      <div className="surface-card">
        <label className="check-row">
          <input type="checkbox" className="switch" checked={used} onChange={(e) => setUsed(e.target.checked)} />
          <span>显示已用比例（规则始终按剩余比例）</span>
        </label>
        <label className="check-row">
          <input
            type="checkbox"
            className="switch"
            checked={q?.manual_recovery ?? false}
            onChange={(e) => {
              const v = e.target.checked;
              run(() => guards.recovery(epoch, v));
            }}
          />
          <span>额度数据失效后，必须手动刷新成功才恢复调度</span>
        </label>
        <small className="mt-2">
          上次有效读取：{q?.sampled_at != null ? time(q.sampled_at) : '暂无'}。
          {q?.needs_manual ? '等待手动刷新成功后恢复。' : ''}
        </small>
        <small className="mt-1">
          本地检查：{r ? time(r.now) : '等候后台运行'}。
          {act?.stale
            ? '额度数据失效，暂停新的模拟投递。'
            : act?.exhausted
              ? '额度已耗尽，放行也不会派发。'
              : act?.stopped
                ? '已暂停 Pacer 模拟发送。'
                : act?.pause_new
                  ? '保护条件命中，阻止新的模拟投递。'
                  : '无额度阻断。'}
        </small>
        <small className="mt-1">
          当前本地时段：{activeRule}。最近阻断：{s.last_block ?? '无'}。不具备已核实的原生中断能力。
        </small>
        <small className="mt-1">
          系统通知：
          {['未请求授权', '已允许', '已拒绝，改在面板提示', '不可用，改在面板提示'][s.permission] ?? '不可用'}
          。不会显示任务正文。
        </small>
        {s.permission === 0 && (
          <div className="row mt-2">
            <button onClick={() => run(() => guards.notify(epoch))}>启用系统通知</button>
          </div>
        )}
      </div>

      {s.notice && <p role="status">{s.notice}</p>}

      {act && act.active.length > 0 && (
        <aside aria-label="当前保护">
          <strong>当前命中的阈值</strong>
          <p>受规则限制的 Pacer 待发目标：{r?.affected_targets ?? 0} 个。正在运行的真实 Codex 对话数未知。</p>
          {act.deadline !== null && (
            <p>核心倒计时：{Math.max(0, act.deadline - (r?.now ?? 0))} 秒。关闭窗口不会放行。</p>
          )}
          {act.active.map((k) => {
            const rule = s.rules.find((v) => v.revision === k.rule),
              lv = rule?.levels.find((l) => l.id === k.threshold && l.window === k.window);
            if (!lv) return null;
            return (
              <div key={[k.rule, k.window, k.cycle, k.threshold].join('/')} className="rule-card">
                <b>
                  规则 {s.rules.indexOf(rule!) + 1} · {wlabel(k.window)}剩余 ≤ {lv.threshold}% · {actions[lv.action]}
                </b>
                <small>
                  当前剩余 {k.window === 'Week' ? q?.week : q?.five}% · 预计重置{' '}
                  {time((k.window === 'Week' ? q?.week_reset : q?.five_reset) ?? 0)}
                </small>
                <div className="row mt-2">
                  <button onClick={() => run(() => guards.reply(epoch, s.version, k, 'Allow'))}>放行此阈值</button>
                  <button onClick={() => run(() => guards.reply(epoch, s.version, k, 'Snooze'))}>15 分钟后提醒</button>
                  <button onClick={() => run(() => guards.reply(epoch, s.version, k, 'Window'))}>
                    本窗口本周期不拦截
                  </button>
                  {lv.action === 'Countdown' && !act.stopped && (
                    <button className="primary" onClick={() => run(() => guards.reply(epoch, s.version, k, 'Stop'))}>
                      现在暂停 Pacer
                    </button>
                  )}
                </div>
              </div>
            );
          })}
          <small>只控制本地模拟发送，不中断 Codex 正在运行的工作。</small>
        </aside>
      )}

      <details>
        <summary>停机后的原生新工作</summary>
        <p>当前只有模拟事件源。未接入真实 Codex 新任务监测或中断；Pacer 自己的派发仍受额度保护。</p>
        <label className="field-label">
          观察到新的手动工作时
          <Select
            aria-label="原生新工作偏好"
            value={s.native.ask_again ? 'ask' : 'ignore'}
            onChange={(e) => {
              const ask = e.target.value === 'ask';
              run(() => guards.nativePref(epoch, ask));
            }}
          >
            <option value="ask">再次询问（默认）</option>
            <option value="ignore">不干预原生新工作</option>
          </Select>
        </label>
        <button
          onClick={() =>
            run(async () => {
              const v = await guards.nativeStart(epoch);
              setSignal(
                {
                  Asked: '已询问',
                  Ignored: '按偏好不干预',
                  NotStopped: '当前未处于停止派发状态',
                  Duplicate: '已处理该事件',
                  Unavailable: '当前数据不可用，不采取干预',
                }[v],
              );
            })
          }
        >
          模拟观察到原生新工作
        </button>
        {signal && <small className="mt-2">{signal}</small>}
      </details>

      {s.native.pending && (
        <aside aria-label="原生新工作询问">
          <strong>停止派发后，检测到 {s.native.pending.count} 个新的模拟原生工作。</strong>
          <p>没有中断证据，不会自动停止。你要自行处理，还是对此次工作不干预？两项都不会放行 Pacer。</p>
          <div className="row mt-2">
            {['我会手动处理', '本次不干预'].map((label) => (
              <button key={label} onClick={() => run(() => guards.nativeAck(epoch, s.native.pending!.last_event))}>
                {label}
              </button>
            ))}
          </div>
        </aside>
      )}

      <details>
        <summary>保护规则 · {s.rules.length} 条</summary>
        {draft === null ? (
          <>
            <ul className="rule-list">
              {s.rules.map((r, i) => (
                <li key={r.revision}>
                  <span>
                    规则 {i + 1} · {r.all_day ? '全天' : fmt(r.start) + '–' + fmt(r.end)}
                  </span>
                  <span className="badge">{r.levels.length} 个阈值</span>
                </li>
              ))}
            </ul>
            <button
              onClick={() => {
                setBase(s.version);
                edit(structuredClone(s.rules));
              }}
            >
              编辑规则
            </button>
          </>
        ) : (
          <>
            <p>时段按本地星期，结束早于开始表示跨午夜。两个生效时段不能重叠。</p>
            {rows.map((rule, idx) => (
              <fieldset key={rule.revision} className="rule-card">
                <legend>规则 {idx + 1}</legend>
                <div className="days">
                  {['一', '二', '三', '四', '五', '六', '日'].map((d, n) => (
                    <label key={d}>
                      <input
                        type="checkbox"
                        className="day-check"
                        checked={!!(rule.days & (1 << n))}
                        onChange={() => set(idx, { ...rule, days: rule.days ^ (1 << n) })}
                      />
                      {d}
                    </label>
                  ))}
                </div>
                <label className="check-row">
                  <input
                    type="checkbox"
                    className="switch"
                    checked={rule.all_day}
                    onChange={(e) => set(idx, { ...rule, all_day: e.target.checked })}
                  />
                  <span>全天</span>
                </label>
                {!rule.all_day && (
                  <div className="row my-2">
                    <label className="inline-field">
                      开始
                      <input
                        type="time"
                        value={fmt(rule.start)}
                        onChange={(e) => set(idx, { ...rule, start: min(e.target.value) })}
                      />
                    </label>
                    <label className="inline-field">
                      结束
                      <input
                        type="time"
                        value={fmt(rule.end)}
                        onChange={(e) => set(idx, { ...rule, end: min(e.target.value) })}
                      />
                    </label>
                  </div>
                )}
                <p>每个窗口独立设置；删除某窗口的全部阈值即可禁用。</p>
                {rule.levels.map((l, j) => {
                  const lev = (delta: Partial<Level>) =>
                    set(idx, { ...rule, levels: rule.levels.map((x, i) => (i === j ? { ...x, ...delta } : x)) });
                  return (
                    <div key={l.id} className="level">
                      <label>
                        额度窗口
                        <Select
                          size="sm"
                          value={l.window}
                          onChange={(e) => lev({ window: e.target.value as Level['window'] })}
                        >
                          <option value="FiveHours">5 小时</option>
                          <option value="Week">周</option>
                        </Select>
                      </label>
                      <label>
                        剩余 ≤
                        <input
                          type="number"
                          min="0"
                          max="100"
                          step="0.1"
                          value={l.threshold}
                          onChange={(e) => lev({ threshold: e.target.valueAsNumber })}
                        />
                        %
                      </label>
                      <label>
                        动作
                        <Select
                          size="sm"
                          value={l.action}
                          onChange={(e) => lev({ action: e.target.value as Level['action'] })}
                        >
                          {Object.entries(actions).map(([k, v]) => (
                            <option key={k} value={k}>
                              {v}
                            </option>
                          ))}
                        </Select>
                      </label>
                      <button
                        className="btn-ghost btn-danger"
                        onClick={() => set(idx, { ...rule, levels: rule.levels.filter((_, i) => i !== j) })}
                      >
                        删除阈值
                      </button>
                    </div>
                  );
                })}
                <div className="row mt-2">
                  <button
                    onClick={() =>
                      set(idx, {
                        ...rule,
                        levels: [...rule.levels, { id: newId(), window: 'Week', threshold: 10, action: 'Notify' }],
                      })
                    }
                  >
                    增加阈值
                  </button>
                  <button className="btn-ghost btn-danger" onClick={() => edit(rows.filter((_, i) => i !== idx))}>
                    移除规则
                  </button>
                </div>
              </fieldset>
            ))}
            <div className="row mt-2">
              <button onClick={() => edit([...rows, newRule()])}>新增规则</button>
            </div>
            {check?.rules === draft && check.conflict && (
              <p role="alert">
                规则 {check.conflict.first + 1} 与规则 {check.conflict.second + 1} 重叠：周
                {['一', '二', '三', '四', '五', '六', '日'][check.conflict.day]} {fmt(check.conflict.start)}–
                {fmt(check.conflict.end)}。
              </p>
            )}
            {check?.invalid && check.rules === draft && <p role="alert">请检查生效日、时间和阈值。</p>}
            <div className="row mt-3">
              <button
                className="primary"
                disabled={!check || check.rules !== draft || !!check.conflict || check.invalid}
                onClick={() =>
                  run(async () => {
                    await guards.setRules(epoch, base, rows);
                    edit(null);
                  })
                }
              >
                保存全部规则
              </button>
              <button onClick={() => edit(null)}>取消编辑</button>
            </div>
          </>
        )}
      </details>

      <details>
        <summary>模拟数据与接收结果</summary>
        <p>只影响当前演示，收到模拟回执才移除任务。</p>
        <fieldset className="rule-card">
          <legend>模拟输入</legend>
          <div className="compose-grid">
            {(['five', 'week'] as const).map((k) => (
              <label key={k} className="field-label">
                {k === 'five' ? '5 小时' : '每周'}剩余 %
                <input
                  type="number"
                  min="0"
                  max="100"
                  step="0.1"
                  value={cfg[k]}
                  onChange={(e) => change({ [k]: e.target.valueAsNumber })}
                />
              </label>
            ))}
          </div>
          <label className="field-label">
            倒计时（秒）
            <input
              type="number"
              min="1"
              max="3600"
              value={cfg.countdown}
              onChange={(e) => change({ countdown: e.target.valueAsNumber })}
            />
          </label>
          {(
            [
              ['online', '模拟网络连通'],
              ['fresh', '模拟额度为新鲜数据'],
              ['idle', '模拟目标空闲'],
            ] as const
          ).map(([k, label]) => (
            <label key={k} className="check-row">
              <input
                type="checkbox"
                className="switch"
                checked={cfg[k]}
                onChange={(e) => change({ [k]: e.target.checked })}
              />
              <span>{label}</span>
            </label>
          ))}
          <label className="field-label mt-3">
            模拟投递结果
            <Select
              value={cfg.reply}
              onChange={(e) => change({ reply: e.target.value as Inputs['reply'] })}
            >
              {Object.entries({
                Accepted: '已收到 · 开始情况未知',
                AcceptedStarted: '已收到且有开始执行证据',
                AcceptedQueued: '已收到但回执时尚未开始',
                LostAck: '回执丢失，下次核对成功',
                Unknown: '结果未知，不自动重发',
                Rejected: '明确拒收',
              }).map(([k, v]) => (
                <option key={k} value={k}>
                  {v}
                </option>
              ))}
            </Select>
          </label>
          <button
            className="primary"
            onClick={() =>
              run(async () => {
                await guards.setInputs(epoch, cfg);
                setInputs(null);
              })
            }
          >
            应用模拟数据
          </button>
        </fieldset>
      </details>
    </section>
  );
}
