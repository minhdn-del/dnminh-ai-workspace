import {createContext,useContext,useEffect,useLayoutEffect,useMemo,useRef,useState,type ReactNode} from 'react';
import {Copy,Eye,FileText,FolderOpen,Maximize2,SquarePen} from 'lucide-react';
import {revealItemInDir} from '@tauri-apps/plugin-opener';
import {writeText} from '@tauri-apps/plugin-clipboard-manager';
import {Button,Dialog,Popover,Row,Segmented} from '../../ui';
import {Preview} from './AttachmentTray';
import {baseName,isPicture,type FileRef} from './fileRef';
import {hub,tell} from './hub';
import {paint,paintable} from './paint';
import {CodePreview,previewKind} from './preview';
import './files.css';

const Host=createContext<{folder:string;open:(file:FileRef)=>void}|null>(null);
const said=(e:unknown)=>e instanceof Error?e.message:String(e);
const act=(work:()=>Promise<unknown>,failed:string,done='')=>void work().then(()=>{if(done)tell(done)}).catch(e=>tell(failed+' '+said(e)));

/** Lets the answers inside open the files and pictures they name, from the session's folder. */
export function FileHost({folder,children}:{folder:string;children:ReactNode}){
  // The last file stays drawn while its window closes. Each opening reads the file again.
  const [shown,show]=useState<{file:FileRef;turn:number;open:boolean}>();
  const value=useMemo(()=>({folder,open:(file:FileRef)=>show(last=>({file,turn:(last?.turn||0)+1,open:true}))}),[folder]);
  return <Host.Provider value={value}>{children}
    {shown&&<FileView key={shown.turn} folder={folder} file={shown.file} open={shown.open} close={()=>show(last=>last&&{...last,open:false})}/>}
  </Host.Provider>;
}

/** The name of a file as a button that opens it. Outside a `FileHost` it is only text. */
export function FileName({file,children}:{file:FileRef;children:ReactNode}){
  const host=useContext(Host);
  const [menu,open]=useState(false);
  const name=useRef<HTMLButtonElement>(null);
  if(!host)return <>{children}</>;
  const {folder}=host;
  // The answer names the file from the session's folder; only the Hub knows where that is.
  const place=async()=>(await hub<Opened>({action:'readFile',folder,path:file.path})).path;
  const pick=(run:()=>void)=>()=>{open(false);run()};
  return <><button ref={name} type="button" className="dn-file" title={'Mở '+file.path+(file.line?', dòng '+file.line:'')+'\nChuột phải để xem thêm'} onClick={()=>host.open(file)}
    onContextMenu={e=>{e.preventDefault();open(true)}}>
    <FileText aria-hidden="true"/><span>{baseName(file.path)}</span>{file.line&&<small>dòng {file.line}</small>}</button>
    <Popover open={menu} onClose={()=>open(false)} anchorRef={name} label={'Việc với '+baseName(file.path)} className="dn-menu">
      <Row leading={<Eye size={16}/>} title="Xem tại đây" onPick={pick(()=>host.open(file))}/>
      <Row leading={<SquarePen size={16}/>} title="Mở bằng app sửa mã" onPick={pick(()=>act(()=>hub({action:'openEditor',folder,path:file.path,line:file.line}),'Chưa mở được.'))}/>
      <Row leading={<FolderOpen size={16}/>} title="Mở thư mục chứa tệp" onPick={pick(()=>act(async()=>revealItemInDir(await place()),'Không mở được thư mục.'))}/>
      <Row leading={<Copy size={16}/>} title="Chép đường dẫn" onPick={pick(()=>act(async()=>writeText(await place()),'Không chép được.','Đã chép đường dẫn.'))}/>
    </Popover></>;
}

function usePicture(folder:string,path:string){
  const [src,show]=useState(''),[failed,fail]=useState('');
  useEffect(()=>{
    if(!isPicture(path))return;
    let ignore=false;
    show('');fail('');
    void hub<string>({action:'readImage',folder,path})
      .then(url=>{if(!ignore&&/^data:image\/(?:jpeg|png|gif|webp);base64,/.test(url))show(url)})
      .catch(e=>{if(!ignore)fail(said(e))});
    return ()=>{ignore=true};
  },[folder,path]);
  return {src,failed};
}
/** A picture the AI put in its answer: a click shows it large. */
export function AnswerImage({path,label}:{path:string;label:string}){
  const host=useContext(Host);
  const {src,failed}=usePicture(host?.folder??'',path);
  const [large,open]=useState(false);
  const name=label||baseName(path);
  if(failed)return <span className="dn-shot-missing">{name}<small>{failed}</small></span>;
  return <span className="dn-shot" role="group" aria-label={name}>
    <button type="button" disabled={!src} aria-label={'Phóng to ảnh: '+name} onClick={()=>open(true)}>
      {src&&<img src={src} alt={name}/>}<span><Maximize2 aria-hidden="true"/>Phóng to</span></button>
    <small>{name}</small>
    {large&&<Preview src={src} label={name} close={()=>open(false)}/>}
  </span>;
}
export const useFileHost=()=>useContext(Host);

