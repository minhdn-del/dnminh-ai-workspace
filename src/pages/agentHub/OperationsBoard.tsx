import {useEffect,useRef,useState,type ReactNode} from 'react';
import {ArrowUp, BookOpen, Check, ChevronRight, Clock3, Crown, FolderOpen, Gauge, Layers3, Pause, Play, Plus, RotateCcw, Search, Square, Trash2, X} from 'lucide-react';
import {acceptCard,advance,armQueue,folder as chooseFolder,pauseQueue,short,stopCard,useBoard,zoom,available,keyOf,identityChanged,changeView,archiveDone,archiveRows,reopenWorker} from './hub';
import {useOps,allowance,persist,signal,enqueue,editCard,removeCard,ready,dependencies,accountKey,usedBy,type Card} from './operations';
import {DirectorPanel} from './DirectorPanel';
import {metrics} from './teamwork';
import './operations.css';
import {Worktrees} from './Worktrees';

const columns=['Chờ làm','Đang làm','Cần xem','Đã xong'];
const stages=(t:Card)=>t.status==='pending'?0:t.status==='running'?1:t.status==='done'?3:2;
const date=(value:number)=>new Date(value).toLocaleString('vi-VN',{hour:'2-digit',minute:'2-digit',day:'2-digit',month:'2-digit'});
export function BoardBadge(){
 const op=useOps();
 const n=op.items.filter(t=>stages(t)===2).length;
 return n||op.armed?<small>{op.armed?'● ':''}{n||'Đang chạy'}</small>:null;
}
function Dialog({name,children,close}:{name:string;children:ReactNode;close:()=>void}){
 const ref=useRef<HTMLDialogElement>(null);
 useEffect(()=>{const d=ref.current!; d.showModal();return ()=>d.close()},[]);
 return <dialog ref={ref} aria-label={name} onCancel={close} className="dh-dialog op-dialog">
   <div className="dh-line"><h2>{name}</h2><button onClick={close} aria-label="Đóng"><X/></button></div>{children}
 </dialog>
}
export function Operations(){
 const b=useBoard(),op=useOps();
 const projects=[...new Set([...b.sessions.map(s=>s.folder),b.folder,...op.items.map(t=>t.folder),...Object.keys(op.notes)].filter(Boolean))];
 const [choice,select]=useState(b.focusProject||b.folder);
 const path=choice==='*'||projects.includes(choice)?choice:projects[0]||'';
 const all=path==='*';
 const [search,find]=useState('');
 const [popup,show]=useState('');
 const [goal,setGoal]=useState(''),[after,waitFor]=useState(''),[due,when]=useState(''),[priority,prioritize]=useState(false);
 const [note,setNote]=useState(''),[cap,setCap]=useState(''),[feedback,report]=useState('');
 const [caps,setCaps]=useState<Record<string,number>>({});
 const [extra,waitAlso]=useState<string[]>([]);
 const identities=b.accounts.filter((a,i,all)=>available(a)&&all.findIndex(x=>available(x)&&accountKey(x)===accountKey(a))===i);
 const [project,pick]=useState('');
 const rows=op.items.filter(t=>all||t.folder===path);
 const cards=rows.filter(t=>!search||[t.goal,t.result,t.feedback,t.folder].join(' ').toLowerCase().includes(search.trim().toLowerCase()));
 const leader=b.sessions.find(s=>s.folder===path&&s.director);
 const candidate=leader||b.sessions.find(s=>s.folder===path&&!s.branch&&!s.loading&&!s.paused&&!s.job&&!s.running&&b.accounts.some(a=>a.kind==='codex'&&keyOf(a)===s.key&&available(a)&&!identityChanged(s,a)));
 const account=b.accounts.find(a=>keyOf(a)===candidate?.key);
 const leaders=b.sessions.filter(s=>s.director&&(all||s.folder===path));
 const selected=op.items.find(t=>t.id===popup);
 const close=()=>show('');
 const newCard=(seed?:Card)=>{pick(seed?.folder||(all?projects[0]:path));setGoal(seed?.goal||'');waitFor('');waitAlso([]);when('');prioritize(false);show('new')};
 const used=allowance();
 const active=rows.filter(t=>t.status==='running').length;
 const left=rows.filter(t=>t.status==='pending').length;
 const launch=()=>{
   if(all&&!window.confirm('Chạy hàng đợi các dự án đã bật CEO, theo đúng quyền của từng phiên?'))return;
   armQueue(all?'*':leader!.id);
 };
 return <section className="ws-page ops">
   <header><div className="op-head"><span className="op-glyph"><Layers3/></span><div><h2>Điều phối</h2>
      <small>{leaders.length} CEO · {b.parallel} phiên song song theo tải máy</small></div></div>
      <div className="op-actions">
        <button onClick={()=>{setCap(String(op.limit||''));setCaps({...op.caps});show('budget')}}><Gauge/>{used}{op.limit?' / '+op.limit:''} lượt hôm nay</button>
        <button onClick={()=>show('metrics')}>Hiệu suất</button>
        <button disabled={all||!path} onClick={()=>{setNote(op.notes[path]||'');show('note')}}><BookOpen/>Ghi nhớ</button>
        <button className="primary" disabled={!path||!op.ready||!!op.error} onClick={()=>newCard()}><Plus/>Thêm việc</button>
      </div>
   </header>
   <div className="op-toolbar">
     {projects.length?<select aria-label="Dự án trên bảng" title={path} value={path} onChange={e=>select(e.target.value)}>
       {projects.length>1&&<option value="*">Tất cả dự án</option>}
       {projects.map(f=><option key={f} value={f}>{projects.some(v=>v!==f&&short(v)===short(f))?f:short(f)}</option>)}
     </select>:<button onClick={()=>void chooseFolder()}><FolderOpen/>Chọn dự án</button>}
     <label className="op-search"><Search/><input placeholder="Tìm việc…" aria-label="Tìm việc" value={search} onChange={e=>find(e.target.value)}/></label>
     <div className="op-actions">
       {candidate&&account&&<button className="op-ceo" disabled={candidate.running||!!candidate.job||!!op.armed} onClick={()=>show('ceo')}><Crown/>{leader?'CEO · '+leader.key.toUpperCase():'Thiết lập CEO'}</button>}
       {op.armed?<button className="op-run" onClick={()=>pauseQueue()}><Pause/>Tạm dừng</button>:<button className="op-run" disabled={!leaders.length||!left||!!op.error||!!active||leaders.some(s=>s.running||s.job||s.paused)} onClick={launch}><Play/>{all?'Chạy các dự án':'Chạy hàng đợi'}</button>}
     </div>
   </div>
   <div className="op-meta"><span>{op.error||op.notice||(!leaders.length?(candidate?'Bật CEO để tự chia việc và tổng hợp kết quả.':'Mở một phiên Codex trong dự án để điều phối.'):op.armed?'Đang tự điều phối · Duyệt kết quả để mở việc phụ thuộc.':'Bạn duyệt kết quả trước khi mở việc phụ thuộc.')}</span>
   {archiveRows().some(s=>s.folder===path)&&<button onClick={()=>void archiveDone(path)}>Cất phiên đã duyệt</button>}
   {!!op.archive?.length&&<button onClick={()=>show('archive')}>Phiên đã cất · {op.archive.length}</button>}
   <small>{op.error?'Chưa lưu':op.saving?'Đang lưu…':op.ready?'Lưu trên máy':'Đang mở…'}</small></div>
   <div className="op-grid">{columns.map((label,i)=>{
    const tasks=cards.filter(t=>stages(t)===i).sort((a,b)=>Number(!!b.priority)-Number(!!a.priority)||(i?b.at-a.at:a.at-b.at));
    return <section className={'op-col c'+i} key={i}><h3><i/>{label}<b>{tasks.length}</b></h3>
    {tasks.map(t=>{
      const s=b.sessions.find(s=>s.id===t.lead);
      const r=t.status==='running';
      const pending=dependencies(t).filter(id=>!rows.some(x=>x.folder===t.folder&&x.id===id&&x.status==='done'));
      const previous=rows.find(x=>x.id===pending[0]);
      return <button key={t.id} className="op-card" data-status={t.status} onClick={()=>{show(t.id);report('')}}>
       <small>{t.priority&&<ArrowUp/>}{all?short(t.folder):t.lead&&s?'CEO · '+s.key.toUpperCase():'Việc '+(rows.indexOf(t)+1)}<time>{date(t.at)}</time></small>
       <strong>{t.goal}</strong>
       {r&&b.sessions.filter(x=>x.job&&x.job.owner===t.lead&&x.id!==t.lead).map(x=><span className="op-member" key={x.id}>{x.running?'● ':x.step==='Đã trả lời'?'✓ ':'· '}{x.title}</span>)}
       {t.result&&<p>{t.result}</p>}
       <em>{r?s?.ticket?'Cần cấp quyền':s?.step||'CEO đang nhận việc':t.status==='pending'?(t.due&&t.due>Date.now()?<><Clock3/>{date(t.due)}</>:ready(t,rows)?t.feedback?'Chờ sửa':'Sẵn sàng':pending.length>1?'Chờ duyệt '+pending.length+' việc':'Chờ '+(previous?.goal.slice(0,30)||'việc trước')):t.status==='blocked'?'Bị ngắt · Xem lại':t.status==='review'?'Chờ bạn duyệt':'Đã duyệt'}<ChevronRight/></em>
      </button>
    })}
    {!tasks.length&&<div className="op-empty">{search?'Không có kết quả':i===0?<button disabled={!path} onClick={()=>newCard()}><Plus/>Thêm việc</button>:['','Chưa có việc đang chạy','Chưa cần bạn xử lý','Kết quả đã duyệt'][i]}</div>}
    </section>})}</div>
    {popup==='ceo'&&candidate&&account&&<Dialog name="CEO · Tự điều phối" close={close}><DirectorPanel s={candidate} a={account} close={()=>{close();changeView('board')}}/></Dialog>}
    {popup==='archive'&&<Dialog name="Phiên đã cất" close={close}><div className="tm-form">
      <small>Hàng đợi tự cất các phiên con đã duyệt khi sắp đầy 12 chỗ. Mở lại ở chế độ chỉ đọc.</small>
      {op.archive?.map(r=><button key={r.id} onClick={()=>{close();reopenWorker(r.id)}}>{short(r.folder)} · {r.key.toUpperCase()} · {r.title}<ChevronRight/></button>)}
    </div></Dialog>}
    {popup==='new'&&<Dialog name="Giao việc" close={close}><form className="tm-form" onSubmit={e=>{
     e.preventDefault();if(enqueue(project,goal,after||undefined,due?new Date(due).getTime():undefined,priority,extra)){close();if(!all)select(project);find('');advance()}
    }}>
     <div className="tm-target">
       <select aria-label="Dự án nhận việc" value={project} title={project} onChange={e=>{pick(e.target.value);waitFor('');waitAlso([])}}>{[...new Set([project,...projects].filter(Boolean))].map(f=><option key={f} value={f}>{f}</option>)}</select>
       <Worktrees path={project} apply={repo=>{pick(repo.root);waitFor('');waitAlso([])}} purpose="Chọn cho công việc"/>
     </div>
     {project&&!b.sessions.some(s=>s.folder===project&&s.director)&&<small>Việc sẽ chờ đến khi bạn bật CEO trong đúng thư mục này.</small>}
     <textarea autoFocus aria-label="Nội dung việc" placeholder="Bạn muốn đạt kết quả gì?" maxLength={6000} value={goal} onChange={e=>setGoal(e.target.value)}/>
     <label>Điều kiện bắt đầu<select aria-label="Việc cần xong trước" value={after} onChange={e=>{waitFor(e.target.value);waitAlso([])}}><option value="">Không cần chờ việc khác</option>
      {op.items.filter(t=>t.folder===project).map(t=><option key={t.id} value={t.id}>Sau khi duyệt · {t.goal.slice(0,68)}</option>)}</select></label>
     {after&&op.items.some(t=>t.folder===project&&t.id!==after)&&<details className="op-more">
       <summary>Chờ thêm kết quả · {1+extra.length}/8</summary>
       {op.items.filter(t=>t.folder===project&&t.id!==after).map(t=><label key={t.id} className="op-verify"><input type="checkbox" checked={extra.includes(t.id)} disabled={!extra.includes(t.id)&&extra.length>=7} onChange={e=>waitAlso(e.target.checked?[...extra,t.id]:extra.filter(v=>v!==t.id))}/>{t.goal.slice(0,68)}</label>)}
     </details>}
     <label>Hẹn giờ nếu cần<input type="datetime-local" value={due} aria-label="Giờ bắt đầu" onChange={e=>when(e.target.value)}/></label>
     <label className="op-verify"><input type="checkbox" checked={priority} onChange={e=>prioritize(e.target.checked)}/>Ưu tiên làm trước</label>
     <small>{op.armed?'Việc đủ điều kiện sẽ tự chạy nếu dự án đang được điều phối.':'Bấm Chạy hàng đợi khi đã sẵn sàng.'} {due&&'Cần giữ ứng dụng mở.'}</small>
     <footer><button type="button" onClick={close}>Hủy</button><button type="submit" className="primary" disabled={!goal.trim()}>Thêm vào bảng</button></footer>
    </form></Dialog>}
    {popup==='metrics'&&<Dialog name="Hiệu suất theo công việc" close={close}><div className="tm-form">
      <small>480 lượt gần nhất trong 90 ngày trên máy. Tỷ lệ ghi nhận nhóm hoàn thành đến bước chờ duyệt. CEO ưu tiên tỷ lệ cao rồi thời gian ngắn khi có ít nhất 3 lượt so sánh cùng loại.</small>
      {!metrics(op.measures||[]).size&&<p>Chưa có lượt tự điều phối.</p>}
      {[...metrics(op.measures||[])].map(([key,v])=><div key={key} className="op-limit op-measure">
        <span><b>{v.slot.toUpperCase()} · {v.kind}</b><small>{v.model}</small></span>
        <span><b>{v.ok}/{v.n} · {Math.max(1,Math.round(v.ms/v.n/1000))} giây/lượt</b>
        <small>{v.measured?Math.round(v.tokens/v.measured).toLocaleString('vi-VN')+' token/lượt có số liệu':'Chưa có số token'}{v.n<3?' · Ít mẫu':''}</small></span>
      </div>)}
    </div></Dialog>}
    {popup==='note'&&<Dialog name={'Ghi nhớ · '+short(path)} close={close}><div className="tm-form">
      <small>CEO chỉ dùng nội dung này nếu bạn bật Dùng ghi nhớ dự án. Không ghi mật khẩu hay mã truy cập.</small>
      <textarea aria-label="Ghi nhớ dự án" maxLength={3000} value={note} placeholder="Mục tiêu, quy ước, quyết định cần giữ…" onChange={e=>setNote(e.target.value)}/>
      {rows.filter(t=>t.status==='done').sort((a,b)=>b.at-a.at).slice(0,3).map(t=><details key={t.id}><summary>{t.goal.slice(0,80)}</summary><pre>{t.result?.slice(0,600)}</pre></details>)}
      <footer><button onClick={close}>Hủy</button><button className="primary" onClick={()=>{persist({notes:{...op.notes,[path]:note.trim()}});close()}}>Lưu ghi nhớ</button></footer>
    </div></Dialog>}
    {popup==='budget'&&<Dialog name="Lượt AI mỗi ngày" close={close}><div className="tm-form">
      <small>Đếm mỗi lần Workspace gọi AI, gồm lập kế hoạch, thực hiện, soát và tổng hợp. Đây là giới hạn riêng trên máy. Hạn mức dịch vụ nằm ở thẻ Hạn mức.</small>
      <label>Giới hạn mỗi ngày<input aria-label="Giới hạn mỗi ngày" type="number" min={1} max={100000} value={cap} placeholder="Để trống nếu không giới hạn" onChange={e=>setCap(e.target.value)}/></label>
      {!!identities.length&&<div className="op-limits"><b>Theo tài khoản</b><small>Các phiên cùng dịch vụ và email dùng chung số lượt.</small>
        {identities.map(a=>{
          const k=accountKey(a),name=b.accounts.filter(x=>accountKey(x)===k).map(x=>keyOf(x).toUpperCase()).join(' + ');
          return <label className="op-limit" key={k}><span><b>{name} · {usedBy(a)} lượt</b><small>{a.email||a.kind}</small></span>
            <input aria-label={'Giới hạn '+name} type="number" min={1} max={100000} placeholder="Tự do" value={caps[k]||''} onChange={e=>setCaps({...caps,[k]:Number(e.target.value)})}/></label>
        })}
      </div>}
      <footer><button onClick={close}>Hủy</button><button className="primary" disabled={!!cap&&(!Number.isInteger(+cap)||+cap<1||+cap>100000)||Object.values(caps).some(n=>!Number.isInteger(n)||n<0||n>100000)} onClick={()=>{persist({limit:Number(cap),caps,reviewBudget:false});close()}}>Lưu giới hạn</button></footer>
    </div></Dialog>}
    {selected&&<Dialog name={columns[stages(selected)]+' · '+short(selected.folder)} close={close}><div className="tm-form">
      <b>{selected.goal}</b>
      {dependencies(selected).map(id=>{
        const item=op.items.find(t=>t.id===id&&t.folder===selected.folder);
        return item?<button key={id} className="op-link" onClick={()=>{report('');show(id)}}>{item.status==='done'?<Check/>:<Clock3/>}{item.goal.slice(0,60)}<ChevronRight/></button>:null;
      })}
      {selected.result&&<pre>{selected.result}</pre>}
      {selected.recovery&&<details><summary>Điểm lưu gần nhất · Chưa nghiệm thu</summary><pre>{selected.recovery.point}</pre></details>}
      {selected.usage&&<small>{selected.usage}</small>}
      {selected.transfers?.map((t,i)=><details key={t.batch+'-'+i}>
       <summary>Đổi nhóm · {t.keep.map(k=>k.toUpperCase()).join(', ')} · {new Date(t.at).toLocaleString('vi-VN')}</summary>
       {t.parts.map(p=><details key={p.id}><summary>{p.from.toUpperCase()} · {p.title} · {p.state==='writing'?'Chưa xác nhận ghi':p.state==='received'?'Đã nhận':p.state==='reading'?'Đang đọc':'Chờ làm'}</summary>
         <pre>{p.point}</pre></details>)}
      </details>)}
      {selected.reports?.map((r,i)=><details key={i}><summary>{r.key.toUpperCase()} · {r.name}</summary><pre>{r.text}</pre></details>)}
      {selected.history?.map((r,i)=><details key={i}><summary>Kết quả lần {i+1}</summary><pre>{r}</pre></details>)}
      {selected.lead&&b.sessions.some(s=>s.id===selected.lead)&&<button onClick={()=>zoom(selected.lead!)}><Crown/>Mở phiên CEO</button>}
      {stages(selected)===2&&<textarea value={feedback} aria-label="Yêu cầu sửa" maxLength={600} placeholder="Muốn giao lại? Nhập yêu cầu điều chỉnh tại đây." onChange={e=>report(e.target.value)}/>}
      <footer>
       {selected.status!=='running'&&<button aria-label="Xóa việc" onClick={()=>{if(window.confirm('Xóa việc này và kết quả trên bảng?')){if(!removeCard(selected.id))signal({notice:'Còn việc phụ thuộc. Hãy xử lý việc đó trước.'});close();advance()}}}><Trash2/></button>}
       {selected.status==='running'?<button onClick={()=>{stopCard(selected);close()}}><Square/>Dừng nhóm</button>:<button onClick={()=>newCard(selected)}>Dùng lại</button>}
       {stages(selected)===2&&<button disabled={selected.status==='review'&&!feedback.trim()} onClick={()=>{
         editCard(selected.id,{status:'pending',feedback:feedback.trim(),history:[...selected.history||[],selected.result||''].slice(-5),result:'',due:undefined});close();advance()
       }}><RotateCcw/>Giao lại</button>}
       {selected.status==='review'&&<button className="primary" disabled={op.saving||!!op.error} onClick={async()=>{if(await acceptCard(selected))show(id=>id===selected.id?'':id)}}><Check/>Duyệt kết quả</button>}
      </footer>
    </div></Dialog>}
 </section>;
}
