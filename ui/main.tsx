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
import './style.css';
const modes = { Standby: '待机', Unbound: '等待确认账号', Syncing: '同步中', Ready: '就绪' };
function App() {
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
      } catch {
        await smokeApi.finish(false);
      }
    })().catch(() => {});
  }, [s, demo]);
  // Subscribe before draining the native intent so a click during mount cannot
  // fall between the initial read and listener registration.
  const canNavigate = s?.mode === 'Ready' && (demo || !!view?.quota);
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
      } else if (action === 1 || action === 5) {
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
  }, [canNavigate, s?.epoch]);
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
            <label>
              <input
                type="checkbox"
                checked={idle.enabled}
                onChange={(e) => {
                  const value = e.target.checked;
                  run(() => powerApi.set(value));
                }}
              />{' '}
              待发时防止空闲休眠 {idle.held ? '（生效中）' : idle.unavailable ? '（系统不可用）' : ''}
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
          <p>{note || '正在连接 Codex…'}</p>
        )}
      </main>
    );
  return (
    <main>
      <header>CODEX PACER · 本地开发版</header>
      <h1>{s ? modes[s.mode] : '读取状态'}</h1>
      <p>隔离模拟工作区 · 只在 Pacer 本机处理，不会操作 Codex。</p>
      <CapsuleControls />
      {idle && (
        <label>
          <input
            type="checkbox"
            checked={idle.enabled}
            onChange={(e) => {
              const v = e.target.checked;
              run(() => powerApi.set(v));
            }}
          />
          仅在任务可自动推进时防止空闲休眠 ·{' '}
          {idle.unavailable ? '系统无法防止休眠' : idle.held ? '生效中' : '未持有'}
        </label>
      )}
      <button onClick={() => refresh((n) => n + 1)}>刷新</button>
      <p role="status">
        {note} {receipt}
      </p>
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
