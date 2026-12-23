import {useEffect,useRef,useState} from 'react';
import {createRoot} from 'react-dom/client';
import {listen} from '@tauri-apps/api/event';
import {api,plansApi,smokeApi,type Snapshot,type Plan} from './ipc';
import {fixture,type Report} from './fixture';
import {Tasks} from './Tasks';
import './style.css';
const modes={Standby:'待机',Unbound:'等待确认账号',Syncing:'同步中',Ready:'就绪'};
function App(){
 const [s,set]=useState<Snapshot|null>(null),[ps,plans]=useState<Plan[]>([]),[rep,report]=useState<Report|null>(null),[demo,mode]=useState(false);
 const [note,say]=useState(''),[busy,work]=useState(false),[rev,refresh]=useState(0),once=useRef(false);
 const run=async(f:()=>Promise<void>)=>{if(busy)return;work(true);try{await f();say('已更新。');refresh(n=>n+1)}catch(e){say('操作未完成（'+String(e)+'）。请核对当前状态。')}finally{work(false)}};
 useEffect(()=>{let closed=false,t:ReturnType<typeof setTimeout>,stop:(()=>void)|undefined;const read=async()=>{try{const d=await plansApi.demo();const snap=await api.snapshot();const [p,r]=d&&snap.mode==='Ready'?await Promise.all([plansApi.list(snap.epoch),fixture.report(snap.epoch)]):[[],null] as [Plan[],null];if(!closed){set(snap);plans(p);report(r);mode(d)}}catch{if(!closed)say('暂时无法读取状态，请刷新。')}};
 (async()=>{try{const unlisten=await listen('pacer-presence-changed',()=>{if(!closed)refresh(n=>n+1)});if(closed)unlisten();else stop=unlisten}catch{}if(closed)return;const tick=async()=>{await read();if(!closed&&await plansApi.demo())t=setTimeout(tick,650)};await tick()})().catch(()=>{});return()=>{closed=true;clearTimeout(t);stop?.()}
 },[rev]);
 useEffect(()=>{if(!s||!demo||once.current)return;once.current=true;(async()=>{if(!await smokeApi.active())return;try{
  const id='smoke-synthetic',ep=s.epoch;await fixture.save(ep,id,null,'演示对话-A','synthetic',{kind:'after',seconds:60},false);
  const t=(await api.snapshot()).tasks.find(t=>t.id===id);if(!t)throw Error();
  await fixture.action(ep,t,{kind:'copy',new_id:'smoke-copy'});await plansApi.pause(ep,t,true);
  if(!(await plansApi.list(ep)).some(p=>p.id===id&&p.paused))throw Error();await smokeApi.finish(true)
 }catch{await smokeApi.finish(false)}})().catch(()=>{})},[s,demo]);
 return <main><header>CODEX PACER · 本地开发版</header><h1>{s?modes[s.mode]:'读取状态'}</h1><p>{demo?'隔离模拟工作区 · 只在 Pacer 本机处理；不会操作 Codex。':'仅被动观察桌面应用，无法确认真实账号，不会发送消息。'}</p>
 <button onClick={()=>refresh(n=>n+1)}>刷新</button><p role="status">{note}</p>
 {demo&&s?.mode==='Ready'&&<Tasks key={s.epoch} s={s} plans={ps} report={rep} run={run} disabled={busy}/>}</main>
}
createRoot(document.getElementById('root')!).render(<App/>);
