import {useEffect,useState} from 'react';
import {createRoot} from 'react-dom/client';
import {api,type Snapshot} from './ipc';
import './style.css';

const modes={Standby:'待机',Unbound:'等待确认账号',Syncing:'同步中',Ready:'就绪'};
function App(){
 const [snap,set]=useState<Snapshot|null>(null),[error,fail]=useState(false),[rev,refresh]=useState(0);
 useEffect(()=>{let active=true;set(null);fail(false);api.snapshot().then(s=>{if(active)set(s)},()=>{if(active)fail(true)});return()=>{active=false}},[rev]);
 return <section className="mx-auto max-w-2xl p-8"><header className="text-sm font-semibold text-teal-800">CODEX PACER · 本地开发版</header>
 <h1 className="mt-8 text-3xl font-semibold">{error?'无法读取本地状态':snap?modes[snap.mode]:'读取中…'}</h1>
 <p className="mt-3 text-stone-600">此版本尚未接入真实 Codex 生命周期，不会登录、切号或投递消息。</p>
 {snap?.mode==='Ready'&&<p>任务 {snap.tasks.length} · 待核对 {snap.unresolved.length}</p>}
 <button className="mt-6 rounded-md border border-stone-400 px-3 py-2" onClick={()=>refresh(n=>n+1)}>刷新本地状态</button></section>;
}
createRoot(document.getElementById('root')!).render(<App/>);
