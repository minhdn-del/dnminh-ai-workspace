export type Phase = 'active'|'finished'|'stopped'|'paused';
/** One answer the AI offers when it asks the user a question. */
export type Option = {label:string; detail?:string};
/** One line of the AI's plan and how far it is. */
export type Step = {text:string; status:'done'|'doing'|'todo'};
export type ActivityEvent = {
  /** `output` carries what a running command has printed so far. */
  type:string; text:string; state?:'started'|'output'|'ended'|'failed'|'stopped'; item?:string; detail?:string;
  /** What sort of work an activity is: command, edit, read, search, web, mcp, agent, image or tool. */
  kind?:string;
  /** Where a command ran. */
  dir?:string;
  /** With a plan: every step. */
  steps?:Step[];
  /** Present when the AI is asking a question rather than asking for a permission. */
  options?:Option[];
  /** With a note: it was already on screen while it was being written. */
  seen?:boolean;
};
/**
 * One entry of what the AI did in a turn, in the order it happened.
 * `step` with a `tool` is work still running, `done` and `error` are how it ended.
 * `note` is what the AI said along the way, `think` its reasoning, `plan` its checklist,
 * `info` a remark of the Workspace itself, `waiting` a question to the user.
 */
export type ActivityRow = {
  /** Its number in the turn. It stays the same while the entry is updated or moved. */
  n:number;
  at:number; end?:number; source:string; text:string;
  kind:'step'|'note'|'info'|'think'|'waiting'|'error'|'done'|'plan';
  tool?:string; item?:string; detail?:string; steps?:Step[];
  /** Where a command ran. */
  dir?:string;
  /** Already read while it was being written, so it takes its place without coming in again. */
  seen?:boolean;
  /** A helper the AI opened by itself, what it is doing now, how many steps it took and whether it was cut short. */
  helper?:string; now?:string; did?:number; cut?:boolean;
};
export type Snapshot = {started:number; ended?:number; phase:Phase; rows:ActivityRow[]; trimmed:boolean;
  /** What is going on right now, when no row says it: connecting, thinking. */
  status:string};

// Scoped to the user message. It shows what the tool really did:
// the command, the file, the query. It is never written into a prompt.
const history = new WeakMap<object, Timeline>();
export function progressOf(prompt:object){return history.get(prompt)}
export function startProgress(prompt:object,saved?:Snapshot){
  const feed=new Timeline(saved);
  history.set(prompt,feed);
  return feed;
}

export const limit=500;
const TITLE=1200,TEXT=20_000,DETAIL=20_000;
const tidy=(value:string)=>value.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u202a-\u202e\u2066-\u2069]/g,' ');
/** The latest rows of a long turn. A helper stays however long ago it was opened: it may still be at work. */
export const latest=(rows:ActivityRow[],most:number)=>rows.length<=most?rows:[...rows.slice(0,-most).filter(row=>row.helper),...rows.slice(-most)];
/** The end of a long output, where the result usually is. */
const tail=(value:string|undefined)=>value?.trim()?tidy(value.trim().slice(-DETAIL)):undefined;

