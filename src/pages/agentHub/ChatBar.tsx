import {useEffect,useRef,useState,type ReactNode} from 'react';
import {Brain,CalendarClock,Check,ChevronDown,Clock3,CornerDownRight,Layers,Paperclip,Plug,Search,ShieldCheck,Square,Trash2,X,Zap} from 'lucide-react';
import {attach,canAttach,connections,patch,addReminder,changeReminder,keyOf,setAccess,setAutoSwitch,allowsSwitch,type Session,type Identity} from './hub';
import {activeControls,useOps} from './operations';
import {effectiveAccess} from './control';
import {accessDetail} from './workspace';
import './chatbar.css';
import {Worktrees} from './Worktrees';

const levels:Record<string,string>={low:'Thấp',minimal:'Tối thiểu',medium:'Vừa',high:'Cao',xhigh:'Rất cao',max:'Tối đa',none:'Tắt'};
const claudeModels=['opus','sonnet','haiku','fable'].map(id=>({id,label:'Claude '+id[0].toUpperCase()+id.slice(1),efforts:id==='haiku'?[]:id==='sonnet'?['low','medium','high']:['low','medium','high','xhigh','max'],tiers:['opus','fable'].includes(id)?['fast']:[]}));
const speedName=(k?:string)=>k==='fast'||k==='priority'?'Nhanh':k==='default'?'Tiêu chuẩn':k||'Tự động';
const titles:Record<string,string>={model:'Mô hình',effort:'Mức suy luận',speed:'Tốc độ',access:'Hỏi và cấp quyền',send:'Cách gửi',schedule:'Hẹn giờ',queue:'Tin đang chờ',server:'Tiện ích và MCP'};
export function ChatBar({s,a,children}:{s:Session;a:Identity;children:ReactNode}){
 const [menu,open]=useState(''),[search,find]=useState('');
 const trigger=useRef<HTMLButtonElement|null>(null),dialog=useRef<HTMLDialogElement>(null);
 const [date,setDate]=useState(''),[period,repeat]=useState(0),[visible,focus]=useState(false),[warn,say]=useState('');
 const [resume,setResume]=useState(false);
 const op=useOps(),alarms=op.alarms?.filter(x=>x.session===s.id)||[];
 const running=!!(s.job||s.running),locked=!!(s.loading||running);
 const policy=activeControls(),real=effectiveAccess(s.access,policy);
 const claude=a.kind==='claude',agy=a.kind==='agy';
 const models:NonNullable<Identity['models']>=claude?claudeModels:a.models||[];
 const model=s.model?models.find(m=>m.id===s.model):models.find(m=>m.base);
 const options=model?.efforts||(claude?['low','medium','high','xhigh','max']:[]);
 const speeds=[...new Set(model?.tiers?.filter(t=>t&&t!=='default'&&(t!=='fast'||!model.tiers?.includes('priority')))||[])];
 const label=model?.label||s.model||(claude?'Claude':'Codex');
 // Nothing to choose in the normal case, so the button only speaks up when the session differs from it.
 const access=real==='full'?'Toàn quyền':s.auto&&!agy?'Tự xét':'';
 const close=()=>{open('');find('');say('')};
 const update=(x:Partial<Session>)=>{patch(s.id,x,true);close()};
 const show=(e:React.MouseEvent<HTMLButtonElement>,name:string)=>{trigger.current=e.currentTarget;open(name);find('');say('')};
 useEffect(()=>{
  const d=dialog.current;
  if(!menu||!d)return;
  const place=()=>{
   const b=trigger.current?.getBoundingClientRect();
   d.style.left=Math.max(10,Math.min((b?.left||50)-8,window.innerWidth-d.offsetWidth-12))+'px';
   d.style.top=Math.max(10,Math.min((b?.top||window.innerHeight)-d.offsetHeight-10,window.innerHeight-d.offsetHeight-12))+'px';
  };
  d.showModal();place();const obs=new ResizeObserver(place);obs.observe(d);
  window.addEventListener('resize',place);
  return ()=>{obs.disconnect();window.removeEventListener('resize',place);d.close()};
 },[menu]);
 const item=(name:string,on:boolean,action:()=>void,details?:string,disabled=false)=><button type="button" key={name} disabled={disabled} aria-pressed={on} onClick={action}>
   <span>{name}{details&&<small>{details}</small>}</span>{on&&<Check/>}</button>;
 const pending=s.queuedMessages||[];
 const button=(name:string,icon:ReactNode,value:string,disabled=false)=><button type="button" title={titles[name]+(value?' · '+value:'')} className={'cb-btn cb-'+name} aria-label={titles[name]} disabled={disabled} onClick={e=>show(e,name)}>{icon}{value&&<span>{value}</span>}{value&&<ChevronDown/>}</button>;
 return <>
 <div className="cb-row">
   <div className="cb-opts">
    {!agy&&<button type="button" aria-label="Đính kèm tệp" title="Đính kèm tệp · Dán ảnh bằng Ctrl+V hoặc kéo thả" disabled={!canAttach(s)} onClick={()=>void attach(s.id)}><Paperclip/></button>}
    {!agy&&button('model',null,label,locked)}
    {!agy&&button('effort',<Brain/>,levels[s.effort||model?.defaultEffort||'']||'Suy luận',locked)}
    {!agy&&button('speed',<Zap/>,speedName(s.speed),locked)}
    {!agy&&button('access',<ShieldCheck/>,access,!!s.loading)}
    {!agy&&button('server',<Plug/>,'')}
    {!agy&&<label className="cb-switch" title="Cho phiên này tự chuyển sang tài khoản khác khi hạn mức 5 giờ còn 5%, hoặc khi đã hết hạn mức. Dùng cho việc chạy lâu hay qua đêm. Phiên con làm theo.">
      <input type="checkbox" checked={allowsSwitch(s)} onChange={e=>setAutoSwitch(s.id,e.target.checked)}/>Tự đổi tk</label>}
   </div>
   {children}
   {pending.length>0&&button('queue',<Layers/>,String(pending.length))}
   {!agy&&(!s.hideSend||alarms.length>0)&&button('send',alarms.length?<CalendarClock/>:s.sendMode==='interrupt'?<Square/>:s.sendMode==='wait'?<Clock3/>:<CornerDownRight/>,alarms.length?String(alarms.length):'')}
 </div>
 {menu&&<dialog className="cb-popup" aria-label={titles[menu]} ref={dialog} onCancel={close} onClick={e=>{if(e.target===e.currentTarget)close()}}>
  <div><header><b>{titles[menu]}</b><button aria-label="Đóng" onClick={close}><X/></button></header>
   {menu==='model'&&<>
     <label className="cx-search"><Search/><input autoFocus placeholder={claude?'Tìm hoặc nhập mã mô hình':'Tìm mô hình…'} value={search} onChange={e=>find(e.target.value)}/></label>
     {item('Theo tài khoản',!s.model,()=>update({model:'',effort:'',speed:''}),models.find(m=>m.base)?.label)}
     {models.filter(m=>(m.id+' '+m.label).toLowerCase().includes(search.trim().toLowerCase())).map(m=>item(m.label||m.id,s.model===m.id,()=>update({model:m.id,effort:'',speed:''}),m.id+(m.tiers?.length?' · Có tùy chọn tốc độ':'')))}
     {claude&&/^[a-z0-9][\w.:\[\]-]{1,99}$/i.test(search.trim())&&!models.some(m=>m.id===search.trim())&&item('Dùng '+search.trim(),false,()=>update({model:search.trim(),effort:'',speed:''}))}
     {claude&&<p>Claude Code tự chọn phiên bản theo tên. Khả năng sử dụng phụ thuộc gói tài khoản.</p>}
   </>}
   {menu==='effort'&&<>{item('Mặc định',!s.effort,()=>update({effort:''}))}
     {options.map(v=>item(levels[v]||v,s.effort===v,()=>update({effort:v})))}
     {!options.length&&<p>Chọn mô hình có hỗ trợ điều chỉnh suy luận.</p>}</>}
   {menu==='speed'&&<>{item('Tự động',!s.speed,()=>update({speed:''}),'Theo thiết lập của công cụ')}
     {item('Tiêu chuẩn',s.speed==='default',()=>update({speed:'default'}))}
     {speeds.map(v=>item(speedName(v),s.speed===v,()=>{if(window.confirm('Tốc độ này có thể tính phí thêm hoặc sử dụng hạn mức nhanh hơn. Bật cho phiên hiện tại?'))update({speed:v})},claude?'Có thể cần tín dụng trả phí và quyền của tổ chức.':'Có thể tốn thêm hạn mức.'))}
     {!speeds.length&&<p>Chọn mô hình cho phép chế độ nhanh. Tốc độ thực tế do nhà cung cấp quyết định.</p>}</>}
   {menu==='access'&&<>
     <p>{accessDetail(real)} Khi chia việc cho tài khoản khác, AI tự chọn quyền cho từng phần việc.</p>
     <label className="cb-choice"><input type="checkbox" checked={s.access==='full'} disabled={policy.blockFull&&s.access!=='full'} onChange={e=>setAccess(s.id,e.target.checked?'full':'agent')}/> Toàn quyền: chạy lệnh và sửa tệp ở mọi nơi, không hỏi lại</label>
     {a.kind==='codex'&&real!=='full'&&<label className="cb-choice"><input type="checkbox" checked={s.network} onChange={e=>patch(s.id,{network:e.target.checked},true)}/> Cho dùng mạng khi chạy lệnh</label>}
     {real!=='full'&&<label className="cb-choice"><input type="checkbox" checked={s.auto} onChange={e=>patch(s.id,{auto:e.target.checked},true)}/> Để công cụ tự xét các yêu cầu thay vì hỏi từng lần</label>}
     {claude&&!!s.allowed?.length&&<section><span>Đã cho phép cả phiên<small>{s.allowed.join(', ')}</small></span><button onClick={()=>patch(s.id,{allowed:[]},true)}>Xóa</button></section>}
     {(real!==s.access||running)&&<p>{real!==s.access?'Bạn đang khóa toàn quyền trong Điều hành. ':''}{running?'Thay đổi áp dụng từ lượt kế tiếp.':''}</p>}
   </>}
   {menu==='server'&&<>
     <p>Phiên dùng đúng MCP, plugin, skill và thiết lập của {claude?'Claude Code':'Codex'} như khi bạn chạy trực tiếp trong CLI.</p>
     {s.folder&&<Worktrees path={s.folder} label="MCP theo worktree"/>}
     {item('Quản lý tiện ích và MCP',false,()=>{close();connections(keyOf(a),s.folder)})}
   </>}
   {menu==='send'&&<>
     {item('Đưa vào lượt đang chạy',!s.sendMode,()=>update({sendMode:undefined}),'Như khi gõ trong CLI: AI nhận tin ở bước kế tiếp, không phải dừng lại.')}
     {item('Xếp hàng',s.sendMode==='wait',()=>update({sendMode:'wait'}),'Đợi lượt đang chạy kết thúc rồi gửi.')}
     {item('Ngắt và gửi',s.sendMode==='interrupt',()=>update({sendMode:'interrupt'}),'Dừng câu trả lời hiện tại, gửi chung các tin đang chờ.')}
     {item('Hẹn giờ gửi',false,()=>open('schedule'),'Một lần hoặc lặp lại, hiện phiên hoặc chạy nền.')}
     {item('Ẩn nút cách gửi',false,()=>update({hideSend:true}),'Bật lại trong Thiết lập phiên.')}
     {!!alarms.length&&<p>Đã hẹn {alarms.length} tin. Mở Hẹn giờ gửi để quản lý.</p>}
   </>}
   {menu==='queue'&&<>
      {pending.map((x,i)=><section key={i}>{x.text.slice(0,170)}<button aria-label="Bỏ tin" onClick={()=>{patch(s.id,{queuedMessages:pending.filter((_,j)=>i!==j)});if(pending.length===1)close()}}><X/></button></section>)}
      {item('Chuyển về bản nháp',false,()=>update({draft:[...pending.map(x=>x.text),s.draft].join('\n\n'),queuedMessages:[]}))}
   </>}
   {menu==='schedule'&&<>
     {alarms.map(x=><section key={x.id}><span>{x.text.slice(0,90)}<small>{new Date(x.due).toLocaleString('vi-VN')}</small></span><button disabled={x.claimed} onClick={()=>changeReminder(x.id,!x.active)}>{x.claimed?'Đang xử lý':x.active?'Dừng':'Bật'}</button><button aria-label="Xóa lịch" onClick={()=>changeReminder(x.id)}><Trash2/></button></section>)}
     <p>Gửi tin đang soạn vào phiên này đúng giờ, với quyền hiện tại của phiên. Cần máy đang thức và Workspace đang mở.</p>
     <input aria-label="Thời điểm gửi" type="datetime-local" value={date} onChange={e=>setDate(e.target.value)}/>
     <select value={period} aria-label="Lặp lại" onChange={e=>repeat(+e.target.value)}>
       <option value={0}>Một lần</option><option value={3600000}>Mỗi giờ</option><option value={86400000}>Mỗi ngày</option><option value={604800000}>Mỗi tuần</option>
     </select>
     <label className="cb-choice"><input type="checkbox" checked={visible} onChange={e=>focus(e.target.checked)}/> Hiện phiên trong Hub khi bắt đầu</label>
     {period>0&&a.kind==='codex'&&<label className="cb-choice"><input type="checkbox" checked={resume} onChange={e=>setResume(e.target.checked)}/> Tiếp tục khi mở lại Workspace</label>}
     <p>{resume&&period>0?'Mỗi kỳ chạy ở một hội thoại mới và nhận kết quả kỳ trước để đối chiếu. Bỏ qua kỳ lỡ. Kết quả gần nhất lưu trong Điều hành.':'Lịch tạm dừng khi thoát ứng dụng.'}</p>
     <button className="primary" onClick={()=>{if(addReminder(s,a,new Date(date).getTime(),period,visible,resume&&period>0&&a.kind==='codex')){setResume(false);close()}else say('Nhập tin nhắn, chọn giờ trong tương lai và đợi phiên rảnh. Lịch không kèm tệp.')}}>Lưu lịch gửi</button>
   </>}
   {warn&&<p role="alert">{warn}</p>}
  </div>
 </dialog>}
 </>
}
