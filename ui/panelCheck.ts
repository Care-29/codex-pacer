// Only mounted by --panel-smoke. The backend uses memory and rejects
// live_save and all dispatch in this mode. No task is submitted.
export async function checkPanel() {
  const find = (name: string) =>
    Array.from(document.querySelectorAll('button')).find((b) => b.textContent === name);
  const until = async (test: () => boolean) => {
    for (let i = 0; i < 100; i++) {
      if (test()) return;
      await new Promise((resolve) => setTimeout(resolve, 35));
    }
    throw Error('panel');
  };
  if (document.querySelectorAll('.balance meter').length !== 2 || !find('＋ 新建定时消息'))
    throw Error('overview');
  window.dispatchEvent(new CustomEvent('pacer-new-draft', { detail: false }));
  await until(() => !!document.querySelector('.compose textarea'));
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
  find('返回编辑')!.click();
  await until(
    () =>
      document.querySelector<HTMLTextAreaElement>('.compose textarea')?.value === 'synthetic panel preview',
  );
}
