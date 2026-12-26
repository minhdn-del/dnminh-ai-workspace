import {Fragment,memo,useEffect,useRef,useState,type RefObject} from 'react';
import {ArrowRightLeft,BookOpen,Copy,CornerUpLeft,Quote,SearchCheck,Undo2} from 'lucide-react';
import {writeText} from '@tauri-apps/plugin-clipboard-manager';
import type {DraftFiles} from './attachments';
import {AttachmentTray} from './AttachmentTray';
import {hub,tell,type RecordLine,type Session} from './hub';
import {Message} from './Message';
import {clean} from './operations';
import {TurnProgress} from './TurnProgress';

/** What the buttons under a message do. One object for the life of the conversation. */
export type RowActions={
  /** Puts a text in the message box. */
  edit:(text:string)=>void;
  quote:(text:string)=>void;
  remember:(text:string)=>void;
  /** Hands an answer to another session. */
  relay:(text:string)=>void;
  /** Has another AI check the last answer. */
  review:()=>void;
  /** Takes the conversation back to before a message. */
  back:(row:RecordLine)=>void;
};
export const previewImage=(path:string)=>hub<string>({action:'attachmentPreview',path});

const copy=(text:string)=>void writeText(text).then(()=>tell('Đã sao chép.')).catch(e=>tell(String(e)));
/** The part of a message the person has marked, or all of it. */
function excerpt(el:HTMLElement,text:string){
  const selection=window.getSelection();
  const selected=selection?.rangeCount&&!selection.isCollapsed&&el.contains(selection.anchorNode)&&el.contains(selection.focusNode)?selection.toString():'';
  return clean((selected||text).trim());
}

type RowProps={
  row:RecordLine;
  /** Read off the row by the list: both are filled in on the same object while a turn runs. */
  detail?:string; turn?:string;
  found:boolean; answer:boolean; back:boolean; keepsake:boolean; relay:boolean; reviewer:string; media?:DraftFiles; actions:RowActions;
};
const LogRow=memo(function LogRow({row,detail,turn,found,answer,back,keepsake,relay,reviewer,media,actions}:RowProps){
  return <div data-match={found} className={'dh-msg '+row.type} data-answer={answer?'':undefined}>
    {media&&<AttachmentTray media={media} read={previewImage}/>}
    {row.type==='reply'?<Message text={row.text}/>:<div>{row.text}</div>}
    {detail&&<details className="tm-prompt"><summary>{row.type==='you'?'Xem nội dung đã gửi':row.type==='note'?'Xem nội dung Workspace gửi cho AI':'Xem lệnh AI gửi Workspace'}</summary>{detail}</details>}
    {row.type==='you'&&<div className="dh-buttons dh-mine">
      <button title="Sao chép tin nhắn" aria-label="Sao chép tin nhắn" onClick={()=>copy(row.text)}><Copy/></button>
      <button title="Soạn lại tin này" aria-label="Soạn lại tin này" onClick={()=>actions.edit(row.text)}><CornerUpLeft/></button>
      {turn&&back&&<button title="Đưa hội thoại về trước tin này để sửa và gửi lại. Tệp đã sửa vẫn giữ nguyên." aria-label="Sửa từ đây"
        onClick={()=>actions.back(row)}><Undo2/></button>}
    </div>}
    {row.type==='reply'&&<div className="dh-buttons">
      <button title="Sao chép toàn bộ câu trả lời" aria-label="Sao chép toàn bộ câu trả lời" onClick={()=>copy(row.text)}><Copy/></button>
      <button title="Trích dẫn: bôi đen đoạn cần trích hoặc dùng cả câu trả lời" aria-label="Trích dẫn" onMouseDown={e=>e.preventDefault()}
        onClick={e=>actions.quote(excerpt(e.currentTarget.closest<HTMLElement>('.dh-msg')!,row.text))}><Quote/><span>Trích dẫn</span></button>
      {keepsake&&<button title="Ghi nhớ: thêm đoạn đang chọn hoặc cả câu trả lời vào ghi nhớ dự án" aria-label="Ghi nhớ" onMouseDown={e=>e.preventDefault()}
        onClick={e=>actions.remember(excerpt(e.currentTarget.closest<HTMLElement>('.dh-msg')!,row.text))}><BookOpen/><span>Ghi nhớ</span></button>}
      {relay&&<button title="Chuyển kết quả sang phiên khác" aria-label="Chuyển kết quả" onClick={()=>actions.relay(row.text)}><ArrowRightLeft/><span>Chuyển kết quả</span></button>}
      {reviewer&&<button title={reviewer+' đọc lại câu trả lời và tệp thật, không sửa gì. Có dùng thêm lượt của tài khoản đó.'} onClick={actions.review}><SearchCheck/>Nhờ AI khác kiểm lại</button>}
    </div>}
  </div>;
});

// A row keeps its place in React when older rows leave the front of a long conversation.
const numbers=new WeakMap<object,number>();
let serial=0;
const numberOf=(row:object)=>{
  let n=numbers.get(row);
  if(n===undefined)numbers.set(row,n=++serial);
  return n;
};

/** How many messages are drawn at first, and with each step back into the past. */
const PAGE=40;
/** The messages of a session. The older ones of a long conversation are drawn when the person goes back to them. */
export const Conversation=memo(function Conversation({log,sent,hit,searching,follow,box,back,keepsake,relay,reviewer,actions}:{
  log:RecordLine[]; sent:Session['lastFiles']; hit?:number; searching:boolean; follow:()=>void; box:RefObject<HTMLDivElement|null>;
  back:boolean; keepsake:boolean; relay:boolean;
  /** Who would check the last answer. Empty while that is not on offer. */
  reviewer:string; actions:RowActions;
}){
  const [first,setFirst]=useState<RecordLine|undefined>(()=>log[log.length-PAGE]);
  const [size,setSize]=useState(log.length);
  if(size!==log.length){
    setSize(log.length);
    // A saved conversation has just been read. One that grows message by message stays whole.
    if(log.length-size>PAGE)setFirst(log[log.length-PAGE]);
  }
  // Searching looks at everything, so everything is there to be scrolled to. It stays when the search closes.
  if(searching&&first&&log.length)setFirst(undefined);
  const start=first&&!searching?Math.max(0,log.indexOf(first)):0;
  const older=useRef<HTMLDivElement>(null);
  useEffect(()=>{
    if(!start||!older.current)return;
    const watch=new IntersectionObserver(seen=>{
      if(seen.some(entry=>entry.isIntersecting))setFirst(log[Math.max(0,start-PAGE)]);
    },{root:box.current,rootMargin:'1200px 0px 0px'});
    watch.observe(older.current);
    return ()=>watch.disconnect();
  },[start,log,box]);
  const last=log[log.length-1];
  return <>
    {start>0&&<div ref={older} className="dn-older">Đang mở {start} tin cũ hơn…</div>}
    {log.slice(start).map((row,i)=><Fragment key={numberOf(row)}>
      <LogRow row={row} detail={row.detail} turn={row.turn} found={start+i===hit} answer={row===last&&row.type==='reply'} back={back}
        keepsake={keepsake} relay={relay} reviewer={row===last?reviewer:''} media={sent?.prompt===row?sent.media:undefined} actions={actions}/>
      {(row.type==='you'||row.type==='note')&&<TurnProgress prompt={row} follow={follow} pinned/>}
    </Fragment>)}
  </>;
});
