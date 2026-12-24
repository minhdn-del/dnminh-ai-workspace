import { useEffect, useState } from 'react';
import { Activity, BookOpen, CalendarClock, ChevronRight, Cpu, DatabaseBackup, Folder, Gauge, LockKeyhole, Pause, Plug, Store, Trash2 } from 'lucide-react';
import { available, changeReminder, changeView, connections, pauseAutomation, stoppingReminder, sampleResources, short, useBoard, zoom, type Resources } from './hub';
import { accessLabel } from './workspace';
import { allowance, backupOps, clean, persist, recoverOps, useOps } from './operations';
import { approvalTarget, controls, workerLimit, type Controls, type SharedNote } from './control';
import { Business } from './Business';
import './control.css';

const when=(n:number)=>new Date(n).toLocaleString('vi-VN',{day:'2-digit',month:'2-digit',year:'numeric',hour:'2-digit',minute:'2-digit'});
const gb=(n:number)=>(n/1073741824).toLocaleString('vi-VN',{maximumFractionDigits:1});
const tabs=[['live','Tổng quan',Activity],['policy','Tài nguyên và quyền',Gauge],['notes','Ghi nhớ',BookOpen],['business','Mộc Sinh',Store]] as const;

function SystemLoad(){
  const {parallel}=useBoard();
  const policy=controls(useOps().controls);
  const [machine,set]=useState<Resources>();
  useEffect(()=>{
    let active=true, pending=false;
    async function update(){
      if(pending||document.hidden)return;
      pending=true;
      try{const value=await sampleResources();if(active)set(value)}
      catch{if(active)set(undefined)}
      finally{pending=false}
    }
    void update();
    const timer=window.setInterval(update,6000);
    document.addEventListener('visibilitychange',update);
    return ()=>{active=false;clearInterval(timer);document.removeEventListener('visibilitychange',update)};
  },[]);
  return <div className="cr-machine"><Cpu/>
    <span>{workerLimit(parallel,policy)} phiên con tối đa cùng lúc</span>
    {machine&&<><span>CPU {machine.cpu===null?'đang đo':Math.round(machine.cpu)+'%'}</span>
      <span>RAM trống {gb(machine.available)} / {gb(machine.total)} GB</span></>}
  </div>;
}
function Live(){
  const b=useBoard(), op=useOps();
  const alarms=op.alarms||[];
  const active=alarms.filter(x=>x.active).length;
  const rows=[...b.sessions].sort((a,b)=>Number(!!b.ticket)-Number(!!a.ticket)||Number(b.running)-Number(a.running)||(b.updated||0)-(a.updated||0));
  const cards=op.items.filter(t=>t.status!=='done');
  const pending=cards.filter(t=>t.status==='pending').length;
  const attention=cards.filter(t=>t.status==='blocked'||t.status==='review').length;
  const samples=(op.measures||[]).filter(s=>new Date(s.at).toDateString()===new Date().toDateString()&&s.tokens!==undefined);
  return <>
    <div className="cr-stats">
      <div><span>Đang chạy</span><strong>{rows.filter(s=>s.running).length}</strong><small>{rows.filter(s=>s.ticket).length} chờ cấp quyền</small></div>
      <div><span>Tài khoản sẵn sàng</span><strong>{b.accounts.filter(available).length}</strong><small>trong {b.accounts.length} hồ sơ CLI</small></div>
      <div><span>Lượt AI hôm nay</span><strong>{allowance()}{op.limit?' / '+op.limit:''}</strong><small>{samples.length?samples.reduce((n,s)=>n+(s.tokens||0),0).toLocaleString('vi-VN')+' token đã đo ở phiên con':'Chưa có số token phiên con'}</small></div>
      <button onClick={()=>changeView('board')}><span>Cần xem trên bảng</span><strong>{attention}</strong><small>{pending} việc đang chờ <ChevronRight/></small></button>
    </div>
    <div className="cr-split">
      <section className="cr-panel"><h3><Activity/> Phiên làm việc</h3>
        {!rows.length&&<p>Chọn Mở phiên để bắt đầu.</p>}
        {rows.map(s=><button key={s.id} className="cr-row" onClick={()=>zoom(approvalTarget(b.sessions,s))}>
          <i className={s.ticket?'wait':s.running?'on':''}/>
          <span><b>{s.title||s.key.toUpperCase()}</b>
            <small>{[s.key.toUpperCase(),short(s.folder),s.routedModel||s.model,
              s.assigned&&s.branch?'AI giao: '+accessLabel(s.assigned):s.access==='full'?'Toàn quyền':''].filter(Boolean).join(' · ')}</small></span>
          <em>{s.question?'Chờ trả lời':s.ticket?'Chờ duyệt':s.step||'Sẵn sàng'}</em><ChevronRight/>
        </button>)}
      </section>
      <div className="cr-stack">
        <section className="cr-panel"><h3><CalendarClock/> Lịch và hàng đợi</h3>
          <p>{op.armed?'Đang nhận việc':'Hàng đợi nghỉ'} · {active} lịch đang bật</p>
          {alarms.map(x=><div key={x.id} className="cr-alarm">
            <button onClick={()=>zoom(x.session)}><b>{x.text.slice(0,80)}</b><small>{when(x.due)}{x.resume?' · Tự tiếp tục':''}</small></button>
            {x.last&&<small>Hoàn tất gần nhất {when(x.last)}</small>}
            {x.lastReport&&<details><summary>Kết quả gần nhất</summary><pre>{x.lastReport}</pre></details>}
            {x.reason&&<small>{stoppingReminder(x)?'Sẽ tạm dừng sau lượt hiện tại.':x.reason}</small>}
            <div className="cr-actions"><button className="outlined" disabled={x.claimed} onClick={()=>changeReminder(x.id,!x.active)}>{x.claimed?'Đang xử lý':x.active?'Tạm dừng':'Bật lịch'}</button>
            <button aria-label="Xóa lịch" onClick={()=>{if(window.confirm('Xóa lịch gửi này?'))changeReminder(x.id)}}><Trash2/></button></div>
          </div>)}
          <div className="cr-actions"><button className="outlined" disabled={!op.armed&&!active&&!alarms.some(x=>x.claimed&&!stoppingReminder(x))} onClick={pauseAutomation}><Pause/> Dừng nhận việc và lịch mới</button></div>
          <small>Giữ nguyên lượt đang chạy. Đặt lịch trong menu Cách gửi của phiên.</small>
        </section>
        <section className="cr-panel"><h3><Plug/> Kết nối</h3>
          <p>Mỗi phiên dùng đúng MCP, plugin và skill của CLI như khi chạy trực tiếp.</p><button className="outlined" onClick={()=>connections()}>Mở tiện ích và MCP <ChevronRight/></button>
        </section>
      </div>
    </div>
  </>;
}

