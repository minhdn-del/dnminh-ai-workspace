export type Phase = 'active'|'finished'|'stopped'|'paused';
export type ActivityEvent = {
  type:string; text:string; state?:'started'|'ended'|'failed'; item?:string;
};
export type ActivityRow = {
  at:number; source:string; text:string; kind:'step'|'note'|'waiting'|'error'|'done';
  item?:string;
};
type Snapshot = {started:number; ended?:number; phase:Phase; rows:ActivityRow[]; trimmed:boolean};

// Ephemeral, scoped to the user message. Never serialize this into a prompt,
// checkpoint, persisted session or the final answer.
const history = new WeakMap<object, Timeline>();
export function progressOf(prompt:object){return history.get(prompt)}
export function startProgress(prompt:object){
  const feed=new Timeline();
  history.set(prompt,feed);
  return feed;
}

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
  add(source:string,text:string,kind:ActivityRow['kind']='step',item?:string){
    const {phase,rows,trimmed}=this.state;
    if(phase!=='active')return;
    const label=text.trim().replace(/[\u0000-\u0008\u000b-\u001f\u202a-\u202e\u2066-\u2069]/g,' ').slice(0,900);
    if(!label)return;
    const prev=rows[rows.length-1];
    if(prev&&prev.text===label&&prev.source===source&&prev.kind===kind&&prev.item===item)return;
    this.publish({...this.state,trimmed:trimmed||rows.length>=80,
      rows:[...rows.slice(-79),{at:Date.now(),text:label,source,kind,item}]});
  }
  event(source:string,event:ActivityEvent){
    if(this.state.phase!=='active')return;
    const {type,text,item,state}=event;
    if(type==='activity'){
      if(state==='started')return this.add(source,text,'step',item);
      const rows=this.state.rows.slice();
      const index=item?rows.findIndex(r=>r.item===item&&r.source===source):-1;
      const kind=state==='failed'?'error':'done';
      if(index<0)return this.add(source,text,kind);
      rows[index]={...rows[index],kind,item:undefined};
      this.publish({...this.state,rows});
    }else if(type==='commentary')this.add(source,text,'note');
    else if(type==='step'||type==='decision')this.add(source,text);
    else if(type==='approval')this.add(source,'Chờ bạn duyệt','waiting');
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
