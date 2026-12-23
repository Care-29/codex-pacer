import {useEffect,useState} from 'react';
import {listen} from '@tauri-apps/api/event';
import {createRoot} from 'react-dom/client';
import {api,plansApi,smokeApi,type Snapshot,type Plan} from './ipc';
import './style.css';

const modes={Standby:'待机',Unbound:'等待确认账号',Syncing:'同步中',Ready:'就绪'};
const messages:Record<string,string>={stale_binding:'账号上下文已改变，请刷新。',not_ready:'当前不能操作任务。',task_changed:'任务版本已改变或已有未决提交，请刷新。',invalid_input:'请检查输入。'};
function App(){
 const [snap,set]=useState<Snapshot|null>(null),[plans,setPlans]=useState<Plan[]>([]),[demo,setDemo]=useState(false);
 const [notice,say]=useState(''),[rev,refresh]=useState(0),[busy,working]=useState(false),[draft,write]=useState('');
 const [seconds,delay]=useState('60'),[target,choose]=useState('演示对话-A');
 useEffect(()=>{let closed=false,stop:(()=>void)|undefined;
   (async()=>{if(await plansApi.demo()||closed)return;
     const unlisten=await listen('pacer-presence-changed',()=>{if(!closed)refresh(n=>n+1)});
     if(closed){unlisten();return}stop=unlisten;refresh(n=>n+1);
   })().catch(()=>{if(!closed)say('状态变化提醒不可用，请手动刷新。')});
   return()=>{closed=true;stop?.()};
 },[]);
 useEffect(()=>{let active=true;set(null);setPlans([]);(async()=>{
   const [s,d]=await Promise.all([api.snapshot(),plansApi.demo()]);
   const ps=s.mode==='Ready'?await plansApi.list(s.epoch):[];
   if(active){set(s);setDemo(d);setPlans(ps);}
 })().catch(()=>{if(active)say('无法读取本地状态，请刷新。')});return()=>{active=false}},[rev]);
 useEffect(()=>{if(!snap||!demo)return;
    (async()=>{if(!await smokeApi.active())return;
      try{
        const id='smoke-synthetic';await api.create(snap.epoch,id,'room','synthetic fixture');
        const t=(await api.snapshot()).tasks.find(x=>x.id===id);if(!t)throw Error();
        await plansApi.schedule(snap.epoch,t,60);const p=(await plansApi.list(snap.epoch))[0];
        if(p.id!==id||p.kind!=='relative')throw Error();await plansApi.pause(snap.epoch,p,true);
        if(!(await plansApi.list(snap.epoch))[0].paused)throw Error();
        await smokeApi.finish(true);
      }catch{await smokeApi.finish(false)}
    })().catch(()=>{});
 },[snap,demo]);
 const act=async(f:()=>Promise<void>)=>{if(busy)return;working(true);say('');try{await f();refresh(n=>n+1)}catch(e){say(messages[String(e)]??'操作未完成，请刷新后核对。')}finally{working(false)}};
 const ticks=Number(seconds),valid=/^\d+$/.test(seconds)&&Number.isSafeInteger(ticks);
 return <section className="mx-auto max-w-2xl p-8"><header className="text-sm font-semibold text-teal-800">CODEX PACER · 本地开发版</header>
 <h1 className="mt-5 text-3xl font-semibold">{snap?modes[snap.mode]:'读取状态'}</h1>
 <p className="mt-3 text-stone-600">{demo?'模拟模式：数据仅保存在内存，关闭即清空，不会实际投递。':'仅被动检测 Codex 桌面端是否运行，无法确认真实账号，不会登录、切号或投递消息。'}</p>
 <button disabled={busy} onClick={()=>{say('');refresh(n=>n+1)}}>刷新</button>
 {demo&&snap?.mode==='Ready'&&<fieldset disabled={busy}><legend>演示任务</legend>
 <label>目标 <select value={target} onChange={e=>choose(e.target.value)}><option>演示对话-A</option><option>演示对话-B</option></select></label>
 <label>正文 <textarea value={draft} onChange={e=>write(e.target.value)} /></label>
 <button disabled={!draft.trim()} onClick={()=>act(async()=>{await api.create(snap.epoch,crypto.randomUUID(),target,draft);write('')})}>保存草稿</button>
 <label>相对时长（秒）<input type="number" min="0" value={seconds} onChange={e=>delay(e.target.value)} /></label>
 <ul>{snap.tasks.map(t=>{const p=plans.find(x=>x.id===t.id);return <li key={t.id}><b>{t.target}</b> · {p?p.paused?'已暂停':'到期 '+new Date(p.due*1000).toLocaleString():'草稿'} · v{t.version}
 <div><button disabled={!valid} onClick={()=>act(()=>plansApi.schedule(snap.epoch,t,ticks))}>{p?'修改时间':'安排时间'}</button>
 {p&&<button onClick={()=>act(()=>plansApi.pause(snap.epoch,t,!p.paused))}>{p.paused?'恢复':'暂停'}</button>}
 <button onClick={()=>act(()=>api.remove(snap.epoch,t))}>删除演示任务</button></div></li>})}</ul></fieldset>}
 <p role="status" className="mt-2 text-amber-800">{notice}</p></section>;
}
createRoot(document.getElementById('root')!).render(<App/>);
