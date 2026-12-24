import { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { copy, useLocale } from './i18n';

const TILE_OPTIONS = [
  { bit: 4, key: 'used', glyph: '%' },
  { bit: 64, key: 'detach', glyph: '⌖' },
  { bit: 8, key: 'alwaysTop', glyph: '↑' },
  { bit: 128, key: 'idleMini', glyph: '◎' },
] as const;

export function CapsuleControls() {
  const [locale] = useLocale();
  const t = copy[locale].capsule;
  const [v, set] = useState<number | null>(null),
    [error, show] = useState<'unavailable' | 'saveFailed' | null>(null);
  const [saving, setSaving] = useState(false);
  const [showDesc, setShowDesc] = useState(false);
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
  const mode = v !== null ? v & 3 : 1;
  const modeName = mode === 0 ? t.modeMinimal : mode === 2 ? t.modeDetailedShort : t.modeStandard;
  const summaryMeta =
    v !== null
      ? `${modeName} · ${v & 64 ? t.detachedShort : t.dockedShort}${v & 16 ? ` · ${t.hiddenShort}` : ''}`
      : null;

  const tileCopy = {
    used: { title: t.usedTitle, hint: t.usedHint, full: t.usedRatio },
    detach: { title: t.detachTitle, hint: t.detachHint, full: t.detach },
    alwaysTop: { title: t.alwaysTopTitle, hint: t.alwaysTopHint, full: t.alwaysTop },
    idleMini: { title: t.idleMini, hint: t.idleMiniShortHint, full: t.idleMiniHint },
  } as const;

  return (
    <details id="capsule-settings" className="settings-section capsule-settings">
      <summary>
        <span className="summary-title">{t.summary}</span>
        {summaryMeta && <span className="summary-meta">{summaryMeta}</span>}
      </summary>
      {v !== null && (
        <div className="capsule-body">
          <div className="capsule-modes" role="group" aria-label={t.modeLabel}>
            {(
              [
                { value: 0, label: t.modeMinimal, title: t.modeMinimal },
                { value: 1, label: t.modeStandard, title: t.modeStandard },
                { value: 2, label: t.modeDetailedShort, title: t.modeDetailed },
              ] as const
            ).map((item) => {
              const active = mode === item.value;
              return (
                <button
                  key={item.value}
                  type="button"
                  title={item.title}
                  aria-pressed={active}
                  disabled={saving}
                  className={active ? 'capsule-mode-card is-active' : 'capsule-mode-card'}
                  onClick={() => void change((v & ~3) | item.value)}
                >
                  <span className="capsule-wireframe" aria-hidden="true">
                    {item.value === 0 && (
                      <span className="wf-pill wf-minimal">
                        <i className="wf-bar wf-bar-strong" />
                        <i className="wf-bar wf-bar-soft" />
                      </span>
                    )}
                    {item.value === 1 && (
                      <span className="wf-pill wf-standard">
                        <i className="wf-bar wf-bar-strong" />
                        <i className="wf-dot" />
                      </span>
                    )}
                    {item.value === 2 && (
                      <span className="wf-pill wf-detailed">
                        <span className="wf-row">
                          <i className="wf-bar wf-bar-strong" />
                          <i className="wf-bar wf-bar-mid" />
                        </span>
                        <i className="wf-bar wf-bar-sub" />
                      </span>
                    )}
                  </span>
                  <span className="capsule-mode-label">{item.label}</span>
                </button>
              );
            })}
          </div>

          <div className="capsule-tiles">
            {TILE_OPTIONS.map(({ bit, key, glyph }) => {
              const checked = !!(v & bit);
              const meta = tileCopy[key];
              return (
                <label
                  key={bit}
                  title={meta.full}
                  className={checked ? 'capsule-tile is-checked' : 'capsule-tile'}
                >
                  <span className="capsule-tile-top">
                    <span className="capsule-tile-title">{meta.title}</span>
                    <span className="capsule-tile-glyph" aria-hidden="true">{glyph}</span>
                  </span>
                  <span className="capsule-tile-bottom">
                    <span className="capsule-tile-hint">{meta.hint}</span>
                    <input
                      type="checkbox"
                      data-pref={key}
                      className="switch tile-switch"
                      checked={checked}
                      disabled={saving}
                      onChange={() => void change(v ^ bit)}
                    />
                  </span>
                </label>
              );
            })}
          </div>

          <div className="capsule-footer">
            <label className="capsule-hide-row">
              <span>{t.hide}</span>
              <input
                type="checkbox"
                data-pref="hide"
                className="switch tile-switch"
                checked={!!(v & 16)}
                disabled={saving}
                onChange={() => void change(v ^ 16)}
              />
            </label>
            <button
              type="button"
              className="capsule-info-toggle"
              aria-expanded={showDesc}
              aria-controls="capsule-dock-note"
              onClick={() => setShowDesc((open) => !open)}
            >
              <span>{t.dockInfoToggle}</span>
              <svg
                viewBox="0 0 24 24"
                width="13"
                height="13"
                fill="none"
                stroke="currentColor"
                strokeWidth="2.1"
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
                className={showDesc ? 'is-open' : ''}
              >
                <path d="m6 9 6 6 6-6" />
              </svg>
            </button>
          </div>

          {showDesc && (
            <p id="capsule-dock-note" className="capsule-dock-note">
              {t.desc}
            </p>
          )}
        </div>
      )}
      {error && <small role="status" className="capsule-error">{t[error]}</small>}
    </details>
  );
}
