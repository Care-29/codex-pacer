// Deliberately no actual account, local store, native bridge, or network.
const fixture = { epoch: 'fixture-a', locale: 'zh', failHistory: false, reads: 0 };
const statuses = ['received','unknown','not_sent','user_confirmed','cancelled'];
const rows = Array.from({length: 51}, (_, i) => ({
  id: 'record-'+i, version: 2,
  target: 'synthetic-target-'+i+'-abcdefghijklmnopqrstuvwxyz-0123456789',
  title: '合成测试对话 '+i+'abcdefghijklmnopqrstuvwxyz',
  project_id: 'fixture-project', project_name: '合成项目',
  due: 1000, updated_at: 2000-i, status: statuses[i<5?i:0],
  preview: '合成消息 '+i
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
      case 'capsule_theme':return 'paper-bot';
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
    for(let i=0;i<180;i++){if(fn())return;await new Promise(r=>setTimeout(r,30))}
    throw Error(stage);
  };
  const check=(ok,stage)=>{if(!ok)throw Error(stage)};
  const click=(s)=>{check(q(s),'missing '+s);q(s).click()};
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
  click('.history-entry button');
  await wait(()=>qa('.history-record').length===50,'first page');geometry();
  click('.history-pager button:last-child');
  await wait(()=>qa('.history-record').length===1,'next page');
  click('.history-pager button:first-child');
  await wait(()=>qa('.history-record').length===50,'previous page');
  const filter=q('.history-filter select');
  filter.value='unknown';filter.dispatchEvent(new Event('change',{bubbles:true}));
  await wait(()=>qa('.history-record').length===1&&q('.history-record').innerText.includes('送达待确认'),'unknown filter');
  click('.history-record');
  await wait(()=>!!q('.history-body')&&q('.history-body').textContent===body,'complete body');
  check(!q('#fixture-injection'),'message is plain text');
  check(q('.history-detail').innerText.includes('未知'),'execution is unknown');
  check(q('.history-timeline').innerText.includes('不会自动重发'),'unknown timeout');
  check(q('.history-timeline').innerText.includes('本次未投递'),'preclaim timeout');
  geometry();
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
    const englishFilter=q('.history-filter select');
    englishFilter.value='unknown';englishFilter.dispatchEvent(new Event('change',{bubbles:true}));
    await wait(()=>qa('.history-record').length===1,'English unknown filter');
    click('.history-record');
    await wait(()=>q('.history-body')?.textContent===body,'English detail');
  }
  await wait(()=>q('.history-nav h1')?.textContent==='Send history','English history');
  check(q('.history-detail').innerText.includes('Unknown · no verified turn status'),'English execution');
  geometry();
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
  }
  return 'filters, pages, version detail, full plain text, both timeout outcomes, bilingual layout and '+(full?'identity loss':'keyboard navigation')+' passed';
};
