// Deliberately no actual account, local store, native bridge, or network.
const fixture = { epoch: 'fixture-a', locale: 'zh', theme: 'paper-bot', failHistory: false, reads: 0 };
const statuses = ['received','unknown','not_sent','user_confirmed','cancelled'];
const rows = Array.from({length: 51}, (_, i) => ({
  id: 'record-'+i, version: 2,
  target: 'synthetic-target-'+i+'-abcdefghijklmnopqrstuvwxyz-0123456789',
  title: ['整理项目需求和开发路线','复核调度状态机','更新本机测试清单','继续整理设计文档','检查窗口布局与边界'][i%5]+(i===0?' · 较长的对话名称用于测试截断和窄窗口':' '+i),
  project_id: 'fixture-project', project_name: '合成项目',
  due: 1798092000, updated_at: 1798093200-i*360, status: statuses[i<5?i:0],
  preview: ['请继续开发下一阶段的计划，并逐项验证。','核对之前的未决任务，不要重复发送。','运行本地测试并总结结果。','整理当前版本的变更说明。','检查不同窗口大小下的布局。'][i%5]
}));
const entries = () => fixture.epoch==='fixture-a' ? rows : [{
  ...rows[0], id:'fixture-b-only',title:'Other fixture account',preview:'Other synthetic message'
}];
const body = '合成完整正文\n<em id="fixture-injection">plaintext</em>\n'+'abcdefghijklmnopqrstuvwxyz'.repeat(10);
const detailFor=(id,version,offset)=>{
  const record=entries().find(r=>r.id===id);
  if(!record)throw Error('synthetic identity mismatch');
  const message={version:version??record.version,target:record.target,title:record.title,project_id:record.project_id,project_name:record.project_name,due:record.due,body:version===1?'旧版合成正文':body};
  const attempts=[
    {id:'fixture-attempt-2',version:2,started_at:1000,reserved_at:record.status==='not_sent'?null:1002,ended_at:1003,status:record.status,reason:['unknown','not_sent'].includes(record.status)?'read_timeout':null,queue_id:record.status==='received'?'queue-fixture':null},
    {id:'fixture-attempt-1',version:1,started_at:900,reserved_at:null,ended_at:901,status:'not_sent',reason:'read_timeout',queue_id:null}
  ];
  return {record,message,attempts:{items:attempts.slice(offset,offset+50),more:false}};
};
const callbacks=new Map(), listeners=new Map(); let nextCallback=1;
window.__TAURI_INTERNALS__={
  transformCallback:(fn)=>{const n=nextCallback++;callbacks.set(n,fn);return n;},
  invoke:async(cmd,args={})=>{
    switch(cmd) {
      case 'idle_status':return {enabled:false,held:false,unavailable:false};
      case 'demo_enabled':case 'usage_test':case 'panel_check':return false;
      case 'get_snapshot':return {mode:'Ready',epoch:fixture.epoch,tasks:[],unresolved:[]};
      case 'live_view':return {quota:{at:1,five:60,week:70,five_reset:100,week_reset:200},stale:false,projects:[],threads:[],received:false,queue_accepted:false,status:'ready',pending:null,reasons:{},rules:[],revision:0};
      case 'get_plans':return [];
      case 'capsule_locale':return fixture.locale;
      case 'set_capsule_locale':fixture.locale=args.locale;return;
      case 'capsule_theme':return fixture.theme;
      case 'set_capsule_theme':fixture.theme=args.theme;return;
      case 'capsule_prefs':case 'take_panel_action':return 0;
      case 'plugin:event|listen': {
        if(!listeners.has(args.event))listeners.set(args.event,[]);
        listeners.get(args.event).push(args.handler);
        return args.handler;
      }
      case 'plugin:event|unlisten':case 'set_panel_editing':return;
      case 'live_history': {
        fixture.reads++;
        if(fixture.failHistory||args.epoch!==fixture.epoch)throw Error('changed');
        let all=entries().filter(r=>!args.filter||r.status===args.filter||(args.filter==='received'&&r.status==='user_confirmed'));
        return {items:all.slice(args.offset,args.offset+50),more:all.length>args.offset+50};
      }
      case 'live_history_detail':
        fixture.reads++;
        if(fixture.failHistory||args.epoch!==fixture.epoch)throw Error('changed');
        return detailFor(args.id,args.version,args.offset);
      default:throw Error('Unavailable in offline history fixture: '+cmd);
    }
  }
};
window.runHistoryFixture=async(width,full)=>{
  const q=(s)=>document.querySelector(s);
  const qa=(s)=>Array.from(document.querySelectorAll(s));
  const wait=async(fn,stage)=>{
    window.fixtureStage=stage;
    for(let i=0;i<180;i++){if(fn())return;await new Promise(r=>setTimeout(r,30))}
    throw Error(stage);
  };
  const check=(ok,stage)=>{if(!ok)throw Error(stage)};
  const click=(s)=>{check(q(s),'missing '+s);q(s).click()};
  const capture=async(stage)=>{
    if(!window.captureScreenshots)return;
    window.snapshotRequest=stage;
    await wait(()=>!window.snapshotRequest,'snapshot '+stage);
  };
  const menuGeometry=()=>{
    const menu=q('.select-menu');
    check(!!menu&&menu.getAttribute('role')==='listbox','shared listbox');
    check(menu.querySelectorAll('[role=option]').length===6,'all six filters');
    check(menu.querySelector('[aria-selected=true] .select-check'),'selected checkmark');
    const r=menu.getBoundingClientRect(), vw=document.documentElement.clientWidth;
    check(r.left>=2&&r.right<=vw+1&&r.top>=0&&r.bottom<=innerHeight+1,'picker clipped');
  };
  const key=(el,name)=>el.dispatchEvent(new KeyboardEvent('keydown',{key:name,bubbles:true,cancelable:true}));
  const selectFilter=async(label,keyboard)=>{
    let trigger=q('.history-filter .select-trigger');
    check(!!trigger&&trigger.getAttribute('role')==='combobox','shared combobox');
    check(q('.history-filter .sr-select')?.getAttribute('aria-hidden')==='true','native select hidden');
    trigger.focus();
    if(keyboard)key(trigger,'ArrowDown');else trigger.click();
    await wait(()=>!!q('.select-menu')&&trigger.getAttribute('aria-expanded')==='true','open custom picker');
    await new Promise(r=>setTimeout(r,180));
    menuGeometry();
    const options=qa('.select-menu [role=option]');
    const index=options.findIndex(o=>o.textContent.trim()===label);
    check(index>=0,'filter option '+label);
    if(keyboard){
      const selected=options.findIndex(o=>o.getAttribute('aria-selected')==='true');
      const moves=(index-selected+options.length)%options.length;
      for(let i=0;i<moves;i++){
        key(trigger,'ArrowDown');
        await new Promise(r=>setTimeout(r,35));
      }
      check(qa('.select-menu [role=option]')[index].classList.contains('is-active'),'keyboard active option');
      key(trigger,'Enter');
    } else options[index].click();
    await wait(()=>!q('.select-menu')&&trigger.getAttribute('aria-expanded')==='false','selection closes');
    check(document.activeElement===trigger,'picker focus restored');
    check(trigger.innerText.includes(label),'selected filter visible');
    const text=trigger.querySelector('.select-value');
    check(text.scrollWidth<=text.clientWidth+1,'filter text clipped: '+label);
  };
  const homeGeometry=()=>{
    const label=q('.history-home-heading .home-heading-title'),group=q('.home-heading-actions');
    const secondary=q('.history-entry button'),primary=q('.home-heading-actions > .primary');
    check(label&&group&&secondary&&primary,'header action group');
    const l=label.getBoundingClientRect(),g=group.getBoundingClientRect(),a=secondary.getBoundingClientRect(),b=primary.getBoundingClientRect();
    check(Math.abs((a.top+a.bottom)-(b.top+b.bottom))<3&&a.right<=b.left+1,'history and create aligned');
    check(g.right<=document.documentElement.clientWidth+1&&g.left>=0,'actions overflow');
    check(l.right<=g.left+2||l.bottom<=g.top+2,'heading overlaps actions');
    if(width>=453)check(Math.abs((l.top+l.bottom)-(g.top+g.bottom))<5,'wide heading wrapped');
  };
  const geometry=()=>{
    const vw=document.documentElement.clientWidth;
    check(innerWidth===width,'viewport');
    check(document.documentElement.scrollWidth<=vw+1,'horizontal overflow');
    for(const el of qa('.history-pane,.history-nav,.history-filter,.history-record,.history-card,.history-body')) {
      const r=el.getBoundingClientRect();
      check(r.left>=-1&&r.right<=vw+1&&r.width>0,'clipped '+el.className);
      check(el.scrollWidth<=el.clientWidth+1,'overflow '+el.className);
    }
  };
  await wait(()=>!!q('.history-entry button')&&!q('.history-entry button').disabled,'home mounted');
  homeGeometry(); await capture('home');
  click('.history-entry button');
  await wait(()=>qa('.history-record').length===50,'first page');geometry();await capture('list');
  const trigger=q('.history-filter .select-trigger');trigger.focus();key(trigger,'ArrowDown');
  await wait(()=>!!q('.select-menu'),'keyboard open');
  await new Promise(r=>setTimeout(r,180));
  menuGeometry();
  if(window.captureScreenshots){
    // Hidden WKWebView can suspend CSS animation frames; capture the displayed
    // final popup, not the transient opacity-zero starting frame.
    const menu=q('.select-menu');
    menu.getAnimations().forEach(a=>{try{a.finish()}catch{}});
    menu.style.animation='none';
    check(getComputedStyle(menu).opacity==='1','menu is visually displayed');
    await new Promise(r=>setTimeout(r,150));
  }
  await capture('menu');
  key(trigger,'Escape');
  await wait(()=>!q('.select-menu')&&!!q('.history-pane'),'escape closes picker only');
  check(document.activeElement===trigger,'escape keeps picker focus');
  click('.history-pager button:last-child');
  await wait(()=>qa('.history-record').length===1,'next page');
  click('.history-pager button:first-child');
  await wait(()=>qa('.history-record').length===50,'previous page');
  await selectFilter('核对中',false);
  await wait(()=>!!q('.history-placeholder')&&!q('.history-record'),'empty filter');
  check(!q('.history-pager'),'empty state avoids redundant pager');geometry();await capture('empty');
  await selectFilter('送达待确认',true);
  await wait(()=>qa('.history-record').length===1&&q('.history-record').innerText.includes('送达待确认'),'unknown filter');
  click('.history-record');
  await wait(()=>!!q('.history-body')&&q('.history-body').textContent===body,'complete body');
  check(!q('#fixture-injection'),'message is plain text');
  check(q('.history-detail').innerText.includes('未知'),'execution is unknown');
  check(q('.history-timeline').innerText.includes('不会自动重发'),'unknown timeout');
  check(q('.history-timeline').innerText.includes('本次未投递'),'preclaim timeout');
  geometry();await capture('detail');
  click('.history-timeline article:last-child button');
  await wait(()=>q('.history-body')?.textContent==='旧版合成正文','old version');
  click('.history-body-head button');
  await wait(()=>q('.history-body')?.textContent===body,'latest body');
  if(q('.lang-segments [lang=en]'))click('.lang-segments [lang=en]');
  else {
    // Earlier panel layouts keep the locale control inside the home settings.
    click('.history-nav button');
    await wait(()=>!!q('.history-filter select')&&!q('.history-body'),'return to history list');
    click('.history-nav button');
    await wait(()=>!q('.history-pane'),'return to home');
    q('#capsule-settings').open=true;
    const button=qa('#capsule-settings .lang-segments button').find(b=>b.textContent.trim()==='English');
    check(!!button,'English preference');
    button.click();
    await wait(()=>q('.history-entry button')?.textContent==='Send history','English preference applied');
    click('.history-entry button');
    await wait(()=>!!q('.history-filter select')&&qa('.history-record').length===50,'English list');
    await selectFilter('Unconfirmed delivery',false);
    await wait(()=>qa('.history-record').length===1,'English unknown filter');
    click('.history-record');
    await wait(()=>q('.history-body')?.textContent===body,'English detail');
  }
  await wait(()=>q('.history-nav h1')?.textContent==='Send history','English history');
  check(q('.history-detail').innerText.includes('Unknown · no verified turn status'),'English execution');
  geometry();
  click('.history-nav button');
  await wait(()=>!!q('.history-filter .select-trigger')&&qa('.history-record').length===1,'English history list');
  await selectFilter('Failed before sending',false);
  await wait(()=>qa('.history-record').length===1&&q('.history-record').innerText.includes('Not sent'),'English preflight filter');
  await selectFilter('Unconfirmed delivery',true);
  await wait(()=>qa('.history-record').length===1&&q('.history-record').innerText.includes('Unconfirmed'),'English unknown filter');
  click('.history-record');
  await wait(()=>q('.history-body')?.textContent===body,'English reopened detail');
  if(width===610){
    click('.theme-trigger');
    await wait(()=>!!q('.theme-popover .theme-item'),'theme menu');
    click('.theme-popover .theme-item');
    await wait(()=>document.documentElement.dataset.theme==='pixel-monster','dark theme');
    geometry();await capture('dark-detail');
  }
  if(full){
    fixture.failHistory=true;
    await wait(()=>!!q('.history-pane [role=alert]')&&!q('.history-body'),'account identity failure hides detail');
    fixture.failHistory=false;
    fixture.epoch='fixture-b';
    await wait(()=>!!q('.history-entry')&&!q('.history-pane'),'account switch closes history');
    click('.history-entry button');
    await wait(()=>q('.history-record')?.innerText.includes('Other fixture account'),'new account records');
    check(!document.body.innerText.includes('合成完整正文'),'old body hidden');
  } else {
    window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}));
    await wait(()=>!!q('.history-filter select')&&!q('.history-body'),'back to list');
    window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}));
    await wait(()=>!q('.history-pane'),'back to home');
    await wait(()=>document.activeElement===q('.history-entry button'),'home return focus');
    homeGeometry();
  }
  return 'aligned home, themed picker and keyboard, empty/list/detail, pages, version body, both timeout outcomes, bilingual layout and '+(full?'identity loss':'keyboard navigation')+' passed';
};
