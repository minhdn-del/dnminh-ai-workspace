import {useEffect, useRef, useState} from 'react';
import { ArrowRight, Check, ChevronRight, CircleCheck, FolderOpen, Layers3, ListChecks, LoaderCircle, Plus, Sparkles, X } from 'lucide-react';
import {beginTeam, cancelTeam, stop, folder, hub, patch, session, short, useBoard, zoom, keyOf, kindOfKey, nameOf, maxSessions, type Identity, type Session} from './hub';
import {candidates, planJson, readPlan, remaining, type Work} from './coordination';
import './teams.css';
import {Worktrees} from './Worktrees';
import {activeControls} from './operations';
import {effectiveAccess} from './control';
import {accessDetail, accessLabel, accessLevels, maxTasks, signature, type Access} from './workspace';

const starters:Work[]=[
  {title:'Phân tích',task:'Khảo sát hiện trạng, tìm nguyên nhân và hướng xử lý ngắn nhất.'},
  {title:'Kiểm tra rủi ro',task:'Tìm trường hợp bị bỏ sót và bằng chứng có thể làm thay đổi kết luận.'},
  {title:'Trải nghiệm',task:'Xem từ góc độ người sử dụng. Nêu điểm khó hiểu và cách đơn giản hóa.'},
  {title:'Kiểm thử',task:'Đề xuất và chạy các bước kiểm thử có thể xác nhận kết quả.'},
];
export const identityLabel=(a:Identity)=>[keyOf(a).toUpperCase(),nameOf(a.kind),a.email,a.space,remaining(a)===null?'':'Còn '+remaining(a)+'%'].filter(Boolean).join(' · ');
/**
 * Hand out work yourself. This is a shortcut, not the only way: typing
 * "chia việc này cho các tài khoản khác" in any chat lets the AI do the same.
 */
