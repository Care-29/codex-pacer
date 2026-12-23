import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { Select } from './Select';

export function CapsuleControls() {
  const [v, set] = useState<number | null>(null),
    [error, show] = useState('');
  const pull = () =>
    invoke<number>('capsule_prefs')
      .then(set)
      .catch(() => show('浮窗设置暂不可用'));
  useEffect(() => {
    void pull();
    const on = () => void pull();
    window.addEventListener('focus', on);
    const subscription = listen('pacer-capsule-changed', on);
    return () => {
      window.removeEventListener('focus', on);
      void subscription.then((off) => off());
    };
  }, []);
  const change = (n: number) => {
    invoke('set_capsule_prefs', { value: n })
      .then(() => set(n))
      .catch(() => show('设置未保存'));
  };
  return (
    <details id="capsule-settings">
      <summary>额度浮窗</summary>
      <p>
        默认跟随 Codex
        顶部。拖动额度文字或左侧圆点到上下边缘自动吸附，拖到窗口中间可自由放置。位置和尺寸会保留。
      </p>
      {v !== null && (
        <>
          <label className="field-label">
            显示模式
            <Select value={v & 3} onChange={(e) => change((v & ~3) | Number(e.target.value))}>
              <option value="0">极简</option>
              <option value="1">标准</option>
              <option value="2">详细 · 含重置倒计时</option>
            </Select>
          </label>
          {(
            [
              [4, '显示已用比例（规则仍按剩余）'],
              [64, '解除吸附，固定在屏幕上'],
              [8, '其他应用前台时也置顶'],
              [16, '隐藏浮窗'],
            ] as const
          ).map(([bit, label]) => (
            <label key={bit} className="check-row">
              <input
                type="checkbox"
                className="switch"
                checked={!!(v & bit)}
                onChange={() => change(v ^ bit)}
              />
              <span>{label}</span>
            </label>
          ))}
        </>
      )}
      {error && <small role="status">{error}</small>}
    </details>
  );
}
