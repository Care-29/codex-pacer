import { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { Select } from './Select';
import { copy, useLocale } from './i18n';

export function CapsuleControls() {
  const [locale, setLocale] = useLocale();
  const t = copy[locale].capsule;
  const [v, set] = useState<number | null>(null),
    [error, show] = useState<'unavailable' | 'saveFailed' | null>(null);
  const [saving, setSaving] = useState(false);
  const savingRef = useRef(false);
  const revision = useRef(0);
  const alive = useRef(true);
  const pull = async () => {
    if (savingRef.current) return;
    const request = ++revision.current;
    try {
      const value = await invoke<number>('capsule_prefs');
      if (alive.current && request === revision.current) {
        set(value);
        show(null);
      }
    } catch {
      if (alive.current && request === revision.current) show('unavailable');
    }
  };
  useEffect(() => {
    alive.current = true;
    void pull();
    const on = () => void pull();
    window.addEventListener('focus', on);
    const subscription = listen('pacer-capsule-changed', on);
    return () => {
      alive.current = false;
      revision.current++;
      window.removeEventListener('focus', on);
      void subscription.then((off) => off()).catch(() => {});
    };
  }, []);
  const change = async (n: number) => {
    // The native setter accepts a complete bitmask. Two overlapping writes
    // based on the same old mask would silently undo the earlier preference.
    if (savingRef.current) return;
    savingRef.current = true;
    revision.current++;
    setSaving(true);
    show(null);
    try {
      await invoke('set_capsule_prefs', { value: n });
      const actual = await invoke<number>('capsule_prefs');
      if (alive.current) set(actual);
    } catch {
      if (alive.current) show('saveFailed');
    } finally {
      savingRef.current = false;
      if (alive.current) setSaving(false);
    }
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
            <Select value={v & 3} disabled={saving} onChange={(e) => void change((v & ~3) | Number(e.target.value))}>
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
              [128, t.idleMini],
            ] as const
          ).map(([bit, label]) => (
            <label key={bit} className="check-row">
              <input
                type="checkbox"
                className="switch"
                checked={!!(v & bit)}
                disabled={saving}
                onChange={() => void change(v ^ bit)}
              />
              <span>{label}{bit === 128 && <small className="capsule-idle-hint">{t.idleMiniHint}</small>}</span>
            </label>
          ))}
        </>
      )}
      {error && <small role="status">{t[error]}</small>}
    </details>
  );
}