type Opened={path:string;inside?:string|null;text?:string;note?:string;fresh?:[number,number][];added?:number;removed?:number;new?:boolean};
/** Drawing every line of a very long file would freeze the window: only what is around the wanted line is drawn. */
const NEAR=1500;
function FileView({folder,file,open,close}:{folder:string;file:FileRef;open:boolean;close:()=>void}){
  const picture=isPicture(file.path);
  const [got,setGot]=useState<Opened>(),[error,fail]=useState('');
  const shot=usePicture(folder,file.path);
  const here=useRef<HTMLDivElement>(null);
  useEffect(()=>{
    let ignore=false;
    void hub<Opened>({action:'readFile',folder,path:file.path}).then(v=>{if(!ignore)setGot(v)}).catch(e=>{if(!ignore)fail(said(e))});
    return ()=>{ignore=true};
  },[folder,file.path]);
  useLayoutEffect(()=>{here.current?.scrollIntoView({block:'center'})},[got]);
  const lines=useMemo(()=>got?.text?.replace(/\r?\n$/,'').split(/\r?\n/)||[],[got]);
  const from=lines.length>NEAR*2?Math.max(0,Math.min((file.line||1)-NEAR,lines.length-NEAR*2)):0;
  const part=lines.slice(from,from+NEAR*2);
  const fresh=useMemo(()=>{
    const set=new Set<number>();
    for(const [a,b] of got?.fresh||[])for(let n=a;n<=b&&set.size<200_000;n++)set.add(n);
    return set;
  },[got]);
  const color=paintable(file.path.split('.').pop()||'');
  const place=got?.inside?got.inside.split('/').slice(0,-1).join('/')||'Thư mục chính của dự án':got?.path.replace(/[\\/][^\\/]+$/,'');
  const change=!got||got.text===undefined?'':got.new?', tệp mới, chưa lưu vào Git':got.added||got.removed
    ?', so với bản đã lưu trong Git: thêm '+(got.added||0)+' dòng, bỏ '+(got.removed||0)+' dòng':'';
  const kind=previewKind(file.path.split('.').pop()||'');
  const [seen,see]=useState(!!kind&&!file.line);
  return <Dialog open={open} onClose={close} closeLabel="Đóng" className="dn-view" title={baseName(file.path)} description={place?place+change:undefined}
    footer={<>
      <Button variant="quiet" disabled={!got} onClick={()=>act(()=>revealItemInDir(got!.path),'Không mở được thư mục.')}><FolderOpen size={16} aria-hidden="true"/>Mở thư mục</Button>
      <Button variant="quiet" disabled={!got} onClick={()=>act(()=>writeText(got!.path),'Không chép được.','Đã chép đường dẫn.')}><Copy size={16} aria-hidden="true"/>Chép đường dẫn</Button>
      <span className="dn-view-gap"/>
      {!picture&&<Button variant="primary" disabled={!got} onClick={()=>act(()=>hub({action:'openEditor',folder,path:file.path,line:file.line}),'Chưa mở được.')}>Mở bằng app sửa mã</Button>}
    </>}>
    {picture?(shot.src?<img className="dn-view-picture" src={shot.src} alt={baseName(file.path)}/>:<p className="dn-view-note">{shot.failed||'Đang mở ảnh…'}</p>)
      :error||got?.note?<p className="dn-view-note">{error||got?.note}</p>
      :!got?<p className="dn-view-note">Đang mở tệp…</p>
      :<>
        {kind&&<Segmented compact label="Cách xem tệp" className="dn-view-as" value={seen?'seen':'code'} options={[{value:'seen',label:'Xem trước'},{value:'code',label:'Mã'}]} onValueChange={value=>see(value==='seen')}/>}
        {kind&&seen?<CodePreview kind={kind} text={got.text||''}/>:<><div className="dn-code" role="region" tabIndex={0} aria-label={'Nội dung '+baseName(file.path)}>
          {part.map((text,i)=>{
            const n=from+i+1;
            return <div key={n} ref={n===file.line?here:undefined} data-here={n===file.line||undefined} data-new={fresh.has(n)||undefined}>
              <i>{n}</i><span>{text?(color?paint(text):text):' '}</span></div>;
          })}
        </div>
        {part.length<lines.length&&<p className="dn-view-note">Tệp dài {lines.length.toLocaleString('vi-VN')} dòng, đang hiện dòng {(from+1).toLocaleString('vi-VN')} đến {(from+part.length).toLocaleString('vi-VN')}.</p>}
        {fresh.size>0&&<p className="dn-view-note">Dòng nền xanh là dòng mới so với bản đã lưu trong Git.</p>}</>}
      </>}
  </Dialog>;
}
