import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { Select } from './Select';
import { copy, useLocale } from './i18n';

export function CapsuleControls() {
  const [locale, setLocale] = useLocale();
  const t = copy[locale].capsule;
  const [v, set] = useState<number | null>(null),
    [error, show] = useState('');
  const pull = () =>
    invoke<number>('capsule_prefs')
      .then(set)
      .catch(() => show(t.unavailable));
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
      .catch(() => show(t.saveFailed));
  };
  return (
    <details id="capsule-settings">
      <summary>{t.summary}</summary>
      <p>{t.desc}</p>
      <div className="field-label lang-row">
        <span>{t.language}</span>
        <div className="row segments lang-segments" role="group" aria-label={t.language}>
          <button
            type="button"
            aria-pressed={locale === 'zh'}
            onClick={() => setLocale('zh')}
          >
            中文
          </button>
          <button
            type="button"
            aria-pressed={locale === 'en'}
            onClick={() => setLocale('en')}
          >
            English
          </button>
        </div>
      </div>
      {v !== null && (
        <>
          <label className="field-label">
            {t.modeLabel}
            <Select value={v & 3} onChange={(e) => change((v & ~3) | Number(e.target.value))}>
              <option value="0">{t.modeMinimal}</option>
              <option value="1">{t.modeStandard}</option>
              <option value="2">{t.modeDetailed}</option>
            </Select>
          </label>
          {(
            [
              [4, t.usedRatio],
              [64, t.detach],
              [8, t.alwaysTop],
              [16, t.hide],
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
