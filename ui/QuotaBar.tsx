import type { ThemeSpec } from './themes';

type Props = {
  value: number;
  ariaLabel?: string;
  secondary?: boolean;
  barStyle: ThemeSpec['barStyle'];
};

export function QuotaBar({ value, ariaLabel, secondary = false, barStyle }: Props) {
  const clamped = Math.max(0, Math.min(100, Number.isFinite(value) ? value : 0));
  const blocks = 16;
  const filled = Math.round((clamped / 100) * blocks);

  return (
    <div className="quota-meter-wrap">
      <meter
        className={barStyle === 'segmented' ? 'meter-sr' : undefined}
        aria-label={ariaLabel}
        min={0}
        max={100}
        low={11}
        high={21}
        optimum={100}
        value={clamped}
      />
      {barStyle === 'segmented' && (
        <div className="retro-meter" aria-hidden="true">
          {Array.from({ length: blocks }, (_, idx) => (
            <span
              key={idx}
              className={`retro-block ${idx < filled ? (secondary ? 'is-secondary' : 'is-primary') : ''}`}
            />
          ))}
        </div>
      )}
    </div>
  );
}
