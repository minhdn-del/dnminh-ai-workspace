import {useEffect,useRef,useState} from 'react';
import {createPortal} from 'react-dom';
import {ArrowLeft,Check,ChevronRight,FolderOpen,GitBranch,LoaderCircle,LockKeyhole,RefreshCw,Search,X} from 'lucide-react';
import {folder,hub,useBoard,type Repo} from './hub';
import {projectKey} from './coordination';
import './worktrees.css';

type Entry={path:string;branch:string;head:string;locked:boolean;stale:boolean;bare:boolean};
type Registry={root:string;group:string;rows:Entry[]};
const fold=(value:string)=>value.toLowerCase().normalize('NFD').replace(/\p{M}/gu,'').replace(/đ/g,'d').replace(/\\/g,'/');
const branch=(r:Entry)=>r.branch||(r.bare?'Kho không có bản làm việc':'Bản cố định');
const names=(list:string[]|null)=>list===null?'Chưa đọc được cấu hình':list.join(', ')||'Chưa khai báo';
type Props={path:string;apply?:(repo:Repo)=>boolean|void;label?:string;compact?:boolean;disabled?:boolean;purpose?:string};
export function Worktrees({path,apply,label='Chọn worktree',compact,disabled,purpose='Dùng cho phiên mới'}:Props){
 const [visible,toggle]=useState(false);
 const dialog=useRef<HTMLDialogElement>(null);
 const state=useBoard();
 const choices=[...new Set([path,state.folder,...state.sessions.map(s=>s.folder)].filter(Boolean))];
 const [source,pick]=useState('');
 const [registry,set]=useState<Registry|null>(null);
 const [filter,search]=useState('');
 const [page,more]=useState(40);
 const [busy,wait]=useState(false);
 const [error,say]=useState('');
 const [selected,preview]=useState<{item:Entry;repo:Repo}|null>(null);
 const serial=useRef(0);
 const close=()=>{serial.current++;toggle(false);set(null);preview(null);wait(false);say('');search('')};
 useEffect(()=>{
   if(!visible)return;
   const el=dialog.current!;el.showModal();
   return ()=>{el.close()};
 },[visible]);
 useEffect(()=>()=>{serial.current++},[]);
 async function load(dir:string){
   const seq=++serial.current;
   pick(dir);search('');more(40);set(null);preview(null);say('');wait(true);
   try{
     const data=await hub<Registry|null>({action:'worktrees',folder:dir});
     if(serial.current!==seq)return;
     if(data?.rows?.length)set(data);
     else say('Chọn thư mục có Git để xem các bản làm việc.');
   }catch(e){if(serial.current===seq)say(String(e))}
   finally{if(serial.current===seq)wait(false)}
 }
 async function browse(){
   const seq=serial.current;
   const dir=await folder(undefined,true);if(dir&&seq===serial.current)void load(dir);
 }
 async function check(item:Entry,commit=false){
   const seq=++serial.current;
   wait(true);say('');
   try{
     const repo=await hub<Repo|null>({action:'selectWorktree',folder:source,group:registry?.group,path:item.path,branch:item.branch,head:item.head});
     if(seq!==serial.current)return;
     if(!repo||repo.group!==registry?.group||projectKey(repo.root)!==projectKey(item.path)||repo.head!==item.head||repo.branch!==item.branch)
       throw Error('Thư mục hoặc nhánh đã đổi. Hãy làm mới.');
     if(commit&&apply){
       if(selected?.repo.dirty!==repo.dirty||JSON.stringify(selected?.repo.connections)!==JSON.stringify(repo.connections)){
         preview({item,repo});say('Thay đổi trong Git hoặc MCP vừa được phát hiện. Xem lại trước khi chọn.');return
       }
       if(apply(repo)!==false)close();
     }else preview({item,repo});
   }catch(e){if(seq===serial.current){preview(null);say(String(e))}}
   finally{if(seq===serial.current)wait(false)}
 }
 const key=projectKey(registry?.root||source);
 const ranking=new Map(state.sessions.map(s=>[projectKey(s.folder),s.running||s.job?'Đang làm':'Đang mở']));
 const rank=(row:Entry)=>row.stale||row.bare?5:projectKey(row.path)===key?0:ranking.has(projectKey(row.path))?1:2;
 const words=fold(filter).trim().split(/\s+/);
 const filtered=(registry?.rows||[]).filter(r=>{
   const haystack=fold(r.branch+' '+r.path);return words.every(w=>haystack.includes(w)||r.head.startsWith(w));
 }).sort((a,b)=>rank(a)-rank(b));
 const repo=selected?.repo;
 return <>
  <button type="button" className="outlined wt-open" title={label} aria-label={label} disabled={disabled} onClick={()=>{
    toggle(true);
    if(choices.length)void load(choices[0]);else void browse();
  }}><GitBranch/>{!compact&&<span>{label}</span>}</button>
  {visible&&createPortal(<dialog className="dh-dialog wt" aria-label="Worktree của dự án" ref={dialog} onCancel={e=>{e.stopPropagation();close()}} onKeyDown={e=>e.stopPropagation()}>
   <div className="wt-head"><GitBranch/><h2>{apply?'Chọn worktree':'Kết nối theo worktree'}</h2>
    <button type="button" aria-label="Đóng danh sách worktree" onClick={close}><X/></button></div>
   <div className="wt-tools">
    <select aria-label="Thư mục tra cứu" value={source} disabled={busy} onChange={e=>void load(e.target.value)}>
      {![...new Set([source,...choices])].filter(Boolean).length&&<option value="">Chọn dự án Git</option>}
      {[...new Set([source,...choices])].filter(Boolean).map(v=><option key={v} value={v}>{v}</option>)}
    </select>
    <button type="button" disabled={busy} onClick={()=>void browse()}><FolderOpen/>Duyệt…</button>
    <button type="button" disabled={busy||!source} aria-label="Làm mới worktree" onClick={()=>void load(source)}><RefreshCw/></button>
   </div>
   {error&&<p role="alert">{error}</p>}
   {busy&&<p className="wt-busy" role="status"><LoaderCircle className="dh-spin"/>Đang đối chiếu với Git…</p>}
   {!selected&&registry&&<>
    <label className="wt-search"><Search/><input autoFocus placeholder="Tìm nhánh, thư mục hoặc mã Git…" aria-label="Tìm worktree" value={filter} onChange={e=>{search(e.target.value);more(40)}}/><small>{filtered.length} / {registry.rows.length}</small></label>
    <div className="wt-entries">{filtered.slice(0,page).map(r=>{
      const current=projectKey(r.path)===key;
      return <button className="wt-entry" type="button" disabled={busy||r.stale||r.bare} key={r.path} title={r.path} onClick={()=>void check(r)}>
       <span><strong>{branch(r)}</strong><small>{r.path}</small></span>
       {r.locked&&<LockKeyhole/>}
       <em>{r.stale?'Không còn':current?'Đang chọn':ranking.get(projectKey(r.path))||r.head.slice(0,8)}</em><ChevronRight/>
      </button>
    })}
    {filtered.length>page&&<button type="button" className="outlined" onClick={()=>more(n=>n+40)}>Xem thêm</button>}
    {!filtered.length&&<p>Không tìm thấy worktree phù hợp.</p>}</div>
    <small>Chọn để xem trước. Giữ nguyên nhánh Git và các phiên đã có thư mục.</small>
   </>}
   {repo&&selected&&<section className="wt-review">
     <strong>{branch(selected.item)} · {repo.head.slice(0,10)||'Chưa có commit'}</strong>
     <small>{repo.root}</small>
     <p className={repo.dirty?'wt-warn':'wt-ok'}>{repo.dirty?'Có thay đổi chưa lưu vào Git':'Chưa có thay đổi trong Git'}{selected.item.locked?' · Đã khóa trong Git':''}</p>
     {repo.connections&&<><h3>MCP khai báo trong thư mục</h3>
       <p>Codex · {names(repo.connections.codex)}</p><p>Claude Code · {names(repo.connections.claude)}</p>
       <small>Chỉ xem tên trong .codex/config.toml và .mcp.json ở gốc. Máy chủ chưa được bật hay kiểm tra tại đây.</small></>}
     <footer><button type="button" disabled={busy} onClick={()=>{preview(null);say('')}}><ArrowLeft/>Trở lại</button>
       {apply&&<button type="button" className="primary" disabled={busy} onClick={()=>void check(selected.item,true)}><Check/>{purpose}</button>}
     </footer>
   </section>}
   {!source&&!busy&&<p>Chọn một thư mục trong dự án để tìm các worktree đang có.</p>}
  </dialog>,document.querySelector('.dh')||document.body)}
 </>;
}
