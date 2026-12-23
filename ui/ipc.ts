import {invoke} from '@tauri-apps/api/core';
export type Task = {id:string;target:string;version:number};
export type Attempt = {task:string;target:string;version:number;id:string};
export type Snapshot = {mode:'Standby'|'Unbound'|'Syncing'|'Ready';epoch:string;tasks:Task[];unresolved:Attempt[]};
export const api = {
  snapshot:()=>invoke<Snapshot>('get_snapshot'),
  body:(epoch:string,id:string)=>invoke<string>('get_body',{epoch,id}),
  create:(epoch:string,id:string,target:string,body:string)=>invoke<void>('create_task',{epoch,id,target,body}),
  edit:(epoch:string,t:Task,target:string,body:string)=>invoke<void>('edit_task',{epoch,id:t.id,version:t.version,target,body}),
  remove:(epoch:string,t:Task)=>invoke<void>('remove_task',{epoch,id:t.id,version:t.version}),
};
