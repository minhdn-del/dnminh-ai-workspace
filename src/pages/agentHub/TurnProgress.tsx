import {memo,useEffect,useLayoutEffect,useMemo,useState,useSyncExternalStore} from 'react';
import {Bot,Brain,Check,ChevronDown,ChevronRight,CircleCheck,CircleDashed,CircleDot,CirclePause,FilePenLine,FileSearch,FileText,Globe,
  Image as Picture,Info,ListChecks,LoaderCircle,MessageCircleQuestion,OctagonAlert,Plug,SquareTerminal,Wrench} from 'lucide-react';
import {changed,elapsed,limit,progressOf,stepsView,watchStepsView,type ActivityRow,type Step,type Timeline} from './activity';
import {plain} from './chatMarkdown';
import {stepFile} from './fileRef';
import {FileName} from './files';
import {Message} from './Message';
import {ownPlan,stages,summary} from './stages';
import type {RecordLine} from './hub';
import {diffType} from './messageParts';
import './activity.css';

function Duration({start,end}:{start:number;end?:number}){
  const [now,tick]=useState(Date.now);
  useEffect(()=>{
    if(end!==undefined)return;
    const id=window.setInterval(()=>tick(Date.now()),1000);
    return ()=>window.clearInterval(id);
  },[end]);
  return <span className="dn-duration">{elapsed((end??now)-start)}</span>;
}

const states={
  active:['Đang làm',LoaderCircle],finished:['Đã trả lời',CircleCheck],
  stopped:['Đã dừng',OctagonAlert],paused:['Tạm dừng',CirclePause],
} as const;
const tools={command:SquareTerminal,edit:FilePenLine,read:FileText,search:FileSearch,web:Globe,mcp:Plug,agent:Bot,image:Picture,tool:Wrench} as const;
const clock=(at:number)=>new Date(at).toLocaleTimeString('vi-VN',{hour12:false});

/** What a tool printed or changed. Long output shows its end, a long diff its start; the rest is one click away. */
function Output({text,diff,cap}:{text:string;diff:boolean;cap:number}){
  const lines=useMemo(()=>text.split('\n'),[text]);
  const [open,setOpen]=useState(false);
  const over=lines.length-cap;
  const shown=open||over<=0?lines:diff?lines.slice(0,cap):lines.slice(-cap);
  const more=over>0&&<button type="button" className="dn-more" aria-expanded={open} onClick={()=>setOpen(value=>!value)}>
    {open?'Thu gọn':diff?'Xem thêm '+over+' dòng':'Xem '+over+' dòng phía trên'}</button>;
  return <div className="dn-out" data-open={open}>
    {!diff&&more}
    <pre>{diff?shown.map((line,i)=><span key={i} className={'dn-line '+diffType(line)}>{line+'\n'}</span>):shown.join('\n')}</pre>
    {diff&&more}
  </div>;
}

/** What a step was: a command as it was typed, or a file that opens when its name is pressed. */
function Label({text}:{text:string}){
  if(text.startsWith('$ '))return <span className="dn-cmd">{text}</span>;
  const named=stepFile(text);
  return <span className="dn-title">{named?<>{named.verb} <FileName file={named.file}>{text.slice(named.verb.length+1)}</FileName></>:text}</span>;
}

