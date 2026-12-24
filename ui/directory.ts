import {invoke} from '@tauri-apps/api/core';
export type Conversation={id:string;project_id:string;project:string;title:string;last_active:number;short_id:string};
export const listDirectory=(epoch:string)=>invoke<Conversation[]>('fixture_directory',{epoch});
export const name=(c:Conversation)=>c.project+' / '+c.title+' · '+c.short_id;
