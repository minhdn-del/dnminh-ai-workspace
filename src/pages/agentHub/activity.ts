export type Phase = 'active'|'finished'|'stopped'|'paused';
/** One answer the AI offers when it asks the user a question. */
export type Option = {label:string; detail?:string};
export type ActivityEvent = {
  type:string; text:string; state?:'started'|'ended'|'failed'; item?:string; detail?:string;
  /** Present when the AI is asking a question rather than asking for a permission. */
  options?:Option[];
};
export type ActivityRow = {
  at:number; source:string; text:string; kind:'step'|'note'|'think'|'waiting'|'error'|'done';
  item?:string; detail?:string;
};
type Snapshot = {started:number; ended?:number; phase:Phase; rows:ActivityRow[]; trimmed:boolean};

// Ephemeral, scoped to the user message. It shows what the tool really did:
// the command, the file, the query. It is never written into a prompt.
const history = new WeakMap<object, Timeline>();
export function progressOf(prompt:object){return history.get(prompt)}
export function startProgress(prompt:object){
  const feed=new Timeline();
  history.set(prompt,feed);
  return feed;
}

export const limit=200;
export class Timeline {
  private state:Snapshot={started:Date.now(),phase:'active',rows:[],trimmed:false};
  private listeners=new Set<()=>void>();
  snapshot=()=>this.state;
  subscribe=(notify:()=>void)=>{
    this.listeners.add(notify);
    return ()=>{this.listeners.delete(notify)};
  };
  private publish(next:Snapshot){
    this.state=next;
    this.listeners.forEach(fn=>fn());
  }
  add(source:string,text:string,kind:ActivityRow['kind']='step',item?:string,detail?:string){
    const {phase,rows,trimmed}=this.state;
    if(phase!=='active')return;
    const tidy=(value:string,max:number)=>value.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u202a-\u202e\u2066-\u2069]/g,' ').slice(0,max);
    const label=tidy(text.trim(),1200);
    if(!label)return;
    const extra=detail?.trim()?tidy(detail.trim().slice(-8000),8000):undefined;
    const prev=rows[rows.length-1];
    if(prev&&prev.text===label&&prev.source===source&&prev.kind===kind&&prev.item===item)return;
    this.publish({...this.state,trimmed:trimmed||rows.length>=limit,
      rows:[...rows.slice(1-limit),{at:Date.now(),text:label,source,kind,item,detail:extra}]});
  }
  event(source:string,event:ActivityEvent){
    if(this.state.phase!=='active')return;
    const {type,text,item,state,detail}=event;
    if(type==='activity'){
      if(state==='started')return this.add(source,text,'step',item,detail);
      const rows=this.state.rows.slice();
      const index=item?rows.findIndex(r=>r.item===item&&r.source===source):-1;
      const kind=state==='failed'?'error':'done';
      if(index<0)return this.add(source,text,kind,undefined,detail);
      rows[index]={...rows[index],kind,item:undefined,detail:detail?.trim()?detail.trim().slice(-8000):rows[index].detail};
      this.publish({...this.state,rows});
    }else if(type==='commentary')this.add(source,text,'note',undefined,text.trim().length>1200?text:undefined);
    else if(type==='thinking')this.add(source,text,'think');
    else if(type==='step'||type==='decision')this.add(source,text);
    else if(type==='approval')this.add(source,event.options?'Chờ bạn trả lời':'Chờ bạn duyệt','waiting',undefined,text);
  }
  finish(phase:Exclude<Phase,'active'>){
    if(this.state.phase==='active')this.publish({...this.state,phase,ended:Date.now()});
  }
}

export function elapsed(ms:number){
  const seconds=Math.max(0,Math.floor(ms/1000));
  const min=Math.floor(seconds/60);
  return min ? min+' phút '+seconds%60+' giây' : seconds+' giây';
}
