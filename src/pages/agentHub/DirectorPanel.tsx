import { useEffect, useState } from 'react';
import { ArrowRight, Crown, FolderOpen, ShieldCheck, Trash2 } from 'lucide-react';
import { available, clearPoint, keyOf, nameOf, resumePoint, setDirector, useBoard, type Identity, type Session } from './hub';
import { candidates, remaining } from './coordination';
import { low, signature } from './director';
import { getPoint } from './recovery';

export function DirectorPanel({s,a,close}:{s:Session;a:Identity;close:()=>void}){
  const {accounts,sessions,parallel}=useBoard();
  const pool=[a,...candidates(accounts,sessions).filter(b=>b.email?.toLowerCase()!==a.email?.toLowerCase())];
  const [allowed,allow]=useState(()=>s.director?.allowed||pool.filter(b=>a===b||b.slot!=='desktop'&&(remaining(b)??0)>10).map(signature));
  const [limit,change]=useState(s.director?.limit||3);
  const [write,enable]=useState(!!s.director?.write);
  const [handoff,transfer]=useState(!!s.director?.handoff);
  const [verify,review]=useState(s.director?.verify??false);
  const [memory,remember]=useState(!!s.director?.memory);
  const claude=accounts.find(b=>b.kind==='claude'&&available(b)&&b.email);
  const agy=accounts.find(b=>b.kind==='agy'&&available(b));
  const [partner,collaborate]=useState(s.director?.claude);
  const [advisor,advise]=useState(!!s.director?.advisor);
  return <div className="tm-form ceo-form">
    <div className="tm-summary"><FolderOpen/>{s.folder}</div>
    <p>Gửi mục tiêu ngay trong ô chat. CEO tự đặt tên, mở phiên con và tổng hợp tại đây. Bạn có thể yêu cầu đổi tên phiên cùng thư mục.</p>
    <div className="tm-line"><b>Tài khoản được nhận việc</b><small>Chọn tài khoản tin cậy</small></div>
    <div className="ceo-pool">{pool.map(b=>{
      const token=signature(b);
      return <label key={keyOf(b)} className="ceo-account">
        <input type="checkbox" checked={allowed.includes(token)} disabled={b===a||(remaining(b)??0)<=5}
          onChange={e=>allow(e.target.checked?[...allowed,token]:allowed.filter(t=>t!==token))}/>
        <span><b>{b.slot.toUpperCase()}{b===a?' · CEO':''}</b> {b.email}{b.space?' · '+b.space:''}</span>
        <small>{remaining(b)===null?'Chưa rõ':'Còn '+remaining(b)+'%'}</small>
      </label>})}</div>
    <div className="tm-line"><b>Số phiên con tối đa mỗi lần</b>
      <select aria-label="Giới hạn phiên con" value={limit} onChange={e=>change(Number(e.target.value))}>
        {[1,2,3,4].map(n=><option key={n} value={n} disabled={write&&n<2}>{n} phiên</option>)}
      </select>
    </div>
    <div className="op-options">
      <label><input type="checkbox" checked={handoff} onChange={e=>transfer(e.target.checked)}/><span>Chuyển tiếp khi còn 5%<small>Lưu việc, chuyển một lần sang tài khoản đã chọn còn trên 10%. Gửi kèm trích đoạn công việc.</small></span></label>
      <label><input type="checkbox" checked={memory} onChange={e=>remember(e.target.checked)}/><span>Dùng ghi nhớ dự án<small>Chia sẻ ghi chú và 3 kết quả đã duyệt gần nhất với nhóm.</small></span></label>
      <label><input type="checkbox" checked={!!claude&&partner===signature(claude)} disabled={!claude} onChange={e=>collaborate(e.target.checked&&claude?signature(claude):undefined)}/><span>Claude soát độc lập<small>{claude?claude.email:'Cần đăng nhập Claude Code'}</small></span></label>
      <label><input type="checkbox" checked={!!agy&&advisor} disabled={!agy} onChange={e=>advise(e.target.checked)}/><span>Antigravity tư vấn<small>{agy?'Nếu còn chỗ, gửi mục tiêu để tư vấn trong thư mục tạm. Chế độ lập kế hoạch không cách ly hệ thống.':'Cần kết nối Antigravity'}</small></span></label>
    </div>
    <label className="ceo-account"><input type="checkbox" checked={write} onChange={e=>{enable(e.target.checked);if(e.target.checked&&limit<2)change(2)}}/>
      <span>Cho phép một phiên sửa tệp, sau đó soát riêng</span></label>
    {write&&<label className="op-verify"><input type="checkbox" checked={verify} onChange={e=>review(e.target.checked)}/> Tự giao sửa và soát lại một lần nếu có lỗi cụ thể</label>}
    <small><ShieldCheck/> {write?'Chỉ sửa khi bạn giao việc thực hiện.':'Mọi phiên chỉ đọc.'} Tối đa {Math.min(limit,parallel)} phiên chạy cùng lúc. Dùng thêm lượt cho từng phần và tổng hợp. Tự tắt khi mở lại.</small>
    {low(a)&&<p role="alert">Tài khoản này sắp hết hạn mức. Hãy chọn tài khoản khác.</p>}
    <footer>{s.director?<button onClick={()=>{setDirector(s.id);close()}}>Tắt CEO</button>:<button onClick={close}>Hủy</button>}
      <button className="primary" disabled={low(a)||!available(a)||!allowed.includes(signature(a))||s.running||!!s.job}
        onClick={()=>{setDirector(s.id,{limit,write,allowed,handoff,memory,verify:write&&verify,claude:claude&&signature(claude)===partner?partner:undefined,advisor:!!agy&&advisor});close()}}><Crown/>{s.director?'Lưu thay đổi':'Bật CEO'}</button>
    </footer>
  </div>;
}
export function RecoveryPanel({s,close}:{s:Session;close:()=>void}){
  const {accounts,sessions}=useBoard();
  const pool=candidates(accounts,sessions).filter(a=>(remaining(a)??0)>5);
  const [token,pick]=useState(()=>pool.length?signature(pool[0]):'');
  const dest=pool.find(a=>signature(a)===token);
  const [draft,edit]=useState(s.temporary||'');
  const [error,fail]=useState(false);
  useEffect(()=>{
    let done=false;
    if(!s.temporary)void getPoint(s).then(v=>{if(!done)edit(v)}).catch(()=>{if(!done)fail(true)});
    return ()=>{done=true};
  },[s]);
  return <div className="tm-form ceo-form">
    <div className="tm-summary"><FolderOpen/>{s.folder}</div>
    <small>{s.temporary?'Chỉ còn trong cửa sổ này':'Đã lưu trên máy'} · {new Date(s.paused!).toLocaleString('vi-VN')}</small>
    {error?<p role="alert">Không mở được điểm lưu. Hãy kiểm tra tài khoản gốc và lịch sử phiên.</p>:
      <textarea className="ceo-preview" aria-label="Nội dung tiếp tục" value={draft} onChange={e=>edit(e.target.value)}/>}
    <label>Chọn tài khoản tiếp tục</label>
    <select value={token} aria-label="Tài khoản tiếp tục" onChange={e=>pick(e.target.value)}>
      {!dest&&<option value="">Chọn tài khoản còn hạn mức</option>}
      {pool.map(a=><option key={a.slot} value={signature(a)}>{nameOf(a.kind)} {a.slot.toUpperCase()} · {a.email} {a.space} · Còn {remaining(a)}%</option>)}
    </select>
    <small>Kiểm tra nội dung và quyền truy cập dự án trước khi gửi. Bản nháp mới chỉ đọc, không chuyển lịch sử đăng nhập hay quyền sửa.</small>
    <footer><button onClick={()=>{if(window.confirm('Xóa điểm lưu của phiên này khỏi máy?')){clearPoint(s.id);close()}}}><Trash2/>Xóa điểm lưu</button>
      <button className="primary" disabled={!dest||!draft.trim()||!!s.job||s.running}
        onClick={()=>{if(dest){resumePoint(s.id,dest,draft);close()}}}>Mở bản nháp<ArrowRight/></button></footer>
  </div>
}