export function TeamForm({close,initial,onAccounts}:{close:()=>void;initial:string;onAccounts:()=>void}){
  const {accounts,sessions,folder:current,refreshing}=useBoard();
  const options=candidates(accounts,sessions);
  const policy=activeControls();
  const [selected,choose]=useState(initial || current);
  const [goal,setGoal]=useState('');
  const [access,setAccess]=useState<Access>(effectiveAccess(policy.defaultAccess,policy));
  const [rows,setRows]=useState(starters.slice(0,2));
  const [name,rename]=useState('');
  const [picked,pick]=useState<string[]>(()=>options.map(signature));
  const [problem,warn]=useState('');
  const [busy,setBusy]=useState('');
  const [confirm,review]=useState(false);
  const active=useRef('');
  function cancel(){
    const id=active.current;
    active.current='';
    if(id) void hub({action:'stop',id}).catch(()=>{});
  }
  useEffect(()=>()=>cancel(),[]);
  const ordered=[...new Set([selected,initial,current,...sessions.map(s=>s.folder)].filter(Boolean))];
  const path=selected||current;
  const chosen=Array.from({length:rows.length+1},(_,i)=>picked[i] ? options.find(a=>signature(a)===picked[i]) : options[i%options.length]);
  const missing=chosen.some(a=>!a);
  const noRoom=sessions.length+1>maxSessions;
  function setRole(index:number,who:string){
    const next=picked.slice();next[index]=who;pick(next);warn('');
  }
  const select=(index:number)=>(
    <select aria-label={index?'Tài khoản phần '+index:'Tài khoản tổng hợp'} value={chosen[index] ? signature(chosen[index]!) : ''}
      onChange={e=>setRole(index,e.target.value)}>
      {!chosen[index]&&<option value="">Chọn lại tài khoản</option>}
      {options.map(a=><option key={keyOf(a)} value={signature(a)}>{identityLabel(a)}</option>)}
    </select>
  );
  function edit(i:number,change:Partial<Work>){setRows(rows.map((w,n)=>i===n?{...w,...change}:w));}
  async function propose(){
    const a=chosen[0];
    if(!a||active.current||!goal.trim())return;
    const id=crypto.randomUUID();active.current=id;setBusy(id);warn('');
    try{
      const res=await hub<{text:string}>({action:'run',id,kind:a.kind,slot:a.slot,email:a.email,space:a.space,
        folder:path||await hub<string>({action:'chatFolder'}),access:'read',network:false,auto:false,ephemeral:true,purpose:'plan',text:[
          'Hãy chia mục tiêu sau thành '+rows.length+' phần việc có thể giao cho các phiên AI khác chạy song song.',
          'Trả về đúng một đối tượng JSON dạng {"title":"tên ngắn của nhóm","tasks":[{"title":"tên ngắn","task":"chỉ dẫn đầy đủ, tự đứng được một mình"}]} và không thêm chữ nào khác.',
          'Mục tiêu:\n'+goal.trim(),
        ].join('\n\n')});
      if(active.current===id){
        const plan=readPlan(res.text,maxTasks);
        setRows(plan);
        const title=planJson(res.text).title;
        if(typeof title==='string') rename(title.trim().slice(0,48));
      }
    } catch {
      if(active.current===id) warn('Chưa lấy được gợi ý. Bạn vẫn có thể dùng hoặc sửa các phần việc bên dưới.');
    } finally {active.current='';setBusy('');}
  }
  if(!options.length)return <div className="tm-empty"><Layers3/><p>{refreshing?'Đang kiểm tra tài khoản…':'Cần ít nhất một tài khoản Codex hoặc Claude đã đăng nhập.'}</p>
    <button className="primary" onClick={onAccounts}>Xem tài khoản</button></div>;
  const invalid=!goal.trim()||noRoom||missing||rows.some(row=>!row.task.trim());
  if(confirm) return <div className="tm-form">
    <div className="tm-summary"><FolderOpen/>{path||'Chưa chọn thư mục'}</div>
    <strong>{goal}</strong>
    {rows.map((row,i)=><div key={i} className="tm-confirm">
      <b>{row.title}</b><em>{accessLabel(access,chosen[i+1]?.kind)}</em>
      <div>{row.task}</div><small>{chosen[i+1] ? identityLabel(chosen[i+1]!) : 'Hãy chọn lại tài khoản'}</small>
    </div>)}
    <div><b>Phiên chính</b> · {chosen[0] && identityLabel(chosen[0])}</div>
    <small>Các phần việc chạy song song. Khi xong, kết quả được gửi cho AI ở phiên chính. AI tự đánh giá, có thể giao thêm việc rồi trả lời bạn.</small>
    {problem&&<p role="alert">{problem}</p>}
    <footer><button onClick={()=>{review(false);warn('')}}>Quay lại</button>
      <button className="primary" disabled={invalid} onClick={()=>{
        if(access==='full'&&!window.confirm('Chạy cả nhóm với toàn quyền? Các phiên sẽ chạy lệnh và sửa tệp mà không hỏi lại.'))return;
        const error=beginTeam(path,goal.trim(),chosen[0]!,rows.map((row,i)=>({...row,account:chosen[i+1]!})),access,name);
        if(error)warn(error);else close();
      }}><Check/>Bắt đầu nhóm</button></footer>
  </div>;
  return <div className="tm-form">
    <fieldset disabled={!!busy}>
    <div className="tm-target"><FolderOpen/>
      <select aria-label="Thư mục giao việc" value={path} onChange={e=>choose(e.target.value)}>
        {!path&&<option value="">Chọn thư mục</option>}
        {ordered.map(p=><option key={p} value={p}>{p}</option>)}
      </select>
      <button className="outlined" onClick={async()=>{const p=await folder(undefined,true);if(p)choose(p)}}>Chọn thư mục</button>
      <Worktrees path={path} disabled={!!busy} apply={repo=>choose(repo.root)} purpose="Dùng cho nhóm này"/>
    </div>
    <textarea rows={3} placeholder="Bạn muốn nhóm hoàn thành việc gì?" aria-label="Mục tiêu của nhóm" value={goal} onChange={e=>{rename('');setGoal(e.target.value)}} />
    {name && <input value={name} aria-label="Tên phiên chính" maxLength={48} onChange={e=>rename(e.target.value)}/>}
    <div className="tm-line"><b>Quyền của nhóm</b>
      <select aria-label="Quyền của nhóm" title={accessDetail(access)} value={access} onChange={e=>setAccess(e.target.value as Access)}>
        {accessLevels.map(level=><option key={level} value={level} disabled={effectiveAccess(level,policy)!==level}>{accessLabel(level)}</option>)}
      </select>
    </div>
    <div className="tm-line"><b>Phân công</b>
      <button title="Dùng một lượt của tài khoản ở phiên chính" disabled={!goal.trim()||missing} onClick={propose}>
        {busy?<LoaderCircle className="dh-spin"/>:<Sparkles/>}{busy?'Đang chia việc…':'AI chia việc · 1 lượt'}</button>
    </div>
    {rows.map((row,i)=><div key={i} className="tm-task">
      <div className="tm-line"><input aria-label={'Tên phần '+(i+1)} maxLength={48} value={row.title} onChange={e=>edit(i,{title:e.target.value})}/>
        {select(i+1)}
        <button disabled={rows.length<=1} aria-label={'Bỏ phần '+(i+1)} onClick={()=>{
          setRows(rows.filter((_,n)=>n!==i));pick(chosen.filter((_,n)=>n!==i+1).map(a=>a?signature(a):''))
        }}><X/></button></div>
      <textarea aria-label={'Phần việc '+(i+1)} rows={2} value={row.task} onChange={e=>edit(i,{task:e.target.value})}/>
    </div>)}
    {rows.length<maxTasks && <button onClick={()=>setRows([...rows,{...(starters[rows.length]||{title:'Phần '+(rows.length+1),task:''})}])}><Plus/>Thêm phần việc</button>}
    <div className="tm-line"><b>Phiên chính</b>{select(0)}</div>
    </fieldset>
    <small>Không cần dùng mẫu này để chia việc. Trong bất kỳ phiên chat nào, bạn chỉ cần nhắn và AI tự quyết định giao cho tài khoản nào.</small>
    {noRoom&&<p role="alert">Đang mở đủ {maxSessions} phiên. Hãy đóng hoặc lưu bớt phiên đã xong.</p>}
    {problem&&<p role="alert">{problem}</p>}
    <footer><small>{rows.length} phần việc song song + phiên chính</small>
      {busy?<button className="outlined" onClick={cancel}>Dừng chia việc</button>:<button className="primary" disabled={invalid} onClick={()=>review(true)}>Xem trước<ArrowRight/></button>}</footer>
  </div>;
}

