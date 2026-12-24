import {
  Children,
  isValidElement,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ChangeEventHandler,
  type KeyboardEvent,
  type OptionHTMLAttributes,
  type ReactNode,
} from 'react';
import { createPortal } from 'react-dom';

type OptionItem = {
  kind: 'option';
  value: string;
  label: string;
  detail?: string;
  title?: string;
  disabled?: boolean;
};

type GroupItem = {
  kind: 'group';
  label: string;
  title?: string;
  options: OptionItem[];
};

type ParsedItem = OptionItem | GroupItem;

function textOf(node: ReactNode): string {
  if (node == null || typeof node === 'boolean') return '';
  if (typeof node === 'string' || typeof node === 'number') return String(node);
  if (Array.isArray(node)) return node.map(textOf).join('');
  if (isValidElement<{ children?: ReactNode }>(node)) return textOf(node.props.children);
  return '';
}

function parseChildren(children: ReactNode): ParsedItem[] {
  const items: ParsedItem[] = [];
  Children.forEach(children, (child) => {
    if (!isValidElement<OptionHTMLAttributes<HTMLOptionElement> & { 'data-detail'?: string }>(child)) return;
    if (child.type === 'optgroup') {
      items.push({
        kind: 'group',
        label: child.props.label ?? '',
        title: child.props.title,
        options: parseChildren(child.props.children).filter((item) => item.kind === 'option'),
      });
    } else if (child.type === 'option') {
      const label = textOf(child.props.children);
      items.push({
        kind: 'option',
        value: String(child.props.value ?? label),
        label,
        detail: child.props['data-detail'],
        title: child.props.title,
        disabled: !!child.props.disabled,
      });
    } else if (child.props.children) {
      items.push(...parseChildren(child.props.children));
    }
  });
  return items;
}

type Props = {
  id?: string;
  value: string | number;
  onChange: ChangeEventHandler<HTMLSelectElement>;
  disabled?: boolean;
  'aria-label'?: string;
  className?: string;
  size?: 'sm' | 'md';
  children: ReactNode;
};

