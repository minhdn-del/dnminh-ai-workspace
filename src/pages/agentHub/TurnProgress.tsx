import {memo,useEffect,useLayoutEffect,useState,useSyncExternalStore} from 'react';
import {ChevronDown,ChevronRight,CircleCheck,CirclePause,LoaderCircle,OctagonAlert} from 'lucide-react';
import {elapsed,limit,progressOf,type Timeline} from './activity';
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

function ActivityList({feed,follow}:{feed:Timeline;follow:()=>void}){
  const {phase,started,ended,rows,trimmed}=useSyncExternalStore(feed.subscribe,feed.snapshot);
  const [expanded,toggle]=useState(false);
  const live=phase==='active';
  const [title,Icon]=states[phase];
  const preview=live?rows.slice(-4):[];
  const visible=expanded?rows:preview;
  const last=rows[rows.length-1];
  useLayoutEffect(()=>{if(!expanded)follow()},[rows,phase,expanded,follow]);
  return <section className="dn-progress" data-state={phase} aria-label="Tiến độ lượt này">
    <button type="button" aria-expanded={expanded} onClick={()=>toggle(value=>!value)}>
      <Icon className={live?'dh-spin':''}/>
      <strong>{title}</strong>
      <Duration start={started} end={ended}/>
      <span>{expanded?'Thu gọn':'Xem các bước'}</span>
      {expanded?<ChevronDown/>:<ChevronRight/>}
    </button>
    {live&&<span className="dn-sr" role="status">{last?.source} {last?.text}</span>}
    {visible.length>0&&<ol>
      {expanded&&trimmed&&<li>Chỉ hiển thị {limit} cập nhật gần nhất</li>}
      {visible.map((row,i)=><li key={rows.length-visible.length+i} data-kind={row.kind}>
        <time>{new Date(row.at).toLocaleTimeString('vi-VN',{hour12:false})}</time>
        <div>{row.source&&<b>{row.source}</b>}
          {row.kind==='error'&&<em>Lỗi · </em>}{row.text}
          {row.detail&&(expanded?<details><summary>Chi tiết</summary><pre>{row.detail}</pre></details>:null)}
        </div>
      </li>)}
    </ol>}
  </section>;
}

export const TurnProgress=memo(function TurnProgress({prompt,follow}:{prompt:object;follow:()=>void}){
  const feed=progressOf(prompt);
  return feed?<ActivityList key={feed.snapshot().started} feed={feed} follow={follow}/>:null;
});
