import { invoke } from '@tauri-apps/api/core';
// Only mounted by --panel-smoke. The backend uses memory and rejects
// live_save and all dispatch in this mode. No task is submitted.
export async function checkPanel() {
  async function waitWindow(cmd: string) {
    for (let i = 0; i < 60; i++) {
      if (await invoke<boolean>(cmd)) return;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw Error(cmd);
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
  await waitWindow('panel_is_front');
  await invoke('panel_check_minimize', { hide: true });
  if (await invoke<boolean>('panel_is_front')) throw Error('hide');
  await invoke('panel_press_add');
  await waitWindow('panel_is_front');
  await invoke('panel_check_minimize', { hide: false });
  await waitWindow('panel_check_minimized');
  await invoke('panel_press_add');
  await waitWindow('panel_is_front');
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
  await until(() => !!find('核对定时消息') && !find('核对定时消息')!.disabled);
  find('指定时间')!.click();
  await until(() => !!document.querySelector('input[type=datetime-local]'));
  find('30 分钟')!.click();
  await until(() => !!document.querySelector('.duration'));
  find('核对定时消息')!.click();
  await until(() => !!find('确认定时发送'));
  if (!find('确认定时发送')!.disabled || !document.querySelector('.review')?.textContent?.includes('30 分钟'))
    throw Error('confirmation');
  document.querySelector<HTMLInputElement>('.review input')!.click();
  await until(() => !find('确认定时发送')!.disabled);
  await invoke('panel_press_add');
  await until(() => document.activeElement === document.querySelector('.compose textarea'));
  await until(
    () =>
      document.querySelector<HTMLTextAreaElement>('.compose textarea')?.value === 'synthetic panel preview',
  );
}