export function Select({
  id,
  value,
  onChange,
  disabled = false,
  'aria-label': ariaLabel,
  className = '',
  size = 'md',
  children,
}: Props) {
  const autoId = useId();
  const triggerId = id ?? autoId;
  const listboxId = `${autoId}-listbox`;
  const optionId = (index: number) => `${autoId}-option-${index}`;
  const selectRef = useRef<HTMLSelectElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [activeIndex, setActiveIndex] = useState(-1);
  const [pos, setPos] = useState<{
    top?: number;
    bottom?: number;
    left: number;
    width: number;
    maxHeight: number;
    up: boolean;
  } | null>(null);

  const items = parseChildren(children);
  const flatOptions: OptionItem[] = items.flatMap((it) => (it.kind === 'group' ? it.options : [it]));
  const strValue = String(value);
  const selected = flatOptions.find((o) => o.value === strValue) ?? flatOptions[0];
  const isPlaceholder = !strValue && selected?.value === '';

  const computePosition = () => {
    const el = triggerRef.current;
    if (!el) return null;
    const raw = el.getBoundingClientRect();
    // WebKit can sample the animated transform and the trigger bounds at
    // different times. Measure the horizontal slide in the same layout as the trigger.
    const pane = el.closest('.panel-pane');
    const stage = pane?.parentElement;
    const slide = pane && stage ? pane.getBoundingClientRect().left - stage.getBoundingClientRect().left : 0;
    const rect = { left: raw.left - slide, top: raw.top, bottom: raw.bottom, width: raw.width };
    const pad = 8;
    const spaceBelow = window.innerHeight - rect.bottom - pad;
    const spaceAbove = rect.top - pad;
    const up = spaceBelow < 190 && spaceAbove > spaceBelow;
    const maxHeight = Math.round(Math.min(280, Math.max(120, (up ? spaceAbove : spaceBelow) - 6)));
    const preferredWidth = size === 'sm' ? Math.max(rect.width, 112) : Math.max(rect.width, 240);
    const width = Math.round(Math.min(window.innerWidth - pad * 2, preferredWidth));
    const left = Math.round(Math.max(pad, Math.min(rect.left, window.innerWidth - width - pad)));
    return up
      ? { bottom: Math.round(window.innerHeight - rect.top + 6), left, width, maxHeight, up: true }
      : { top: Math.round(rect.bottom + 6), left, width, maxHeight, up: false };
  };

  const updatePosition = () => {
    const next = computePosition();
    if (!next) return;
    setPos((prev) =>
      prev &&
      prev.top === next.top &&
      prev.bottom === next.bottom &&
      prev.left === next.left &&
      prev.width === next.width &&
      prev.maxHeight === next.maxHeight &&
      prev.up === next.up
        ? prev
        : next,
    );
  };

  const openMenu = () => {
    if (disabled) return;
    setPos(computePosition());
    const cur = flatOptions.findIndex((o) => o.value === strValue && !o.disabled);
    setActiveIndex(cur >= 0 ? cur : flatOptions.findIndex((o) => !o.disabled));
    setOpen(true);
  };

  useLayoutEffect(() => {
    if (!open) {
      setPos(null);
      return;
    }
    updatePosition();
    const onResize = () => updatePosition();
    const onScroll = (e: Event) => {
      if (menuRef.current && e.target instanceof Node && menuRef.current.contains(e.target)) return;
      updatePosition();
    };
    window.addEventListener('resize', onResize);
    window.addEventListener('scroll', onScroll, true);
    return () => {
      window.removeEventListener('resize', onResize);
      window.removeEventListener('scroll', onScroll, true);
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (triggerRef.current?.contains(t) || menuRef.current?.contains(t)) return;
      setOpen(false);
    };
    const onBlur = () => setOpen(false);
    document.addEventListener('mousedown', onPointerDown);
    window.addEventListener('blur', onBlur);
    return () => {
      document.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('blur', onBlur);
    };
  }, [open]);

  // A portalled popup cannot stay interactive when its control, or the
  // enclosing fieldset, becomes disabled during a refreshed snapshot.
  useLayoutEffect(() => {
    if (open && (disabled || triggerRef.current?.matches(':disabled'))) {
      setOpen(false);
      setActiveIndex(-1);
    } else if (open && (activeIndex < 0 || !flatOptions[activeIndex] || flatOptions[activeIndex].disabled)) {
      const index = flatOptions.findIndex((o) => o.value === strValue && !o.disabled);
      const next = index >= 0 ? index : flatOptions.findIndex((o) => !o.disabled);
      if (next !== activeIndex) setActiveIndex(next);
    }
  });
  const choose = (opt: OptionItem) => {
    if (disabled || triggerRef.current?.matches(':disabled') || opt.disabled) return;
    setOpen(false);
    triggerRef.current?.focus();
    const el = selectRef.current;
    if (el && el.value !== opt.value) {
      const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')?.set;
      setter?.call(el, opt.value);
      el.dispatchEvent(new Event('change', { bubbles: true }));
    }
  };

  const move = (dir: 1 | -1) => {
    if (!flatOptions.length) return;
    let idx = activeIndex;
    for (let i = 0; i < flatOptions.length; i++) {
      idx = (idx + dir + flatOptions.length) % flatOptions.length;
      if (!flatOptions[idx].disabled) {
        setActiveIndex(idx);
        menuRef.current?.querySelectorAll<HTMLElement>('[role="option"]')[idx]?.scrollIntoView({ block: 'nearest' });
        break;
      }
    }
  };

  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (disabled) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (!open) openMenu();
      else move(1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (!open) openMenu();
      else move(-1);
    } else if (e.key === 'Enter' || e.key === ' ') {
      if (open) {
        e.preventDefault();
        const opt = flatOptions[activeIndex];
        if (opt && !opt.disabled) choose(opt);
      }
    } else if (e.key === 'Escape' && open) {
      e.preventDefault();
      setOpen(false);
    } else if (e.key === 'Tab' && open) {
      setOpen(false);
    }
  };

  let optionIdx = -1;

  return (
    <span className={`select-wrap ${size === 'sm' ? 'select-sm' : ''} ${className}`.trim()}>
      <button
        id={triggerId}
        ref={triggerRef}
        type="button"
        role="combobox"
        title={selected?.title}
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listboxId : undefined}
        aria-activedescendant={open && activeIndex >= 0 && flatOptions[activeIndex] ? optionId(activeIndex) : undefined}
        disabled={disabled}
        className={`select-trigger ${isPlaceholder ? 'is-placeholder' : ''} ${open ? 'is-open' : ''}`}
        onClick={() => {
          if (disabled) return;
          if (open) setOpen(false);
          else openMenu();
        }}
        onKeyDown={onKeyDown}
      >
        <span className="select-value">
          {selected?.label}{selected?.detail && ' · ' + selected.detail}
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
      <select
        ref={selectRef}
        className="sr-select"
        aria-label={ariaLabel}
        aria-hidden="true"
        tabIndex={-1}
        disabled={disabled}
        value={strValue}
        onChange={onChange}
      >
        {children}
      </select>
      {open &&
        pos &&
        createPortal(
          <div
            ref={menuRef}
            id={listboxId}
            role="listbox"
            className={`select-menu ${pos.up ? 'open-up' : 'open-down'}`}
            style={{
              top: pos.top,
              bottom: pos.bottom,
              left: pos.left,
              width: pos.width,
              maxHeight: pos.maxHeight,
            }}
          >
            {items.map((item, gi) => {
              if (item.kind === 'group') {
                return (
                  <div key={`g-${gi}-${item.label}`} className="select-group" role="group" aria-label={item.label}>
                    <div className="select-group-label" title={item.title}>{item.label}</div>
                    {item.options.map((opt) => {
                      const idx = ++optionIdx;
                      const isSelected = opt.value === strValue;
                      const isActive = idx === activeIndex;
                      return (
                        <button
                          key={opt.value}
                          title={opt.title}
                          type="button"
                          role="option"
                          id={optionId(idx)}
                          aria-selected={isSelected}
                          aria-disabled={opt.disabled}
                          disabled={opt.disabled}
                          className={`select-option ${isSelected ? 'is-selected' : ''} ${isActive ? 'is-active' : ''}`}
                          onMouseEnter={() => !opt.disabled && setActiveIndex(idx)}
                          onClick={() => choose(opt)}
                        >
                          <span className="select-option-label">
                            {opt.label}
                            {opt.detail && <span className="select-option-detail">{opt.detail}</span>}
                          </span>
                          {isSelected && (
                            <svg
                              className="select-check"
                              viewBox="0 0 24 24"
                              width="14"
                              height="14"
                              fill="none"
                              stroke="currentColor"
                              strokeWidth="2.4"
                              strokeLinecap="round"
                              strokeLinejoin="round"
                              aria-hidden="true"
                            >
                              <path d="M20 6 9 17l-5-5" />
                            </svg>
                          )}
                        </button>
                      );
                    })}
                  </div>
                );
              }
              const idx = ++optionIdx;
              const isSelected = item.value === strValue;
              const isActive = idx === activeIndex;
              return (
                <button
                  key={`${gi}-${item.value}`}
                  title={item.title}
                  type="button"
                  role="option"
                  id={optionId(idx)}
                  aria-selected={isSelected}
                  aria-disabled={item.disabled}
                  disabled={item.disabled}
                  className={`select-option ${isSelected ? 'is-selected' : ''} ${isActive ? 'is-active' : ''}`}
                  onMouseEnter={() => !item.disabled && setActiveIndex(idx)}
                  onClick={() => choose(item)}
                >
                  <span className="select-option-label">
                    {item.label}
                    {item.detail && <span className="select-option-detail">{item.detail}</span>}
                  </span>
                  {isSelected && (
                    <svg
                      className="select-check"
                      viewBox="0 0 24 24"
                      width="14"
                      height="14"
                      fill="none"
                      stroke="currentColor"
                      strokeWidth="2.4"
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      aria-hidden="true"
                    >
                      <path d="M20 6 9 17l-5-5" />
                    </svg>
                  )}
                </button>
              );
            })}
          </div>,
          document.body,
        )}
    </span>
  );
}
