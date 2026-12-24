import { useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { listen } from '@tauri-apps/api/event';
import { api, powerApi, plansApi, smokeApi, type Snapshot, type Plan } from './ipc';
import { fixture, type Report } from './fixture';
import { CapsuleControls } from './CapsuleControls';
import { Tasks } from './Tasks';
import { GuardDesk } from './GuardDesk';
import { guards, type Settings } from './guards';
import { editorMemory } from './editorMemory';
import { smoke } from './smoke';
import { Usage } from './Usage';
import { usageApi } from './ipc';
import { LivePanel, live, type LiveView } from './LivePanel';
import { MascotLogo } from './MascotLogo';
import { ThemeHeaderControl } from './ThemeSwitcher';
import { initTheme, useTheme } from './themes';
import { copy, initLocale, useLocale } from './i18n';
import './style.css';

initTheme();
initLocale();

function App() {
  const [theme] = useTheme();
  const [locale] = useLocale();
  const t = copy[locale].app;
  useEffect(() => {
    const subscription = listen('pacer-live-changed', () => refresh((n) => n + 1));
    return () => {
      void subscription.then((off) => off()).catch(() => {});
    };
  }, []);
  const [view, setView] = useState<LiveView | null>(null),
    [readTest, testUsage] = useState(false);
  const [idle, setIdle] = useState<Awaited<ReturnType<typeof powerApi.read>> | null>(null);
  const [s, set] = useState<Snapshot | null>(null),
    [ps, plans] = useState<Plan[]>([]),
    [rep, report] = useState<Report | null>(null),
    [demo, mode] = useState(false);
  const [receipt, setReceipt] = useState('');
  const seen = useRef(''),
    receiptTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(receiptTimer.current), []);
  useEffect(() => {
    if (!rep?.delivered.length) return;
    const key = rep.now + ':' + rep.delivered.join(',');
    if (seen.current === key) return;
    seen.current = key;
    setReceipt(
      rep.receipts
        .map(
          (x) =>
            '已确认模拟送达 · ' +
            (x.execution === 'Started'
              ? '有开始执行证据'
              : x.execution === 'NotStarted'
                ? '回执时尚未开始'
                : '是否开始执行未知'),
        )
        .join('；') + '。已清除对应正文。',
    );
    clearTimeout(receiptTimer.current);
    receiptTimer.current = setTimeout(() => setReceipt(''), 4000);
  }, [rep]);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [note, say] = useState(''),
    [busy, work] = useState(false),
    [rev, refresh] = useState(0),
    once = useRef(false),
    earlyClick = useRef(false);
  const run = async (f: () => Promise<void>) => {
    if (busy) return;
    work(true);
    try {
      await f();
      say('已更新。');
      refresh((n) => n + 1);
    } catch (e) {
      say(
        String(e) === 'overlap_or_changed'
          ? '保存失败：规则时段重叠，或规则已被其他窗口修改。'
          : '操作未完成（' + String(e) + '）。请核对当前状态。',
      );
    } finally {
      work(false);
    }
  };
  useEffect(() => {
    let closed = false,
      serial = 0,
      t: ReturnType<typeof setTimeout>,
      stop: (() => void) | undefined;
    let interval = 0;
    const read = async () => {
      const token = serial;
      try {
        const power = await powerApi.read();
        if (!closed && token === serial) setIdle(power);
        const d = await plansApi.demo();
        const snap = await api.snapshot();
        const test = !d && (await usageApi.testing());
        interval = d ? 650 : test || snap.mode === 'Standby' ? 0 : 1200;
        const current = d || test ? null : await live.view(snap.epoch);
        const list = !d && snap.mode === 'Ready' ? await plansApi.list(snap.epoch) : [];
        const [p, r, conf] =
          d && snap.mode === 'Ready'
            ? await Promise.all([
                plansApi.list(snap.epoch),
                fixture.report(snap.epoch),
                guards.read(snap.epoch),
              ])
            : ([[], null, null] as [Plan[], null, null]);
        // Exercise a real click between native readiness and mounting the editor.
        if (current?.quota && snap.mode === 'Ready' && !earlyClick.current) {
          earlyClick.current = true;
          if (await api.panelCheck()) await api.pressAdd();
        }
        if (!closed && token === serial) {
          set(snap);
          setView(current);
          testUsage(test);
          say((prev) => (prev === '暂时无法读取状态，正在重试。' ? '' : prev));
          plans(d ? p : list);
          report(r);
          setSettings(conf);
          mode(d);
        }
      } catch {
        if (!closed && token === serial) {
          set(null);
          plans([]);
          report(null);
          setSettings(null);
          setReceipt('');
          mode(false);
          interval = 3000;
          say('暂时无法读取状态，正在重试。');
        }
      }
    };
    (async () => {
      try {
        const unlisten = await listen('pacer-presence-changed', () => {
          if (!closed) {
            serial++;
            editorMemory.drop();
            set(null);
            plans([]);
            report(null);
            setSettings(null);
            setReceipt('');
            refresh((n) => n + 1);
          }
        });
        if (closed) unlisten();
        else stop = unlisten;
      } catch {}
      if (closed) return;
      const tick = async () => {
        await read();
        if (!closed && interval) t = setTimeout(tick, interval);
      };
      await tick();
    })().catch(() => {});
    return () => {
      closed = true;
      clearTimeout(t);
      stop?.();
    };
  }, [rev]);
  useEffect(() => {
    if (!s || !demo || once.current) return;
    once.current = true;
    (async () => {
      if (!(await smokeApi.active())) return;
      try {
        await smoke(s.epoch);
        await smokeApi.finish(true);
      } catch (e) {
        await smokeApi.finish(false, e instanceof Error ? e.message : String(e));
      }
    })().catch(() => {});
  }, [s, demo]);
  // Subscribe before draining the native intent so a click during mount cannot
  // fall between the initial read and listener registration.
  const canNavigate = s?.mode === 'Ready' && (demo || !!view?.quota);
  const canCompose = canNavigate && (demo || !view?.stale);
  useEffect(() => {
    if (!canNavigate) return;
    let closed = false;
    const drain = async () => {
      if (closed) return;
      const action = await api.takePanelAction();
      if (action === 2) {
        const settings = document.querySelector<HTMLDetailsElement>('#capsule-settings');
        if (settings) {
          settings.open = true;
          settings.scrollIntoView();
        }
      } else if (canCompose && (action === 1 || action === 5)) {
        window.dispatchEvent(new CustomEvent('pacer-new-draft', { detail: action === 5 }));
      }
    };
    const subscription = listen('pacer-panel-action', drain);
    void subscription.then(drain);
    window.addEventListener('focus', drain);
    return () => {
      closed = true;
      window.removeEventListener('focus', drain);
      void subscription.then((off) => off());
    };
  }, [canNavigate, canCompose, s?.epoch]);

  if (!demo && s && view)
    return (
      <LivePanel
        key={s.epoch}
        s={s}
        plans={ps}
        v={view}
        reload={() => refresh((n) => n + 1)}
        power={
          idle && (
            <label className="check-row">
              <input
                type="checkbox"
                className="switch"
                checked={idle.enabled}
                onChange={(e) => {
                  const value = e.target.checked;
                  run(() => powerApi.set(value));
                }}
              />
              <span>
                {t.idleLive}
                {idle.held ? t.idleHeld : idle.unavailable ? t.idleUnavailable : ''}
              </span>
            </label>
          )
        }
      />
    );

  if (!demo)
    return (
      <main>
        {readTest && s?.mode === 'Unbound' ? (
          <Usage key={s.epoch} epoch={s.epoch} />
        ) : (
          <div className="center-state">
            <div className="empty-icon" aria-hidden="true">
              <MascotLogo theme={theme.id} size="md" />
            </div>
            <strong>{note || t.connecting}</strong>
            <small>{t.connectingHint}</small>
          </div>
        )}
      </main>
    );

  const statusText = s ? t.modes[s.mode] : t.modes.Syncing;
  const maxUsedPct = rep?.quota?.usable
    ? Math.round(Math.max(100 - (rep.quota.five ?? 100), 100 - (rep.quota.week ?? 100)))
    : 0;
  return (
    <main>
      <header className={`app-header ${theme.peeking ? 'has-peeking-cat' : ''}`}>
        <div className="brand">
          <MascotLogo theme={theme.id} size="md" usedPercent={maxUsedPct} />
          <span>Codex Pacer</span>
          <span className="brand-sub">{t.demoBadge}</span>
        </div>
        <div className="header-actions">
          <span className={s?.mode === 'Ready' ? 'status-pill connected' : 'status-pill warn'}>
            {statusText}
          </span>
          <ThemeHeaderControl />
          <button onClick={() => refresh((n) => n + 1)}>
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
            {t.refresh}
          </button>
        </div>
      </header>

      <small className="mt-3">{t.demoHint}</small>

      <div className="settings-group mt-3">
        <CapsuleControls />
        {idle && (
          <div className="power-card">
            <label className="check-row">
              <input
                type="checkbox"
                className="switch"
                checked={idle.enabled}
                onChange={(e) => {
                  const v = e.target.checked;
                  run(() => powerApi.set(v));
                }}
              />
              <span>
                {t.idleDemoPrefix}
                {idle.unavailable ? t.idleDemoUnavailable : idle.held ? t.idleDemoHeld : t.idleDemoOff}
              </span>
            </label>
          </div>
        )}
      </div>

      {(note || receipt) && (
        <p role="status">
          {note} {receipt}
        </p>
      )}

      {demo && s?.mode === 'Ready' && settings && (
        <GuardDesk key={'g' + s.epoch} epoch={s.epoch} s={settings} r={rep} run={run} />
      )}
      {demo && s?.mode === 'Ready' && (
        <Tasks
          key={s.epoch}
          s={s}
          plans={ps}
          report={rep}
          rules={settings?.rules ?? []}
          run={run}
          disabled={busy}
        />
      )}
    </main>
  );
}

createRoot(document.getElementById('root')!).render(<App />);