function Policy(){
  const op=useOps(), b=useBoard(), p=controls(op.controls);
  const [message,say]=useState(''),[busy,lock]=useState(false);
  const change=(x:Partial<Controls>)=>persist({controls:{...p,...x}});
  const running=b.sessions.some(s=>s.job||s.running||s.loading||s.queuedMessages?.length);
  const unsaved=b.sessions.some(s=>s.draft||s.files?.length||s.addingImages);
  async function snapshot(restore:boolean){
    if(restore&&!window.confirm('Thay bảng việc và ghi nhớ hiện tại bằng bản sao đã chọn? Lịch và hàng đợi sẽ dừng. Workspace sẽ tải lại.'))return;
    if(!restore&&op.snapshotAt&&!window.confirm('Thay bản sao cũ bằng dữ liệu bảng việc hiện tại?'))return;
    lock(true);
    try{
      if(restore){if(await recoverOps()){window.location.reload();return}say('Chưa thể khôi phục bảng việc.')}
      else say(await backupOps()?'Đã lưu và đọc lại bản sao.':'Chưa sao lưu được.');
    }finally{lock(false)}
  }
  return <div className="cr-split">
    <div className="cr-stack">
      <section className="cr-panel"><h3><Gauge/> Cách AI làm việc</h3>
        <label className="cr-check"><input type="checkbox" checked={p.defaultAccess==='full'} onChange={e=>{
            if(e.target.checked&&!window.confirm('Cho phiên mới chạy toàn quyền?\n\nMọi phiên mới sẽ chạy lệnh, sửa tệp ở mọi nơi và dùng mạng mà không hỏi lại.'))return;
            change({defaultAccess:e.target.checked?'full':'agent'});
          }}/>Phiên mới chạy toàn quyền, không hỏi lại</label>
        <small>Bình thường AI tự làm trong thư mục dự án và hỏi bạn trước khi vượt ra ngoài. Khi chia việc cho tài khoản khác, AI tự chọn quyền cho từng phần việc và không vượt quyền của phiên giao việc.</small>
        <label>Ưu tiên gợi ý cho AI
          <select value={p.strategy} onChange={e=>change({strategy:e.target.value as Controls['strategy']})}>
            <option value="balanced">Để AI tự quyết</option><option value="economy">Tiết kiệm hạn mức</option><option value="thorough">Ưu tiên chất lượng</option>
          </select>
        </label>
        <small>Đây là một câu gợi ý gửi kèm bối cảnh, AI vẫn tự chọn cách làm. Riêng Tiết kiệm còn giữ tối đa hai phiên con chạy cùng lúc.</small>
        <label>Số phiên con chạy song song
          <select value={p.workers} onChange={e=>change({workers:+e.target.value})}>
            <option value={0}>Tự chọn theo CPU và RAM</option>{[1,2,3,4,5,6,7,8].map(n=><option key={n} value={n}>Tối đa {n}</option>)}
          </select>
        </label>
        <label>Khi tài khoản hết hạn mức
          <select value={p.rotate} onChange={e=>change({rotate:e.target.value as Controls['rotate']})}>
            <option value="early">Tự chuyển sang tài khoản khác, kể cả khi sắp hết (còn 5%)</option>
            <option value="spent">Chỉ tự chuyển khi đã hết hẳn</option>
            <option value="never">Không tự chuyển, tôi tự chọn tài khoản</option>
          </select>
        </label>
        <label>Số vòng AI được giao việc cho một tin nhắn
          <select value={p.rounds} onChange={e=>change({rounds:+e.target.value})}>
            <option value={0}>Không giới hạn, AI tự quyết</option>{[16,40,100].map(n=><option key={n} value={n}>Hỏi lại tôi sau {n} vòng</option>)}
          </select>
        </label>
        <label className="cr-check"><input type="checkbox" checked={p.notify} onChange={e=>change({notify:e.target.checked})}/>Báo ra ngoài cửa sổ khi AI xong việc hoặc cần tôi duyệt</label>
        <label>Thử lại khi CLI chưa kịp mở phiên
          <select value={p.retries} onChange={e=>change({retries:+e.target.value})}>
            <option value={0}>Tắt</option><option value={1}>Một lần</option><option value={2}>Hai lần</option>
          </select>
        </label>
        <button className="outlined" onClick={()=>changeView('board')}>Giới hạn lượt theo tài khoản <ChevronRight/></button>
      </section>
    </div>
    <div className="cr-stack">
      <section className="cr-panel"><h3><LockKeyhole/> Khóa do bạn bật</h3>
        {([['blockFull','Không cho dùng toàn quyền'],['blockConnections','Không cho đổi cấu hình MCP và tiện ích']] as const).map(([key,label])=>
          <label className="cr-check" key={key}><input type="checkbox" checked={p[key]} onChange={e=>change({[key]:e.target.checked})}/>{label}</label>)}
        <small>Mặc định đều tắt. Workspace không tự bật khóa nào.</small>
      </section>
      <section className="cr-panel"><h3><DatabaseBackup/> Bản sao bảng việc</h3>
        <p>{op.snapshotAt?'Đã sao lưu '+when(op.snapshotAt):'Chưa tạo bản sao'}</p>
        <small>Lưu mã hóa trên máy này, gồm thẻ việc, ghi nhớ, lịch và phiên đã lưu trữ. Cần giữ hồ sơ ứng dụng để khôi phục.</small>
        <div className="cr-actions">
          <button className="outlined" disabled={busy||!op.ready||!!op.error||op.saving} onClick={()=>void snapshot(false)}>Sao lưu</button>
          <button disabled={busy||!op.snapshotAt||!!op.armed||running||unsaved||op.saving} onClick={()=>void snapshot(true)}>Khôi phục</button>
        </div>
        {(running||unsaved||op.armed)&&<small>Hãy xử lý bản nháp, đóng hàng đợi và chờ phiên đang chạy trước khi khôi phục.</small>}
        {message&&<p role="status">{message}</p>}
      </section>
    </div>
  </div>;
}

