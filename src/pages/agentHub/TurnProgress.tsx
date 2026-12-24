import {memo,useEffect,useLayoutEffect,useMemo,useState,useSyncExternalStore} from 'react';
import {Bot,Brain,ChevronDown,ChevronRight,CircleCheck,CircleDashed,CircleDot,CirclePause,FilePenLine,FileSearch,FileText,Globe,
  Image as Picture,Info,ListChecks,LoaderCircle,MessageCircleQuestion,OctagonAlert,Plug,SquareTerminal,Wrench} from 'lucide-react';
import {changed,elapsed,limit,progressOf,stepsView,watchStepsView,type ActivityRow,type Timeline} from './activity';
import {plain} from './chatMarkdown';
import {Message} from './Message';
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

const Entry=memo(function Entry({row,live,brief}:{row:ActivityRow;live:boolean;brief:boolean}){
  const [open,setOpen]=useState(false);
  const who=row.source&&<b className="dn-who">{row.source}</b>;
  if(row.kind==='note')return <li data-kind="note" title={clock(row.at)}><i className="dn-mark"><CircleDot/></i>
    <div className="dn-say">{who}{brief?<p>{plain(row.text,260)}</p>:<Message text={row.text}/>}</div></li>;
  if(row.kind==='think')return <li data-kind="think" title={clock(row.at)}><i className="dn-mark"><Brain/></i>
    <div className="dn-thought" data-open={open}>{who}
      <button type="button" aria-expanded={open} onClick={()=>setOpen(value=>!value)}>Suy nghĩ{open?<ChevronDown/>:<ChevronRight/>}</button>
      {!brief&&<div className="dn-clip"><Message text={row.text}/></div>}</div></li>;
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
  const stat=edit?changed(row.detail):null;
  const took=row.end!==undefined?row.end-row.at:0;
  return <li data-kind={row.kind} data-tool={row.tool} data-running={running||undefined} title={clock(row.at)}>
    <i className="dn-mark">{running?<LoaderCircle className="dh-spin"/>:<Icon/>}</i>
    <div className="dn-tool">
      <div className="dn-head">{who}
        <span className={row.text.startsWith('$ ')?'dn-cmd':'dn-title'}>{row.text}</span>
        {stat&&(stat.added>0||stat.removed>0)&&<span className="dn-stat"><ins>+{stat.added}</ins><del>−{stat.removed}</del></span>}
        {row.kind==='error'&&<em>Lỗi</em>}
        {took>=2000&&<small>{elapsed(took)}</small>}
        {quiet&&lines>0&&!brief&&<button type="button" className="dn-peek" aria-expanded={open} onClick={()=>setOpen(value=>!value)}>
          {lines} dòng{open?<ChevronDown/>:<ChevronRight/>}</button>}
      </div>
      {row.detail&&!brief&&(!quiet||open)&&<Output text={row.detail} diff={edit} cap={quiet?400:edit?40:running?10:14}/>}
    </div>
  </li>;
});

/** What to say is going on when no entry says it. */
const nowText=(live:boolean,status:string,last:ActivityRow|undefined)=>
  live?status||(last?.kind==='step'&&last.tool?'':last?.kind==='waiting'?'':'Đang làm'):'';

function ActivityList({feed,follow}:{feed:Timeline;follow:()=>void}){
  const {phase,started,ended,rows,trimmed,status}=useSyncExternalStore(feed.subscribe,feed.snapshot);
  const preferred=useSyncExternalStore(watchStepsView,stepsView);
  // The choice made on this turn holds for this turn. The others follow the setting.
  const [own,choose]=useState<boolean>();
  const full=own??preferred==='full';
  const live=phase==='active';
  const [title,Icon]=states[phase];
  const visible=full?rows:live?rows.slice(-3):[];
  const last=rows[rows.length-1];
  const busy=nowText(live,status,last);
  const work=rows.filter(row=>row.tool).length;
  useLayoutEffect(()=>{if(live)follow()},[rows,status,live,full,follow]);
  return <section className="dn-progress" data-state={phase} data-view={full?'full':'brief'} aria-label="Việc AI đã làm trong lượt này">
    <button type="button" className="dn-turn" aria-expanded={full} onClick={()=>choose(!full)}>
      <Icon className={live?'dh-spin':''}/>
      <strong>{title}</strong>
      <Duration start={started} end={ended}/>
      {work>0&&<span className="dn-count">{work} việc</span>}
      <span>{full?'Thu gọn':'Xem các bước'}</span>
      {full?<ChevronDown/>:<ChevronRight/>}
    </button>
    {live&&<span className="dn-sr" role="status">{last?.source} {status||last?.text}</span>}
    {visible.length>0&&<ol>
      {full&&trimmed&&<li data-kind="info"><i className="dn-mark"><Info/></i><div className="dn-remark">Chỉ hiển thị {limit} mục gần nhất</div></li>}
      {visible.map(row=><Entry key={row.n} row={row} live={live} brief={!full}/>)}
    </ol>}
    {busy&&<p className="dn-now"><LoaderCircle className="dh-spin"/>{busy}…</p>}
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
    {shown.length>0&&<ol>{shown.map(row=><Entry key={row.n} row={row} live={live} brief/>)}</ol>}
    {busy&&<p className="dn-now"><LoaderCircle className="dh-spin"/>{busy}…</p>}
  </section>;
}

/** The last steps of a turn, one line each: what a session is doing, without opening it. */
export const TurnDigest=memo(function TurnDigest({prompt,max=5}:{prompt:object;max?:number}){
  const feed=progressOf(prompt);
  return feed?<Digest key={feed.snapshot().started} feed={feed} max={max}/>:null;
});

export const TurnProgress=memo(function TurnProgress({prompt,follow}:{prompt:object;follow:()=>void}){
  const feed=progressOf(prompt);
  return feed?<ActivityList key={feed.snapshot().started} feed={feed} follow={follow}/>:null;
});
