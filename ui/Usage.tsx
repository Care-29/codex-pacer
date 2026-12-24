import { useEffect, useRef, useState } from 'react';
import { usageApi, type UsageSample } from './ipc';
import { QuotaBar } from './QuotaBar';
import { useTheme } from './themes';
import type { ThemeSpec } from './themes';

const expiryOf = (sample: UsageSample) => Math.min(sample.at + 120, sample.five_reset, sample.week_reset) * 1000;
const date = (seconds: number) => new Date(seconds * 1000).toLocaleString();

function Meter({
  title,
  remaining,
  reset,
  secondary = false,
  barStyle,
}: {
  title: string;
  remaining: number;
  reset: number;
  secondary?: boolean;
  barStyle: ThemeSpec['barStyle'];
}) {
  return (
    <article>
      <span>{title}剩余</span>
      <strong>{remaining}%</strong>
      <QuotaBar value={remaining} ariaLabel={title + '剩余'} secondary={secondary} barStyle={barStyle} />
      <small>预计重置 {date(reset)}</small>
    </article>
  );
}

export function Usage({ epoch }: { epoch: string }) {
  const [theme] = useTheme();
  const [data, setData] = useState<UsageSample | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState('');
  const generation = useRef(0);
  const section = useRef<HTMLElement>(null);
  const read = async (test = false) => {
    const token = ++generation.current;
    setData(null);
    setBusy(true);
    setNote('');
    try {
      const sample = await usageApi.read(epoch);
      if (token !== generation.current) return;
      if (Date.now() < sample.at * 1000 || Date.now() >= expiryOf(sample)) throw Error('expired');
      setData(sample);
    } catch (e) {
      if (token !== generation.current) return;
      const reasons: Record<string, string> = {
        read_timeout: '读取超时，请稍后重试。',
        in_progress: '已有查询进行中，请稍后再试。',
        desktop_unavailable: '请确认只有一个 Codex 桌面实例运行，并使用受支持的安装位置。',
        desktop_changed: '桌面实例已更换，请重新读取。',
        cli_unavailable: '无法启动此版本自带的 CLI。',
        expired: '快照已失效，请重新读取。',
      };
      setNote(reasons[String(e)] ?? '未取得一致的账号与额度信息，请确认 Codex 已登录后重试。');
      if (test) void usageApi.finish(false);
    } finally {
      if (token === generation.current) setBusy(false);
    }
  };
  useEffect(() => {
    let live = true;
    void usageApi.testing().then((test) => {
      if (test && live) void read(true);
    }).catch(() => {});
    const clear = () => {
      ++generation.current;
      setBusy(false);
      setData(null);
      setNote('');
    };
    const hide = () => {
      if (document.hidden) clear();
    };
    document.addEventListener('visibilitychange', hide);
    window.addEventListener('blur', clear);
    return () => {
      live = false;
      ++generation.current;
      window.removeEventListener('blur', clear);
      document.removeEventListener('visibilitychange', hide);
    };
  }, [epoch]);
  useEffect(() => {
    if (!data) return;
    const meters = section.current?.querySelectorAll('meter');
    const ok = meters?.length === 2 && meters[0].value === data.five && meters[1].value === data.week;
    void usageApi.testing().then((test) => {
      if (test) return usageApi.finish(ok);
    }).catch(() => {});
    const expiry = expiryOf(data);
    const timer = setTimeout(() => {
      setData(null);
      setNote('快照已失效，请重新读取。');
    }, Math.max(0, expiry - Date.now()));
    return () => clearTimeout(timer);
  }, [data]);
  return (
    <section ref={section} aria-label="只读额度" className="surface-card usage">
      <div className="usage-bar">
        <h2>本机 CLI 额度</h2>
        <button className="primary" onClick={() => void read()} disabled={busy}>
          {busy ? '读取中…' : data ? '重新读取' : '读取当前额度'}
        </button>
      </div>
      <small>手动查询本机 CLI 登录账号的额度，不读取对话。结果仅供参考，不能确认桌面账号或授权发送。</small>
      {data && (
        <>
          <div className="usage-grid">
            <Meter title="5 小时" remaining={data.five} reset={data.five_reset} barStyle={theme.barStyle} />
            <Meter title="本周" remaining={data.week} reset={data.week_reset} secondary barStyle={theme.barStyle} />
          </div>
          <small>采样于 {date(data.at)} · 离开窗口或快照过期时隐藏</small>
        </>
      )}
      {note && <p role="status">{note}</p>}
    </section>
  );
}
