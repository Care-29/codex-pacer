import { copy, useLocale } from './i18n';
import { MascotLogo } from './MascotLogo';
import { ThemeHeaderControl } from './ThemeSwitcher';
import { useTheme } from './themes';

type Props = {
  status: string;
  tone: 'connected' | 'warn' | '';
  usedPercent: number;
  demo?: boolean;
  refreshDisabled?: boolean;
  onRefresh: () => void;
};

export function AppHeader({ status, tone, usedPercent, demo, refreshDisabled, onRefresh }: Props) {
  const [theme] = useTheme();
  const [locale, setLocale] = useLocale();
  const t = copy[locale];
  return (
    <header className={`app-header ${theme.peeking ? 'has-peeking-cat' : ''}`}>
      <div className="brand">
        <MascotLogo theme={theme.id} size="md" usedPercent={usedPercent} />
        <div className="brand-info">
          <span>Codex Pacer</span>
          <span className={`status-pill ${tone}`}>{demo && `${t.app.demoBadge} · `}{status}</span>
        </div>
      </div>
      <div className="header-actions">
        <ThemeHeaderControl />
        <div className="segments lang-segments" role="group" aria-label={t.capsule.language}>
          <button type="button" lang="zh-CN" aria-label="中文" title="中文" aria-pressed={locale === 'zh'}
            onClick={() => setLocale('zh')}>中文</button>
          <button type="button" lang="en" aria-label="English" title="English" aria-pressed={locale === 'en'}
            onClick={() => setLocale('en')}>EN</button>
        </div>
        <button type="button" className="refresh" disabled={refreshDisabled} title={t.app.refresh}
          aria-label={t.app.refresh} onClick={onRefresh}>
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor"
            strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M21 12a9 9 0 1 1-2.64-6.36" />
            <path d="M21 3v6h-6" />
          </svg>
          <span>{t.app.refresh}</span>
        </button>
      </div>
    </header>
  );
}