/** How much of an entry is written out: with what came back, its own line with the rest one click away, or a line to glance at. */
type Mode='full'|'head'|'line';
/** `quietly` leaves out who did it: the group around the entry already says so. */
const Entry=memo(function Entry({row,live,mode,quietly=false}:{row:ActivityRow;live:boolean;mode:Mode;quietly?:boolean}){
  const [own,setOpen]=useState<boolean>();
  const open=!!own;
  const brief=mode==='line';
  const who=!quietly&&row.source&&<b className="dn-who">{row.source}</b>;
  if(row.kind==='note')return <li data-kind="note" title={clock(row.at)}><i className="dn-mark"><CircleDot/></i>
    <div className="dn-say">{who}{brief?<p>{plain(row.text,260)}</p>:<Message text={row.text}/>}</div></li>;
  if(row.kind==='think')return <li data-kind="think" title={clock(row.at)}><i className="dn-mark"><Brain/></i>
    <div className="dn-thought" data-open={open}>{who}
      <button type="button" aria-expanded={open} onClick={()=>setOpen(!open)}>Suy nghĩ{open?<ChevronDown/>:<ChevronRight/>}</button>
      {(open||mode==='full')&&<div className="dn-clip"><Message text={row.text}/></div>}</div></li>;
  if(row.kind==='plan'){
    const steps=row.steps||[];
    return <li data-kind="plan" title={clock(row.at)}><i className="dn-mark"><ListChecks/></i>
      <div className="dn-plan">{who}<strong>Kế hoạch</strong><small>{steps.filter(step=>step.status==='done').length}/{steps.length} bước</small>
        {!brief&&<ul>{steps.map((step,i)=><li key={i} data-status={step.status}>
          {step.status==='done'?<CircleCheck/>:step.status==='doing'?<CircleDot/>:<CircleDashed/>}<span>{step.text}</span></li>)}</ul>}
      </div></li>;
  }
  if(row.kind==='waiting')return <li data-kind="waiting" title={clock(row.at)}><i className="dn-mark"><MessageCircleQuestion/></i>
    <div className="dn-ask">{who}<strong>{row.text}</strong>{row.detail&&!brief&&!live&&<pre>{row.detail}</pre>}</div></li>;
  if(!row.tool){
    // A remark, not work: a retry, a warning, the answer to a question.
    const Icon=row.kind==='error'?OctagonAlert:row.kind==='done'?CircleCheck:Info;
    return <li data-kind={row.kind} title={clock(row.at)}><i className="dn-mark"><Icon/></i>
      <div className="dn-remark">{who}{row.kind==='error'&&<em>Lỗi · </em>}{row.text}
        {row.detail&&!brief&&<Output text={row.detail} diff={false} cap={8}/>}</div></li>;
  }
  const running=live&&row.kind==='step';
  const Icon=tools[row.tool as keyof typeof tools]||Wrench;
  const edit=row.tool==='edit';
  // What was read or found is the AI's material, not its result. It is listed, and shown on request.
  const quiet=row.tool==='read'||row.tool==='search';
  const lines=row.detail?row.detail.split('\n').length:0;
  const shown=own??(mode==='full'&&!quiet);
  const stat=edit?changed(row.detail):null;
  const took=row.end!==undefined?row.end-row.at:0;
  return <li data-kind={row.kind} data-tool={row.tool} data-running={running||undefined} title={clock(row.at)}>
    <i className="dn-mark">{running?<span className="dn-spinner"/>:<Icon/>}</i>
    <div className="dn-tool">
      <div className="dn-head">{who}
        <Label text={row.text}/>
        {stat&&(stat.added>0||stat.removed>0)&&<span className="dn-stat"><ins>+{stat.added}</ins><del>−{stat.removed}</del></span>}
        {row.kind==='error'&&<em>Lỗi</em>}
        {took>=2000&&<small>{elapsed(took)}</small>}
        {lines>0&&!brief&&(!running||quiet)&&<button type="button" className="dn-peek" aria-expanded={shown} onClick={()=>setOpen(!shown)}>
          {quiet?lines+' dòng':edit?'Thay đổi':'Kết quả'}{shown?<ChevronDown/>:<ChevronRight/>}</button>}
      </div>
      {row.detail&&!brief&&(running&&!quiet?!row.detail.startsWith('Tại '):shown)&&<Output text={row.detail} diff={edit} cap={quiet?400:edit?40:running?8:14}/>}
    </div>
  </li>;
});

/** What to say is going on when no entry says it. */
const nowText=(live:boolean,status:string,last:ActivityRow|undefined)=>
  live?status||(last?.kind==='step'&&last.tool?'':last?.kind==='waiting'?'':'Đang làm'):'';

