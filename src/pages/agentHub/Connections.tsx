import {useState,useEffect} from 'react';
import {Worktrees} from './Worktrees';
import {openUrl} from '@tauri-apps/plugin-opener';
import {ArrowUpRight, Blocks, Check, ChevronLeft, CirclePlus, Globe2, KeyRound, LoaderCircle, Monitor, Plug, RefreshCw, Search, Terminal, Trash2} from 'lucide-react';
import {aiBrowserService} from '../../services/aiBrowserService';
import {hub,connectionTarget,connectionFolder,connections,changeView,useBoard,keyOf,kindOfKey,connectDefault,available,nameOf,type Repo} from './hub';

type Desktop={codex:{email:string;current:boolean;plan?:string}[];claude:{email:string;current:boolean}[];servers:string[];extensions:string[]};
type List={plugins:Record<string,boolean>;servers:Record<string,boolean>;missing?:string[]};
const empty:List={plugins:{},servers:{}};
const go=(target:string)=>window.dispatchEvent(new CustomEvent('dn-hub-account-page',{detail:target}));
function useDesktop(){
 const [data,save]=useState<Desktop>();
 const [error,warn]=useState('');
 useEffect(()=>{let alive=true;void hub<Desktop>({action:'desktopAccounts'}).then(x=>{if(alive)save(x)}).catch(()=>{if(alive)warn('Chưa đọc được danh sách đã lưu.')});return ()=>{alive=false}},[]);
 return {data,error};
}
export function DesktopAccounts({close}:{close:()=>void}){
 const {data,error}=useDesktop();
 const [opening,set]=useState(false);
 const {notice}=useBoard();
 return <div className="cx-desktop">
   {(['codex','claude'] as const).map(k=><section key={k}>
    <div className="cx-heading"><Monitor/><b>{k==='codex'?'Codex':'Claude'} Desktop</b><button onClick={()=>{close();go(k)}}>Quản lý<ArrowUpRight/></button></div>
    {data?.[k]?.map((v,i)=><p key={i}><span>{v.email}</span>{v.current&&<em>Đã chọn trong Workspace</em>}</p>)}
    {!data?.[k]?.length&&<p>{error||(!data?'Đang tải…':'Chưa có tài khoản đã lưu trong Workspace.')}</p>}
    <div className="cx-flex">
    <button onClick={()=>{close();connections(k==='codex'?'desktop':'claude-desktop')}}><Blocks/>Tiện ích và MCP</button>
    {k==='codex'&&<button disabled={opening} onClick={async()=>{set(true);if(await connectDefault())close();set(false)}}><Terminal/>{opening?'Đang kết nối…':'Chat qua hồ sơ mặc định'}</button>}
    </div>
   </section>)}
   <small>Danh sách lấy từ trình quản lý tài khoản Desktop. Chat trong Hub dùng CLI. Với Codex, hồ sơ mặc định có thể khác tài khoản trong cửa sổ Desktop. Hãy đối chiếu email trên phiên.</small>
   {notice&&<small>{notice}</small>}
 </div>
}
export function BrowserAccounts({close}:{close:()=>void}){
 const [names,save]=useState<string[]>([]);
 useEffect(()=>{void aiBrowserService.listProfiles().then(v=>save(v.filter(p=>!p.archived).map(p=>p.name))).catch(()=>{})},[]);
 return <div className="cx-desktop"><section><div className="cx-heading"><Globe2/><b>Hồ sơ trình duyệt</b><button onClick={()=>{close();go('ai-browser')}}>Quản lý<ArrowUpRight/></button></div>
 {names.map((name,i)=><p key={i}>{name}</p>)}
 </section><small>Tên hồ sơ do bạn đặt. Đăng nhập trên web được giữ riêng với ứng dụng Desktop và CLI.</small></div>
}
export function Connections(){
 const {accounts,sessions,folder:current,focus}=useBoard();
 const [target,select]=useState(connectionTarget()||'desktop');
 const [scope,pick]=useState<Repo>();
 const origin=connectionFolder()||sessions.find(s=>s.id===focus)?.folder||current||'';
 const path=scope?.root||origin;
 const [tab,choose]=useState<'mcp'|'plugins'>('mcp');
 const [data,set]=useState<List>(empty),[message,say]=useState(''),[busy,spin]=useState('');
 const [name,type]=useState(''),[url,address]=useState(''),[query,find]=useState('');
 const [catalog,load]=useState<string[]>([]);
 const desktop=target==='claude-desktop',kind=target==='claude'?'claude':'codex';
 const slot=kind==='claude'?'':target;
 const account=accounts.find(a=>keyOf(a)===target);
 const label=desktop?'Claude Desktop':target==='desktop'?'Codex · Hồ sơ mặc định':target==='claude'?'Claude Code CLI':'Codex CLI · '+target.toUpperCase();
 // Every Claude login shares one configuration, whichever account a session runs on.
 const running=sessions.some(s=>(target==='claude'?kindOfKey(s.key)==='claude':s.key===target)&&(s.running||s.job));
 const server=tab==='mcp';
 const list=server?data.servers:data.plugins;
 const rows=Object.entries(list).filter(([k])=>k.toLowerCase().includes(query.toLowerCase()));
 const found=catalog.filter(k=>!(k in data.plugins)&&k.toLowerCase().includes(query.toLowerCase()));
 const selectTarget=(key:string)=>{select(key);find('');type('');address('');load([]);set(empty);say('')};
 const actions:Record<string,string>={add:'Thêm MCP',remove:'Gỡ kết nối',login:'Đăng nhập',logout:'Đăng xuất',install:'Cài tiện ích',uninstall:'Gỡ tiện ích',enable:'Bật',disable:'Tắt'};
 const perform=async(op:string,key='')=>{
  const confirm=op!=='list'&&op!=='catalog';
  const probe=kind==='claude'&&op==='probe';
  const inFolder=probe?'\nThư mục · '+(path||'Mặc định của ứng dụng'):'';
  if(confirm&&!window.confirm(op==='probe'?'Kiểm tra '+key+' · '+label+'?'+inFolder+'\nCLI có thể khởi động máy chủ đã cấu hình. Chỉ tiếp tục nếu bạn tin cậy máy chủ và thư mục.':actions[op]+' · '+key+'\n'+label+(op==='add'?'\n'+url:'')+'\nThay đổi áp dụng cho hồ sơ này. Chỉ dùng nguồn bạn tin cậy.'))return;
  spin(op);say('');
  try{
    if(desktop){
      const v=await hub<Desktop>({action:'desktopAccounts'});
      set({servers:Object.fromEntries(v.servers.map(k=>[k,true])),plugins:Object.fromEntries(v.extensions.map(k=>[k,true]))});
    }else{
      if(probe&&scope){
        await hub({action:'selectWorktree',folder:path,path,branch:scope.branch,group:scope.group,head:scope.head});
      }
      const req={action:'connections',kind,slot,key,url,op,confirm,...(probe&&path?{folder:path}:{})};
      if(op==='probe'){
       const result=await hub<{connected:boolean;tools?:number}>(req);
       say(key+(result.connected?' · Kết nối thành công'+(result.tools!==undefined?' · '+result.tools+' công cụ':''):' · Chưa xác nhận kết nối'));
      }else if(op==='catalog'){
       const items=await hub<string[]>(req);load(items);say(items.length?items.length+' tiện ích trong kho. Tìm theo tên bên dưới.':'Không có danh mục. Bạn có thể nhập tên tiện ích để cài.');
      }else{
       set(await hub<List>(req));
       if(confirm){say('Đã xử lý yêu cầu. Mở lượt chat mới để dùng cấu hình mới.');type('');address('')}
      }
    }
  }catch(e){say(String(e))}
  finally{spin('')}
 };
 useEffect(()=>{void perform('list')},[target]);
 const disabled=running||!!busy;
 return <div className="ws-page cx-page">
   <header><button onClick={()=>changeView('agents')}><ChevronLeft/>Về phiên</button><h2>Tiện ích và MCP</h2>
    <Worktrees path={(kind==='claude'?path:origin)||sessions.find(s=>s.folder)?.folder||''} disabled={!!busy} label="MCP theo worktree"
      apply={kind==='claude'?repo=>{pick(repo);say('')}:undefined} purpose="Chọn để kiểm tra Claude"/>
    <button disabled={!!busy} onClick={()=>void perform('list')}><RefreshCw className={busy?'dh-spin':''}/>Làm mới</button>
   </header>
   <div className="cx-layout">
     <aside>
       <h3><Monitor/>Ứng dụng Desktop</h3>
       {['desktop','claude-desktop'].map(k=><button key={k} aria-pressed={target===k} disabled={!!busy} onClick={()=>selectTarget(k)}>{k==='desktop'?'Codex mặc định':'Claude Desktop'}</button>)}
       <h3><Terminal/>Phiên CLI</h3>
       {accounts.filter((a,i)=>a.kind==='codex'&&a.slot!=='desktop'||a.kind==='claude'&&accounts.findIndex(b=>b.kind==='claude')===i).map(a=>{
         const k=a.kind==='claude'?'claude':keyOf(a);
         return <button key={k} aria-pressed={target===k} disabled={!!busy} onClick={()=>selectTarget(k)}>
         <b>{nameOf(a.kind)} {a.kind==='claude'?'':a.slot.toUpperCase()}</b><small>{a.kind==='claude'?'Dùng chung cho mọi tài khoản':available(a)?a.email||'Đã kết nối':'Cần đăng nhập'}</small></button>})}
     </aside>
     <main>
       <h2>{label}</h2><p>{desktop?'Danh sách trong hồ sơ Desktop mặc định. Dùng trình quản lý của Claude để thay đổi tiện ích.':target==='desktop'?'Dùng chung cấu hình mặc định .codex trên máy. Hồ sơ Desktop riêng có thể khác.':target==='claude'?'Dùng chung cho mọi tài khoản Claude Code trên máy này.':account?.email||'Cấu hình riêng theo hồ sơ CLI.'}</p>
       {kind==='claude'&&server&&<div className="cx-scope">
         <span>{path?'Kiểm tra tại · '+path:'Chọn MCP theo worktree để kiểm tra ở thư mục Claude đã tin cậy.'}</span>
         {scope&&<button disabled={!!busy} onClick={()=>{pick(undefined);say('')}}>Đặt lại</button>}
       </div>}
       <div className="cx-flex cx-tabs">
         <button aria-pressed={server} disabled={!!busy} onClick={()=>{choose('mcp');type('');find('')}}><Plug/>Máy chủ MCP · {Object.keys(data.servers).length}</button>
         <button aria-pressed={!server} disabled={!!busy} onClick={()=>{choose('plugins');type('');find('')}}><Blocks/>Tiện ích · {Object.keys(data.plugins).length}</button>
       </div>
       {desktop?<div className="cx-editor"><p>Trong Claude, chọn Cài đặt → Ứng dụng Desktop → Tiện ích → Quản lý. Các kết nối đám mây của Claude nằm trong mục Kết nối.</p>
       <button onClick={()=>void openUrl('https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop').catch(()=>say('Không mở được trình duyệt.'))}>Hướng dẫn chính thức<ArrowUpRight/></button></div>:
       <form className="cx-editor" onSubmit={e=>{e.preventDefault();void perform(server?'add':'install',name.trim())}}>
         <div className="cx-flex"><input aria-label="Tên kết nối" placeholder={server?'Tên kết nối':'tên-tiện-ích@kho'} value={name} maxLength={200} onChange={e=>type(e.target.value)}/>
         {server&&<input type="url" aria-label="Địa chỉ MCP" placeholder="https://…/mcp" value={url} onChange={e=>address(e.target.value.trim())}/>}
         <button type="submit" className="primary" disabled={disabled||!name.trim()||server&&!url}><CirclePlus/>{server?'Thêm MCP':'Cài'}</button>
         {!server&&<button type="button" disabled={!!busy} onClick={()=>void perform('catalog')}>Xem kho</button>}</div>
         <small>{server?'Hỗ trợ HTTPS và HTTP trên máy này. Dùng Đăng nhập cho OAuth. Không dán khóa hay mật khẩu.':'Tiện ích có thể chạy mã trên máy. Kiểm tra kỹ tên và nguồn trước khi cài.'}</small>
       </form>}
       {(running||busy||message)&&<p role="status" className="cx-message">{busy?<><LoaderCircle className="dh-spin"/> Đang xử lý…</>:running?'Chờ phiên đang chạy kết thúc để thay đổi cấu hình.':message}</p>}
       <label className="cx-search"><Search/><input value={query} onChange={e=>find(e.target.value)} placeholder="Tìm theo tên…" aria-label="Tìm kết nối"/></label>
       {rows.map(([k,enabled])=><div key={k} className="cx-row">
        <span><b>{k}</b>{server&&data.missing?.includes(k)?<small className="cx-missing">Thiếu tệp khởi động · Khôi phục rồi làm mới</small>:<small>{desktop?'Có trên máy':!enabled?'Chưa bật':server?'Đã cấu hình':'Đã bật'}</small>}</span>
        {!desktop&&server&&<><button disabled={disabled||!enabled||data.missing?.includes(k)} aria-label={'Kiểm tra '+k} onClick={()=>void perform('probe',k)}>Kiểm tra</button><button disabled={disabled} onClick={()=>void perform('login',k)}><KeyRound/>Đăng nhập</button><button disabled={disabled} onClick={()=>void perform('logout',k)}><KeyRound/>Đăng xuất</button></>}
        {!desktop&&!server&&kind==='claude'&&<button disabled={disabled} onClick={()=>void perform(enabled?'disable':'enable',k)}>{enabled?'Tắt':'Bật'}</button>}
        {!desktop&&<button aria-label={'Gỡ '+k} disabled={disabled} onClick={()=>void perform(server?'remove':'uninstall',k)}><Trash2/></button>}
       </div>)}
       {!rows.length&&!busy&&!found.length&&<p>Chưa có mục nào trong danh sách này.</p>}
       {!server&&found.slice(0,60).map(k=><div className="cx-row" key={k}><span>{k}</span><button disabled={disabled} onClick={()=>void perform('install',k)}><Check/>Cài</button></div>)}
       {!server&&found.length>60&&<small>Đang hiện 60 kết quả đầu. Tìm theo tên để thu hẹp.</small>}
     </main>
   </div>
 </div>
}