export function TeamStatus({s}:{s:Session}) {
  const {sessions,accounts}=useBoard();
  if(!s.job)return null;
  const {id,owner}=s.job;
  const lead=session(owner);
  const rows=sessions.filter(r=>r.job?.id===id && r.id!==owner);
  return <div className="tm-status">
    {s.id===owner?<><div className="tm-line"><b><Layers3/>{s.step}</b>
      <button onClick={()=>cancelTeam(id)}>Dừng nhóm</button></div>
      {rows.filter(r=>r.ticket).map(r=><div className="dh-approval" key={'approval-'+r.id}>
        <b>{r.title} · {r.key.toUpperCase()} {r.tool?'xin dùng '+r.tool:'xin phép thực hiện'}</b>
        <pre>{r.request||'Công cụ không gửi kèm mô tả.'}</pre>
        <button onClick={()=>void stop(r,'deny')}>Từ chối</button>
        <button onClick={()=>void stop(r,'once')}>Cho phép một lần</button>
        <button onClick={()=>void stop(r,'always')}>{kindOfKey(r.key)==='claude'&&r.tool?'Luôn cho phép '+r.tool:'Không hỏi lại trong lượt này'}</button>
      </div>)}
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
            r.key.toUpperCase(),accessLabel(r.access,kindOfKey(r.key)),balance!=null?'Còn '+Math.round(balance)+'%':'',r.routedModel,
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
