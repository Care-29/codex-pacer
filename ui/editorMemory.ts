// One in-memory buffer, owned by a verified connection generation. Never write
// unsaved message bodies to localStorage, logs, or a later account's buffer.
export type Draft={id:string|null;version:number|null;body:string;target:string;project:string;kind:string;sec:string;date:string;queued:boolean;quotaReview:boolean};
export const empty=():Draft=>({id:null,version:null,body:'',target:'',project:'',kind:'after',sec:'900',date:'',queued:false,quotaReview:false});
export class DraftBuffer{
 private key='';private d=empty();
 enter(k:string){if(k!==this.key){this.key=k;this.d=empty()}return {...this.d}}
 put(k:string,d:Draft){if(k===this.key)this.d={...d}}
 drop(){this.key='';this.d=empty()}
}
export const editorMemory=new DraftBuffer();
