import {useState,useEffect} from 'react';
import {listDirectory,name,type Conversation} from './directory';
import {api,plansApi,type Snapshot,type Task,type Plan} from './ipc';
import {fixture,type Report,type When} from './fixture';
const status:Record<string,string>={QuotaReview:'额度耗尽后暂停 · 需手动恢复',Unknown:'送达待确认',Failed:'已明确拒收',ConfirmMissed:'已过期 · 需确认',ConfirmReset:'重置时间待确认',Reconcile:'同一对话有待核对任务',RefreshReset:'等待重置证据',NotDue:'已安排',Ready:'已到期',Paused:'已暂停',WaitForIdle:'等待对话空闲',WaitForEarlier:'等待同一对话中更早的任务',WaitQuota:'等待额度',WaitGuard:'受保护规则暂停',WaitEnvironment:'等待重新连接',TargetUnverified:'目标待核实',Delivered:'模拟已送达'};
type Props={s:Snapshot;plans:Plan[];report:Report|null;run:(f:()=>Promise<void>)=>void;disabled:boolean};
export function Tasks({s,plans,report,run,disabled}:Props){
 const [id,setId]=useState<string|null>(null),[version,setV]=useState<number|null>(null),[body,write]=useState(''),[target,choose]=useState(''),[kind,setK]=useState('after'),[sec,setSec]=useState('60'),[date,setDate]=useState(''),[queued,setQ]=useState(false);
 const [dir,setDir]=useState<Conversation[]>([]),[project,group]=useState('');useEffect(()=>{let live=true;listDirectory(s.epoch).then(rows=>{if(live)setDir(rows)}).catch(()=>{if(live)setDir([])});return()=>{live=false}},[s.epoch]);
 const projects=Array.from(new Map(dir.map(c=>[c.project_id,c.project])).entries());const chosen=dir.find(c=>c.id===target);
 const [quotaReview,setPolicy]=useState(false);
 const [pending,confirm]=useState<{t:Task;kind:string;attempt?:string}|null>(null);
 const clear=()=>{setId(null);setV(null);write('');choose('');group('');setK('after');setQ(false);setPolicy(false)};
 useEffect(()=>{const open=(e:Event)=>{clear();const quick=(e as CustomEvent<boolean>).detail;if(quick){write('继续');setK('five')}requestAnimationFrame(()=>document.querySelector('textarea')?.focus());};window.addEventListener('pacer-new-draft',open);return()=>window.removeEventListener('pacer-new-draft',open)},[]);
 const edit=(t:Task,p:Plan|undefined)=>run(async()=>{const text=await api.body(s.epoch,t.id);setId(t.id);setV(t.version);write(text);choose(t.target);group(dir.find(c=>c.id===t.target)?.project_id??'');setPolicy(t.quota_review);setQ(p?.queued??false);setK(p?'keep':'draft')});
 const when=():When=>{if(kind==='after'){const n=Number(sec);if(!/^\d+$/.test(sec)||!Number.isSafeInteger(n))throw Error('invalid_input');return {kind,seconds:n}}
 if(kind==='at'){const n=Date.parse(date);if(!Number.isFinite(n))throw Error('invalid_input');return {kind,at:Math.floor(n/1000)}}return {kind:kind as 'five'|'week'|'draft'|'keep'}};
 const save=()=>run(async()=>{await fixture.save(s.epoch,id??crypto.randomUUID(),version,target,body,when(),queued,quotaReview);clear()});
 return <section><h2>任务管理</h2><fieldset disabled={disabled}><legend>{id?'编辑任务':'新建任务'}</legend>
 <label>项目 <select aria-label="项目筛选" value={project} onChange={e=>{group(e.target.value);choose('')}}><option value="">全部项目</option>{projects.map(([p,label])=><option value={p} key={p}>{label}</option>)}</select></label>
 <label>固定目标 <select aria-label="固定目标" value={target} onChange={e=>choose(e.target.value)}><option value="">请选择对话</option>{projects.filter(([p])=>!project||p===project).map(([p,label])=><optgroup label={label} key={p}>{dir.filter(c=>c.project_id===p).map(c=><option value={c.id} key={c.id}>{c.title} · {c.short_id} · {new Date(c.last_active*1000).toLocaleDateString()}</option>)}</optgroup>)}</select></label><small>当前窗口的对话未核实，请手选。固定目标不会跟随窗口改变。</small>
 <label>任务正文 <textarea rows={3} value={body} onChange={e=>write(e.target.value)}/></label>
 <label>触发条件 <select value={kind} onChange={e=>setK(e.target.value)}>
 {id&&<option value="keep">保留原定时间</option>}<option value="draft">只存草稿</option><option value="after">相对时长</option><option value="at">指定本地日期时间</option><option disabled={!report?.quota.usable} value="five">下次模拟 5 小时额度重置</option><option disabled={!report?.quota.usable} value="week">下次模拟周额度重置</option></select></label>
 {kind==='after'&&<label>延后秒数 <input type="number" min="0" value={sec} onChange={e=>setSec(e.target.value)}/></label>}
 {kind==='at'&&<label>日期时间（{Intl.DateTimeFormat().resolvedOptions().timeZone}） <input type="datetime-local" value={date} onChange={e=>setDate(e.target.value)}/></label>}
 {!report?.quota.usable&&<small>没有有效额度快照，暂不能绑定下次重置。</small>}
 <label>额度耗尽时 <select value={quotaReview?'review':'wait'} onChange={e=>setPolicy(e.target.value==='review')}><option value="wait">等额度恢复后自动重检（默认）</option><option value="review">暂停此任务，恢复额度后由我确认</option></select></label>
 <label><input type="checkbox" checked={queued} onChange={e=>setQ(e.target.checked)}/>模拟原生入队（默认等空闲，实际队列一旦接收可能无法撤回）</label>
 <button disabled={!body.trim()||!chosen} onClick={save}>{kind==='draft'?'保存草稿':'保存安排'}</button>{id&&<button onClick={clear}>放弃编辑</button>}</fieldset>
 <h3>待处理任务 · {s.tasks.length}</h3><ul>{s.tasks.map(t=>{const p=plans.find(x=>x.id===t.id),a=s.unresolved.find(x=>x.task===t.id),r=report?.rows.find(x=>x.id===t.id)?.state;
 const state=a?'Unknown':r==='Unknown'?'Ready':p?.paused?'Paused':r;const act=(kind:string)=>run(()=>fixture.action(s.epoch,t,{kind,...(kind==='copy'?{new_id:crypto.randomUUID()}:{} )}));
 return <li key={t.id}><strong>{dir.find(c=>c.id===t.target)?name(dir.find(c=>c.id===t.target)!):"目标待核实"}</strong> · {p?new Date(p.due*1000).toLocaleString():'草稿'} · {p?status[state??'NotDue']??state:'未排程'} · {t.id.slice(0,8)}<p>{t.preview}</p>
 {a?<div>可能已经模拟送达，请先核对；重发可能产生重复。<button onClick={()=>confirm({t,kind:'received',attempt:a.id})}>已收到，移除</button><button onClick={()=>confirm({t,kind:'not_received',attempt:a.id})}>确认未收到，重新发送</button></div>:
 <div><button onClick={()=>edit(t,p)}>编辑</button><button onClick={()=>act('copy')}>复制为草稿</button>
 {p&&<button onClick={()=>run(()=>plansApi.pause(s.epoch,t,!p.paused))}>{p.paused?'恢复':'暂停'}</button>}
 {state==='QuotaReview'&&<button disabled={!report?.quota.usable||report.guard.exhausted} onClick={()=>act('resume_quota')}>额度已恢复，重新检查此任务</button>}
 {p&&!p.paused&&state!=='QuotaReview'&&state!=='Failed'&&state!=='ConfirmMissed'&&<button onClick={()=>confirm({t,kind:'now'})}>立即模拟发送</button>}
 {state==='Failed'&&<button onClick={()=>act('retry_failed')}>重试明确失败任务</button>}{state==='ConfirmMissed'&&<button onClick={()=>confirm({t,kind:'confirm_missed'})}>确认补发</button>}
 <button onClick={()=>confirm({t,kind:'remove'})}>取消并删除</button></div>}</li>})}</ul>
 {pending&&<div role="alert"><p>{pending.kind==='not_received'?'仅在能确认未收到时重发。':pending.kind==='remove'?'删除后无法恢复。':'将对这条模拟任务执行所选操作。'}</p><button onClick={()=>{const a=pending;confirm(null);run(()=>a.kind==='remove'?api.remove(s.epoch,a.t):fixture.action(s.epoch,a.t,{kind:a.kind,attempt:a.attempt}))}}>确认</button><button onClick={()=>confirm(null)}>返回</button></div>}</section>
}
