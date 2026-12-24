import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { THEME_LIST, useTheme, type ThemeId } from './themes';
import { copy, THEME_LABELS, useLocale } from './i18n';
import { MascotLogo } from './MascotLogo';

export function ThemeHeaderControl() {
  const [theme, setTheme] = useTheme();
  const [locale] = useLocale();
  const t = copy[locale].theme;
  const activeLabel = THEME_LABELS[theme.id][locale];
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ top?: number; bottom?: number; left: number; width: number; maxHeight: number } | null>(null);

  const updatePosition = () => {
    const el = triggerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const pad = 12;
    const width = Math.min(318, Math.max(240, window.innerWidth - pad * 2));
    const left = Math.max(pad, Math.min(rect.right - width, window.innerWidth - width - pad));
    const spaceBelow = window.innerHeight - rect.bottom - pad;
    const spaceAbove = rect.top - pad;
    const up = spaceBelow < 200 && spaceAbove > spaceBelow;
    const maxHeight = Math.max(140, (up ? spaceAbove : spaceBelow) - 8);
    setPos(
      up
        ? { bottom: window.innerHeight - rect.top + 6, left, width, maxHeight }
        : { top: rect.bottom + 6, left, width, maxHeight },
    );
  };

  useLayoutEffect(() => {
    if (!open) {
      setPos(null);
      return;
    }
    updatePosition();
    window.addEventListener('resize', updatePosition);
    window.addEventListener('scroll', updatePosition, true);
    return () => {
      window.removeEventListener('resize', updatePosition);
      window.removeEventListener('scroll', updatePosition, true);
    };
  }, [open, locale, theme.id]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (!wrapRef.current?.contains(target) && !popRef.current?.contains(target)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        setOpen(false);
        triggerRef.current?.focus();
      }
    };
    const onBlur = () => setOpen(false);
    document.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    window.addEventListener('blur', onBlur);
    return () => {
      document.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('blur', onBlur);
    };
  }, [open]);

  return (
    <div className="theme-pop-wrap" ref={wrapRef}>
      <button
        ref={triggerRef}
        type="button"
        className="theme-trigger"
        title={`${t.trigger} · ${activeLabel.name}`}
        aria-label={t.trigger}
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <span className="theme-dots" aria-hidden="true">
          <i style={{ background: theme.swatch[0] }} />
          <i style={{ background: theme.swatch[1] }} />
        </span>
        <span className="theme-trigger-name">{activeLabel.name}</span>
        <span className="theme-trigger-compact">{t.compactLabel}</span>
      </button>
      {open &&
        pos &&
        createPortal(
          <div
            ref={popRef}
            className="theme-popover"
            role="menu"
            aria-label={t.menuLabel}
            style={{
              top: pos.top,
              bottom: pos.bottom,
              left: pos.left,
              width: pos.width,
              maxHeight: pos.maxHeight,
            }}
          >
            <div className="theme-pop-head">
              <strong>{t.title}</strong>
              <small>{t.synced}</small>
            </div>
            <div className="theme-grid">
              {THEME_LIST.map((item) => {
                const active = item.id === theme.id;
                const label = THEME_LABELS[item.id][locale];
                return (
                  <button
                    key={item.id}
                    type="button"
                    role="menuitemradio"
                    aria-checked={active}
                    className={`theme-item ${active ? 'is-active' : ''}`}
                    onClick={() => {
                      setTheme(item.id as ThemeId);
                      setOpen(false);
                    }}
                  >
                    <span className="theme-preview-chip" style={{ background: item.swatch[0], borderColor: item.tokens['--border'] }}>
                      <MascotLogo theme={item.id} size="sm" />
                    </span>
                    <span className="theme-item-text">
                      <b>{label.name}</b>
                      <small>{label.tag}</small>
                    </span>
                  </button>
                );
              })}
            </div>
          </div>,
          document.body,
        )}
    </div>
  );
}
