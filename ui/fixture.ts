import {invoke} from '@tauri-apps/api/core';
import type {Task} from './ipc';
export type When={kind:'draft'|'keep'|'five'|'week'}|{kind:'after';seconds:number}|{kind:'at';at:number};
export type Key={rule:number;window:'FiveHours'|'Week';cycle:number;threshold:number};
export type Guard={current_rule:number|null;blocking_keys:Key[];active:Key[];notify:Key[];deadline:number|null;pause_new:boolean;stopped:boolean;stale:boolean;exhausted:boolean};
export type Quota={sampled_at:number|null;usable:boolean;manual_recovery:boolean;needs_manual:boolean;next_check:number;five:number|null;week:number|null;five_reset:number|null;week_reset:number|null};
export type Report={affected_targets:number;receipts:{id:string;execution:'Started'|'NotStarted'|'Unknown'}[];quota:Quota;now:number;five_reset:number;week_reset:number;rows:{id:string;state:string;causes:string[];blocking_keys:Key[];recovery_estimate:number|null}[];guard:Guard;submitted:string|null;delivered:string[]};
export const fixture={
 report:(epoch:string)=>invoke<Report|null>('fixture_report',{epoch}),
 save:(epoch:string,id:string,version:number|null,target:string,body:string,when:When,queued:boolean,quotaReview?:boolean,reviewedReset?:number)=>invoke<void>('save_editor',{epoch,quotaReview,reviewedReset,editor:{id,version,target,body,when,queued}}),
 action:(epoch:string,t:Task,action:{kind:string;new_id?:string;attempt?:string})=>invoke<void>('task_action',{epoch,id:t.id,version:t.version,action})
};