export class Timeline {
  private state:Snapshot;
  private listeners=new Set<()=>void>();
  private serial=0;
  constructor(saved?:Snapshot){
    this.state=saved?{...saved,status:'',phase:saved.phase==='active'?'stopped':saved.phase,
        // A turn the app closed on ended when its last step did; without this its duration would grow for ever.
        ended:saved.ended??Math.max(saved.started,...saved.rows.map(row=>row.end??row.at))}
      :{started:Date.now(),phase:'active',rows:[],trimmed:false,status:''};
    for(const row of this.state.rows)this.serial=Math.max(this.serial,row.n+1);
  }
  snapshot=()=>this.state;
  subscribe=(notify:()=>void)=>{
    this.listeners.add(notify);
    return ()=>{this.listeners.delete(notify)};
  };
  private publish(next:Snapshot){
    this.state=next;
    this.listeners.forEach(fn=>fn());
  }
  private push(row:Omit<ActivityRow,'n'>,rows=this.state.rows){
    this.publish({...this.state,status:'',trimmed:this.state.trimmed||rows.length>=limit,rows:[...latest(rows,limit-1),{...row,n:this.serial++}]});
  }
  add(source:string,text:string,kind:ActivityRow['kind']='step',item?:string,detail?:string,tool?:string,seen?:boolean,dir?:string){
    const {phase,rows}=this.state;
    if(phase!=='active')return;
    const label=tidy(text.trim()).slice(0,kind==='note'||kind==='think'?TEXT:TITLE);
    if(!label)return;
    const prev=rows[rows.length-1];
    if(prev&&prev.text===label&&prev.source===source&&prev.kind===kind&&prev.item===item)return;
    this.push({at:Date.now(),text:label,source,kind,item,detail:tail(detail),tool:tool||undefined,...(seen?{seen}:{}),...(dir?{dir}:{})});
  }
  /** What is happening this moment. It is replaced by the next thing that happens. */
  status(text:string){
    if(this.state.phase==='active'&&text.trim()!==this.state.status)this.publish({...this.state,status:tidy(text.trim()).slice(0,200)});
  }
  event(source:string,event:ActivityEvent){
    if(this.state.phase!=='active')return;
    const {type,text,item,state,detail}=event;
    if(type==='activity'){
      if(state==='started')return this.add(source,text,'step',item,detail,event.kind||'tool',false,event.dir);
      const rows=this.state.rows.slice();
      const index=item?rows.findIndex(r=>r.item===item&&r.source===source):-1;
      if(state==='output'){
        // The command is still running: only what it printed changes.
        const shown=tail(detail);
        if(index<0||!shown||shown===rows[index].detail)return;
        rows[index]={...rows[index],detail:shown};
        return this.publish({...this.state,rows});
      }
      const kind=state==='failed'?'error':'done';
      if(index<0)return this.add(source,text,kind,undefined,detail,event.kind||'tool',false,event.dir);
      rows[index]={...rows[index],kind,item:undefined,end:Date.now(),detail:tail(detail)??rows[index].detail};
      this.publish({...this.state,rows});
    }else if(type==='helper'&&item)this.helper(source,item,event);
    else if(type==='plan'){
      const steps=(event.steps||[]).slice(0,60).map(step=>({text:tidy(String(step.text||'')).slice(0,400),status:step.status}));
      if(!steps.length)return this.add(source,text);
      // One checklist per AI. An update replaces it and brings it down to where the work is.
      const old=this.state.rows.findIndex(r=>r.kind==='plan'&&r.source===source);
      if(old>=0&&JSON.stringify(this.state.rows[old].steps)===JSON.stringify(steps))return;
      const rows=old<0?this.state.rows:this.state.rows.filter((_,i)=>i!==old);
      this.push({at:Date.now(),source,kind:'plan',text:tidy(text.trim()).slice(0,TITLE)||'Kế hoạch',steps},rows);
    }else if(type==='commentary')this.add(source,text,'note',undefined,undefined,undefined,event.seen);
    else if(type==='thinking')this.add(source,text,'think');
    else if(type==='status')this.status(text);
    else if(type==='step')this.add(source,text);
    else if(type==='decision'){
      // The answer is written on the question it belongs to.
      const rows=this.state.rows.slice();
      let index=-1;
      for(let i=rows.length-1;i>=0;i--)if(rows[i].kind==='waiting'&&rows[i].source===source){index=i;break}
      if(index<0||!text.trim())return this.add(source,text);
      rows[index]={...rows[index],kind:'info',text:tidy(text.trim()).slice(0,TITLE),end:Date.now()};
      this.publish({...this.state,rows});
    }
    else if(type==='approval')this.add(source,event.options?'Chờ bạn trả lời':'Chờ bạn duyệt','waiting',undefined,text);
  }
  private helper(source:string,item:string,{state,text,detail}:ActivityEvent){
    const at=this.state.rows.findIndex(row=>row.helper===item&&row.source===source),old=this.state.rows[at];
    if(!old){
      if(state==='started')this.push({at:Date.now(),source,kind:'step',tool:'agent',helper:item,text:tidy((HELPER+(text.trim()&&' · '+text.trim()))).slice(0,TITLE)});
      return;
    }
    const rows=this.state.rows.slice();
    rows[at]=state==='started'?{...old,kind:'step',end:undefined,now:undefined,cut:undefined}
      :state==='output'?{...old,now:tidy(text.trim()).slice(0,300),did:(old.did||0)+1}
      :{...old,kind:state==='failed'?'error':'done',cut:state==='stopped'||undefined,now:undefined,end:Date.now(),detail:tail(detail)??old.detail};
    this.publish({...this.state,rows});
  }
  finish(phase:Exclude<Phase,'active'>){
    if(this.state.phase==='active')this.publish({...this.state,status:'',phase,ended:Date.now()});
  }
}

