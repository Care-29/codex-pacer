import {invoke} from '@tauri-apps/api/core';
import type {Key} from './fixture';
export type Level={window:'FiveHours'|'Week';id:number;threshold:number;action:'Notify'|'Alert'|'Countdown'|'Stop'};
export type Rule={revision:number;days:number;all_day:boolean;start:number;end:number;levels:Level[]};
export type Inputs={online:boolean;idle:boolean;fresh:boolean;five:number;week:number;reply:'Accepted'|'AcceptedStarted'|'AcceptedQueued'|'LostAck'|'Unknown'|'Rejected';countdown:number};
export type Overlap={first:number;second:number;day:number;start:number;end:number};
export type NativeResult='Asked'|'Ignored'|'NotStopped'|'Duplicate'|'Unavailable';
export type Settings={native:{ask_again:boolean;pending:{last_event:number;count:number;target:string}|null};last_block:string|null;version:number;rules:Rule[];inputs:Inputs;permission:number;notice:string|null};
export const guards={
 nativePref:(epoch:string,askAgain:boolean)=>invoke<void>("set_native_pref",{epoch,askAgain}),
 nativeStart:(epoch:string)=>invoke<NativeResult>("simulate_native_started",{epoch}),
 nativeAck:(epoch:string,seq:number)=>invoke<void>("acknowledge_native",{epoch,seq}),
 inspect:(epoch:string,rules:Rule[])=>invoke<Overlap|null>("inspect_rules",{epoch,rules}),
 refresh:(epoch:string)=>invoke<void>("refresh_quota",{epoch}),
 recovery:(epoch:string,manual:boolean)=>invoke<void>("quota_recovery",{epoch,manual}),
 read:(epoch:string)=>invoke<Settings>('fixture_settings',{epoch}),
 setInputs:(epoch:string,inputs:Inputs)=>invoke<void>('fixture_set_inputs',{epoch,inputs}),
 setRules:(epoch:string,version:number,rules:Rule[])=>invoke<number>('fixture_set_rules',{epoch,version,rules}),
 reply:(epoch:string,version:number,key:Key,choice:'Allow'|'Window'|'Snooze'|'Stop')=>invoke<void>('fixture_guard_reply',{epoch,version,key,choice}),
 notify:(epoch:string)=>invoke<void>('fixture_enable_notifications',{epoch})
};
