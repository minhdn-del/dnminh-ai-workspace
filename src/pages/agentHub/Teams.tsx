import {useState} from 'react';
import { ArrowRight, ChevronRight, CircleCheck, Layers3, ListChecks, LoaderCircle } from 'lucide-react';
import {cancelTeam, patch, session, short, useBoard, zoom, keyOf, type Session} from './hub';
import {remaining} from './coordination';
import './teams.css';
import {Approval} from './Approval';
import {accessLabel} from './workspace';

/** Sessions the AI opened for the work it handed out, shown inside the chat that asked for them. */
export function TeamStatus({s}:{s:Session}) {
  const {sessions,accounts}=useBoard();
  if(!s.job)return null;
  const {id,owner}=s.job;
  const lead=session(owner);
  const rows=sessions.filter(r=>r.job?.id===id && r.id!==owner);
  return <div className="tm-status">
    {s.id===owner?<><div className="tm-line"><b><Layers3/>{s.step}</b>
      <button onClick={()=>cancelTeam(id)}>Dừng nhóm</button></div>
      {rows.filter(r=>r.ticket).map(r=><Approval key={r.ticket} s={r} who={r.title+' · '+r.key.toUpperCase()}/>)}
      {rows.length>0&&<div className="tm-track" aria-label="Tiến độ các phiên">
        {rows.map(r=><i key={r.id} className={r.ticket?'waiting':r.running?'working':r.step==='Đã trả lời'?'finished':''}/>)}
      </div>}
      {rows.map(r=>{
        const account=accounts.find(x=>keyOf(x)===r.key);
        const balance=account&&remaining(account);
        const effort=({xhigh:'rất cao',high:'cao',medium:'vừa',low:'thấp'} as Record<string,string>)[r.routedEffort||''];
        return <button key={r.id} onClick={()=>zoom(r.id)}>
          {r.running?<LoaderCircle className="dh-spin"/>:r.step==='Đã trả lời'?<CircleCheck/>:<ListChecks/>}
          <span className="tm-assignment">{r.title}<em>{[
            r.key.toUpperCase(),accessLabel(r.assigned||r.access),balance!=null?'Còn '+Math.round(balance)+'%':'',r.routedModel,
            effort?'Suy luận '+effort:''].filter(Boolean).join(' · ')}</em></span>
          <small>{r.step}</small><ChevronRight/>
        </button>
      })}</>:<button onClick={()=>zoom(owner)}><Layers3/>Về phiên chính · {lead?.key.toUpperCase()}<ChevronRight/></button>}
  </div>;
}

export function Overview({current,close}:{current:Session;close:()=>void}) {
  const {sessions}=useBoard();
  const sources=sessions.filter(s=>s.id!==current.id);
  const [ids,select]=useState<string[]>([]);
  const reports=sources.filter(s=>ids.includes(s.id) && !s.running && !s.job && s.log[s.log.length-1]?.type==='reply');
  return <div className="tm-form">
    <small>Chọn kết quả gửi về {current.title || current.key.toUpperCase()}. Bạn sẽ xem lại bản nháp trước khi gửi.</small>
    {sources.map(s=><label className="tm-report" key={s.id}>
      <input type="checkbox" checked={ids.includes(s.id)} disabled={s.running||!!s.job||s.log[s.log.length-1]?.type!=='reply'}
        onChange={e=>select(e.target.checked?[...ids,s.id]:ids.filter(k=>k!==s.id))}/>
      <span>{s.title||s.key.toUpperCase()}<small>{short(s.folder)} · {s.key.toUpperCase()}</small></span>
      <small>{s.accepted?'Đã nghiệm thu':s.step || 'Chưa có kết quả'}</small>
    </label>)}
    <footer><button onClick={close}>Hủy</button>
      <button className="primary" disabled={!reports.length||!!current.job||current.running} onClick={async()=>{

        const draft=reports.map(s=>[short(s.folder)+' · '+(s.title||s.key.toUpperCase()),s.log[s.log.length-1]!.text].join('\n')).join('\n\n');
        patch(current.id,{draft:[current.draft,'Tổng hợp các báo cáo sau:',draft].filter(Boolean).join('\n\n')});
        zoom(current.id);close();
      }}>Tạo bản nháp<ArrowRight/></button>
    </footer>
  </div>;
}
