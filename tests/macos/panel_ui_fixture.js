// Ordinary-panel acceptance against synthetic local IPC only. No Codex process,
// account, real tasks, native preferences, external sends, or network requests.
const fixture = {
  epoch:'fixture-a', locale:'zh', theme:'paper-bot', mode:'Ready', stale:false, status:'ready',
  quota:{at:Math.floor(Date.now()/1000),five:60,week:70,five_reset:Math.floor(Date.now()/1000)+1800,week_reset:Math.floor(Date.now()/1000)+86400},
  rules:[{revision:1,days:127,start:0,end:0,all_day:true,levels:[{id:1,window:'FiveHours',threshold:15,action:'Stop'},{id:2,window:'Week',threshold:20,action:'Stop'}]}],
  revision:1, guardCalls:[], prefs:0,prefCalls:[], queueAccepted:false, tasks:[], plans:[], unresolved:[], saves:[], rejectSave:false
};
const sidebar=[
  {id:'codex:project:alpha',name:'Same Project',roots:['/synthetic/work/alpha'],created_at:1700000000000},
  {id:'codex:project:beta',name:'Same Project',roots:['/synthetic/work/beta'],created_at:1700000010000},
  {id:'chatgpt:project:cloud',name:'Same Project',roots:[],created_at:1700000020000},
  {id:'codex:project:empty',name:'Empty project',roots:['/synthetic/work/empty']},
];
const threads=[
  {id:'fixture-thread-a',title:'Synthetic thread',project:sidebar[0].id,updated:1700000000},
  {id:'fixture-thread-b',title:'Synthetic thread',project:sidebar[0].id,updated:1700000000},
  {id:'fixture-thread-c',title:'Another synthetic thread',project:sidebar[1].id,updated:1700000001},
];
fixture.projects=sidebar;
const callbackMap=new Map(), eventMap=new Map();let next=1;
const sleep=(ms)=>new Promise(r=>setTimeout(r,ms));
const emit=(event)=>{
  for(const id of eventMap.get(event)||[])callbackMap.get(id)?.({event,id,payload:null});
};
const checkEpoch=(a)=>{if(a.epoch!==fixture.epoch)throw Error('stale')};
const data=()=>({quota:fixture.quota,stale:fixture.stale,projects:fixture.projects,threads,received:false,queue_accepted:fixture.queueAccepted,status:fixture.status,pending:null,reasons:Object.fromEntries(fixture.plans.map(p=>[p.id,p.paused?'paused':'scheduled'])),rules:fixture.rules,revision:fixture.revision});
window.__TAURI_INTERNALS__={
  transformCallback:(fn)=>{const id=next++;callbackMap.set(id,fn);return id;},
  invoke:async(cmd,a={})=>{
    switch(cmd){
      case 'plugin:event|listen':{if(!eventMap.has(a.event))eventMap.set(a.event,[]);eventMap.get(a.event).push(a.handler);return a.handler;}
      case 'plugin:event|unlisten':return;
      case 'demo_enabled':case 'usage_test':case 'panel_check':return false;
      case 'idle_status':return {enabled:false,held:false,unavailable:false};
      case 'get_snapshot':return {mode:fixture.mode,epoch:fixture.epoch,tasks:fixture.tasks.map(({body,...t})=>t),unresolved:fixture.unresolved};
      case 'live_view':checkEpoch(a);return data();
      case 'get_plans':checkEpoch(a);return fixture.plans.map(p=>({...p}));
      case 'capsule_locale':return fixture.locale;
      case 'set_capsule_locale':fixture.locale=a.locale;emit('pacer-capsule-changed');return;
      case 'capsule_theme':return fixture.theme;
      case 'set_capsule_theme':fixture.theme=a.theme;emit('pacer-capsule-changed');return;
      case 'capsule_prefs':return fixture.prefs;
      case 'set_capsule_prefs':fixture.prefCalls.push(a.value);await sleep(130);fixture.prefs=a.value;emit('pacer-capsule-changed');return;
      case 'set_panel_editing':return;
      case 'take_panel_action':return 0;
      case 'live_limits':
        checkEpoch(a);fixture.guardCalls.push({five:a.five,week:a.week,revision:a.revision});
        await sleep(130);
        if(fixture.stale||a.revision!==fixture.revision||![a.five,a.week].every(n=>Number.isInteger(n)&&n>=0&&n<=100))throw Error('invalid');
        fixture.revision++;fixture.rules=[{revision:fixture.revision,days:127,start:0,end:0,all_day:true,levels:[{id:1,window:'FiveHours',threshold:a.five,action:'Stop'},{id:2,window:'Week',threshold:a.week,action:'Stop'}]}];return;
      case 'live_refresh':fixture.stale=false;fixture.status='ready';return;
      case 'live_save':{
        checkEpoch(a);fixture.saves.push(a.message);
        await sleep(110);
        if(fixture.rejectSave||fixture.stale||(!fixture.queueAccepted&&!a.message.accept_queue))throw Error('fixture refusal');
        const m=a.message,old=fixture.tasks.find(t=>t.id===m.id);
        if(old&&old.version!==m.version)throw Error('version');
        const version=(old?.version||0)+1,due=m.when.kind==='at'?m.when.at:Math.floor(Date.now()/1000)+m.when.seconds;
        fixture.queueAccepted=true;
        const prior=fixture.plans.find(p=>p.id===m.id);
        fixture.tasks=fixture.tasks.filter(t=>t.id!==m.id).concat({id:m.id,target:m.target,version,body:m.body,preview:m.body.slice(0,80),quota_review:false});
        fixture.plans=fixture.plans.filter(p=>p.id!==m.id).concat({id:m.id,target:m.target,version,due,kind:m.when.kind==='at'?'at':'relative',cycle:null,queued:true,paused:prior?.paused||false,order:1});
        return due;
      }
      case 'get_body':checkEpoch(a);return fixture.tasks.find(t=>t.id===a.id)?.body||'';
      case 'pause_plan':{
        checkEpoch(a);
        const task=fixture.tasks.find(t=>t.id===a.id),p=fixture.plans.find(p=>p.id===a.id);
        if(!task||task.version!==a.version)throw Error('version');
        task.version++;p.version=task.version;p.paused=a.paused;return;
      }
      case 'live_cancel':{
        checkEpoch(a);
        if(fixture.unresolved.some(x=>x.task===a.id))throw Error('unresolved');
        fixture.tasks=fixture.tasks.filter(t=>t.id!==a.id);fixture.plans=fixture.plans.filter(p=>p.id!==a.id);return;
      }
      case 'live_ack':{
        checkEpoch(a);const claim=fixture.unresolved.find(x=>x.id===a.id);
        if(!claim)throw Error('missing claim');
        fixture.tasks=fixture.tasks.filter(t=>t.id!==claim.task);fixture.plans=fixture.plans.filter(p=>p.id!==claim.task);fixture.unresolved=fixture.unresolved.filter(x=>x.id!==a.id);return;
      }
      case 'live_history':return {items:[],more:false};
      default:throw Error('Unavailable in synthetic panel fixture: '+cmd);
    }
  }
};
window.runHistoryFixture=async(width,full)=>{
  const q=s=>document.querySelector(s), qa=s=>Array.from(document.querySelectorAll(s));
  const visible=el=>!!el&&el.getClientRects().length>0;
  const failures=[];window.qaFailures=failures;
  const check=(ok,stage)=>{if(!ok)throw Error(stage)};
  const expect=(ok,stage)=>{if(!ok)failures.push(stage)};
  const wait=async(fn,stage)=>{window.fixtureStage=stage;for(let i=0;i<120;i++){if(fn())return;await sleep(35)}throw Error(stage)};
  const text=(value,scope=document)=>Array.from(scope.querySelectorAll('button,summary')).find(b=>visible(b)&&b.textContent.trim()===value);
  const click=(s)=>{const el=typeof s==='string'?q(s):s;check(!!el,'missing click '+s);el.click()};
  const key=(el,name,mods={})=>el.dispatchEvent(new KeyboardEvent('keydown',{key:name,bubbles:true,cancelable:true,...mods}));
  const set=(el,value)=>{const proto=el instanceof HTMLTextAreaElement?HTMLTextAreaElement.prototype:HTMLInputElement.prototype;Object.getOwnPropertyDescriptor(proto,'value').set.call(el,value);el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));};
  const geometry=(stage)=>{
    const vw=document.documentElement.clientWidth;
    check(innerWidth===width,'viewport');
    check(document.documentElement.scrollWidth<=vw+1,'page overflow '+stage);
    for(const el of qa('.app-header,.home-heading-actions,.task-group,.compose,.compose-grid,.dt-sheet,.settings-group,.select-menu').filter(visible)){
      const r=el.getBoundingClientRect();
      check(r.left>=-2&&r.right<=vw+2&&r.width>0,'clipped '+stage+' '+el.className);
      check(el.scrollWidth<=el.clientWidth+2,'inner overflow '+stage+' '+el.className);
    }
  };
  const home=()=>q('.home-heading-actions > .primary');
  const guard=()=>qa('.settings-group details').find(d=>d.querySelector('summary .summary-title')?.textContent.trim()===(fixture.locale==='zh'?'额度保护':'Quota Guard'));
  const guardFields=()=>Array.from(guard().querySelectorAll('input'));
  const guardSave=()=>guard().querySelector('button.guard-save');
  const editor=()=>q('.compose textarea');
  const project=()=>q('.compose-grid label:first-child .select-trigger');
  const target=()=>q('.compose-grid label:nth-child(2) .select-trigger');
  const option=label=>qa('.select-menu [role=option]').find(o=>o.textContent.includes(label));
  const pick=async(btn,label)=>{btn.click();await wait(()=>!!q('.select-menu'),'open project/thread picker');const op=option(label);check(!!op,'option '+label);op.click();await wait(()=>!q('.select-menu'),'picker selected');};
  const chooseBody=body=>set(editor(),body);
  const send=()=>qa('.compose button').find(b=>['定时发送','保存修改','Schedule','Save changes'].includes(b.textContent.trim()));
  const consent=()=>q('.compose input[type=checkbox]');
  const hasText=needle=>document.body.innerText.includes(needle);

  await wait(()=>visible(home())&&!home().disabled,'home ready');geometry('home');
  check(guard(),'quota guard');
  guard().open=true;
  check(guard().innerText.includes('待额度恢复后自动继续'),'exact Chinese guard copy');
  const prior=fixture.guardCalls.length;
  set(guardFields()[0],'');
  await sleep(50);
  expect(guardFields()[0].value==='','guard clearing must not silently become 0');
  click(guardSave());
  await sleep(250);
  expect(fixture.guardCalls.length===prior,'invalid blank threshold must not be saved');
  // Repair synthetic state deterministically for independent tests.
  fixture.rules[0].levels[0].threshold=15;fixture.revision++;emit('pacer-live-changed');
  await wait(()=>guard()&&guardFields()[0].value==='15','guard fixture reset');
  guard().open=true;
  for(const invalid of ['-1','101','1.5']){
    set(guardFields()[0],invalid);await sleep(25);
    check(guardSave().disabled,'invalid guard value rejected '+invalid);
  }
  set(guardFields()[0],'0');set(guardFields()[1],'100');await sleep(25);
  check(!guardSave().disabled,'explicit 0 and 100 are valid thresholds');
  set(guardFields()[0],'17');set(guardFields()[1],'25');
  const count=fixture.guardCalls.length;
  click(guardSave());click(guardSave());
  await wait(()=>fixture.rules[0].levels[0].threshold===17&&fixture.rules[0].levels[1].threshold===25,'valid guard saved');
  await sleep(150);
  expect(fixture.guardCalls.length===count+1,'duplicate guard save must be suppressed');
  expect(guard().open,'guard stays open after revision refresh');
  // Synthetic preference toggles exercise the absolute bitmask race.
  const cap=q('#capsule-settings');cap.open=true;
  const boxes=qa('#capsule-settings input[type=checkbox]');
  await wait(()=>boxes.length===5,'capsule controls');
  boxes[0].click();boxes[1].click();
  await wait(()=>fixture.prefCalls.length>0&&fixture.prefs!==0,'capsule write');
  await sleep(200);
  expect(fixture.prefs&4,'rapid second capsule change must not overwrite first');
  if(!(fixture.prefs&4)){fixture.prefs=4;emit('pacer-capsule-changed');await sleep(120);}
  if(!(fixture.prefs&64)){const b=qa('#capsule-settings input[type=checkbox]')[1];b.click();await wait(()=>!!(fixture.prefs&64),'second setting persisted');}
  check((fixture.prefs&68)===68,'both capsule settings kept');
  const mini=q('#capsule-settings input[data-pref="idleMini"]');
  check(!mini.checked&&mini.closest('label').textContent.includes('最小化浮窗'),'idle option off by default and separate from hide');
  check(mini.closest('label').textContent.includes('鼠标移出')&&!mini.closest('label').textContent.includes('3 秒'),'mini copy says immediate pointer exit, no delay');
  const dockToggle=q('#capsule-settings .capsule-info-toggle');
  if(dockToggle&&!q('#capsule-dock-note'))dockToggle.click();
  await wait(()=>!!q('#capsule-dock-note'),'docking note expanded');
  check(q('#capsule-dock-note').textContent.includes('仅通过下方开关或右键菜单'),'attachment copy requires explicit change');
  await wait(()=>!mini.disabled,'idle mini control ready after detach write');
  mini.click();await wait(()=>!!(fixture.prefs&128)&&mini.checked&&!mini.disabled,'idle mini enabled');
  check((fixture.prefs&68)===68&&!(fixture.prefs&16),'idle option does not overwrite existing settings or hide');
  mini.click();await wait(()=>!(fixture.prefs&128)&&!mini.checked&&!mini.disabled,'idle mini disabled');
  check((fixture.prefs&68)===68,'disabling idle mini retains detach and quota basis');
  geometry('capsule options');
  cap.open=false;
  click(home());await wait(()=>visible(editor()),'ordinary composer');
  await wait(()=>!q('.compose-pane.is-entering'),'composer transition complete');geometry('composer');
  const proj=project();proj.click();await wait(()=>!!q('.select-menu'),'project picker open');
  expect(!!proj.getAttribute('aria-controls')&&!!q('#'+CSS.escape(proj.getAttribute('aria-controls')||'_')),'combobox references its popup');
  expect(!!proj.getAttribute('aria-activedescendant'),'arrow highlighting exposed to accessibility');
  key(proj,'ArrowDown');await sleep(60);
  const activeId=proj.getAttribute('aria-activedescendant');
  expect(!!activeId&&q('#'+CSS.escape(activeId))?.classList.contains('is-active'),'active option references actual rendered row');
  fixture.projects=null;emit('pacer-live-changed');
  await wait(()=>project().disabled,'project control disabled');
  expect(!q('.select-menu'),'disabled picker dismisses stale popup');
  if(q('.select-menu')){document.dispatchEvent(new MouseEvent('mousedown',{bubbles:true}));await wait(()=>!q('.select-menu'),'dismiss disabled popup');}
  fixture.projects=sidebar;emit('pacer-live-changed');await wait(()=>!project().disabled&&q('.compose-grid label:first-child .sr-select').options.length>1,'projects restored');
  await pick(project(),'alpha');
  await pick(target(),'Synthetic thread');
  check(!q('.compose-grid label:nth-child(2) .sr-select').value.includes('fixture-thread-c'),'project-scoped target');
  chooseBody('Synthetic QA message\n'+'long-unbroken-text-'.repeat(25));
  check(consent(),'first use consent');consent().click();
  click(text('指定时间',q('.compose')));await wait(()=>!!q('.dt-trigger'),'custom date trigger');click('.dt-trigger');
  await wait(()=>!!q('.dt-sheet'),'date dialog open');
  const sheet=q('.dt-sheet');geometry('date dialog');
  expect(sheet.contains(document.activeElement),'modal moves keyboard focus inside');
  const focusables=qa('.dt-sheet button:not(:disabled),.dt-sheet input:not(:disabled)');
  focusables.at(-1).focus();key(focusables.at(-1),'Tab');
  expect(document.activeElement===focusables[0],'modal traps Tab at final control');
  focusables[0].focus();key(focusables[0],'Tab',{shiftKey:true});
  expect(document.activeElement===focusables.at(-1),'modal traps Shift-Tab at first control');
  key(document.activeElement,'Escape');await wait(()=>!q('.dt-sheet')&&!!editor(),'escape closes modal only');
  check(document.activeElement===q('.dt-trigger'),'date focus restored');
  click('.dt-trigger');await wait(()=>!!q('.dt-sheet'),'date dialog reopen');
  click('.dt-preset-chip');
  const realNow=Date.now;Date.now=()=>realNow()+2*3600*1000;
  try {
    click('.dt-sheet-foot button.primary');
    await wait(()=>!!q('.dt-sheet')&&q('.dt-sheet-foot button.primary').disabled,'expired date rejected at confirm');
  } finally {Date.now=realNow;}
  click('.dt-preset-chip');await wait(()=>!q('.dt-sheet-foot button.primary').disabled,'future preset available again');click('.dt-sheet-foot button.primary');
  await wait(()=>!q('.dt-sheet')&&!!q('.compose input[type=datetime-local]').value,'valid date selection');
  // English locale and generated metadata (not user-supplied project names).
  const en=q('.lang-segments [lang=en]')||qa('.lang-segments button').find(b=>b.textContent.trim()==='English');
  if(en){en.click();await wait(()=>fixture.locale==='en'&&q('.compose-title').textContent.includes('New Message'),'English composer');}
  else {fixture.locale='en';emit('pacer-capsule-changed');}
  if(fixture.locale==='en'&&q('.compose-title').textContent.includes('New Message')){
    project().click();await wait(()=>!!q('.select-menu'),'English project picker');
    const cloud=option('Same Project');
    const all=qa('.select-menu [role=option]').map(o=>o.textContent+' '+o.title).join('\n');
    expect(!/[云端本地创建于未提供]/.test(all),'generated project metadata follows English locale');
    key(project(),'Escape');await wait(()=>!q('.select-menu'),'English picker closed');
    geometry('English composer');
  }
  fixture.rejectSave=true;
  const body=editor().value, beforeSaves=fixture.saves.length;
  click(send());
  await wait(()=>fixture.saves.length===beforeSaves+1,'synthetic refusal');
  await wait(()=>!!q('.compose [role=status]')&&!send().disabled,'refusal feedback');
  check(editor().value===body,'rejected save preserves full draft');
  fixture.rejectSave=false;click(send());
  await wait(()=>!visible(editor())&&fixture.tasks.length===1,'synthetic saved edit');
  await wait(()=>qa('.task-group article').length===1,'task card');
  geometry('task card');
  check(fixture.tasks[0].body===body,'full synthetic body retained');
  const pause=text(fixture.locale==='en'?'Pause':'暂停',q('.task-group'));
  click(pause);await wait(()=>fixture.plans[0].paused,'pause');
  await wait(()=>!!text(fixture.locale==='en'?'Resume':'恢复',q('.task-group')),'paused state');
  click(text(fixture.locale==='en'?'Resume':'恢复',q('.task-group')));await wait(()=>!fixture.plans[0].paused,'resume');
  // Native queue unknown outcomes have no resend/cancel controls.
  const task=fixture.tasks[0];
  fixture.unresolved=[{task:task.id,target:task.target,version:task.version,id:'fixture-attempt-unknown'}];emit('pacer-live-changed');
  await wait(()=>!!text(fixture.locale==='en'?'Received, clear':'已收到，移除',q('.task-group')),'unknown delivery UI');
  check(!text(fixture.locale==='en'?'Cancel':'取消任务',q('.task-group')),'unknown cannot cancel or re-send');
  fixture.unresolved=[];emit('pacer-live-changed');
  await wait(()=>!!text(fixture.locale==='en'?'Edit':'编辑时间或内容',q('.task-group')),'known local task');
  click(text(fixture.locale==='en'?'Edit':'编辑时间或内容',q('.task-group')));
  await wait(()=>visible(editor())&&editor().value===body,'edit full body');
  chooseBody('Synthetic updated body');
  click(send());await wait(()=>!visible(editor())&&fixture.tasks[0]?.body==='Synthetic updated body','versioned edit');
  fixture.stale=true;fixture.status='read_timeout_quota';emit('pacer-live-changed');
  await wait(()=>home().disabled&&!!q('.quota-issue'),'stale quota blocks new sends');
  check(q('.balance')&&!q('.balance small'),'stale quota retains values without reset assertion');
  check(guard()&&guard().open,'quota guard remains visible and open on read timeout');
  check(guardFields()[0].value==='17'&&guardFields()[1].value==='25','stale guard retains persisted rules');
  check(guardFields().every(x=>x.disabled)&&guardSave().disabled,'stale guard cannot be edited');
  const beforeStaleSave=fixture.guardCalls.length;click(guardSave());await sleep(50);
  check(fixture.guardCalls.length===beforeStaleSave,'stale guard save sends no IPC');
  click('.quota-issue button');await wait(()=>!home().disabled&&!q('.quota-issue'),'quota recovered');
  check(guard()&&guard().open&&guardFields().every(x=>!x.disabled)&&!guardSave().disabled,'guard editing returns on verified recovery');
  if(width===610){
    // Every supported appearance uses the same controls and geometry.
    for(const theme of [0,1,2,3,4,5]){
      click('.theme-trigger');await wait(()=>qa('.theme-popover .theme-item').length===6,'theme picker');
      click(qa('.theme-popover .theme-item')[theme]);await wait(()=>!q('.theme-popover'),'theme committed');geometry('theme '+theme);
    }
  }
  // Explicit cancel only a never-submitted synthetic local task.
  click(text(fixture.locale==='en'?'Cancel':'取消任务',q('.task-group')));
  await wait(()=>!!q('.task-group [role=alert]'),'cancel confirmation');
  click(q('.task-group [role=alert] button.primary'));
  await wait(()=>fixture.tasks.length===0&&!q('.task-group article'),'cancel local');
  click(home());await wait(()=>visible(editor()),'new draft before identity change');
  chooseBody('Private synthetic draft');
  fixture.epoch='fixture-b';emit('pacer-live-changed');
  await wait(()=>!visible(editor()),'new binding clears old draft');
  check(!hasText('Private synthetic draft'),'old draft hidden');
  if(failures.length)throw Error('BUGS: '+failures.join('; '));
  return 'ordinary task/guard/editor, date dialog, custom selects, floating preferences, error recovery, all theme geometry and account isolation';
};
