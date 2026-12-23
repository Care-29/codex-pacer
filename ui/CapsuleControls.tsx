import {useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
export function CapsuleControls(){const [v,set]=useState<number|null>(null),[error,show]=useState('');
 const pull=()=>invoke<number>('capsule_prefs').then(set).catch(()=>show('浮窗设置暂不可用'));useEffect(()=>{void pull();const on=()=>void pull();window.addEventListener('focus',on);return ()=>window.removeEventListener('focus',on)},[]);
 const change=(n:number)=>{invoke('set_capsule_prefs',{value:n}).then(()=>set(n)).catch(()=>show('设置未保存'))};
 return <details id="capsule-settings"><summary>额度浮窗</summary><p>默认仅在目标应用或 Pacer 位于前台时显示。使用左侧三个点拖动；未知账号下不显示。</p>{v!==null&&<><label>显示模式 <select value={v&3} onChange={e=>change((v&~3)|Number(e.target.value))}><option value="0">极简</option><option value="1">标准</option><option value="2">详细 · 含重置倒计时</option></select></label>{([[4,'显示已用比例（规则仍按剩余）'],[8,'其他应用前台时也置顶'],[16,'隐藏浮窗']] as const).map(([bit,label])=><label key={bit}><input type="checkbox" checked={!!(v&bit)} onChange={()=>change(v^bit)}/>{label}</label>)}</>}<small role="status">{error}</small></details>
}
