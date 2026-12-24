import { useEffect, useMemo, useRef, useState, type ChangeEventHandler } from 'react';
import { createPortal } from 'react-dom';

type Props = {
  value: string;
  onChange: ChangeEventHandler<HTMLInputElement>;
  step?: string | number;
  disabled?: boolean;
  'aria-label'?: string;
};

const pad2 = (n: number) => String(n).padStart(2, '0');

const toIsoLocal = (d: Date) =>
  `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}T${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())}`;

const parseLocal = (val: string): Date | null => {
  if (!val) return null;
  const ms = Date.parse(val);
  return Number.isFinite(ms) ? new Date(ms) : null;
};

const defaultFuture = () => {
  const d = new Date(Date.now() + 15 * 60 * 1000);
  d.setSeconds(0, 0);
  return d;
};

const WEEKDAYS = ['日', '一', '二', '三', '四', '五', '六'];

export function DateTimePicker({ value, onChange, step = '1', disabled = false, 'aria-label': ariaLabel }: Props) {
  const inputRef = useRef<HTMLInputElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);

  const initial = useMemo(() => parseLocal(value) ?? defaultFuture(), [value, open]);
  const [cursorYear, setCursorYear] = useState(initial.getFullYear());
  const [cursorMonth, setCursorMonth] = useState(initial.getMonth());
  const [selDate, setSelDate] = useState<Date>(initial);
  const [editingPart, setEditingPart] = useState<{ part: 'h' | 'm' | 's'; raw: string } | null>(null);

  useEffect(() => {
    if (!open) return;
    const base = parseLocal(value) ?? defaultFuture();
    setSelDate(base);
    setCursorYear(base.getFullYear());
    setCursorMonth(base.getMonth());
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        setOpen(false);
        triggerRef.current?.focus();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open]);

  const commit = (next: Date) => {
    const formatted = toIsoLocal(next);
    const el = inputRef.current;
    if (el && el.value !== formatted) {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
      setter?.call(el, formatted);
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    }
    setOpen(false);
    triggerRef.current?.focus();
  };

  const parsedCurrent = parseLocal(value);
  const displayDate = parsedCurrent
    ? `${parsedCurrent.getFullYear()}年${parsedCurrent.getMonth() + 1}月${parsedCurrent.getDate()}日 周${WEEKDAYS[parsedCurrent.getDay()]}`
    : '';
  const displayTime = parsedCurrent
    ? `${pad2(parsedCurrent.getHours())}:${pad2(parsedCurrent.getMinutes())}:${pad2(parsedCurrent.getSeconds())}`
    : '';

  const now = new Date();
  const todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();

  const firstWeekday = new Date(cursorYear, cursorMonth, 1).getDay();
  const daysInMonth = new Date(cursorYear, cursorMonth + 1, 0).getDate();
  const prevMonthDays = new Date(cursorYear, cursorMonth, 0).getDate();

  const cells: { date: Date; outside: boolean }[] = [];
  for (let i = firstWeekday - 1; i >= 0; i--) {
    cells.push({ date: new Date(cursorYear, cursorMonth - 1, prevMonthDays - i), outside: true });
  }
  for (let d = 1; d <= daysInMonth; d++) {
    cells.push({ date: new Date(cursorYear, cursorMonth, d), outside: false });
  }
  while (cells.length < 42) {
    const d = cells.length - (firstWeekday + daysInMonth) + 1;
    cells.push({ date: new Date(cursorYear, cursorMonth + 1, d), outside: true });
  }

  const shiftMonth = (delta: number) => {
    const next = new Date(cursorYear, cursorMonth + delta, 1);
    setCursorYear(next.getFullYear());
    setCursorMonth(next.getMonth());
  };

  const updateDay = (d: Date) => {
    const next = new Date(d.getFullYear(), d.getMonth(), d.getDate(), selDate.getHours(), selDate.getMinutes(), selDate.getSeconds());
    setSelDate(next);
    setCursorYear(d.getFullYear());
    setCursorMonth(d.getMonth());
  };

  const updateTime = (part: 'h' | 'm' | 's', val: number) => {
    setEditingPart(null);
    const next = new Date(selDate);
    if (part === 'h') next.setHours((val + 24) % 24);
    if (part === 'm') next.setMinutes((val + 60) % 60);
    if (part === 's') next.setSeconds((val + 60) % 60);
    setSelDate(next);
  };

  const applyPreset = (d: Date) => {
    setSelDate(d);
    setCursorYear(d.getFullYear());
    setCursorMonth(d.getMonth());
  };

  const presets = useMemo(() => {
    const t = new Date();
    const plus1h = new Date(t.getTime() + 60 * 60 * 1000);
    plus1h.setSeconds(0, 0);

    const tonight = new Date(t.getFullYear(), t.getMonth(), t.getDate(), 20, 0, 0);
    const tomorrow9 = new Date(t.getFullYear(), t.getMonth(), t.getDate() + 1, 9, 0, 0);
    const tomorrow14 = new Date(t.getFullYear(), t.getMonth(), t.getDate() + 1, 14, 0, 0);

    return [
      { label: '1 小时后', date: plus1h },
      ...(tonight.getTime() > t.getTime() + 60_000 ? [{ label: '今晚 20:00', date: tonight }] : []),
      { label: '明早 09:00', date: tomorrow9 },
      { label: '明天 14:00', date: tomorrow14 },
    ];
  }, [open]);

  const isValidFuture = selDate.getTime() > Date.now();
  const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;

  return (
    <span className="dt-wrap">
      <button
        ref={triggerRef}
        type="button"
        disabled={disabled}
        aria-label={ariaLabel}
        aria-expanded={open}
        className={`dt-trigger ${parsedCurrent ? '' : 'is-placeholder'} ${open ? 'is-open' : ''}`}
        onClick={() => !disabled && setOpen(true)}
      >
        <span className="dt-trigger-left">
          <svg
            className="dt-icon"
            viewBox="0 0 24 24"
            width="15"
            height="15"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.9"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
          >
            <rect x="3" y="4" width="18" height="18" rx="3" />
            <path d="M16 2v4M8 2v4M3 10h18" />
          </svg>
          {parsedCurrent ? (
            <span className="dt-readout">
              <span>{displayDate}</span>
              <span className="dt-time-chip">{displayTime}</span>
            </span>
          ) : (
            <span>选择日期与时间</span>
          )}
        </span>
        <svg
          className="select-chevron"
          viewBox="0 0 24 24"
          width="14"
          height="14"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.1"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d="m6 9 6 6 6-6" />
        </svg>
      </button>

      <input
        ref={inputRef}
        type="datetime-local"
        step={step}
        className="sr-select"
        aria-hidden="true"
        tabIndex={-1}
        disabled={disabled}
        value={value}
        onChange={onChange}
      />

      {open &&
        createPortal(
          <div
            className="dt-backdrop"
            onMouseDown={(e) => {
              if (e.target === e.currentTarget) {
                setOpen(false);
                triggerRef.current?.focus();
              }
            }}
          >
            <div className="dt-sheet" role="dialog" aria-modal="true" aria-label="选择发送时间">
              <div className="dt-sheet-head">
                <div>
                  <strong>选择发送时间</strong>
                  <small>{tz}</small>
                </div>
                <button
                  type="button"
                  className="btn-ghost dt-close"
                  aria-label="关闭"
                  onClick={() => {
                    setOpen(false);
                    triggerRef.current?.focus();
                  }}
                >
                  <svg
                    viewBox="0 0 24 24"
                    width="15"
                    height="15"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="2.1"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    aria-hidden="true"
                  >
                    <path d="M18 6 6 18M6 6l12 12" />
                  </svg>
                </button>
              </div>

              <div className="dt-presets">
                {presets.map((p) => (
                  <button key={p.label} type="button" className="dt-preset-chip" onClick={() => applyPreset(p.date)}>
                    {p.label}
                  </button>
                ))}
              </div>

              <div className="dt-calendar">
                <div className="dt-cal-nav">
                  <span className="dt-cal-title">
                    {cursorYear} 年 {cursorMonth + 1} 月
                  </span>
                  <div className="dt-cal-btns">
                    <button type="button" className="dt-nav-btn" aria-label="上个月" onClick={() => shiftMonth(-1)}>
                      <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round"><path d="m15 18-6-6 6-6"/></svg>
                    </button>
                    <button
                      type="button"
                      className="dt-today-btn"
                      onClick={() => {
                        const n = new Date();
                        setCursorYear(n.getFullYear());
                        setCursorMonth(n.getMonth());
                        updateDay(n);
                      }}
                    >
                      今天
                    </button>
                    <button type="button" className="dt-nav-btn" aria-label="下个月" onClick={() => shiftMonth(1)}>
                      <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round"><path d="m9 18 6-6-6-6"/></svg>
                    </button>
                  </div>
                </div>

                <div className="dt-weekdays">
                  {WEEKDAYS.map((w) => (
                    <span key={w}>{w}</span>
                  ))}
                </div>

                <div className="dt-grid">
                  {cells.map(({ date, outside }) => {
                    const cellMs = date.getTime();
                    const isPastDay = cellMs < todayStart;
                    const isToday =
                      date.getFullYear() === now.getFullYear() &&
                      date.getMonth() === now.getMonth() &&
                      date.getDate() === now.getDate();
                    const isSelected =
                      date.getFullYear() === selDate.getFullYear() &&
                      date.getMonth() === selDate.getMonth() &&
                      date.getDate() === selDate.getDate();

                    return (
                      <button
                        key={date.toISOString()}
                        type="button"
                        disabled={isPastDay}
                        className={[
                          'dt-day',
                          outside ? 'is-outside' : '',
                          isToday ? 'is-today' : '',
                          isSelected ? 'is-selected' : '',
                        ]
                          .filter(Boolean)
                          .join(' ')}
                        onClick={() => updateDay(date)}
                      >
                        {date.getDate()}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="dt-time-section">
                <div className="dt-time-row">
                  <span className="dt-time-label">时间</span>
                  <div className="dt-time-steppers">
                    {(
                      [
                        ['h', '时', selDate.getHours(), 23],
                        ['m', '分', selDate.getMinutes(), 59],
                        ['s', '秒', selDate.getSeconds(), 59],
                      ] as const
                    ).map(([part, unit, num, max], idx) => (
                      <div key={part} className="dt-unit-group">
                        {idx > 0 && <span className="dt-colon">:</span>}
                        <div className="dt-spinner">
                          <button
                            type="button"
                            className="dt-spin-btn"
                            aria-label={`减少${unit}`}
                            onClick={() => updateTime(part, num - 1)}
                          >
                            −
                          </button>
                          <input
                            type="number"
                            inputMode="numeric"
                            aria-label={unit}
                            min={0}
                            max={max}
                            value={editingPart?.part === part ? editingPart.raw : pad2(num)}
                            onFocus={(e) => {
                              setEditingPart({ part, raw: pad2(num) });
                              e.target.select();
                            }}
                            onChange={(e) => {
                              const raw = e.target.value.replace(/\D+/g, '').slice(-2);
                              if (raw !== '') {
                                const v = Math.max(0, Math.min(max, Math.floor(Number(raw))));
                                updateTime(part, v);
                                setEditingPart({ part, raw: Number(raw) > max ? pad2(v) : raw });
                              } else {
                                setEditingPart({ part, raw: '' });
                              }
                            }}
                            onBlur={() => setEditingPart(null)}
                          />
                          <button
                            type="button"
                            className="dt-spin-btn"
                            aria-label={`增加${unit}`}
                            onClick={() => updateTime(part, num + 1)}
                          >
                            +
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
                <div className="dt-minute-chips">
                  {[0, 15, 30, 45].map((m) => (
                    <button
                      key={m}
                      type="button"
                      className={selDate.getMinutes() === m && selDate.getSeconds() === 0 ? 'dt-min-chip is-active' : 'dt-min-chip'}
                      onClick={() => {
                        const next = new Date(selDate);
                        next.setMinutes(m, 0, 0);
                        setSelDate(next);
                      }}
                    >
                      :{pad2(m)}
                    </button>
                  ))}
                </div>
              </div>

              <div className="dt-sheet-foot">
                <span className={isValidFuture ? 'dt-foot-summary' : 'dt-foot-warn'}>
                  {isValidFuture
                    ? `${selDate.getMonth() + 1}月${selDate.getDate()}日 ${pad2(selDate.getHours())}:${pad2(selDate.getMinutes())}:${pad2(selDate.getSeconds())}`
                    : '请选择当前之后的未来时间'}
                </span>
                <div className="row">
                  <button
                    type="button"
                    onClick={() => {
                      setOpen(false);
                      triggerRef.current?.focus();
                    }}
                  >
                    取消
                  </button>
                  <button type="button" className="primary" disabled={!isValidFuture} onClick={() => commit(selDate)}>
                    确定
                  </button>
                </div>
              </div>
            </div>
          </div>,
          document.body,
        )}
    </span>
  );
}
