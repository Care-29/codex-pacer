import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type { ThemeId } from './themes';

export type Locale = 'zh' | 'en';
export const DEFAULT_LOCALE: Locale = 'zh';

const STORAGE_KEY = 'codex-pacer-locale';
const listeners = new Set<(locale: Locale) => void>();

export function isLocale(value: string | null | undefined): value is Locale {
  return value === 'zh' || value === 'en';
}

export function readStoredLocale(): Locale {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (isLocale(saved)) return saved;
  } catch {}
  return DEFAULT_LOCALE;
}

function applyLocaleDom(locale: Locale) {
  if (typeof document !== 'undefined') {
    document.documentElement.lang = locale === 'en' ? 'en' : 'zh-CN';
    document.documentElement.dataset.locale = locale;
  }
}

let revision = 0;

export function setActiveLocale(locale: Locale, syncNative = true) {
  revision++;
  applyLocaleDom(locale);
  try {
    localStorage.setItem(STORAGE_KEY, locale);
  } catch {}
  if (syncNative) {
    void invoke('set_capsule_locale', { locale }).catch(() => {});
  }
  listeners.forEach((fn) => fn(locale));
}

export function initLocale() {
  applyLocaleDom(readStoredLocale());
}

export async function syncNativeLocale() {
  const request = ++revision;
  const value = await invoke<string>('capsule_locale');
  // A newer panel choice takes priority over an outstanding native read.
  if (isLocale(value) && request === revision && value !== document.documentElement.dataset.locale) {
    setActiveLocale(value, false);
  }
}

export function useLocale(): [Locale, (next: Locale) => void] {
  const [locale, setLocale] = useState<Locale>(() => readStoredLocale());
  useEffect(() => {
    listeners.add(setLocale);
    return () => {
      listeners.delete(setLocale);
    };
  }, []);
  return [locale, (next) => setActiveLocale(next, true)];
}

export const THEME_LABELS: Record<ThemeId, Record<Locale, { name: string; tag: string }>> = {
  'pixel-monster': {
    zh: { name: '像素小怪兽', tag: '暗黑终端' },
    en: { name: 'Pixel Monster', tag: 'Dark CLI' },
  },
  'paper-bot': {
    zh: { name: '暖白小机器人', tag: '纸感几何' },
    en: { name: 'Paper Bot', tag: 'Warm Mono' },
  },
  'sage-cat': {
    zh: { name: '探头黑猫', tag: '鼠尾草绿' },
    en: { name: 'Sage Cat', tag: 'Clean Light' },
  },
  'retro-duck': {
    zh: { name: '1-Bit 像素鸭', tag: '复古掌机' },
    en: { name: '1-Bit Duck', tag: 'Retro Mac' },
  },
  'terminal-kaomoji': {
    zh: { name: '终端颜文字', tag: '极客字符' },
    en: { name: 'Kaomoji CLI', tag: 'Text Badge' },
  },
  'cobalt-ghost': {
    zh: { name: '深空小幽灵', tag: '瑞士极简' },
    en: { name: 'Cobalt Ghost', tag: 'Swiss Dark' },
  },
};

export function formatTime(seconds: number, locale: Locale): string {
  return new Date(seconds * 1000).toLocaleString(locale === 'en' ? 'en-US' : 'zh-CN', {
    month: 'numeric',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  });
}

