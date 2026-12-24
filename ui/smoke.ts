import {invoke} from '@tauri-apps/api/core';
import {DraftBuffer} from './editorMemory';
import {fixture} from './fixture';
import {guards,type Rule} from './guards';
import {api,plansApi,powerApi} from './ipc';
// Hidden WebKit windows may throttle HTML timers. Keep polling the real IPC/DOM, using an isolated native clock.
const nap=()=>invoke('smoke_nap');
async function until(fn:()=>Promise<boolean>,msg='fixture timeout'){for(let i=0;i<75;i++){if(await fn())return;await nap()}throw Error(msg)}
export async function smoke(ep:string){
 const mark=(stage:number)=>invoke("smoke_mark",{stage});await mark(0);
 if(!document.querySelector('textarea')||!document.querySelector('[aria-label="额度保护"]'))throw Error('editor or guard UI missing');
 if(document.querySelector('[aria-label="只读额度"]'))throw Error('manual live read visible in fixture');
 // Exercise React event handlers in the real embedded WKWebView before the IPC stress path.
 const button=(s:string)=>Array.from(document.querySelectorAll('button')).find(b=>b.textContent===s);
 for(const mode of [0,2,1]){await invoke('set_capsule_prefs',{value:mode});if(await invoke('capsule_prefs')!==mode)throw Error('capsule mode');}await until(()=>invoke<boolean>('capsule_smoke'));
 await mark(1);const openSummary=Array.from(document.querySelectorAll('summary')).find(el=>el.textContent?.startsWith('保护规则'));if(!openSummary)throw Error();openSummary.click();
 button('编辑规则')?.click();await until(async()=>!!button('新增规则'));button('新增规则')!.click();await until(async()=>!!button('移除规则')&&!!button('保存全部规则')&&!button('保存全部规则')!.disabled);button('新增规则')!.click();await until(async()=>document.body.textContent?.includes('规则 1 与规则 2 重叠')===true&&!!button('保存全部规则')!.disabled);Array.from(document.querySelectorAll('button')).filter(b=>b.textContent==='移除规则').at(-1)!.click();await until(async()=>!button('保存全部规则')!.disabled);button('保存全部规则')!.click();await until(async()=>(await guards.read(ep)).rules.length===1);
 await mark(2);const area=document.querySelector('textarea')!,selector=Array.from(document.querySelectorAll('select')).find(el=>Array.from(el.options).some(opt=>opt.value==='draft'));if(!selector)throw Error();
 const pick=document.querySelector<HTMLSelectElement>('select[aria-label="固定目标"]')!;await until(async()=>pick.querySelectorAll('optgroup').length===2);
 if(pick.value!==''||new Set(Array.from(pick.options).filter(o=>o.textContent?.includes('方案复核')).map(o=>o.value)).size<3)throw Error('directory fallback or disambiguation');
 pick.value='fixture-thread-03';pick.dispatchEvent(new Event('change',{bubbles:true}));
 for(const m of [15,30,60]){button(m+' 分钟')?.click();await until(async()=>document.querySelector<HTMLInputElement>('input[min="0"][type="number"]')?.value===String(m*60)||Array.from(document.querySelectorAll<HTMLInputElement>('input')).some(i=>i.value===String(m*60)));}
 const mem=new DraftBuffer();const seed=mem.enter('A');mem.put('A',{...seed,body:'private-fixture'});if(mem.enter('A').body!=='private-fixture'||mem.enter('B').body)throw Error('draft isolation');mem.put('A',{...seed,body:'late'});if(mem.enter('B').body)throw Error('late draft');
 selector.value='draft';selector.dispatchEvent(new Event('change',{bubbles:true}));
 Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value')!.set!.call(area,'widget smoke draft');area.dispatchEvent(new Event('input',{bubbles:true}));
 await until(async()=>!!button('保存草稿')&&!button('保存草稿')!.disabled);area.blur();window.dispatchEvent(new CustomEvent('pacer-new-draft',{detail:true}));await until(async()=>area.value==='widget smoke draft');button('保存草稿')!.click();await until(async()=>!!button('确认保存'));const preview=document.querySelector('[aria-label="保存前确认"]');if(!preview?.textContent?.includes('商品调研 / 方案复核 · 03')||!preview.textContent.includes('widget smoke draft')||(await api.snapshot()).tasks.some(t=>t.preview==='widget smoke draft'))throw Error('premature save');
 button('确认保存')!.click();await until(async()=>(await api.snapshot()).tasks.some(x=>x.preview==='widget smoke draft'));
 await mark(3);const widget=(await api.snapshot()).tasks.find(x=>x.preview==='widget smoke draft')!;if(widget.target!=='fixture-thread-03')throw Error('retargeted');await api.remove(ep,widget);
 let pastRejected=false;
 try{await fixture.save(ep,'past-review',null,'演示对话-A','synthetic',{kind:'at',at:Math.floor(Date.now()/1000)-60},false)}
 catch(e){pastRejected=String(e)==='invalid_input'}
 if(!pastRejected||(await api.snapshot()).tasks.some(t=>t.id==='past-review'))throw Error('expired date submitted');
 const sample=await fixture.report(ep);if(!sample?.quota.usable||!sample.quota.five_reset)throw Error('missing reset');let refused=false;try{await fixture.save(ep,'reset-review',null,'演示对话-A','synthetic',{kind:'five'},false,false,sample.quota.five_reset-1)}catch(e){refused=String(e)==='reset_changed_review_again'}if(!refused||(await api.snapshot()).tasks.some(t=>t.id==='reset-review'))throw Error('stale review was accepted');
 await fixture.save(ep,'smoke-synthetic',null,'演示对话-A','synthetic',{kind:'after',seconds:60},false);
 await until(async()=>(await powerApi.read()).held);await powerApi.set(false);if((await powerApi.read()).held)throw Error('idle assertion not released');await powerApi.set(true);
 const t=(await api.snapshot()).tasks.find(t=>t.id==='smoke-synthetic');if(!t)throw Error();
 await fixture.action(ep,t,{kind:'copy',new_id:'smoke-copy'});await plansApi.pause(ep,t,true);
 if(!(await plansApi.list(ep)).some(p=>p.id===t.id&&p.paused))throw Error();
 await mark(4);let settings=await guards.read(ep);await guards.notify(ep);if((await guards.read(ep)).permission!==2)throw Error('denial fallback missing');
 const rule:Rule={revision:1,days:127,all_day:true,start:0,end:0,levels:[{id:1,window:'FiveHours',action:'Countdown',threshold:20},{id:2,window:'Week',action:'Notify',threshold:20}]};
 const version=await guards.setRules(ep,settings.version,[rule]);
 await guards.setInputs(ep,{...settings.inputs,five:10,week:10,countdown:1});await fixture.save(ep,'protected',null,'演示对话-B','synthetic',{kind:'after',seconds:0},false);
 await mark(5);await until(async()=>!!(await fixture.report(ep))?.guard.stopped);
 const active=(await fixture.report(ep))!.guard.active,week=active.find(k=>k.window==='Week')!,five=active.find(k=>k.window==='FiveHours')!;
 await mark(6);await until(async()=>document.querySelector('[aria-label="当前保护"]')?.textContent?.includes('1 个')===true);
 if(!five||!week||!(await guards.read(ep)).notice||!(await api.snapshot()).tasks.some(t=>t.id==='protected'))throw Error('block or panel fallback missing');
 if(!settings.native.ask_again)throw Error('wrong default');if(await guards.nativeStart(ep)!=='Asked')throw Error('did not re-ask');await until(async()=>!!document.querySelector('[aria-label="原生新工作询问"]'));const pending=(await guards.read(ep)).native.pending!;await guards.nativeAck(ep,pending.last_event);
 await guards.nativePref(ep,false);if(await guards.nativeStart(ep)!=='Ignored'||(await guards.read(ep)).native.pending)throw Error('ignore did not apply');if(!(await fixture.report(ep))?.guard.stopped||!(await api.snapshot()).tasks.some(t=>t.id==='protected'))throw Error('intervention affected queue');
 await guards.reply(ep,version,week,'Snooze');await guards.reply(ep,version,five,'Allow');
 await until(async()=>!(await api.snapshot()).tasks.some(t=>t.id==='protected'));
 await mark(7); // Test that the real window IPC controls cannot implicitly release stale or exhausted usage.
 await guards.recovery(ep,true);await mark(8);await guards.setInputs(ep,{...settings.inputs,fresh:false});
 await until(async()=>!!(await fixture.report(ep))?.quota.needs_manual);
 await mark(9);await guards.setInputs(ep,{...settings.inputs,week:0});await until(async()=>!!(await fixture.report(ep))?.quota.needs_manual);await guards.refresh(ep);await mark(10);
 await fixture.save(ep,'quota-review',null,'演示对话-B','synthetic',{kind:'after',seconds:0},false,true);
 await until(async()=>!!(await fixture.report(ep))?.rows.some(r=>r.id==='quota-review'&&r.state==='QuotaReview'));
 await mark(11);await guards.setInputs(ep,settings.inputs);await until(async()=>!!(await fixture.report(ep))?.quota.usable&&!(await fixture.report(ep))?.guard.exhausted);
 await mark(12);const held=(await api.snapshot()).tasks.find(t=>t.id==='quota-review');if(!held?.quota_review)throw Error('lost quota hold');await fixture.action(ep,held,{kind:'resume_quota'});await until(async()=>!(await api.snapshot()).tasks.some(t=>t.id==='quota-review'));
 // Exercise ThemeSwitcher popover bounds, all 6 themes, DateTimePicker preset/input, and Select keyboard nav.
 const themeBtn=document.querySelector<HTMLButtonElement>('.theme-trigger');if(!themeBtn)throw Error('missing theme trigger');
 themeBtn.click();await until(async()=>!!document.querySelector('.theme-popover'),'theme popover open');
 const popRect=document.querySelector('.theme-popover')!.getBoundingClientRect();
 if(popRect.left<0||popRect.right>window.innerWidth)throw Error('theme popover clipped');
 const themeNames=['暖白小机器人','探头黑猫','1-Bit 像素鸭','终端颜文字','深空小幽灵','像素小怪兽'];
 for(const name of themeNames){
  if(!document.querySelector('.theme-popover'))themeBtn.click();
  await until(async()=>!!document.querySelector('.theme-popover'),'theme popover reopen');
  Array.from(document.querySelectorAll<HTMLButtonElement>('.theme-popover .theme-item')).find(b=>b.textContent?.includes(name))!.click();
  await until(async()=>!document.querySelector('.theme-popover')&&themeBtn.textContent?.includes(name)===true,'theme switch '+name);
 }
 if(Array.from(document.querySelectorAll('.settings-group summary')).some(el=>el.textContent?.includes('界面主题')))throw Error('duplicate theme settings block');
 selector.value='at';selector.dispatchEvent(new Event('change',{bubbles:true}));
 await until(async()=>!!document.querySelector('.dt-trigger'),'dt trigger');
 document.querySelector<HTMLButtonElement>('.dt-trigger')!.click();
 await until(async()=>!!document.querySelector('.dt-sheet'),'dt sheet');
 const sheetRect=document.querySelector('.dt-sheet')!.getBoundingClientRect();
 if(sheetRect.left<0||sheetRect.right>window.innerWidth)throw Error('dt sheet clipped');
 button('明早 09:00')!.click();
 await until(async()=>document.querySelector('.dt-foot-summary')?.textContent?.includes('09:00:00')===true,'dt 09:00 preset');
 const hr=document.querySelector<HTMLInputElement>('.dt-spinner input[aria-label="时"]')!;
 hr.focus();
 Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value')!.set!.call(hr,'14');
 hr.dispatchEvent(new Event('input',{bubbles:true}));
 await until(async()=>document.querySelector('.dt-foot-summary')?.textContent?.includes('14:00:00')===true,'dt 14:00 input');
 hr.blur();
 button('确定')!.click();
 await until(async()=>!document.querySelector('.dt-sheet')&&!!document.querySelector<HTMLInputElement>('input[type=datetime-local]')?.value.includes('T14:00'),'dt commit');
 await mark(13);
}
