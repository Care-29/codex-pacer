import type { ThemeId } from './themes';

type Props = {
  theme: ThemeId;
  size?: 'sm' | 'md';
  usedPercent?: number;
  className?: string;
};

export function MascotLogo({ theme, size = 'md', usedPercent = 0, className = '' }: Props) {
  const px = size === 'sm' ? 16 : 22;

  if (theme === 'pixel-monster') {
    const dim = size === 'sm' ? 20 : 20;
    return (
      <svg
        className={`mascot mascot-pixel ${className}`.trim()}
        viewBox="0 0 11 11"
        width={dim}
        height={dim}
        shapeRendering="crispEdges"
        aria-hidden="true"
      >
        <path
          fill="#E06C47"
          d="M2 1.5h1v1H2zM8 1.5h1v1H8zM3 2.5h1v1H3zM7 2.5h1v1H7zM2 3.5h7v1H2zM1 4.5h2v1H1zM4 4.5h3v1H4zM8 4.5h2v1H8zM0 5.5h11v1H0zM0 6.5h1v2H0zM2 6.5h7v1H2zM10 6.5h1v2H10zM2 7.5h1v1H2zM8 7.5h1v1H8zM3 8.5h2v1H3zM6 8.5h2v1H6z"
        />
        <rect x="3" y="4.5" width="1" height="1" fill="#FFFFFF" />
        <rect x="7" y="4.5" width="1" height="1" fill="#FFFFFF" />
      </svg>
    );
  }

  if (theme === 'paper-bot') {
    if (size === 'sm') {
      return (
        <svg className={`mascot ${className}`.trim()} viewBox="0 0 20 20" width="18" height="18" fill="none" aria-hidden="true">
          <path d="M10 2.5v2.5" stroke="#1F1F1F" strokeWidth="1.5" strokeLinecap="round" />
          <circle cx="10" cy="2" r="1.2" fill="#1F1F1F" />
          <rect x="3" y="5" width="14" height="11.5" rx="3.5" fill="#FAF8F5" stroke="#1F1F1F" strokeWidth="1.5" />
          <rect x="5.2" y="7.5" width="9.6" height="6.2" rx="1.8" fill="#1F1F1F" />
          <circle cx="8" cy="10.2" r="0.9" fill="#FAF8F5" />
          <circle cx="12" cy="10.2" r="0.9" fill="#FAF8F5" />
          <path d="M8.4 12.2c.9.7 2.3.7 3.2 0" stroke="#FAF8F5" strokeWidth="1.1" strokeLinecap="round" />
        </svg>
      );
    }
    return (
      <svg className={`mascot ${className}`.trim()} viewBox="0 0 24 24" width="24" height="24" fill="none" aria-hidden="true">
        <path d="M11 2.2v2.2" stroke="#1F1F1F" strokeWidth="1.5" strokeLinecap="round" />
        <circle cx="11" cy="1.8" r="1.1" fill="#1F1F1F" />
        <rect x="4.5" y="4.5" width="13" height="9.5" rx="3" fill="#FAF8F5" stroke="#1F1F1F" strokeWidth="1.5" />
        <rect x="6.6" y="6.7" width="8.8" height="5" rx="1.4" fill="#1F1F1F" />
        <circle cx="9.2" cy="8.9" r="0.8" fill="#FAF8F5" />
        <circle cx="12.8" cy="8.9" r="0.8" fill="#FAF8F5" />
        <path d="M9.6 10.6c.8.5 2 .5 2.8 0" stroke="#FAF8F5" strokeWidth="1" strokeLinecap="round" />
        <rect x="6" y="14.5" width="10" height="7" rx="2.5" fill="#FAF8F5" stroke="#1F1F1F" strokeWidth="1.5" />
        <path d="M4.5 16.5H2.8M16.2 16.5l2.8-2.6" stroke="#1F1F1F" strokeWidth="1.5" strokeLinecap="round" />
      </svg>
    );
  }

  if (theme === 'sage-cat') {
    const w = size === 'sm' ? 20 : 42;
    const h = size === 'sm' ? 20 : 25;
    return (
      <svg
        className={`mascot mascot-cat ${className}`.trim()}
        viewBox={size === 'sm' ? '2 -6 40 38' : '0 0 44 26'}
        width={w}
        height={h}
        fill="none"
        aria-hidden="true"
      >
        {/* Rounded plump cat head with soft triangular ears */}
        <path
          d="M11 18.5V12.2C11 10 10.2 6.8 10.7 4.4C11.1 2.7 12.6 2.5 14 3.7L17.4 6.6C18.8 6.1 20.4 5.8 22 5.8C23.6 5.8 25.2 6.1 26.6 6.6L30 3.7C31.4 2.5 32.9 2.7 33.3 4.4C33.8 6.8 33 10 33 12.2V18.5H11Z"
          fill="#111111"
        />
        {/* Expressive round eyes */}
        <circle cx="17.2" cy="13.8" r="2.7" fill="#FFFFFF" />
        <circle cx="26.8" cy="13.8" r="2.7" fill="#FFFFFF" />
        <circle cx="17.5" cy="14.1" r="1.65" fill="#111111" />
        <circle cx="26.5" cy="14.1" r="1.65" fill="#111111" />
        <circle cx="16.8" cy="13.2" r="0.6" fill="#FFFFFF" />
        <circle cx="25.8" cy="13.2" r="0.6" fill="#FFFFFF" />
        {/* Two 3-toed scalloped paws gripping the top edge */}
        <path
          d="M4.8 19.6C4.8 17.7 6.8 16.5 9.2 16.5C11.6 16.5 13.6 17.7 13.6 19.6C13.6 20.7 12.9 21.6 12.1 21.6C11.5 21.6 11.1 21.2 10.9 20.8C10.7 21.4 10.1 21.9 9.2 21.9C8.3 21.9 7.7 21.4 7.5 20.8C7.3 21.2 6.9 21.6 6.3 21.6C5.5 21.6 4.8 20.7 4.8 19.6Z"
          fill="#111111"
        />
        <path
          d="M30.4 19.6C30.4 17.7 32.4 16.5 34.8 16.5C37.2 16.5 39.2 17.7 39.2 19.6C39.2 20.7 38.5 21.6 37.7 21.6C37.1 21.6 36.7 21.2 36.5 20.8C36.3 21.4 35.7 21.9 34.8 21.9C33.9 21.9 33.3 21.4 33.1 20.8C32.9 21.2 32.5 21.6 31.9 21.6C31.1 21.6 30.4 20.7 30.4 19.6Z"
          fill="#111111"
        />
      </svg>
    );
  }

  if (theme === 'retro-duck') {
    const dim = size === 'sm' ? 20 : 20;
    return (
      <svg
        className={`mascot mascot-pixel ${className}`.trim()}
        viewBox="0 0 14 14"
        width={dim}
        height={dim}
        shapeRendering="crispEdges"
        aria-hidden="true"
      >
        <path
          fill="#1C1C1C"
          d="M5 1h4v1H5zM4 2h1v1H4zM9 2h1v2H9zM3 3h1v3H3zM6 3h1v1H6zM10 4h3v1h-3zM10 5h1v1h-1zM4 6h1v1H4zM9 6h2v1H9zM2 7h2v1H2zM1 8h1v3H1zM11 7h1v3h-1zM4 8h4v1H4zM2 11h9v1H2zM4 12h1v1H4zM8 12h1v1H8z"
        />
      </svg>
    );
  }

  if (theme === 'terminal-kaomoji') {
    const face = usedPercent >= 90 ? '(×_×)' : usedPercent >= 70 ? '(•_•)' : '(•‿•)';
    const tone = usedPercent >= 90 ? 'is-danger' : usedPercent >= 70 ? 'is-warn' : 'is-ok';
    return (
      <span className={`mascot-kaomoji ${tone} ${size === 'sm' ? 'is-sm' : ''} ${className}`.trim()} aria-hidden="true">
        {face}
      </span>
    );
  }

  // cobalt-ghost
  const dim = size === 'sm' ? 20 : 22;
  return (
    <svg
      className={`mascot ${className}`.trim()}
      viewBox="0 0 22 22"
      width={dim}
      height={dim}
      fill="none"
      aria-hidden="true"
    >
      <path
        fill="#3B6BFF"
        d="M11 1.5C6.3 1.5 3 5 3 9.8v9.4c0 .7.8 1.1 1.4.7l2-1.4c.5-.4 1.2-.4 1.7 0l1.9 1.4c.6.4 1.4.4 2 0l1.9-1.4c.5-.4 1.2-.4 1.7 0l2 1.4c.6.4 1.4 0 1.4-.7V9.8C19 5 15.7 1.5 11 1.5Z"
      />
      <circle cx="8.4" cy="9.6" r="1.45" fill="#F8FAFC" />
      <circle cx="13.6" cy="9.6" r="1.45" fill="#F8FAFC" />
    </svg>
  );
}