const HELPER='Phiên con';
/** A helper an AI opened by itself, as the panel lists it. */
export type Helper={id:string; name:string; state:'working'|'done'|'failed'|'stopped'; now?:string; did:number; at:number; end?:number; report?:string};
/** Counts up whenever something about a turn's helpers changed. */
export const helperMoves=(turn:Snapshot)=>turn.rows.reduce((sum,row)=>row.helper&&!row.source?sum+1+(row.did||0)+(row.end?1:0):sum,turn.phase==='active'?0:1);
/** Every helper the AI opened in this session, those at work first, then the latest. */
export function helpersOf(log:object[]):Helper[]{
  const all=log.flatMap(line=>{
    const turn=progressOf(line)?.snapshot();
    return (turn?.rows||[]).filter(row=>row.helper&&!row.source).map((row):Helper=>({
      id:row.helper!,name:row.text.startsWith(HELPER+' · ')?row.text.slice(HELPER.length+3):row.text,
      state:row.kind==='step'?(turn!.phase==='active'?'working':'stopped'):row.kind==='error'?'failed':row.cut?'stopped':'done',
      now:row.now,did:row.did||0,at:row.at,end:row.end,report:row.kind==='step'?undefined:row.detail}));
  }).reverse();
  return [...all.filter(helper=>helper.state==='working'),...all.filter(helper=>helper.state!=='working')];
}

export function elapsed(ms:number){
  const seconds=Math.max(0,Math.floor(ms/1000));
  const min=Math.floor(seconds/60);
  return min ? min+' phút '+seconds%60+' giây' : seconds+' giây';
}

/** Lines added and removed by an edit, counted from its diff. */
export function changed(detail:string|undefined){
  let added=0,removed=0;
  for(const line of (detail||'').split('\n')){
    if(line.startsWith('+')&&!line.startsWith('+++'))added++;
    else if(line.startsWith('-')&&!line.startsWith('---'))removed++;
  }
  return {added,removed};
}

// Whether every step is written out, or each stretch of work is one line that opens. One choice for every session.
const VIEW='dnminh.agentHub.steps.v1';
type StepsView='full'|'brief';
let view:StepsView=(()=>{try{return localStorage.getItem(VIEW)==='full'?'full':'brief'}catch{return 'brief'}})();
const watchers=new Set<()=>void>();
export const stepsView=()=>view;
export function watchStepsView(notify:()=>void){
  watchers.add(notify);
  return ()=>{watchers.delete(notify)};
}
export function setStepsView(next:StepsView){
  if(next===view)return;
  view=next;
  try{localStorage.setItem(VIEW,next)}catch{/* The choice still holds until the app closes. */}
  watchers.forEach(fn=>fn());
}
