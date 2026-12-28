import {useEffect,useRef,useState,type ReactNode,type ClipboardEvent} from 'react';
import {getCurrentWebview} from '@tauri-apps/api/webview';
import {FileText,X,ZoomIn,ZoomOut} from 'lucide-react';
import {fileLabel,imagePath,isClip,readPastedImages,type DraftFiles,type Pasted} from './attachments';
import './attachment.css';

export function Preview({src,label,close}:{src:string;label:string;close:()=>void}){
  const ref=useRef<HTMLDialogElement>(null);
  const [zoom,toggle]=useState(false);
  useEffect(()=>{const el=ref.current!;el.showModal();return ()=>el.close()},[]);
  return <dialog className="dn-preview" ref={ref} aria-label={label} onCancel={close}
    onClick={e=>{if(e.target===e.currentTarget)close()}}>
    <header><span>{label}</span>
      <button type="button" onClick={()=>toggle(!zoom)} aria-label={zoom?'Thu nhỏ':'Phóng to'}>{zoom?<ZoomOut/>:<ZoomIn/>}</button>
      <button type="button" onClick={close} aria-label="Đóng ảnh"><X/></button>
    </header>
    <div><img className={zoom?'zoom':''} src={src} alt={label} onClick={()=>toggle(!zoom)}/></div>
  </dialog>;
}

type FetchImage=(path:string)=>Promise<string>;
function Tile({path,data,read,remove}:{path:string;data?:string;read:FetchImage;remove?:(path:string)=>void}){
  const [local,show]=useState('');
  const [large,open]=useState(false);
  const [failed,fail]=useState(false);
  const label=fileLabel(path);
  useEffect(()=>{
    if(!imagePath(path)||isClip(path))return;
    let ignore=false;
    void read(path).then(url=>{if(!ignore&&/^data:image\/(jpeg|png|gif|webp);base64,/.test(url))show(url)})
      .catch(()=>{if(!ignore)fail(true)});
    return ()=>{ignore=true};
  },[path,read]);
  const src=data||local;
  return <div className="dn-tile" title={isClip(path)?label:path}>
    {src&&!failed?<button type="button" className="dn-thumb" aria-label={'Xem '+label} onClick={()=>open(true)}>
      <img src={src} alt={label} onError={()=>fail(true)}/></button>:
      <span><FileText/><span>{label}{failed&&<small>Không có bản xem trước</small>}</span></span>}
    {remove&&<button type="button" className="dn-remove" onClick={()=>remove(path)} aria-label={'Bỏ '+label}><X/></button>}
    {large&&<Preview src={src} label={label} close={()=>open(false)}/>}
  </div>;
}

export function AttachmentTray({media,read,remove}:{media:DraftFiles;read:FetchImage;remove?:(path:string)=>void}){
  if(!media.files?.length)return null;
  return <div className="dn-attachments" aria-label="Tệp đính kèm">{media.files.map(path=>
    <Tile key={path} path={path} data={media.pasted?.[path]} read={read} remove={remove}/>)}</div>;
}

type Props={
  enabled:boolean; busy?:boolean; children:ReactNode;
  /** The AI is working: silk runs along the top edge. */
  running?:boolean;
  onPaths:(paths:string[])=>void; onClips:(clips:Pasted)=>void;
  onBusy:(value:boolean)=>void; notice:(text:string)=>void;
};

export function ComposerFrame(props:Props){
  const ref=useRef<HTMLDivElement>(null);
  const latest=useRef(props);
  latest.current=props;
  const [over,setOver]=useState(false);
  const capturing=useRef(false);
  useEffect(()=>{
    if(!('__TAURI_INTERNALS__' in window))return;
    let disposed=false,off:(()=>void)|undefined;
    getCurrentWebview().onDragDropEvent(({payload:event})=>{
      if(disposed)return;
      if(event.type==='leave'){setOver(false);return}
      const point=event.position;
      const target=document.elementFromPoint(point.x/window.devicePixelRatio,point.y/window.devicePixelRatio);
      const inside=!!target&&!!(ref.current?.closest('.dh-pane')||ref.current)?.contains(target)&&!target.closest('dialog');
      setOver(inside&&event.type!=='drop'&&latest.current.enabled);
      if(inside&&event.type==='drop'){
        if(latest.current.enabled)latest.current.onPaths(event.paths);
        else latest.current.notice('Phiên này chưa nhận được tệp. Antigravity chỉ nhận chữ; phiên khác thì đợi tải xong rồi thử lại.');
      }
    }).then(stop=>{if(disposed)stop();else off=stop}).catch(()=>{ /* the paperclip remains available */ });
    return ()=>{disposed=true;off?.()};
  },[]);
  async function receive(files:File[]){
    if(!props.enabled||capturing.current){props.notice('Phiên này chưa nhận được ảnh. Antigravity chỉ nhận chữ; phiên khác thì đợi tải xong rồi thử lại.');return}
    capturing.current=true;
    props.onBusy(true);
    try{
      const clips=await readPastedImages(files);
      props.onBusy(false);
      props.onClips(clips);
    }catch(error){
      props.onBusy(false);
      props.notice(error instanceof Error?error.message:'Không đọc được ảnh.');
    }finally{capturing.current=false}
  }
  function paste(event:ClipboardEvent<HTMLDivElement>){
    const files=Array.from(event.clipboardData.files);
    if(!files.length)return;
    event.preventDefault();
    void receive(files);
  }
  return <div className="dh-composer" ref={ref} data-drag={over} data-running={props.running||undefined} onPaste={paste}
    onDragOver={e=>{if(e.dataTransfer.types.includes('Files')){e.preventDefault();setOver(props.enabled)}}}
    onDragLeave={e=>{if(!(e.relatedTarget instanceof Node)||!e.currentTarget.contains(e.relatedTarget))setOver(false)}}
    onDrop={e=>{
      if(!e.dataTransfer.files.length)return;
      e.preventDefault();setOver(false);
      // Windows file paths come from Tauri. Browser drops and image drags have only File objects.
      if(!('__TAURI_INTERNALS__' in window))void receive(Array.from(e.dataTransfer.files));
    }}>
    <span className="dn-silk" aria-hidden="true"><span className="l-silk__flow"/></span>
    {over&&<div className="dn-drop">Thả tệp vào cuộc trò chuyện này</div>}
    {props.busy&&<small role="status">Đang đọc ảnh…</small>}
    {props.children}
  </div>;
}