export const copy = {
  zh: {
    app: {
      demoBadge: '模拟工作区',
      refresh: '刷新',
      connecting: '正在连接 Codex…',
      connectingHint: '保持 Codex 桌面端运行并登录，核验通过后自动进入控制台。',
      idleLive: '待发时防止空闲休眠',
      idleHeld: '（生效中）',
      idleUnavailable: '（系统不可用）',
      demoHint: '隔离模拟工作区 · 只在 Pacer 本机处理，不会操作 Codex。',
      idleDemoPrefix: '仅在任务可自动推进时防止空闲休眠 · ',
      idleDemoUnavailable: '系统无法防止休眠',
      idleDemoHeld: '生效中',
      idleDemoOff: '未持有',
      modes: { Standby: '待机', Unbound: '等待确认账号', Syncing: '同步中', Ready: '就绪' },
    },
    theme: {
      trigger: '切换界面主题',
      compactLabel: '主题',
      menuLabel: '选择界面主题',
      title: '界面主题',
      synced: '浮窗与面板同步',
    },
    capsule: {
      summary: '额度浮窗',
      desc: '默认吸附在 Codex 顶部。其他窗口可以遮住浮窗。切回 Codex 时，面板自动收起为额度条。拖动只调整位置；跟随时靠近上下边缘可吸附，解除吸附后固定在屏幕上。仅通过下方开关或右键菜单切换吸附状态。切换时保持当前位置。',
      language: '界面语言',
      modeLabel: '显示模式',
      modeMinimal: '极简',
      modeStandard: '标准',
      modeDetailed: '详细 · 含重置倒计时',
      modeDetailedShort: '详细',
      dockedShort: '吸附',
      detachedShort: '固定',
      hiddenShort: '隐藏',
      dockInfoToggle: '吸附说明',
      usedRatio: '显示已用比例（规则仍按剩余）',
      usedTitle: '已用比例',
      usedHint: '规则仍按剩余',
      detach: '解除吸附，固定在屏幕上',
      detachTitle: '固定屏幕',
      detachHint: '解除顶部吸附',
      alwaysTop: 'Codex 隐藏或最小化时也置顶',
      alwaysTopTitle: '始终置顶',
      alwaysTopHint: '隐藏时也显示',
      hide: '隐藏浮窗',
      idleMini: '最小化浮窗',
      idleMiniHint: '鼠标移出额度条即缩为双环，外环 5 小时、内环每周，移入即恢复。',
      idleMiniShortHint: '鼠标移出缩为双环',
      unavailable: '浮窗设置暂不可用',
      saveFailed: '设置未保存',
    },
    live: {
      statusStandby: '请先打开 Codex',
      statusReady: '已连接 Codex',
      statusStale: '额度已过期',
      statusUnavailable: '暂不可用',
      staleDetail: (time: string) => `上次更新于 ${time}。已暂停发送，恢复后将重新核验。`,
      retry: '立即重试',
      waitingRefresh: '等待额度更新',
      statusVerifying: '正在核验当前账号…',
      refreshRequested: '已请求刷新',
      quota5h: '5 小时',
      quotaWeek: '本周',
      remainingSuffix: '剩余',
      resetsAt: (t: string) => `预计 ${t} 重置`,
      notReadyHint: '登录状态和额度核验通过后即可选择对话。等待期间不会发送消息。',
      exhaustedHint: (isWeek: boolean) =>
        `${isWeek ? '每周' : '5 小时'}额度已耗尽，仍可安排消息。到点后会等待额度恢复。`,
      blockedHint: '已达到保护阈值，暂停入队。可在下方「额度保护」查看设置。',
      received: '已确认 Codex 原生队列接收。是否开始执行请查看原对话。',
      heading: '定时消息',
      draftBadge: '有草稿',
      newMessage: '＋ 新建定时消息',
      emptyTitle: '没有待发消息',
      emptyHint: '选择对话，写好消息，再设定发送时间。',
      draftLabel: '草稿',
      sending: '正在核对并入队',
      unverified: '送达待确认',
      paused: '已暂停',
      checking: '正在检查',
      targetUnverified: '目标待核实',
      unresolvedHint: '可能已经发出，请先核对原对话。不会自动重发。',
      confirmAck: '确认已收到并清除本地任务？',
      confirmDelete: '确认删除这条定时消息？',
      confirm: '确认',
      backShort: '返回',
      removed: '已移除',
      receivedRemove: '已收到，移除',
      editTask: '编辑时间或内容',
      resume: '恢复',
      pause: '暂停',
      resumed: '已恢复',
      cancelTask: '取消任务',
      footMeta: (t: string) => `额度更新于 ${t} · 仅保护 Pacer 新发送的消息`,
      guardSummary: '额度保护',
      guardDesc: '当 5 小时或每周剩余额度低于或等于对应的保护阈值时，Pacer 将暂停发送定时消息，待额度恢复后自动继续。已入队的消息和正在执行的任务不受影响。',
      guard5h: '5 小时',
      guardWeek: '每周',
      guard5hShort: '5h',
      guardWeekShort: '周',
      guardDec: (label: string) => `降低 ${label} 保护阈值`,
      guardInc: (label: string) => `提高 ${label} 保护阈值`,
      guardSave: '保存保护',
      guardSaved: '已保存',
      guardStale: '已保存的保护规则仍保留。额度重新核验后可修改。',
      guardError: '请检查 0 到 100 的整数值并重试',
      backHome: '← 返回主页',
      composeNew: '新建定时消息',
      composeEdit: '重新安排',
      discardTitle: '有未保存的编辑内容',
      discardKeep: '保留草稿并返回',
      discardClear: '放弃并清空',
      discardStay: '继续编辑',
      project: '项目',
      allProjects: '全部项目',
      sidebarUnavailable: '侧边栏暂不可用',
      projectRemoved: '项目已移除',
      thread: '目标对话',
      selectThread: '选择已有对话',
      emptySidebar: '暂时无法读取侧边栏项目',
      emptyChatgpt: 'ChatGPT 项目暂不支持定时发送',
      emptyThreads: '暂无可选的 Codex 对话',
      invalidTarget: '目标对话已失效，请重新选择。',
      bodyLabel: '消息内容',
      bodyPlaceholder: '输入要定时发送给 Codex 的消息',
      presetMin: (m: number) => `${m} 分钟`,
      presetHour: '1 小时',
      customTime: '指定时间',
      localTime: (tz: string) => `本地时间 · ${tz}`,
      pickSendTime: '选择发送时间',
      delay: '延后',
      customDuration: '自定义时长',
      durationUnit: '时长单位',
      unitMin: '分钟',
      unitSec: '秒',
      unitHour: '小时',
      consent: '同意此账号的定时消息到点加入 Codex 原生队列。对话忙碌时也会排队，入队后可能无法撤回。',
      saving: '保存中…',
      saveEdit: '保存修改',
      schedule: '定时发送',
      composeFoot: '请保持 Pacer 和 Codex 运行。未加载的对话可能需要打开后才执行。',
      invalidTime: '请选择有效的未来时间或至少 1 秒的延迟。',
      actionFailed: '未完成，请核对目标、任务状态与时间后重试。',
      savedPaused: '已保存，任务仍处于暂停状态。',
      scheduledAt: (t: string) => `已安排，预计 ${t} 入队。`,
      quickContinue: '继续',
      reasons: {
        target: '目标无法核实',
        verify: '同一对话有未决消息',
        scheduled: '已安排',
        paused: '已暂停',
        earlier: '等待前一条',
        due: '到点待检查',
        quota: '等待额度恢复',
        guard: '额度保护暂停中',
        missed: '已过期，请重新安排',
      } as Record<string, string>,
      errors: {
        network_error: '网络连接失败，正在自动重试',
        rate_limited: '额度查询过于频繁，稍后自动重试',
        service_unavailable: '额度服务暂不可用，稍后自动重试',
        desktop_changed: 'Codex 实例已更换，正在重新核验',
        cli_unavailable: '无法启动 Codex 的额度读取工具',
        in_progress: '正在读取额度',
        storage_error: '无法读取 Pacer 本地数据',
        desktop_index: '暂时无法读取桌面索引',
        workspace: '无法确认唯一的桌面工作区',
        login: '请确认 Codex 已登录',
        identity_unavailable: '桌面身份核验失败',
        changed: '正在重新核验账号',
        desktop_unavailable: '请确认只运行了一个受支持的 Codex 实例',
        read_failed: '读取失败，稍后自动重试',
        read_timeout: '读取超时，稍后自动重试',
        read_timeout_quota: '额度服务响应超时，稍后自动重试',
        read_timeout_account: '账号核验请求超时，稍后自动重试',
        read_timeout_local: '额度读取工具处理超时，稍后自动重试',
        quota: '等待可用额度',
        target: '未确认目标，暂缓入队',
        unknown: '请核对原对话，系统不会重发',
        quota_unavailable: '额度不可用，稍后自动重试',
      } as Record<string, string>,
    },
    dt: {
      placeholder: '选择日期与时间',
      dialogLabel: '选择发送时间',
      close: '关闭',
      prevMonth: '上个月',
      nextMonth: '下个月',
      today: '今天',
      time: '时间',
      cancel: '取消',
      confirm: '确定',
      invalidFuture: '请选择当前之后的未来时间',
      weekdays: ['日', '一', '二', '三', '四', '五', '六'],
      monthTitle: (y: number, m: number) => `${y} 年 ${m + 1} 月`,
      displayDate: (y: number, m: number, d: number, wd: string) => `${y}年${m}月${d}日 周${wd}`,
      summaryDate: (m: number, d: number, time: string) => `${m}月${d}日 ${time}`,
      units: { h: '时', m: '分', s: '秒' },
      dec: (u: string) => `减少${u}`,
      inc: (u: string) => `增加${u}`,
      presets: { p1h: '1 小时后', pTomorrow9: '明早 09:00', pTonight20: '今晚 20:00', pTomorrow14: '明天 14:00' },
    },
  },
  en: {
    app: {
      demoBadge: 'Sandbox',
      refresh: 'Refresh',
      connecting: 'Connecting to Codex…',
      connectingHint: 'Keep Codex Desktop running and signed in. Controls unlock after verification.',
      idleLive: 'Prevent idle sleep while queued',
      idleHeld: ' (active)',
      idleUnavailable: ' (unavailable)',
      demoHint: 'Isolated sandbox workspace · Local to Pacer only, never touches Codex.',
      idleDemoPrefix: 'Prevent idle sleep while tasks can advance · ',
      idleDemoUnavailable: 'Unavailable on this system',
      idleDemoHeld: 'Active',
      idleDemoOff: 'Off',
      modes: { Standby: 'Standby', Unbound: 'Awaiting account', Syncing: 'Syncing', Ready: 'Ready' },
    },
    theme: {
      trigger: 'Switch theme',
      compactLabel: 'Theme',
      menuLabel: 'Choose theme',
      title: 'Appearance',
      synced: 'Synced with capsule',
    },
    capsule: {
      summary: 'Floating Capsule',
      desc: 'Docks to the top of Codex by default. Other windows can cover it. Switching back to Codex folds the panel. Dragging only moves the capsule. While following Codex, it snaps near the top or bottom edge; when detached, it stays fixed on screen. Change attachment only with the switch or context menu. Both directions keep the current position.',
      language: 'Language',
      modeLabel: 'Display mode',
      modeMinimal: 'Minimal',
      modeStandard: 'Standard',
      modeDetailed: 'Detailed · Reset countdown',
      modeDetailedShort: 'Detailed',
      dockedShort: 'Docked',
      detachedShort: 'Fixed',
      hiddenShort: 'Hidden',
      dockInfoToggle: 'Docking info',
      usedRatio: 'Show used % (rules still use remaining)',
      usedTitle: 'Used %',
      usedHint: 'Rules use left',
      detach: 'Detach and float freely',
      detachTitle: 'Pin screen',
      detachHint: 'Detach top bar',
      alwaysTop: 'Keep above even when Codex hides or minimizes',
      alwaysTopTitle: 'Keep on top',
      alwaysTopHint: 'Even if hidden',
      hide: 'Hide capsule',
      idleMini: 'Minimize capsule',
      idleMiniHint: 'Pointer outside: outer ring 5h, inner ring weekly. Hover to restore immediately.',
      idleMiniShortHint: 'Shrink on leave',
      unavailable: 'Capsule settings unavailable',
      saveFailed: 'Failed to save settings',
    },
    live: {
      statusStandby: 'Open Codex first',
      statusReady: 'Connected',
      statusStale: 'Stale quota',
      statusUnavailable: 'Unavailable',
      staleDetail: (time: string) => `Last updated ${time}. Sending is paused until verification succeeds.`,
      retry: 'Retry now',
      waitingRefresh: 'Awaiting fresh quota',
      statusVerifying: 'Verifying account…',
      refreshRequested: 'Refresh requested',
      quota5h: '5h',
      quotaWeek: 'Weekly',
      remainingSuffix: 'left',
      resetsAt: (t: string) => `Resets ${t}`,
      notReadyHint: 'Threads unlock once sign-in and quota are verified. Nothing is sent while waiting.',
      exhaustedHint: (isWeek: boolean) =>
        `${isWeek ? 'Weekly' : '5-hour'} quota is exhausted. You can still schedule; it will wait for reset.`,
      blockedHint: 'Guard threshold reached; new sends are paused. Check Quota Guard below.',
      received: 'Confirmed queued natively in Codex. Check the thread to see execution status.',
      heading: 'Scheduled',
      draftBadge: 'Draft',
      newMessage: '+ New Message',
      emptyTitle: 'No scheduled messages',
      emptyHint: 'Pick a thread, write a message, and set a send time.',
      draftLabel: 'Draft',
      sending: 'Checking & queueing',
      unverified: 'Needs check',
      paused: 'Paused',
      checking: 'Checking',
      targetUnverified: 'Unverified target',
      unresolvedHint: 'May already be sent. Check the thread first; Pacer will not resend.',
      confirmAck: 'Confirm received and clear this local task?',
      confirmDelete: 'Delete this scheduled message?',
      confirm: 'Confirm',
      backShort: 'Back',
      removed: 'Removed',
      receivedRemove: 'Received, clear',
      editTask: 'Edit',
      resume: 'Resume',
      pause: 'Pause',
      resumed: 'Resumed',
      cancelTask: 'Cancel',
      footMeta: (t: string) => `Updated ${t} · Protects only new Pacer sends`,
      guardSummary: 'Quota Guard',
      guardDesc: 'When the remaining 5-hour or weekly quota is at or below its corresponding protection threshold, Pacer pauses sending scheduled messages and resumes automatically when quota recovers. Messages already in the queue and tasks currently running are unaffected.',
      guard5h: '5h',
      guardWeek: 'Weekly',
      guard5hShort: '5h',
      guardWeekShort: 'Wk',
      guardDec: (label: string) => `Decrease ${label} guard threshold`,
      guardInc: (label: string) => `Increase ${label} guard threshold`,
      guardSave: 'Save',
      guardSaved: 'Saved',
      guardStale: 'Saved protection rules are retained. Editing resumes after quota is reverified.',
      guardError: 'Enter integers from 0 to 100 and retry',
      backHome: '← Back',
      composeNew: 'New Message',
      composeEdit: 'Reschedule',
      discardTitle: 'Unsaved changes',
      discardKeep: 'Keep draft',
      discardClear: 'Discard',
      discardStay: 'Keep editing',
      project: 'Project',
      allProjects: 'All projects',
      sidebarUnavailable: 'Sidebar unavailable',
      projectRemoved: 'Project removed',
      thread: 'Thread',
      selectThread: 'Select a thread',
      emptySidebar: 'Sidebar projects unavailable',
      emptyChatgpt: 'ChatGPT projects do not support scheduling',
      emptyThreads: 'No Codex threads available',
      invalidTarget: 'Target thread is no longer available. Please choose another.',
      bodyLabel: 'Message',
      bodyPlaceholder: 'Write a message to send to Codex later',
      presetMin: (m: number) => `${m} min`,
      presetHour: '1 hr',
      customTime: 'Custom time',
      localTime: (tz: string) => `Local time · ${tz}`,
      pickSendTime: 'Select send time',
      delay: 'Delay',
      customDuration: 'Custom duration',
      durationUnit: 'Duration unit',
      unitMin: 'min',
      unitSec: 'sec',
      unitHour: 'hr',
      consent: 'Allow scheduled messages for this account to join the native Codex queue when due. Messages may not be retractable once queued.',
      saving: 'Saving…',
      saveEdit: 'Save changes',
      schedule: 'Schedule',
      composeFoot: 'Keep Pacer and Codex running. Unloaded threads may need to be opened to run.',
      invalidTime: 'Choose a valid future time or a delay of at least 1 second.',
      actionFailed: 'Action failed. Check target, task state, and time then retry.',
      savedPaused: 'Saved. The task remains paused.',
      scheduledAt: (t: string) => `Scheduled for ${t}.`,
      quickContinue: 'Continue',
      reasons: {
        target: 'Unverified target',
        verify: 'Unresolved task on thread',
        scheduled: 'Scheduled',
        paused: 'Paused',
        earlier: 'Waiting for earlier',
        due: 'Due · checking',
        quota: 'Waiting for quota',
        guard: 'Paused by guard',
        missed: 'Missed · reschedule',
      } as Record<string, string>,
      errors: {
        network_error: 'Network connection failed. Retrying automatically.',
        rate_limited: 'Quota requests are rate limited. Retrying shortly.',
        service_unavailable: 'Quota service unavailable. Retrying shortly.',
        desktop_changed: 'Codex restarted. Verifying again.',
        cli_unavailable: 'Could not start the Codex quota reader.',
        in_progress: 'Reading quota…',
        storage_error: 'Could not read local Pacer data.',
        desktop_index: 'Desktop index unavailable',
        workspace: 'Cannot confirm unique desktop workspace',
        login: 'Make sure Codex is signed in',
        identity_unavailable: 'Account verification failed',
        changed: 'Re-verifying account',
        desktop_unavailable: 'Ensure only one supported Codex instance is running',
        read_failed: 'Read failed. Retrying shortly.',
        read_timeout: 'Read timed out. Retrying shortly.',
        read_timeout_quota: 'Quota service response timed out. Retrying shortly.',
        read_timeout_account: 'Account verification request timed out. Retrying shortly.',
        read_timeout_local: 'Local quota reader timed out. Retrying shortly.',
        quota: 'Waiting for usable quota',
        target: 'Target unconfirmed; holding queue',
        unknown: 'Check the original thread; will not resend',
        quota_unavailable: 'Quota unavailable. Retrying shortly.',
      } as Record<string, string>,
    },
    dt: {
      placeholder: 'Pick date & time',
      dialogLabel: 'Select send time',
      close: 'Close',
      prevMonth: 'Previous month',
      nextMonth: 'Next month',
      today: 'Today',
      time: 'Time',
      cancel: 'Cancel',
      confirm: 'Confirm',
      invalidFuture: 'Choose a time in the future',
      weekdays: ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'],
      monthTitle: (y: number, m: number) =>
        new Date(y, m, 1).toLocaleString('en-US', { month: 'short', year: 'numeric' }),
      displayDate: (y: number, m: number, d: number, wd: string) => `${wd}, ${new Date(y, m - 1, d).toLocaleString('en-US', { month: 'short', day: 'numeric' })}, ${y}`,
      summaryDate: (m: number, d: number, time: string) =>
        `${new Date(2024, m - 1, d).toLocaleString('en-US', { month: 'short', day: 'numeric' })} ${time}`,
      units: { h: 'hr', m: 'min', s: 'sec' },
      dec: (u: string) => `Decrease ${u}`,
      inc: (u: string) => `Increase ${u}`,
      presets: { p1h: 'In 1 hr', pTomorrow9: 'Tomorrow 09:00', pTonight20: 'Tonight 20:00', pTomorrow14: 'Tomorrow 14:00' },
    },
  },
} as const;
