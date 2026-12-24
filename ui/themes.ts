import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';

export type ThemeId =
  | 'pixel-monster'
  | 'paper-bot'
  | 'sage-cat'
  | 'retro-duck'
  | 'terminal-kaomoji'
  | 'cobalt-ghost';

export type ThemeSpec = {
  id: ThemeId;
  name: string;
  tag: string;
  appearance: 'light' | 'dark';
  barStyle: 'solid' | 'segmented';
  peeking?: boolean;
  swatch: [string, string, string];
  tokens: Record<string, string>;
};

export const THEMES: Record<ThemeId, ThemeSpec> = {
  'pixel-monster': {
    id: 'pixel-monster',
    name: '像素小怪兽',
    tag: '暗黑终端',
    appearance: 'dark',
    barStyle: 'solid',
    swatch: ['#141414', '#E06C47', '#F4F4F5'],
    tokens: {
      '--bg-canvas': '#141414',
      '--bg-card': '#181818',
      '--bg-subtle': '#202023',
      '--bg-hover': '#27272A',
      '--bg-input': '#111113',
      '--menu-bg': '#181818',
      '--border': '#2A2A2A',
      '--border-strong': '#3A3A40',
      '--border-subtle': '#242427',
      '--border-w': '1px',
      '--text-primary': '#F4F4F5',
      '--text-secondary': '#A1A1AA',
      '--text-muted': '#71717A',
      '--primary': '#E06C47',
      '--primary-hover': '#EC7B57',
      '--primary-ink': '#141414',
      '--accent': '#E06C47',
      '--accent-soft': 'rgba(224, 108, 71, 0.14)',
      '--accent-border': 'rgba(224, 108, 71, 0.36)',
      '--emerald': '#22C55E',
      '--emerald-soft': 'rgba(34, 197, 94, 0.14)',
      '--emerald-border': 'rgba(34, 197, 94, 0.32)',
      '--amber': '#F59E0B',
      '--amber-soft': 'rgba(245, 158, 11, 0.14)',
      '--amber-border': 'rgba(245, 158, 11, 0.32)',
      '--danger': '#F87171',
      '--danger-soft': 'rgba(248, 113, 113, 0.14)',
      '--danger-border': 'rgba(248, 113, 113, 0.32)',
      '--meter-primary': '#E06C47',
      '--meter-secondary': '#71717A',
      '--meter-track': '#27272A',
      '--meter-height': '6px',
      '--meter-radius': '3px',
      '--radius-card': '10px',
      '--radius-control': '8px',
      '--shadow-group': '0 8px 24px rgba(0, 0, 0, 0.45)',
      '--menu-shadow': '0 12px 32px rgba(0, 0, 0, 0.55)',
      '--focus-ring': 'rgba(224, 108, 71, 0.34)',
      '--font-sans':
        "-apple-system, BlinkMacSystemFont, 'SF Pro Text', 'PingFang SC', 'Helvetica Neue', sans-serif",
      '--font-mono': "'JetBrains Mono', 'SF Mono', ui-monospace, SFMono-Regular, Menlo, monospace",
      '--scroll-thumb': 'rgba(244, 244, 245, 0.18)',
      '--scroll-thumb-hover': 'rgba(244, 244, 245, 0.32)',
      '--backdrop-blur': 'none',
    },
  },
  'paper-bot': {
    id: 'paper-bot',
    name: '暖白小机器人',
    tag: '纸感几何',
    appearance: 'light',
    barStyle: 'solid',
    swatch: ['#FAF8F5', '#1F1F1F', '#E5E1D8'],
    tokens: {
      '--bg-canvas': '#F4F1EA',
      '--bg-card': '#FAF8F5',
      '--bg-subtle': '#EFECE6',
      '--bg-hover': '#E8E4DC',
      '--bg-input': '#FFFFFF',
      '--menu-bg': '#FAF8F5',
      '--border': '#E5E1D8',
      '--border-strong': '#CFC9BC',
      '--border-subtle': '#ECE8E0',
      '--border-w': '1px',
      '--text-primary': '#18181B',
      '--text-secondary': '#52525B',
      '--text-muted': '#71717A',
      '--primary': '#1F1F1F',
      '--primary-hover': '#363636',
      '--primary-ink': '#FAF8F5',
      '--accent': '#1F1F1F',
      '--accent-soft': '#EFECE6',
      '--accent-border': '#D5CFC4',
      '--emerald': '#1F1F1F',
      '--emerald-soft': '#EFECE6',
      '--emerald-border': '#DCD6CA',
      '--amber': '#92400E',
      '--amber-soft': '#F3ECE0',
      '--amber-border': '#DFD2BC',
      '--danger': '#B91C1C',
      '--danger-soft': '#F9EAE8',
      '--danger-border': '#E8C5C0',
      '--meter-primary': '#1F1F1F',
      '--meter-secondary': '#1F1F1F',
      '--meter-track': '#E8E4DC',
      '--meter-height': '6px',
      '--meter-radius': '9999px',
      '--radius-card': '12px',
      '--radius-control': '9px',
      '--shadow-group': '0 6px 20px rgba(24, 24, 27, 0.08)',
      '--menu-shadow': '0 10px 28px rgba(24, 24, 27, 0.12)',
      '--focus-ring': 'rgba(31, 31, 31, 0.2)',
      '--font-sans':
        "-apple-system, BlinkMacSystemFont, 'SF Pro Text', 'PingFang SC', 'Helvetica Neue', sans-serif",
      '--font-mono': "'SF Mono', ui-monospace, SFMono-Regular, Menlo, monospace",
      '--scroll-thumb': 'rgba(24, 24, 27, 0.16)',
      '--scroll-thumb-hover': 'rgba(24, 24, 27, 0.28)',
      '--backdrop-blur': 'none',
    },
  },
  'sage-cat': {
    id: 'sage-cat',
    name: '探头黑猫',
    tag: '鼠尾草绿',
    appearance: 'light',
    barStyle: 'solid',
    peeking: true,
    swatch: ['#FFFFFF', '#5B7A5E', '#0F172A'],
    tokens: {
      '--bg-canvas': '#F6F8F7',
      '--bg-card': '#FFFFFF',
      '--bg-subtle': '#EDF2EE',
      '--bg-hover': '#E2EAE4',
      '--bg-input': '#FFFFFF',
      '--menu-bg': '#FFFFFF',
      '--border': '#E2E8F0',
      '--border-strong': '#CBD5E1',
      '--border-subtle': '#EEF2F6',
      '--border-w': '1px',
      '--text-primary': '#0F172A',
      '--text-secondary': '#475569',
      '--text-muted': '#64748B',
      '--primary': '#5B7A5E',
      '--primary-hover': '#4B674E',
      '--primary-ink': '#FFFFFF',
      '--accent': '#5B7A5E',
      '--accent-soft': '#EDF2EE',
      '--accent-border': 'rgba(91, 122, 94, 0.3)',
      '--emerald': '#5B7A5E',
      '--emerald-soft': '#EDF2EE',
      '--emerald-border': 'rgba(91, 122, 94, 0.28)',
      '--amber': '#B45309',
      '--amber-soft': 'rgba(245, 158, 11, 0.11)',
      '--amber-border': 'rgba(245, 158, 11, 0.28)',
      '--danger': '#DC2626',
      '--danger-soft': 'rgba(220, 38, 38, 0.08)',
      '--danger-border': 'rgba(220, 38, 38, 0.24)',
      '--meter-primary': '#5B7A5E',
      '--meter-secondary': '#5B7A5E',
      '--meter-track': '#E5E7EB',
      '--meter-height': '6px',
      '--meter-radius': '9999px',
      '--radius-card': '12px',
      '--radius-control': '9px',
      '--shadow-group': '0 8px 24px rgba(15, 23, 42, 0.08)',
      '--menu-shadow': '0 12px 30px rgba(15, 23, 42, 0.12)',
      '--focus-ring': 'rgba(91, 122, 94, 0.28)',
      '--font-sans':
        "-apple-system, BlinkMacSystemFont, 'SF Pro Text', 'PingFang SC', 'Helvetica Neue', sans-serif",
      '--font-mono': "'SF Mono', ui-monospace, SFMono-Regular, Menlo, monospace",
      '--scroll-thumb': 'rgba(15, 23, 42, 0.15)',
      '--scroll-thumb-hover': 'rgba(15, 23, 42, 0.28)',
      '--backdrop-blur': 'none',
    },
  },
  'retro-duck': {
    id: 'retro-duck',
    name: '1-Bit 像素鸭',
    tag: '复古掌机',
    appearance: 'light',
    barStyle: 'segmented',
    swatch: ['#F3F1EB', '#D99B26', '#1C1C1C'],
    tokens: {
      '--bg-canvas': '#EAE7DF',
      '--bg-card': '#F3F1EB',
      '--bg-subtle': '#E6E2D8',
      '--bg-hover': '#DCD7CB',
      '--bg-input': '#FAF8F3',
      '--menu-bg': '#F3F1EB',
      '--border': '#1C1C1C',
      '--border-strong': '#1C1C1C',
      '--border-subtle': 'rgba(28, 28, 28, 0.22)',
      '--border-w': '1.5px',
      '--text-primary': '#1C1C1C',
      '--text-secondary': '#44403C',
      '--text-muted': '#57534E',
      '--primary': '#1C1C1C',
      '--primary-hover': '#333333',
      '--primary-ink': '#F3F1EB',
      '--accent': '#D99B26',
      '--accent-soft': 'rgba(217, 155, 38, 0.2)',
      '--accent-border': '#1C1C1C',
      '--emerald': '#1C1C1C',
      '--emerald-soft': '#FAF8F3',
      '--emerald-border': '#1C1C1C',
      '--amber': '#B45309',
      '--amber-soft': 'rgba(217, 155, 38, 0.22)',
      '--amber-border': '#1C1C1C',
      '--danger': '#B91C1C',
      '--danger-soft': '#FBEAE8',
      '--danger-border': '#1C1C1C',
      '--meter-primary': '#D99B26',
      '--meter-secondary': '#1C1C1C',
      '--meter-track': '#F3F1EB',
      '--meter-height': '12px',
      '--meter-radius': '3px',
      '--radius-card': '8px',
      '--radius-control': '6px',
      '--shadow-group': '4px 4px 0px #1C1C1C',
      '--menu-shadow': '4px 4px 0px #1C1C1C',
      '--focus-ring': 'rgba(217, 155, 38, 0.45)',
      '--font-sans':
        "'JetBrains Mono', 'IBM Plex Mono', 'SF Mono', ui-monospace, 'PingFang SC', monospace",
      '--font-mono': "'JetBrains Mono', 'IBM Plex Mono', 'SF Mono', ui-monospace, monospace",
      '--scroll-thumb': 'rgba(28, 28, 28, 0.35)',
      '--scroll-thumb-hover': 'rgba(28, 28, 28, 0.6)',
      '--backdrop-blur': 'none',
    },
  },
  'terminal-kaomoji': {
    id: 'terminal-kaomoji',
    name: '终端颜文字',
    tag: '极客字符',
    appearance: 'dark',
    barStyle: 'solid',
    swatch: ['#121417', '#34D399', '#D1D5DB'],
    tokens: {
      '--bg-canvas': '#0D0F12',
      '--bg-card': '#121417',
      '--bg-subtle': '#191C21',
      '--bg-hover': '#22262D',
      '--bg-input': '#0F1114',
      '--menu-bg': '#121417',
      '--border': '#262A30',
      '--border-strong': '#363C45',
      '--border-subtle': '#1E2228',
      '--border-w': '1px',
      '--text-primary': '#F3F4F6',
      '--text-secondary': '#A1A8B3',
      '--text-muted': '#8B949E',
      '--primary': '#34D399',
      '--primary-hover': '#4ADE80',
      '--primary-ink': '#0A120E',
      '--accent': '#34D399',
      '--accent-soft': 'rgba(52, 211, 153, 0.12)',
      '--accent-border': '#2E3B34',
      '--emerald': '#34D399',
      '--emerald-soft': 'rgba(52, 211, 153, 0.12)',
      '--emerald-border': '#2E3B34',
      '--amber': '#FBBF24',
      '--amber-soft': 'rgba(251, 191, 36, 0.12)',
      '--amber-border': 'rgba(251, 191, 36, 0.3)',
      '--danger': '#F87171',
      '--danger-soft': 'rgba(248, 113, 113, 0.12)',
      '--danger-border': 'rgba(248, 113, 113, 0.3)',
      '--meter-primary': '#34D399',
      '--meter-secondary': '#D1D5DB',
      '--meter-track': '#23272E',
      '--meter-height': '5px',
      '--meter-radius': '9999px',
      '--radius-card': '10px',
      '--radius-control': '8px',
      '--shadow-group': '0 10px 30px rgba(0, 0, 0, 0.5)',
      '--menu-shadow': '0 14px 34px rgba(0, 0, 0, 0.6)',
      '--focus-ring': 'rgba(52, 211, 153, 0.32)',
      '--font-sans':
        "'JetBrains Mono', 'SF Mono', ui-monospace, -apple-system, 'PingFang SC', monospace",
      '--font-mono': "'JetBrains Mono', 'SF Mono', ui-monospace, Menlo, monospace",
      '--scroll-thumb': 'rgba(243, 244, 246, 0.18)',
      '--scroll-thumb-hover': 'rgba(243, 244, 246, 0.3)',
      '--backdrop-blur': 'none',
    },
  },
  'cobalt-ghost': {
    id: 'cobalt-ghost',
    name: '深空小幽灵',
    tag: '瑞士极简',
    appearance: 'dark',
    barStyle: 'solid',
    swatch: ['#0F141F', '#3B6BFF', '#F8FAFC'],
    tokens: {
      '--bg-canvas': '#0B0F18',
      '--bg-card': '#0F141F',
      '--bg-subtle': '#1E293B',
      '--bg-hover': '#263449',
      '--bg-input': '#0C101A',
      '--menu-bg': '#0F141F',
      '--border': '#1E293B',
      '--border-strong': '#334155',
      '--border-subtle': '#192234',
      '--border-w': '1px',
      '--text-primary': '#F8FAFC',
      '--text-secondary': '#CBD5E1',
      '--text-muted': '#94A3B8',
      '--primary': '#3B6BFF',
      '--primary-hover': '#527DFF',
      '--primary-ink': '#FFFFFF',
      '--accent': '#3B6BFF',
      '--accent-soft': 'rgba(59, 107, 255, 0.18)',
      '--accent-border': 'rgba(59, 107, 255, 0.42)',
      '--emerald': '#22C55E',
      '--emerald-soft': 'rgba(34, 197, 94, 0.14)',
      '--emerald-border': 'rgba(34, 197, 94, 0.3)',
      '--amber': '#FBBF24',
      '--amber-soft': 'rgba(251, 191, 36, 0.14)',
      '--amber-border': 'rgba(251, 191, 36, 0.32)',
      '--danger': '#F87171',
      '--danger-soft': 'rgba(248, 113, 113, 0.14)',
      '--danger-border': 'rgba(248, 113, 113, 0.32)',
      '--meter-primary': '#3B6BFF',
      '--meter-secondary': '#3B6BFF',
      '--meter-track': '#1E293B',
      '--meter-height': '6px',
      '--meter-radius': '9999px',
      '--radius-card': '12px',
      '--radius-control': '9px',
      '--shadow-group': '0 10px 28px rgba(2, 6, 23, 0.45)',
      '--menu-shadow': '0 14px 36px rgba(2, 6, 23, 0.6)',
      '--focus-ring': 'rgba(59, 107, 255, 0.38)',
      '--font-sans':
        "-apple-system, BlinkMacSystemFont, 'Inter', 'SF Pro Text', 'PingFang SC', sans-serif",
      '--font-mono': "'SF Mono', ui-monospace, SFMono-Regular, Menlo, monospace",
      '--scroll-thumb': 'rgba(248, 250, 252, 0.18)',
      '--scroll-thumb-hover': 'rgba(248, 250, 252, 0.32)',
      '--backdrop-blur': 'none',
    },
  },
};

