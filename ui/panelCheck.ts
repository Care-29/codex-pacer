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
  const until = async (test: () => boolean) => {
    for (let i = 0; i < 100; i++) {
      if (test()) return;
      await new Promise((resolve) => setTimeout(resolve, 35));
    }
    throw Error('panel');
  };
  if (document.querySelectorAll('.balance meter').length !== 2) throw Error('overview');
  await until(() => !!document.querySelector('.compose textarea')).catch(() => {
    throw Error('early_add');
  });
  find('取消编辑')!.click();
  await until(() => !!find('＋ 新建定时消息'));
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
  await invoke('panel_press_add');
  await until(() => document.activeElement === document.querySelector('.compose textarea'));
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
  await invoke('panel_press_add');
  await until(() => !!document.querySelector('.compose textarea'));
  await waitWindow('panel_is_front', 'panel_first_focus');
  await invoke('panel_check_minimize', { hide: true });
  if (await invoke<boolean>('panel_is_front')) throw Error('hide');
  await invoke('panel_press_add');
  await waitWindow('panel_is_front', 'panel_after_hide');
  await invoke('panel_check_minimize', { hide: false });
  await waitWindow('panel_check_minimized');
  await invoke('panel_press_add');
  await waitWindow('panel_is_front', 'panel_after_minimize');
}
