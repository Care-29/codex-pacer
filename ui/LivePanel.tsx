import { useLayoutEffect, useEffect, useMemo, useState, useRef, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, plansApi, type Plan, type Snapshot, type Task, type UsageSample } from './ipc';
import type { Rule } from './guards';
import { CapsuleControls } from './CapsuleControls';
import { HistoryIcon, HistoryPanel, historyLabel } from './HistoryPanel';
import { Select } from './Select';
import { DateTimePicker } from './DateTimePicker';
import { QuotaBar } from './QuotaBar';
import { AppHeader } from './AppHeader';
import { useTheme, type ThemeSpec } from './themes';
import { copy, formatTime, useLocale, type Locale } from './i18n';
import { threadDirectory, type Project, type Thread } from './threadDirectory';

export type LiveView = {
  quota: UsageSample | null;
  stale: boolean;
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
  cancel: (epoch: string, task: Task) => invoke<void>('live_cancel', { epoch, id: task.id, version: task.version }),
  limits: (epoch: string, revision: number, five: number, week: number) =>
    invoke<void>('live_limits', { epoch, revision, five, week }),
};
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
  locale,
}: {
  label: string;
  n: number;
  reset: number | null;
  secondary?: boolean;
  barStyle: ThemeSpec['barStyle'];
  locale: Locale;
}) {
  const t = copy[locale].live;
  const pct = Math.round(n * 10) / 10;
  return (
    <div className="balance">
      <div>
        <span>{locale === 'en' ? `${label} ${t.remainingSuffix}` : `${label}${t.remainingSuffix}`}</span>
        <span className="quota-value-group">
          <b>{pct}%</b>
          <span className="quota-pct-badge">{pct}%</span>
        </span>
      </div>
      <QuotaBar value={n} ariaLabel={label + t.remainingSuffix} secondary={secondary} barStyle={barStyle} />
      {reset !== null && <small>{t.resetsAt(formatTime(reset, locale))}</small>}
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

function Limits({ v, epoch, done, locale, readOnly }: { v: LiveView; epoch: string; done: () => void; locale: Locale; readOnly: boolean }) {
  const t = copy[locale].live;
  const level = (w: string) => v.rules[0]?.levels.find((l) => l.window === w)?.threshold ?? 0;
  const [five, F] = useState(() => String(level('FiveHours'))),
    [week, W] = useState(() => String(level('Week'))),
    [msg, M] = useState<'guardSaved' | 'guardError' | null>(null),
    [saving, setSaving] = useState(false);
  const saveLock = useRef(false);
  // A new server revision updates the fields without remounting the disclosure
  // or losing its success/error message. Empty input is never a zero threshold.
  useEffect(() => {
    F(String(level('FiveHours')));
    W(String(level('Week')));
  }, [v.revision]);
  const valid = [five, week].every((raw) => /^\d{1,3}$/.test(raw) && Number(raw) <= 100);
  const bump = (current: string, setter: (value: string) => void, delta: number) => {
    if (saving || readOnly) return;
    const base = /^\d{1,3}$/.test(current) ? Number(current) : 0;
    const next = Math.max(0, Math.min(100, base + delta));
    setter(String(next));
    M(null);
  };
  const save = async () => {
    if (readOnly || !valid || saveLock.current) return;
    saveLock.current = true;
    setSaving(true);
    M(null);
    try {
      await live.limits(epoch, v.revision, Number(five), Number(week));
      M('guardSaved');
      done();
    } catch {
      M('guardError');
    } finally {
      saveLock.current = false;
      setSaving(false);
    }
  };
  const summaryFive = level('FiveHours');
  const summaryWeek = level('Week');
  return (
    <details className="settings-section guard-settings">
      <summary>
        <span className="summary-title">{t.guardSummary}</span>
        <span className="summary-meta">{`${t.guard5hShort} ≤${summaryFive}% · ${t.guardWeekShort} ≤${summaryWeek}%`}</span>
      </summary>
      <div className="guard-body">
        <p className="guard-desc">{t.guardDesc}</p>
        <div className="guard-controls">
          <div className="guard-fields">
            <label className="guard-field">
              <span>{t.guard5hShort}</span>
              <span className="guard-stepper">
                <button
                  type="button"
                  aria-label={t.guardDec(t.guard5h)}
                  disabled={saving || readOnly}
                  onClick={() => bump(five, F, -5)}
                >
                  −
                </button>
                <input
                  type="number"
                  min="0"
                  max="100"
                  step="1"
                  disabled={saving || readOnly}
                  value={readOnly ? String(summaryFive) : five}
                  onChange={(e) => { F(e.target.value); M(null); }}
                />
                <button
                  type="button"
                  aria-label={t.guardInc(t.guard5h)}
                  disabled={saving || readOnly}
                  onClick={() => bump(five, F, 5)}
                >
                  +
                </button>
              </span>
              <span className="guard-unit">%</span>
            </label>
            <label className="guard-field">
              <span>{t.guardWeekShort}</span>
              <span className="guard-stepper">
                <button
                  type="button"
                  aria-label={t.guardDec(t.guardWeek)}
                  disabled={saving || readOnly}
                  onClick={() => bump(week, W, -5)}
                >
                  −
                </button>
                <input
                  type="number"
                  min="0"
                  max="100"
                  step="1"
                  disabled={saving || readOnly}
                  value={readOnly ? String(summaryWeek) : week}
                  onChange={(e) => { W(e.target.value); M(null); }}
                />
                <button
                  type="button"
                  aria-label={t.guardInc(t.guardWeek)}
                  disabled={saving || readOnly}
                  onClick={() => bump(week, W, 5)}
                >
                  +
                </button>
              </span>
              <span className="guard-unit">%</span>
            </label>
          </div>
          <button
            type="button"
            className="guard-save"
            disabled={readOnly || !valid || saving}
            onClick={() => void save()}
          >
            {saving ? t.saving : t.guardSave}
          </button>
        </div>
        {readOnly ? <small role="status">{t.guardStale}</small> : (!valid || msg) && <small role="status">{t[!valid ? 'guardError' : msg!]}</small>}
      </div>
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

type PanelNote = 'refreshRequested' | 'actionFailed' | 'invalidTime' | 'savedPaused'
  | 'removed' | 'resumed' | 'paused' | { due: number };

export function LivePanel({ s, plans, v, reload, power }: Props) {
  const [theme] = useTheme();
  const [locale] = useLocale();
  const t = copy[locale].live;
  const [showHistory, setShowHistory] = useState(false);
  const [draft, D] = useState<Draft | null>(null),
    [acknowledged, acknowledge] = useState(false),
    [savedHere, setSavedHere] = useState(false),
    [busy, B] = useState(false),
    [feedback, setFeedback] = useState<PanelNote | null>(null);
  const note = feedback && (typeof feedback === 'string' ? t[feedback] : t.scheduledAt(formatTime(feedback.due, locale)));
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
  const historyBtnRef = useRef<HTMLButtonElement>(null);
  const restoreHistoryFocus = useRef(false);
  const textarea = useRef<HTMLTextAreaElement>(null);
  const inFlight = useRef(false);
  // LivePanel is keyed by binding epoch. Bridge the refresh after a successful save.
  const needsConsent = !v.queue_accepted && !savedHere;
  const ready = s.mode === 'Ready' && !!v.quota && !v.stale;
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
    setShowHistory(false);
    setFeedback(null);
    A(null);
    setConfirmDiscard(false);
    setLeavingCompose(null);
    if (draft) {
      if (quick && !draft.body.trim()) D({ ...draft, body: t.quickContinue });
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
      D({ ...base, body: quick ? t.quickContinue : '' });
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
  }, [ready, draft, preserved, locale]);
  const patch = (x: Partial<Draft>) => {
    if (draft) D({ ...draft, ...x });
    setFeedback(null);
    if (confirmDiscard) setConfirmDiscard(false);
  };
  const { projects, groups, labels } = useMemo(
    () => threadDirectory(v.projects ?? [], v.threads, locale),
    [v.projects, v.threads, locale],
  );
  const selectedProject = projects.get(project);
  const hasThreads = project ? !!groups.get(project)?.length : labels.size > 0;
  const target = v.threads.find((c) => c.id === draft?.target && (!project || c.project === project));
  const targetProject = target?.project ? projects.get(target.project) : undefined;
  const emptyHint = !v.projects
    ? t.emptySidebar
    : selectedProject?.id.startsWith('chatgpt:')
      ? t.emptyChatgpt
      : t.emptyThreads;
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
    setLeavingCompose({ title: draft.version ? t.composeEdit : t.composeNew });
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
    setFeedback(null);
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
  const run = async (f: () => Promise<void | PanelNote>, msg: PanelNote | null = null) => {
    if (inFlight.current) return;
    inFlight.current = true;
    B(true);
    setFeedback(null);
    try {
      const result = await f();
      setFeedback(result ?? msg);
      reload();
    } catch {
      setFeedback('actionFailed');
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
      setFeedback('invalidTime');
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
      if (plans.some((p) => p.id === draft.id && p.paused)) return 'savedPaused' as const;
      return { due };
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
  const exhausted = ready && q && Math.min(q.five, q.week) <= 0;
  const blocked =
    ready && q && v.rules.some((r) => r.levels.some((l) => (l.window === 'Week' ? q.week : q.five) <= l.threshold));
  useEffect(() => {
    if (!v.received) return;
    setFeedback(null);
  }, [v.received]);
  const maxUsedPct = q ? Math.round(Math.max(100 - q.five, 100 - q.week)) : 0;
  const status =
    s.mode === 'Standby'
      ? t.statusStandby
      : ready
        ? t.statusReady
        : v.stale
          ? t.statusStale
          : t.errors[v.status] ? t.statusUnavailable : t.statusVerifying;
  useEffect(() => {
    if (feedback !== 'refreshRequested') return;
    const timer = window.setTimeout(() => setFeedback((value) => value === 'refreshRequested' ? null : value), 3000);
    return () => window.clearTimeout(timer);
  }, [feedback]);
  useEffect(() => {
    if (ready) setFeedback((value) => value === 'refreshRequested' ? null : value);
  }, [ready, q?.at]);
  const retry = () => void run(live.refresh, 'refreshRequested');
  const issue = s.mode !== 'Standby' && !ready && t.errors[v.status];
  const historyVisible = showHistory && !draft && s.mode === 'Ready';
  useEffect(() => { if (s.mode !== 'Ready') setShowHistory(false); }, [s.mode]);
  useEffect(() => {
    if (!historyVisible && restoreHistoryFocus.current) {
      restoreHistoryFocus.current = false;
      historyBtnRef.current?.focus({ preventScroll: true });
    }
  }, [historyVisible]);
  const homePaneClass = [
    'panel-pane home-pane',
    historyVisible ? 'is-hidden' : '',
    draft ? (navPhase === 'entering' ? 'is-leaving-enter' : 'is-hidden') : navPhase === 'returning' ? 'is-entering-back' : '',
  ]
    .filter(Boolean)
    .join(' ');
  const composePaneClass = ['panel-pane compose-pane', navPhase === 'entering' ? 'is-entering' : '']
    .filter(Boolean)
    .join(' ');

  return (
    <main className={draft ? 'live editing' : 'live'}>
      <AppHeader
        status={status}
        tone={ready ? 'connected' : s.mode === 'Standby' ? '' : 'warn'}
        usedPercent={maxUsedPct}
        refreshDisabled={busy || s.mode === 'Standby'}
        onRefresh={retry}
      />
      {issue && (
        <div className="hint quota-issue" role="status">
          <div>
            <strong>{issue}</strong>
            {v.stale && q && <div>{t.staleDetail(formatTime(q.at, locale))}</div>}
          </div>
          <button type="button" disabled={busy} onClick={retry}>{t.retry}</button>
        </div>
      )}
      <div className="panel-stage">
        <section className={homePaneClass} aria-hidden={!!draft || historyVisible}>
          {q && (
            <div className="balances">
              <Quota label={t.quota5h} n={q.five} reset={v.stale ? null : q.five_reset} barStyle={theme.barStyle} locale={locale} />
              <Quota label={t.quotaWeek} n={q.week} reset={v.stale ? null : q.week_reset} secondary barStyle={theme.barStyle} locale={locale} />
            </div>
          )}
          {!ready && !v.stale && <p className="hint">{t.notReadyHint}</p>}
          {exhausted && (
            <p className="hint">
              {t.exhaustedHint(q!.week <= 0)}
            </p>
          )}
          {!exhausted && blocked && (
            <p className="hint">{t.blockedHint}</p>
          )}
          {ready && t.errors[v.status] && <p className="hint">{t.errors[v.status]}</p>}
          {v.received && (
            <p className="success" role="status">
              {t.received}
            </p>
          )}
          <div className="row heading history-home-heading">
            <div className="home-heading-title">
              <h1>{t.heading}</h1>
              {preserved && <span className="draft-badge">{t.draftBadge}</span>}
            </div>
            <div className="home-heading-actions">
              <div className="history-entry">
                <button ref={historyBtnRef} type="button" disabled={s.mode !== 'Ready'} onClick={() => setShowHistory(true)}><HistoryIcon size={14} /><span>{historyLabel(locale)}</span></button>
              </div>
              <button ref={homeNewBtnRef} className="primary" disabled={!ready || !!draft} onClick={() => openCompose()}>
                {t.newMessage}
              </button>
            </div>
          </div>
          {note && <p role="status">{note}</p>}
          {s.mode === 'Ready' && q && !s.tasks.length && (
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
              <span>{t.emptyTitle}</span>
              <small>{ready ? t.emptyHint : t.waitingRefresh}</small>
            </div>
          )}
          {s.tasks.length > 0 && (
            <div className="task-group">
              {s.tasks.map((tItem) => {
                const p = plans.find((p) => p.id === tItem.id),
                  c = v.threads.find((c) => c.id === tItem.target),
                  group = c?.project ? projects.get(c.project) : undefined,
                  a = s.unresolved.find((a) => a.task === tItem.id),
                  sending = v.pending === tItem.id;
                const label = sending
                  ? t.sending
                  : a
                    ? t.unverified
                    : p?.paused
                      ? t.paused
                      : v.stale ? t.waitingRefresh : (t.reasons[v.reasons[tItem.id]] ?? t.checking);
                return (
                  <article key={tItem.id}>
                    <div className="task-head">
                      <strong className="task-time">{p ? formatTime(p.due, locale) : t.draftLabel}</strong>
                      <span className={statusTone(v.stale && !p?.paused ? 'quota' : v.reasons[tItem.id], !!p?.paused, !!a, sending)}>{label}</span>
                    </div>
                    <div className="task-meta">
                      {c ? (
                        <span>
                          {labels.get(c.id) ?? c.title}
                          {group && <> · <span title={group.tooltip}>{group.label}</span></>}
                        </span>
                      ) : t.targetUnverified}
                    </div>
                    <p className="task-preview">{tItem.preview}</p>
                    {a && !sending && <p className="hint">{t.unresolvedHint}</p>}
                    {action?.t.id === tItem.id ? (
                      <div role="alert">
                        <span>{action.ack ? t.confirmAck : t.confirmDelete}</span>
                        <div className="row">
                          <button
                            className="primary"
                            disabled={busy || sending}
                            onClick={() =>
                              void run(async () => {
                                if (action.ack) await live.ack(s.epoch, action.ack);
                                else await live.cancel(s.epoch, action.t);
                                A(null);
                              }, 'removed')
                            }
                          >
                            {t.confirm}
                          </button>
                          <button onClick={() => A(null)}>{t.backShort}</button>
                        </div>
                      </div>
                    ) : (
                      !sending && (
                        <div className="task-actions">
                          {a ? (
                            <button className="primary" disabled={busy} onClick={() => A({ t: tItem, ack: a.id })}>
                              {t.receivedRemove}
                            </button>
                          ) : (
                            <>
                              <button
                                disabled={busy}
                                onClick={() =>
                                  void run(async () => {
                                    const body = await api.body(s.epoch, tItem.id);
                                    const next: Draft = {
                                      ...blank(),
                                      id: tItem.id,
                                      version: tItem.version,
                                      target: tItem.target,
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
                                  })
                                }
                              >
                                {t.editTask}
                              </button>
                              {p && (
                                <button
                                  disabled={busy}
                                  onClick={() =>
                                    void run(
                                      () => plansApi.pause(s.epoch, tItem, !p.paused),
                                      p.paused ? 'resumed' : 'paused',
                                    )
                                  }
                                >
                                  {p.paused ? t.resume : t.pause}
                                </button>
                              )}
                              <button className="btn-ghost btn-danger" disabled={busy} onClick={() => A({ t: tItem })}>
                                {t.cancelTask}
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
              {/* A stale quota is not a lost account binding. Keep the stored
                  rules visible, but never edit until a fresh sample returns. */}
              {s.mode === 'Ready' && q && <Limits v={v} epoch={s.epoch} done={reload} locale={locale} readOnly={!ready} />}
              <CapsuleControls />
              {power && <div className="power-card">{power}</div>}
            </div>
            {q && !v.stale && (
              <small className="foot-meta">
                {t.footMeta(formatTime(q.at, locale))}
              </small>
            )}
          </footer>
        </section>

        {historyVisible && <HistoryPanel key={s.epoch} epoch={s.epoch} locale={locale} pending={v.pending} onBack={() => {
          restoreHistoryFocus.current = true;
          setShowHistory(false);
        }} />}

        {!draft && !historyVisible && navPhase === 'returning' && leavingCompose && (
          <section className="panel-pane compose-pane is-leaving-back" aria-hidden="true">
            <div className="compose-nav">
              <div className="compose-nav-left">
                <button type="button" className="btn-back" tabIndex={-1}>
                  {t.backHome}
                </button>
                <h1 className="compose-title">{leavingCompose.title}</h1>
              </div>
              <span className="compose-kbd-hint">Esc</span>
            </div>
            <div className="compose compose-ghost" />
          </section>
        )}

        {draft && (
          <section className={composePaneClass} aria-label={draft.version ? t.composeEdit : t.composeNew}>
            <div className="compose-nav">
              <div className="compose-nav-left">
                <button type="button" className="btn-back" disabled={busy} onClick={requestBack}>
                  {t.backHome}
                </button>
                <h1 className="compose-title">{draft.version ? t.composeEdit : t.composeNew}</h1>
              </div>
              <span className="compose-kbd-hint">Esc</span>
            </div>
            {confirmDiscard && (
              <div className="discard-bar" role="alertdialog" aria-label={t.discardTitle}>
                <span>{t.discardTitle}</span>
                <div className="discard-actions">
                  <button
                    type="button"
                    className="primary"
                    disabled={busy}
                    onClick={() => leaveCompose('keep', true)}
                  >
                    {t.discardKeep}
                  </button>
                  <button
                    type="button"
                    className="btn-danger"
                    disabled={busy}
                    onClick={() => leaveCompose('discard', true)}
                  >
                    {t.discardClear}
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
                    {t.discardStay}
                  </button>
                </div>
              </div>
            )}
            <fieldset disabled={busy} className="compose">
              <div className="compose-grid">
                <label>
                  {t.project}
                  <Select
                    value={project}
                    disabled={!v.projects}
                    onChange={(e) => {
                      P(e.target.value);
                      patch({ target: '' });
                    }}
                  >
                    <option value="">{v.projects ? t.allProjects : t.sidebarUnavailable}</option>
                    {project && !selectedProject && <option value={project} disabled>{t.projectRemoved}</option>}
                    {Array.from(projects.values(), (p) => (
                      <option key={p.id} value={p.id} title={p.tooltip} data-detail={p.detail}>
                        {p.name}
                      </option>
                    ))}
                  </Select>
                </label>
                <label>
                  {t.thread}
                  <Select value={draft.target} disabled={!hasThreads} onChange={(e) => patch({ target: e.target.value })}>
                    <option value="">{hasThreads ? t.selectThread : emptyHint}</option>
                    {target && !targetProject && <option value={target.id}>{target.title}</option>}
                    {Array.from(groups)
                      .filter(([id, threads]) => threads.length && (!project || id === project))
                      .map(([id, threads]) => (
                        <optgroup key={id} label={projects.get(id)?.label} title={projects.get(id)?.tooltip}>
                          {threads.map((th) => (
                            <option key={th.id} value={th.id} title={labels.get(th.id)}>
                              {labels.get(th.id)}
                            </option>
                          ))}
                        </optgroup>
                      ))}
                  </Select>
                </label>
              </div>
              {targetProject && !project && <small title={targetProject.tooltip}>{targetProject.label}</small>}
              {draft.target && !target && <p role="alert">{t.invalidTarget}</p>}
              <label>
                {t.bodyLabel}
                <textarea
                  ref={textarea}
                  rows={4}
                  value={draft.body}
                  placeholder={t.bodyPlaceholder}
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
                    {m === 60 ? t.presetHour : t.presetMin(m)}
                  </button>
                ))}
                <button aria-pressed={draft.fixed} onClick={() => patch({ fixed: true })}>
                  {t.customTime}
                </button>
              </div>
              {draft.fixed ? (
                <label>
                  {t.localTime(Intl.DateTimeFormat().resolvedOptions().timeZone)}
                  <DateTimePicker
                    aria-label={t.pickSendTime}
                    step="1"
                    value={draft.date}
                    onChange={(e) => patch({ date: e.target.value })}
                  />
                </label>
              ) : (
                <div className="row duration">
                  <span>{t.delay}</span>
                  <input
                    aria-label={t.customDuration}
                    type="number"
                    min="1"
                    value={draft.minutes}
                    onChange={(e) => patch({ minutes: e.target.value })}
                  />
                  <Select
                    size="sm"
                    aria-label={t.durationUnit}
                    value={draft.unit}
                    onChange={(e) => patch({ unit: Number(e.target.value) })}
                  >
                    <option value={60}>{t.unitMin}</option>
                    <option value={1}>{t.unitSec}</option>
                    <option value={3600}>{t.unitHour}</option>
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
                  <span>{t.consent}</span>
                </label>
              )}
              {note && <p role="status">{note}</p>}
              <button
                className="primary wide"
                disabled={!ready || busy || !target || !draft.body.trim() || (needsConsent && !acknowledged)}
                onClick={schedule}
              >
                {busy ? t.saving : draft.version ? t.saveEdit : t.schedule}
              </button>
              <small>{t.composeFoot}</small>
            </fieldset>
          </section>
        )}
      </div>
    </main>
  );
}