export const THEME_LIST: ThemeSpec[] = Object.values(THEMES);
export const DEFAULT_THEME_ID: ThemeId = 'pixel-monster';

const STORAGE_KEY = 'codex-pacer-theme';
const listeners = new Set<(id: ThemeId) => void>();

export function isThemeId(value: string | null | undefined): value is ThemeId {
  return !!value && value in THEMES;
}

export function readStoredTheme(): ThemeId {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (isThemeId(saved)) return saved;
  } catch {}
  return DEFAULT_THEME_ID;
}

export function applyThemeDom(id: ThemeId) {
  const spec = THEMES[id];
  const root = document.documentElement;
  root.dataset.theme = spec.id;
  root.dataset.appearance = spec.appearance;
  root.dataset.barStyle = spec.barStyle;
  root.style.colorScheme = spec.appearance;
  for (const [k, v] of Object.entries(spec.tokens)) {
    root.style.setProperty(k, v);
  }
}

let revision = 0;

export function setActiveTheme(id: ThemeId, syncNative = true) {
  revision++;
  applyThemeDom(id);
  try {
    localStorage.setItem(STORAGE_KEY, id);
  } catch {}
  if (syncNative) {
    void invoke('set_capsule_theme', { theme: id }).catch(() => {});
  }
  listeners.forEach((fn) => fn(id));
}

export function initTheme() {
  applyThemeDom(readStoredTheme());
}

export async function syncNativeTheme() {
  const request = ++revision;
  const value = await invoke<string>('capsule_theme');
  // A newer panel choice takes priority over an outstanding native read.
  if (isThemeId(value) && request === revision && value !== document.documentElement.dataset.theme) {
    setActiveTheme(value, false);
  }
}

export function useTheme(): [ThemeSpec, (id: ThemeId) => void] {
  const [id, setId] = useState<ThemeId>(() => readStoredTheme());
  useEffect(() => {
    listeners.add(setId);
    return () => {
      listeners.delete(setId);
    };
  }, []);
  return [THEMES[id], (next) => setActiveTheme(next, true)];
}
