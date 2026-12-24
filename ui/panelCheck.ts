import { invoke } from '@tauri-apps/api/core';
import { live, type LiveView } from './LivePanel';
import { projectLabels } from './threadDirectory';
// Only mounted by --panel-smoke. The backend uses memory and rejects
// live_save and all dispatch in this mode. No task is submitted.
export async function checkPanel(view: LiveView) {
  if (!(await invoke<boolean>('panel_check'))) throw Error('read_only');
  async function waitWindow(cmd: string, stage = cmd) {
    for (let i = 0; i < 60; i++) {
      if (await invoke<boolean>(cmd)) return;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw Error(stage);
  }
  const find = (name: string) =>
    Array.from(document.querySelectorAll('button')).find((b) => b.textContent === name);
  const until = async (test: () => boolean | Promise<boolean>) => {
    for (let i = 0; i < 100; i++) {
      if (await test()) return;
      await new Promise((resolve) => setTimeout(resolve, 35));
    }
    throw Error('panel');
  };
  if (document.querySelectorAll('.balance meter').length !== 2) throw Error('overview');
  await until(() => !!document.querySelector('.compose textarea')).catch(() => {
    throw Error('early_add');
  });
  if (!document.querySelector('.app-header')) throw Error('header_hidden');
  if (await invoke<boolean>('panel_add_enabled')) throw Error('duplicate_add_enabled');
  find('← 返回主页')!.click();
  await until(() => !!find('＋ 新建定时消息') && !document.querySelector('.compose textarea'));
  await until(async () => await invoke<boolean>('panel_add_enabled'));
  await invoke('panel_press_add');
  await until(() => !!document.querySelector('.compose textarea'));
  await until(() => document.activeElement === document.querySelector('.compose textarea'));
  // Inspect the visible controls, not just the hidden native select.
  const [project, target] = Array.from(document.querySelectorAll<HTMLButtonElement>('.compose-grid .select-trigger'));
  const sidebar = view.projects;
  if (!sidebar) throw Error('sidebar');
  const first = sidebar.findIndex((p) => p.roots.length && view.threads.some((t) => t.project === p.id));
  if (first < 0) throw Error('directory');
  const expected = [...projectLabels(sidebar).values()];
  const path = expected[first].tooltip;
  const options = () => Array.from(document.querySelectorAll<HTMLButtonElement>('.select-menu [role=option]')).slice(1);
  project.click();
  await until(() => options().length === sidebar.length);
  const menuEl = document.querySelector<HTMLElement>('.select-menu')!;
  const mRect1 = menuEl.getBoundingClientRect();
  if (mRect1.left < 0 || mRect1.right > window.innerWidth) throw Error('project_menu_bounds');
  await new Promise((resolve) => setTimeout(resolve, 180));
  const mRect2 = menuEl.getBoundingClientRect();
  if (Math.abs(mRect2.width - mRect1.width) > 0.5 || Math.abs(mRect2.left - mRect1.left) > 0.5)
    throw Error('project_menu_jitter');
  if (options().some((o, i) => o.textContent !== expected[i].name + (expected[i].detail ?? '') || o.title !== expected[i].tooltip))
    throw Error('sidebar_order');
  if (new Set(options().map((o) => o.textContent)).size !== sidebar.length) throw Error('duplicate_project');
  const cloud = sidebar.findIndex((p) => p.id.startsWith('chatgpt:'));
  if (cloud >= 0) {
    options()[cloud].click();
    await until(() => target.disabled && !document.querySelector('.select-menu'));
    if (project.textContent !== expected[cloud].label || !project.title.includes('无本地路径'))
      throw Error('cloud_project');
    project.click();
    await until(() => options().length === sidebar.length);
  }
  options()[first].click();
  await until(() => project.title === path && !document.querySelector('.select-menu'));
  if (project.textContent !== expected[first].label) throw Error('project_label');
  target.click();
  await until(() => document.querySelector<HTMLElement>('.select-group-label')?.title === path);
  if (document.querySelector('.select-group-label')?.textContent !== expected[first].label) throw Error('project_group');
  target.click();
  await until(() => !document.querySelector('.select-menu'));
  const fill = () => {
    const select = document.querySelectorAll<HTMLSelectElement>('.compose label select')[1];
    if (!select || select.value || select.options.length < 2) throw Error('directory');
    select.selectedIndex = 1;
    select.dispatchEvent(new Event('change', { bubbles: true }));
    const body = document.querySelector<HTMLTextAreaElement>('.compose textarea')!;
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')!.set!.call(
      body,
      'synthetic panel preview',
    );
    body.dispatchEvent(new Event('input', { bubbles: true }));
  };
  const send = () => find('定时发送');
  const consent = () => document.querySelector<HTMLInputElement>('.compose input[type=checkbox]');
  fill();
  await until(() => !!consent() && !!send());
  if (!send()!.disabled || consent()!.checked) throw Error('first_consent');
  consent()!.click();
  await until(() => send()?.disabled === false);
  find('指定时间')!.click();
  await until(() => !!document.querySelector('input[type=datetime-local]'));
  send()!.click();
  await until(() => !!document.querySelector('.compose [role=status]')?.textContent?.includes('未来时间'));
  find('30 分钟')!.click();
  await until(() => !!document.querySelector('.duration'));
  // Real IPC must refuse writes in this read-only process and keep the draft.
  send()!.click();
  await until(() => !!document.querySelector('.compose [role=status]')?.textContent?.includes('未完成'));
  if (
    !consent()?.checked ||
    document.querySelector<HTMLTextAreaElement>('.compose textarea')?.value !== 'synthetic panel preview'
  )
    throw Error('lost_draft');
  if (await invoke<boolean>('panel_add_enabled')) throw Error('duplicate_add_dirty');
  // Esc closes open popovers before navigating back from the form.
  const themeBtn = document.querySelector<HTMLButtonElement>('.theme-trigger')!;
  themeBtn.click();
  await until(() => !!document.querySelector('.theme-popover'));
  Array.from(document.querySelectorAll<HTMLButtonElement>('.theme-popover .theme-item'))
    .find((b) => b.textContent?.includes('暖白小机器人'))!
    .click();
  await until(() => !document.querySelector('.theme-popover') && document.documentElement.dataset.theme === 'paper-bot');
  themeBtn.click();
  await until(() => !!document.querySelector('.theme-popover'));
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  await until(() => !document.querySelector('.theme-popover') && !!document.querySelector('.compose textarea') && !document.querySelector('.discard-bar'));
  themeBtn.click();
  await until(() => !!document.querySelector('.theme-popover'));
  Array.from(document.querySelectorAll<HTMLButtonElement>('.theme-popover .theme-item'))
    .find((b) => b.textContent?.includes('像素小怪兽'))!
    .click();
  await until(() => !document.querySelector('.theme-popover') && document.documentElement.dataset.theme === 'pixel-monster');
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  await until(() => !!document.querySelector('.discard-bar'));
  find('保留草稿并返回')!.click();
  await until(() => !!find('＋ 新建定时消息') && !!document.querySelector('.draft-badge'));
  find('＋ 新建定时消息')!.click();
  await until(
    () =>
      document.querySelector<HTMLTextAreaElement>('.compose textarea')?.value === 'synthetic panel preview' &&
      !!consent()?.checked &&
      document.activeElement === document.querySelector('.compose textarea'),
  );
  // Also test discarding a dirty draft cleanly clears it.
  find('← 返回主页')!.click();
  await until(() => !!document.querySelector('.discard-bar'));
  find('放弃并清空')!.click();
  await until(() => !!find('＋ 新建定时消息') && !document.querySelector('.draft-badge'));
  find('＋ 新建定时消息')!.click();
  await until(() => document.querySelector<HTMLTextAreaElement>('.compose textarea')?.value === '');
  fill();
  find('30 分钟')!.click();
  await until(() => !!consent());
  consent()!.click();
  await until(() => send()?.disabled === false);
  // Simulate only the successful IPC response. Rust separately tests actual DB commits.
  const original = live.save;
  const acknowledgements: boolean[] = [];
  try {
    live.save = async (_, message) => {
      if (message.when.kind !== 'after' || message.when.seconds !== (acknowledgements.length ? 900 : 1800))
        throw Error('duration');
      acknowledgements.push(message.accept_queue);
      return Math.floor(Date.now() / 1000) + message.when.seconds;
    };
    const scheduled = () =>
      !!find('＋ 新建定时消息') &&
      !!document.querySelector('p[role=status]')?.textContent?.includes('已安排，预计');
    const first = send()!;
    first.click();
    first.click();
    await until(scheduled);
    find('＋ 新建定时消息')!.click();
    await until(() => !!send());
    if (consent()) throw Error('repeated_consent');
    fill();
    await until(() => send()?.disabled === false);
    send()!.click();
    await until(scheduled);
    if (acknowledgements.join(',') !== 'true,false') throw Error('duplicate_save');
  } finally {
    live.save = original;
  }
  find('← 返回主页')!.click();
  await until(() => !!find('＋ 新建定时消息'));
  await until(async () => await invoke<boolean>('panel_add_enabled'));
  await invoke('panel_press_add');
  await until(() => !!document.querySelector('.compose textarea'));
  await waitWindow('panel_is_front', 'panel_first_focus');
  find('← 返回主页')!.click();
  await until(() => !!find('＋ 新建定时消息'));
  await invoke('panel_check_minimize', { hide: true });
  if (await invoke<boolean>('panel_is_front')) throw Error('hide');
  await invoke('panel_press_add');
  await waitWindow('panel_is_front', 'panel_after_hide');
  find('← 返回主页')!.click();
  await until(() => !!find('＋ 新建定时消息'));
  await invoke('panel_check_minimize', { hide: false });
  await waitWindow('panel_check_minimized');
  await invoke('panel_press_add');
  await waitWindow('panel_is_front', 'panel_after_minimize');
  // Bilingual switch round-trip (zh -> en -> zh) synced with native capsule.
  find('← 返回主页')!.click();
  await until(() => !!find('＋ 新建定时消息'));
  const capSummary = document.querySelector<HTMLElement>('#capsule-settings summary')!;
  capSummary.click();
  await until(() => !!find('English'));
  find('English')!.click();
  await until(async () => !!find('+ New Message') && (await invoke<string>('capsule_locale')) === 'en');
  if (document.documentElement.dataset.locale !== 'en') throw Error('locale_dom_en');
  find('中文')!.click();
  await until(async () => !!find('＋ 新建定时消息') && (await invoke<string>('capsule_locale')) === 'zh');
  await until(() => document.documentElement.lang === 'zh-CN');
}
