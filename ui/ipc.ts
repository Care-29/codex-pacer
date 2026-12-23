import {invoke} from '@tauri-apps/api/core';
export type Task = {quota_review:boolean;id:string;preview:string;target:string;version:number};
export type Attempt = {task:string;target:string;version:number;id:string};
export type Snapshot = {mode:'Standby'|'Unbound'|'Syncing'|'Ready';epoch:string;tasks:Task[];unresolved:Attempt[]};
export const powerApi={read:()=>invoke<{enabled:boolean;held:boolean;unavailable:boolean}>('idle_status'),set:(enabled:boolean)=>invoke<void>('set_idle',{enabled})};
export const api = {
  takePanelAction: () => invoke<0|1|2|5>('take_panel_action'),
  panelCheck: () => invoke<boolean>('panel_check'),
  pressAdd: () => invoke<void>('panel_press_add'),
  snapshot:()=>invoke<Snapshot>('get_snapshot'),
  body:(epoch:string,id:string)=>invoke<string>('get_body',{epoch,id}),
  create:(epoch:string,id:string,target:string,body:string)=>invoke<void>('create_task',{epoch,id,target,body}),
  edit:(epoch:string,t:Task,target:string,body:string)=>invoke<void>('edit_task',{epoch,id:t.id,version:t.version,target,body}),
  remove:(epoch:string,t:Task)=>invoke<void>('remove_task',{epoch,id:t.id,version:t.version}),
};
export type Plan = {id:string;target:string;version:number;due:number;kind:string;cycle:number|null;queued:boolean;paused:boolean;order:number};
export const plansApi={
  demo:()=>invoke<boolean>('demo_enabled'),
  list:(epoch:string)=>invoke<Plan[]>('get_plans',{epoch}),
  schedule:(epoch:string,t:Task,seconds:number)=>invoke<void>('schedule',{epoch,id:t.id,version:t.version,deadline:{kind:'after',seconds},queued:false}),
  pause:(epoch:string,t:Task,paused:boolean)=>invoke<void>('pause_plan',{epoch,id:t.id,version:t.version,paused}),
};
export const smokeApi={active:()=>invoke<boolean>('smoke_enabled'),finish:(ok:boolean,stage?:string)=>invoke<void>('finish_smoke',{ok,stage})};

export type UsageSample = {
  at:number; five:number; week:number; five_reset:number; week_reset:number;
};
export const usageApi = {
  read:(epoch:string)=>invoke<UsageSample>('read_cli_usage',{epoch}),
  testing:()=>invoke<boolean>('usage_test'),
  finish:(ok:boolean)=>invoke<void>('finish_usage_test',{ok}),
};