const LATEST=4;
/** What the AI did after one thing it said: a line that opens into the steps. While it runs, the steps themselves. */
function Work({rows,source,live,full,listed}:{rows:ActivityRow[];source:string;live:boolean;full:boolean;listed:boolean}){
  const [own,choose]=useState<boolean>();
  const open=own??(full||listed);
  const running=live&&!open;
  const near=rows.length-LATEST;
  const current=(row:ActivityRow,i:number)=>i>=near||row.kind==='step';
  const folded=running?rows.filter((row,i)=>!current(row,i)):rows;
  const steps=running?rows.filter(current):open?rows:[];
  return <li data-kind="work" data-open={open||undefined}>
    {folded.length>0&&<button type="button" className="dn-sum" aria-expanded={open} onClick={()=>choose(!open)}>
      <Check aria-hidden="true"/>{source&&<b className="dn-who">{source}</b>}<span>{summary(folded)}</span><ChevronRight aria-hidden="true"/></button>}
    {steps.length>0&&<ol className="dn-steps">{steps.map(row=><Entry key={row.n} row={row} live={live} mode={full||own?'full':'head'} quietly={folded.length>0}/>)}</ol>}
  </li>;
}

function ActivityList({feed,follow,pinned}:{feed:Timeline;follow:()=>void;pinned:boolean}){
  const {phase,started,ended,rows,trimmed,status}=useSyncExternalStore(feed.subscribe,feed.snapshot);
  const full=useSyncExternalStore(watchStepsView,stepsView)==='full';
  // The choice made on this turn holds for this turn. The others follow the setting.
  const [own,choose]=useState<boolean>();
  const live=phase==='active';
  const open=own??(live||full);
  const last=rows[rows.length-1];
  const busy=nowText(live,status,last);
  const work=useMemo(()=>rows.filter(row=>row.tool),[rows]);
  const cut=useMemo(()=>{
    // While the turn runs its checklist sits above the message box.
    const all=stages(live&&pinned?rows.filter(row=>row.kind!=='plan'||row.source):rows);
    let at=all.length-1;
    while(at>=0&&all[at].kind!=='work')at--;
    return {all,latest:all[at]};
  },[rows,live,pinned]);
  useLayoutEffect(()=>{if(live)follow()},[rows,status,live,open,follow]);
  // An answer with nothing done on the way needs no line of its own.
  if(!live&&!rows.length)return null;
  const icons=[...new Set(work.map(row=>row.tool!))].slice(0,4);
  const [title,Icon]=states[phase];
  return <section className="dn-progress" data-state={phase} data-view={open?'open':'folded'} aria-label="Việc AI đã làm trong lượt này">
    <button type="button" className="dn-turn" aria-expanded={open} onClick={()=>choose(!open)}>
      {!live&&(phase==='finished'&&icons.length?<span className="dn-icons" aria-hidden="true">{icons.map(tool=>{
        const Tool=tools[tool as keyof typeof tools]||Wrench;
        return <i key={tool}><Tool/></i>;
      })}</span>:<Icon/>)}
      <span>{live?'Đang làm':phase==='finished'?(work.length?'Đã làm '+work.length+' bước trong':'Đã suy nghĩ trong'):title+(work.length?' sau '+work.length+' bước,':' sau')} <Duration start={started} end={ended}/></span>
      <ChevronRight aria-hidden="true"/>
    </button>
    {live&&<span className="dn-sr" role="status">{last?.source} {status||last?.text}</span>}
    {open?<ol className="dn-stages">
      {trimmed&&<li data-kind="info"><i className="dn-mark"><Info/></i><div className="dn-remark">Chỉ hiển thị {limit} mục gần nhất</div></li>}
      {cut.all.map(stage=>stage.kind==='row'?<Entry key={stage.n} row={stage.row} live={live} mode="full"/>
        :<Work key={stage.n} rows={stage.rows} source={stage.source} full={full} listed={!live}
          live={live&&(stage===cut.latest||stage.rows.some(row=>row.kind==='step'))}/>)}
    </ol>:live&&last&&<ol className="dn-stages"><Entry key={last.n} row={last} live mode="line"/></ol>}
    {busy&&<p className="dn-now"><span className="dn-spinner" aria-hidden="true"/>{busy}…</p>}
  </section>;
}

