import { useLayoutEffect, useEffect, useMemo, useState, useRef, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, plansApi, type Plan, type Snapshot, type Task, type UsageSample } from './ipc';
import type { Rule } from './guards';
import { CapsuleControls } from './CapsuleControls';
import { Select } from './Select';
import { DateTimePicker } from './DateTimePicker';
import { MascotLogo } from './MascotLogo';
import { QuotaBar } from './QuotaBar';
import { ThemeHeaderControl } from './ThemeSwitcher';
import { useTheme, type ThemeSpec } from './themes';
import { threadDirectory, type Project, type Thread } from './threadDirectory';

export type LiveView = {
  quota: UsageSample | null;
  projects: Project[] | null;
  threads: Thread[];
  received: boolean;
  queue_accepted: boolean;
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
  save: (epoch: string, message: Message) => invoke<number>('live_save', { epoch, message }),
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

function Quota({
  label,
  n,
  reset,
  secondary = false,
  barStyle,
}: {
  label: string;
  n: number;
  reset: number;
  secondary?: boolean;
  barStyle: ThemeSpec['barStyle'];
}) {
  const pct = Math.round(n * 10) / 10;
  return (
    <div className="balance">
      <div>
        <span>{label}剩余</span>
        <span className="quota-value-group">
          <b>{pct}%</b>
          <span className="quota-pct-badge">{pct}%</span>
        </span>
      </div>
      <QuotaBar value={n} ariaLabel={label + '剩余'} secondary={secondary} barStyle={barStyle} />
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
        <label className="inline-field">
          5 小时{' '}
          <input type="number" min="0" max="100" value={five} onChange={(e) => F(Number(e.target.value))} />%
        </label>
        <label className="inline-field">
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
      {msg && <small>{msg}</small>}
    </details>
  );
}

const statusTone = (reasonKey: string | undefined, paused: boolean, unresolved: boolean, sending: boolean) => {
  if (sending) return 'badge info';
  if (unresolved || reasonKey === 'missed' || reasonKey === 'target') return 'badge danger';
  if (reasonKey === 'guard' || reasonKey === 'quota' || reasonKey === 'verify' || reasonKey === 'due')
    return 'badge warn';
  if (paused) return 'badge';
  return 'badge success';
};

export function LivePanel({ s, plans, v, reload, power }: Props) {
  const [theme] = useTheme();
  const [draft, D] = useState<Draft | null>(null),
    [acknowledged, acknowledge] = useState(false),
    [savedHere, setSavedHere] = useState(false),
    [busy, B] = useState(false),
    [note, N] = useState('');
  const [project, P] = useState(''),
    [action, A] = useState<{ t: Task; ack?: string } | null>(null);
  const [preserved, setPreserved] = useState<{
    draft: Draft;
    project: string;
    acknowledged: boolean;
    initial: Draft;
  } | null>(null);
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const [navPhase, setNavPhase] = useState<'idle' | 'entering' | 'returning'>('idle');
  const [leavingCompose, setLeavingCompose] = useState<{ title: string } | null>(null);
  const initialDraftRef = useRef<Draft | null>(null);
  const navTimerRef = useRef<number | null>(null);
  const homeNewBtnRef = useRef<HTMLButtonElement>(null);
  const textarea = useRef<HTMLTextAreaElement>(null);
  const inFlight = useRef(false);
  // LivePanel is keyed by binding epoch. Bridge the refresh after a successful save.
  const needsConsent = !v.queue_accepted && !savedHere;
  const ready = s.mode === 'Ready' && !!v.quota;
  const [focusTarget, setFocusTarget] = useState<{ kind: 'editor' | 'home'; seq: number }>({ kind: 'editor', seq: 0 });
  const prefersReducedMotion = () =>
    typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;

  const scheduleFocus = (kind: 'editor' | 'home', delayMs: number) => {
    window.setTimeout(() => {
      setFocusTarget((prev) => ({ kind, seq: prev.seq + 1 }));
    }, delayMs);
  };

  const beginTransition = (phase: 'entering' | 'returning', target: 'editor' | 'home' | null) => {
    if (navTimerRef.current !== null) {
      window.clearTimeout(navTimerRef.current);
      navTimerRef.current = null;
    }
    const reduced = prefersReducedMotion();
    if (reduced) {
      setNavPhase('idle');
      setLeavingCompose(null);
      if (target) requestAnimationFrame(() => setFocusTarget((prev) => ({ kind: target, seq: prev.seq + 1 })));
      return;
    }
    setNavPhase(phase);
    if (target) scheduleFocus(target, 215);
    navTimerRef.current = window.setTimeout(() => {
      navTimerRef.current = null;
      setNavPhase('idle');
      setLeavingCompose(null);
    }, 215);
  };

  useLayoutEffect(() => {
    if (!focusTarget.seq) return;
    if (focusTarget.kind === 'home') {
      const btn = homeNewBtnRef.current;
      if (btn && btn.isConnected) btn.focus({ preventScroll: true });
      return;
    }
    const field = textarea.current;
    if (!field) return;
    field.focus({ preventScroll: true });
    field.scrollIntoView({ block: 'nearest' });
    // An inactive WebView may receive the navigation before AppKit grants
    // keyboard focus. Retry on activation without stealing it from a control.
    const focus = () => {
      if (field.isConnected && (document.activeElement === document.body || document.activeElement === field)) {
        field.focus({ preventScroll: true });
      }
    };
    const frame = requestAnimationFrame(focus);
    window.addEventListener('focus', focus, { once: true });
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener('focus', focus);
    };
  }, [focusTarget]);

  useEffect(() => {
    void invoke('set_panel_editing', { editing: !!draft }).catch(() => {});
  }, [!!draft]);

  useEffect(
    () => () => {
      if (navTimerRef.current !== null) window.clearTimeout(navTimerRef.current);
      void invoke('set_panel_editing', { editing: false }).catch(() => {});
    },
    [],
  );

  const openCompose = (quick = false) => {
    if (!ready || inFlight.current) return;
    N('');
    A(null);
    setConfirmDiscard(false);
    setLeavingCompose(null);
    if (draft) {
      if (quick && !draft.body.trim()) D({ ...draft, body: '继续' });
      setFocusTarget((prev) => ({ kind: 'editor', seq: prev.seq + 1 }));
      return;
    }
    if (preserved && !quick) {
      initialDraftRef.current = preserved.initial;
      D(preserved.draft);
      P(preserved.project);
      acknowledge(preserved.acknowledged);
      setPreserved(null);
    } else {
      const base = blank();
      initialDraftRef.current = base;
      D({ ...base, body: quick ? '继续' : '' });
      P('');
      acknowledge(false);
      if (quick) setPreserved(null);
    }
    beginTransition('entering', 'editor');
  };
  useEffect(() => {
    const listener = (e: Event) => openCompose((e as CustomEvent<boolean>).detail);
    window.addEventListener('pacer-new-draft', listener);
    return () => window.removeEventListener('pacer-new-draft', listener);
  }, [ready, draft, preserved]);
  const patch = (x: Partial<Draft>) => {
    if (draft) D({ ...draft, ...x });
    N('');
    if (confirmDiscard) setConfirmDiscard(false);
  };
  const { projects, groups, labels } = useMemo(
    () => threadDirectory(v.projects ?? [], v.threads),
    [v.projects, v.threads],
  );
  const selectedProject = projects.get(project);
  const hasThreads = project ? !!groups.get(project)?.length : labels.size > 0;
  const target = v.threads.find((c) => c.id === draft?.target && (!project || c.project === project));
  const targetProject = target?.project ? projects.get(target.project) : undefined;
  const emptyHint = !v.projects
    ? '暂时无法读取侧边栏项目'
    : selectedProject?.id.startsWith('chatgpt:')
      ? 'ChatGPT 项目暂不支持定时发送'
      : '暂无可选的 Codex 对话';
  const isDirty = useMemo(() => {
    if (!draft) return false;
    const base = initialDraftRef.current ?? blank();
    if (draft.version !== null) {
      return (
        draft.body !== base.body ||
        draft.target !== base.target ||
        draft.fixed !== base.fixed ||
        draft.date !== base.date ||
        draft.minutes !== base.minutes ||
        draft.unit !== base.unit
      );
    }
    return (
      draft.body.trim().length > 0 ||
      draft.target !== '' ||
      project !== '' ||
      draft.fixed ||
      draft.date !== '' ||
      draft.minutes !== '15' ||
      draft.unit !== 60 ||
      acknowledged
    );
  }, [draft, project, acknowledged]);

  const leaveCompose = (mode: 'keep' | 'discard', focusHome = true) => {
    if (!draft) return;
    setLeavingCompose({ title: draft.version ? '重新安排' : '新建定时消息' });
    if (mode === 'keep') {
      setPreserved({
        draft,
        project,
        acknowledged,
        initial: initialDraftRef.current ?? blank(),
      });
    } else {
      setPreserved(null);
    }
    initialDraftRef.current = null;
    D(null);
    acknowledge(false);
    P('');
    N('');
    setConfirmDiscard(false);
    beginTransition('returning', focusHome ? 'home' : null);
  };

  const requestBack = () => {
    if (!draft || busy) return;
    if (!isDirty) {
      leaveCompose('discard', true);
      return;
    }
    setConfirmDiscard(true);
  };

  useEffect(() => {
    if (!draft) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || e.isComposing || e.keyCode === 229) return;
      if (document.querySelector('.theme-popover, .dt-sheet, .select-menu')) return;
      e.preventDefault();
      if (confirmDiscard) {
        setConfirmDiscard(false);
        textarea.current?.focus({ preventScroll: true });
        return;
      }
      requestBack();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [draft, busy, isDirty, confirmDiscard, project, acknowledged]);
  const run = async (f: () => Promise<void | string>, msg = '') => {
    if (inFlight.current) return;
    inFlight.current = true;
    B(true);
    N('');
    try {
      const result = await f();
      N(result ?? msg);
      reload();
    } catch {
      N('未完成，请核对目标、任务状态与时间后重试。');
    } finally {
      inFlight.current = false;
      B(false);
    }
  };
  const schedule = () => {
    if (!ready || !draft || !target || !draft.body.trim() || (needsConsent && !acknowledged)) return;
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
    void run(async () => {
      const due = await live.save(s.epoch, {
        id: draft.id,
        version: draft.version,
        target: draft.target,
        body: draft.body,
        when: draft.fixed ? { kind: 'at', at } : { kind: 'after', seconds },
        accept_queue: needsConsent && acknowledged,
      });
      setSavedHere(true);
      leaveCompose('discard', true);
      if (plans.some((p) => p.id === draft.id && p.paused)) return '已保存，任务仍处于暂停状态。';
      return '已安排，预计 ' + time(due) + ' 入队。';
    });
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
        await checkPanel(v);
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
  const maxUsedPct = q ? Math.round(Math.max(100 - q.five, 100 - q.week)) : 0;
  const status =
    s.mode === 'Standby'
      ? '请先打开 Codex'
      : ready
        ? '已连接 Codex'
        : (errors[v.status] ?? '正在核验当前账号…');
  const homePaneClass = [
    'panel-pane home-pane',
    draft ? (navPhase === 'entering' ? 'is-leaving-enter' : 'is-hidden') : navPhase === 'returning' ? 'is-entering-back' : '',
  ]
    .filter(Boolean)
    .join(' ');
  const composePaneClass = ['panel-pane compose-pane', navPhase === 'entering' ? 'is-entering' : '']
    .filter(Boolean)
    .join(' ');

  return (
    <main className={draft ? 'live editing' : 'live'}>
      <header className={`app-header ${theme.peeking ? 'has-peeking-cat' : ''}`}>
        <div className="brand">
          <MascotLogo theme={theme.id} size="md" usedPercent={maxUsedPct} />
          <span>Codex Pacer</span>
        </div>
        <div className="header-actions">
          <span className={ready ? 'status-pill connected' : s.mode === 'Standby' ? 'status-pill' : 'status-pill warn'}>
            {status}
          </span>
          <ThemeHeaderControl />
          <button
            className="refresh"
            disabled={busy || s.mode === 'Standby'}
            onClick={() => void run(live.refresh, '已请求刷新')}
          >
            <svg
              viewBox="0 0 24 24"
              width="13"
              height="13"
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
              strokeLinecap="round"
              strokeLinejoin="round"
              aria-hidden="true"
            >
              <path d="M21 12a9 9 0 1 1-2.64-6.36" />
              <path d="M21 3v6h-6" />
            </svg>
            刷新
          </button>
        </div>
      </header>
      <div className="panel-stage">
        <section className={homePaneClass} aria-hidden={!!draft}>
          {q && (
            <div className="balances">
              <Quota label="5 小时" n={q.five} reset={q.five_reset} barStyle={theme.barStyle} />
              <Quota label="本周" n={q.week} reset={q.week_reset} secondary barStyle={theme.barStyle} />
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
            <div className="home-heading-title">
              <h1>定时消息</h1>
              {preserved && <span className="draft-badge">有草稿</span>}
            </div>
            <button ref={homeNewBtnRef} className="primary" disabled={!ready || !!draft} onClick={() => openCompose()}>
              ＋ 新建定时消息
            </button>
          </div>
          {note && <p role="status">{note}</p>}
          {ready && !s.tasks.length && (
            <div className="empty">
              <div className="empty-icon" aria-hidden="true">
                <svg
                  viewBox="0 0 24 24"
                  width="18"
                  height="18"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.8"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                >
                  <path d="M22 2 11 13" />
                  <path d="m22 2-7 20-4-9-9-4Z" />
                </svg>
              </div>
              <span>没有待发消息</span>
              <small>选择对话，写好消息，再设定发送时间。</small>
            </div>
          )}
          {s.tasks.length > 0 && (
            <div className="task-group">
              {s.tasks.map((t) => {
                const p = plans.find((p) => p.id === t.id),
                  c = v.threads.find((c) => c.id === t.target),
                  group = c?.project ? projects.get(c.project) : undefined,
                  a = s.unresolved.find((a) => a.task === t.id),
                  sending = v.pending === t.id;
                const label = sending
                  ? '正在核对并入队'
                  : a
                    ? '送达待确认'
                    : p?.paused
                      ? '已暂停'
                      : (reasons[v.reasons[t.id]] ?? '正在检查');
                return (
                  <article key={t.id}>
                    <div className="task-head">
                      <strong className="task-time">{p ? time(p.due) : '草稿'}</strong>
                      <span className={statusTone(v.reasons[t.id], !!p?.paused, !!a, sending)}>{label}</span>
                    </div>
                    <div className="task-meta">
                      {c ? (
                        <span>
                          {labels.get(c.id) ?? c.title}
                          {group && <> · <span title={group.tooltip}>{group.label}</span></>}
                        </span>
                      ) : '目标待核实'}
                    </div>
                    <p className="task-preview">{t.preview}</p>
                    {a && !sending && <p className="hint">可能已经发出，请先核对原对话。不会自动重发。</p>}
                    {action?.t.id === t.id ? (
                      <div role="alert">
                        <span>{action.ack ? '确认已收到并清除本地任务？' : '确认删除这条定时消息？'}</span>
                        <div className="row">
                          <button
                            className="primary"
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
                      </div>
                    ) : (
                      !sending && (
                        <div className="task-actions">
                          {a ? (
                            <button className="primary" disabled={busy} onClick={() => A({ t, ack: a.id })}>
                              已收到，移除
                            </button>
                          ) : (
                            <>
                              <button
                                disabled={busy}
                                onClick={() =>
                                  void run(async () => {
                                    const body = await api.body(s.epoch, t.id);
                                    const next: Draft = {
                                      ...blank(),
                                      id: t.id,
                                      version: t.version,
                                      target: t.target,
                                      body,
                                      fixed: true,
                                      date: p ? localInput(p.due) : '',
                                    };
                                    initialDraftRef.current = next;
                                    D(next);
                                    P('');
                                    acknowledge(false);
                                    setConfirmDiscard(false);
                                    setPreserved(null);
                                    beginTransition('entering', 'editor');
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
                              <button className="btn-ghost btn-danger" disabled={busy} onClick={() => A({ t })}>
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
            </div>
          )}
          <footer>
            <div className="settings-group">
              {ready && <Limits key={v.revision} v={v} epoch={s.epoch} done={reload} />}
              <CapsuleControls />
              {power && <div className="power-card">{power}</div>}
            </div>
            {q && (
              <small className="foot-meta">
                额度更新于 {time(q.at)} · 仅保护 Pacer 新发送的消息
              </small>
            )}
          </footer>
        </section>

        {!draft && navPhase === 'returning' && leavingCompose && (
          <section className="panel-pane compose-pane is-leaving-back" aria-hidden="true">
            <div className="compose-nav">
              <div className="compose-nav-left">
                <button type="button" className="btn-back" tabIndex={-1}>
                  ← 返回主页
                </button>
                <h1 className="compose-title">{leavingCompose.title}</h1>
              </div>
              <span className="compose-kbd-hint">Esc</span>
            </div>
            <div className="compose compose-ghost" />
          </section>
        )}

        {draft && (
          <section className={composePaneClass} aria-label={draft.version ? '重新安排' : '新建定时消息'}>
            <div className="compose-nav">
              <div className="compose-nav-left">
                <button type="button" className="btn-back" disabled={busy} onClick={requestBack}>
                  ← 返回主页
                </button>
                <h1 className="compose-title">{draft.version ? '重新安排' : '新建定时消息'}</h1>
              </div>
              <span className="compose-kbd-hint">Esc</span>
            </div>
            {confirmDiscard && (
              <div className="discard-bar" role="alertdialog" aria-label="未保存内容确认">
                <span>有未保存的编辑内容</span>
                <div className="discard-actions">
                  <button
                    type="button"
                    className="primary"
                    disabled={busy}
                    onClick={() => leaveCompose('keep', true)}
                  >
                    保留草稿并返回
                  </button>
                  <button
                    type="button"
                    className="btn-danger"
                    disabled={busy}
                    onClick={() => leaveCompose('discard', true)}
                  >
                    放弃并清空
                  </button>
                  <button
                    type="button"
                    className="btn-ghost"
                    disabled={busy}
                    onClick={() => {
                      setConfirmDiscard(false);
                      textarea.current?.focus({ preventScroll: true });
                    }}
                  >
                    继续编辑
                  </button>
                </div>
              </div>
            )}
            <fieldset disabled={busy} className="compose">
              <div className="compose-grid">
                <label>
                  项目
                  <Select
                    value={project}
                    disabled={!v.projects}
                    onChange={(e) => {
                      P(e.target.value);
                      patch({ target: '' });
                    }}
                  >
                    <option value="">{v.projects ? '全部项目' : '侧边栏暂不可用'}</option>
                    {project && !selectedProject && <option value={project} disabled>项目已移除</option>}
                    {Array.from(projects.values(), (p) => (
                      <option key={p.id} value={p.id} title={p.tooltip} data-detail={p.detail}>
                        {p.name}
                      </option>
                    ))}
                  </Select>
                </label>
                <label>
                  目标对话
                  <Select value={draft.target} disabled={!hasThreads} onChange={(e) => patch({ target: e.target.value })}>
                    <option value="">{hasThreads ? '选择已有对话' : emptyHint}</option>
                    {target && !targetProject && <option value={target.id}>{target.title}</option>}
                    {Array.from(groups)
                      .filter(([id, threads]) => threads.length && (!project || id === project))
                      .map(([id, threads]) => (
                        <optgroup key={id} label={projects.get(id)?.label} title={projects.get(id)?.tooltip}>
                          {threads.map((t) => (
                            <option key={t.id} value={t.id} title={labels.get(t.id)}>
                              {labels.get(t.id)}
                            </option>
                          ))}
                        </optgroup>
                      ))}
                  </Select>
                </label>
              </div>
              {targetProject && !project && <small title={targetProject.tooltip}>{targetProject.label}</small>}
              {draft.target && !target && <p role="alert">目标对话已失效，请重新选择。</p>}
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
                  <DateTimePicker
                    aria-label="选择发送时间"
                    step="1"
                    value={draft.date}
                    onChange={(e) => patch({ date: e.target.value })}
                  />
                </label>
              ) : (
                <div className="row duration">
                  <span>延后</span>
                  <input
                    aria-label="自定义时长"
                    type="number"
                    min="1"
                    value={draft.minutes}
                    onChange={(e) => patch({ minutes: e.target.value })}
                  />
                  <Select
                    size="sm"
                    aria-label="时长单位"
                    value={draft.unit}
                    onChange={(e) => patch({ unit: Number(e.target.value) })}
                  >
                    <option value={60}>分钟</option>
                    <option value={1}>秒</option>
                    <option value={3600}>小时</option>
                  </Select>
                </div>
              )}
              {needsConsent && (
                <label className="check-row">
                  <input
                    type="checkbox"
                    checked={acknowledged}
                    onChange={(e) => acknowledge(e.target.checked)}
                  />
                  <span>同意此账号的定时消息到点加入 Codex 原生队列。对话忙碌时也会排队，入队后可能无法撤回。</span>
                </label>
              )}
              {note && <p role="status">{note}</p>}
              <button
                className="primary wide"
                disabled={!ready || busy || !target || !draft.body.trim() || (needsConsent && !acknowledged)}
                onClick={schedule}
              >
                {busy ? '保存中…' : draft.version ? '保存修改' : '定时发送'}
              </button>
              <small>请保持 Pacer 和 Codex 运行。未加载的对话可能需要打开后才执行。</small>
            </fieldset>
          </section>
        )}
      </div>
    </main>
  );
}