function Notes(){
  const op=useOps(), b=useBoard();
  const notes=op.shared||[];
  const blank=():SharedNote=>({id:'',title:'',text:'',folders:[],updated:0});
  const [draft,set]=useState(blank);
  const folders=[...new Set([b.folder,...b.sessions.map(s=>s.folder),...op.items.map(t=>t.folder),...draft.folders].filter(Boolean))];
  const save=()=>{
    if(!draft.title.trim()||!draft.text.trim()||!draft.folders.length)return;
    const note={...draft,id:draft.id||crypto.randomUUID(),title:clean(draft.title.trim()),text:clean(draft.text.trim()),updated:Date.now()};
    if(persist({shared:[note,...notes.filter(n=>n.id!==note.id)]}))set(blank());
  };
  return <div className="cr-split">
    <section className="cr-panel"><h3><BookOpen/> Ghi nhớ dùng chung</h3>
      <p>AI nhận tối đa 5 ghi chú mới nhất của dự án làm bối cảnh khi làm việc ở đó. Không đưa mật khẩu hoặc dữ liệu khách hàng vào đây.</p>
      {!notes.length&&<small>Chưa có ghi chú. Ghi nhớ riêng vẫn nằm trong Bảng việc.</small>}
      {notes.map(n=><article className="cr-note" key={n.id}><b>{n.title}</b><p>{n.text}</p>
        <small>{n.folders.map(short).join(' · ')} · {when(n.updated)}</small>
        <div className="cr-actions"><button className="outlined" onClick={()=>set(n)}>Chỉnh sửa</button>
          <button aria-label="Xóa ghi chú" onClick={()=>{
            if(window.confirm('Xóa ghi chú dùng chung này?')&&persist({shared:notes.filter(x=>x.id!==n.id)})&&draft.id===n.id)set(blank());
          }}><Trash2/></button>
        </div>
      </article>)}
    </section>
    <section className="cr-panel"><h3><Folder/> {draft.id?'Chỉnh sửa':'Thêm ghi chú'}</h3>
      <label>Tiêu đề<input value={draft.title} maxLength={80} onChange={e=>set({...draft,title:e.target.value})}/></label>
      <label>Nội dung<textarea value={draft.text} rows={5} maxLength={1000} onChange={e=>set({...draft,text:e.target.value})}/></label>
      <b>Chia sẻ với dự án</b>
      {!folders.length&&<small>Chọn thư mục dự án trong Phiên làm việc trước.</small>}
      {folders.map(f=><label key={f} className="cr-check"><input type="checkbox" checked={draft.folders.includes(f)}
          onChange={e=>set({...draft,folders:e.target.checked?[...draft.folders,f]:draft.folders.filter(x=>x!==f)})}/>{f}</label>)}
      <div className="cr-actions"><button className="primary" disabled={!draft.folders.length||!draft.title.trim()||!draft.text.trim()||!op.ready||!!op.error} onClick={save}>Lưu ghi chú</button>
        {draft.id&&<button onClick={()=>set(blank())}>Hủy</button>}</div>
    </section>
  </div>;
}

export function ControlRoom(){
  const [tab,select]=useState<typeof tabs[number][0]>('live');
  const op=useOps();
  return <div className="ws-page cr">
    <header><h2>Điều hành</h2><SystemLoad/></header>
    <nav aria-label="Điều hành">{tabs.map(([value,title,Icon])=>
      <button key={value} aria-pressed={tab===value} onClick={()=>select(value)}><Icon/>{title}</button>)}</nav>
    {op.error&&<p role="alert">{op.error}</p>}
    {tab==='live'?<Live/>:tab==='policy'?<Policy/>:tab==='notes'?<Notes/>:<Business/>}
  </div>;
}