function Digest({feed,max}:{feed:Timeline;max:number}){
  const {phase,started,ended,rows,status}=useSyncExternalStore(feed.subscribe,feed.snapshot);
  const live=phase==='active';
  const [title,Icon]=states[phase];
  // The reasoning is for whoever opens the session; here it is what was done.
  const steps=rows.filter(row=>row.kind!=='think');
  const shown=steps.slice(-max);
  const busy=nowText(live,status,rows[rows.length-1]);
  const work=rows.filter(row=>row.tool).length;
  return <section className="dn-progress dn-digest" data-state={phase} data-view="brief" aria-label="Các bước gần nhất của lượt này">
    <p className="dn-digest-head"><Icon className={live?'dh-spin':''}/><strong>{title}</strong><Duration start={started} end={ended}/>
      {work>0&&<span className="dn-count">{work} việc</span>}
      <time dateTime={new Date(ended??started).toISOString()}>{clock(ended??started).slice(0,5)}</time></p>
    {steps.length>shown.length&&<p className="dn-earlier">{steps.length-shown.length} bước trước đó</p>}
    {shown.length>0&&<ol>{shown.map(row=><Entry key={row.n} row={row} live={live} mode="line"/>)}</ol>}
    {busy&&<p className="dn-now"><span className="dn-spinner" aria-hidden="true"/>{busy}…</p>}
  </section>;
}

/** The last steps of a turn, one line each: what a session is doing, without opening it. */
export const TurnDigest=memo(function TurnDigest({prompt,max=5}:{prompt:object;max?:number}){
  const feed=progressOf(prompt);
  return feed?<Digest key={feed.snapshot().started} feed={feed} max={max}/>:null;
});

/** `pinned`: the checklist of a running turn is shown by `PinnedPlan`, so it is left out here. */
export const TurnProgress=memo(function TurnProgress({prompt,follow,pinned=false}:{prompt:object;follow:()=>void;pinned?:boolean}){
  const feed=progressOf(prompt);
  return feed?<ActivityList key={feed.snapshot().started} feed={feed} follow={follow} pinned={pinned}/>:null;
});

const nothing=()=>()=>{};
/** The feeds of the message being worked on: its own, then one for every round of work handed out. */
function feedsOf(log:RecordLine[]){
  const feeds:Timeline[]=[];
  for(let i=log.length-1;i>=0;i--){
    const feed=progressOf(log[i]);
    if(feed)feeds.push(feed);
    if(feed&&log[i].type==='you')break;
  }
  return feeds;
}
/** The checklist of the turn that is running, right above the message box. It leaves when the turn ends. */
export function PinnedPlan({log,waiting,small}:{log:RecordLine[];waiting:boolean;small:boolean}){
  const feeds=useMemo(()=>feedsOf(log),[log]);
  const watch=useMemo(()=>feeds.length?(notify:()=>void)=>{
    const off=feeds.map(feed=>feed.subscribe(notify));
    return ()=>off.forEach(stop=>stop());
  }:nothing,[feeds]);
  const steps:Step[]|undefined=useSyncExternalStore(watch,()=>{
    for(const feed of feeds){const plan=ownPlan(feed.snapshot().rows);if(plan)return plan.steps}
  });
  const [own,choose]=useState<boolean>();
  if(!steps||steps.length<2)return null;
  const open=own??(!small&&!waiting&&window.innerHeight>=740);
  const done=steps.filter(step=>step.status==='done').length;
  const now=steps.find(step=>step.status==='doing')||steps.find(step=>step.status==='todo')||steps[steps.length-1];
  return <section className="dn-pin" aria-label="Các việc của lượt này">
    <button type="button" aria-expanded={open} onClick={()=>choose(!open)}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6.5" pathLength={100}/><circle cx="8" cy="8" r="6.5" pathLength={100} strokeDasharray={done/steps.length*100+' 100'}/></svg>
      <strong>{open?'Các việc của lượt này':now.text}</strong><small>xong {done}/{steps.length}</small><ChevronRight aria-hidden="true"/></button>
    {open&&<ol>{steps.map((step,i)=>{
      const state=step.status==='doing'&&waiting?'waiting':step.status;
      return <li key={i} data-status={state} aria-current={step.status==='doing'?'step':undefined}>
        <i aria-hidden="true">{state==='done'?<Check/>:state==='doing'?<span className="dn-spinner"/>:null}</i><span>{step.text}</span>
        {state==='waiting'&&<em>chờ bạn</em>}</li>;
    })}</ol>}
  </section>;
}
