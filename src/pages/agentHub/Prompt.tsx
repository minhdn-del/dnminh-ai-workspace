import {useEffect,useMemo,useRef,useState} from 'react';
import {File as FileIcon,Folder,SquareSlash} from 'lucide-react';
import {hub,patch,stop,tell,untell,warm,type Identity,type Session} from './hub';
import {insertMention,matchCommands,mentionAt,recall,slashQuery} from './compose';

const again='Nhấn Esc lần nữa để dừng lượt này.';

type Row={key:string;name:string;hint?:string;file?:boolean};
type Props={s:Session;a:Identity;label:string;placeholder:string;
  /** Sends what is in the box, or `text` in its place. */
  submit:(text?:string)=>void;
  /** Commands the CLI of this account offers on its own. */
  own?:string[]};

/** The message box with what the CLIs offer while typing: "/" for commands, "@" for files, ↑ for earlier messages. */
export function Prompt({s,a,label,placeholder,submit,own}:Props){
  const box=useRef<HTMLTextAreaElement>(null);
  const [caret,setCaret]=useState(0);
  const [index,setIndex]=useState(0);
  const [closed,close]=useState<string|null>(null);
  const [found,setFound]=useState<{query:string;items:string[]}|null>(null);
  const back=useRef(0),armed=useRef(0),asked=useRef(0),place=useRef<number|null>(null);
  const pointer=useRef<{x:number;y:number}|null>(null);
  const running=!!(s.running||s.job);
  const slash=slashQuery(s.draft);
  const mention=slash===null?mentionAt(s.draft,caret):null;
  const word=mention?.query;
  useEffect(()=>{if(!s.draft)back.current=0},[s.draft]);
  // The caret goes where the inserted path ends, once React has written the new text.
  useEffect(()=>{
    if(place.current===null||!box.current)return;
    box.current.setSelectionRange(place.current,place.current);
    setCaret(place.current);place.current=null;
  },[s.draft]);
  useEffect(()=>{
    if(word===undefined||!s.folder){setFound(null);return}
    const turn=++asked.current;
    const timer=window.setTimeout(()=>{
      hub<string[]>({action:'files',folder:s.folder,query:word}).then(items=>{
        if(turn===asked.current)setFound({query:word,items:Array.isArray(items)?items.slice(0,40):[]});
      }).catch(()=>{if(turn===asked.current)setFound({query:word,items:[]})});
    },found?90:0);
    return ()=>window.clearTimeout(timer);
    // `found` only chooses the delay; asking again when it changes would loop.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  },[word,s.folder]);
  const rows=useMemo<Row[]>(()=>slash!==null
    ?matchCommands(slash,own).map(c=>({key:c.name,name:c.name,hint:c.hint}))
    :mention&&found&&found.query===word?found.items.map(path=>({key:path,name:path,file:true})):[],[slash,own,mention,found,word]);
  const note=slash===null&&mention?(!s.folder?'Chọn thư mục dự án để nhắc tệp bằng @':found&&found.query===word&&!found.items.length?'Không thấy tệp khớp “'+found.query+'”':''):'';
  const open=closed!==s.draft&&(rows.length>0||!!note);
  const at=Math.min(index,Math.max(0,rows.length-1));
  useEffect(()=>setIndex(0),[slash,word]);
  useEffect(()=>{document.getElementById('dn-suggest-'+s.id+'-'+at)?.scrollIntoView({block:'nearest'})},[at,s.id,open]);
  // The list may open under a pointer that is not moving. Only a pointer that really moves chooses a row,
  // otherwise the row that happens to lie under it would take the choice away from the keyboard.
  useEffect(()=>{pointer.current=null},[open]);
  const hover=(i:number,e:{clientX:number;clientY:number})=>{
    const was=pointer.current;
    pointer.current={x:e.clientX,y:e.clientY};
    if(was&&(was.x!==e.clientX||was.y!==e.clientY))setIndex(i);
  };
  const pick=(row:Row|undefined,complete:boolean)=>{
    if(!row)return;
    if(!row.file){
      if(complete){patch(s.id,{draft:row.name});return}
      close(null);submit(row.name);return;
    }
    if(!mention)return;
    const next=insertMention(s.draft,mention,row.name,a.kind);
    place.current=next.caret;
    // A folder stays open for the next part of the path.
    patch(s.id,{draft:next.text});
    box.current?.focus();
  };
  return <>
    {open&&<div className="dn-suggest" role="listbox" aria-label={slash!==null?'Lệnh':'Tệp trong dự án'}>
      {rows.map((row,i)=>{
        const cut=row.file?row.name.replace(/\/$/,'').lastIndexOf('/')+1:0;
        return <button type="button" role="option" id={'dn-suggest-'+s.id+'-'+i} key={row.key} aria-selected={i===at}
          onMouseDown={e=>e.preventDefault()} onMouseMove={e=>hover(i,e)} onClick={()=>pick(row,false)}>
          {row.file?(row.name.endsWith('/')?<Folder/>:<FileIcon/>):<SquareSlash/>}
          <b>{row.file?row.name.slice(cut):row.name}</b>
          <span>{row.file?row.name.slice(0,cut):row.hint}</span>
        </button>;
      })}
      {note&&<p>{note}</p>}
      {rows.length>0&&<footer>{slash!==null
        ?<><kbd>↑</kbd><kbd>↓</kbd> chọn · <kbd>Enter</kbd> chạy · <kbd>Tab</kbd> điền · Lệnh khác được gửi nguyên cho CLI</>
        :<><kbd>↑</kbd><kbd>↓</kbd> chọn · <kbd>Enter</kbd> chèn đường dẫn · <kbd>Esc</kbd> đóng</>}</footer>}
    </div>}
    <textarea ref={box} value={s.draft} aria-label={label} rows={1} placeholder={placeholder} readOnly={!!s.loading}
      aria-expanded={open} aria-autocomplete="list"
      onChange={e=>{setCaret(e.target.selectionStart);close(null);patch(s.id,{draft:e.target.value,dispatchError:undefined});if(e.target.value.trim())warm(s.id)}}
      onSelect={e=>setCaret(e.currentTarget.selectionStart)}
      onBlur={()=>close(s.draft)}
      onFocus={()=>close(null)}
      onKeyDown={e=>{
        if(e.nativeEvent.isComposing)return;
        const plain=!e.shiftKey&&!e.altKey&&!e.ctrlKey&&!e.metaKey;
        if(open&&rows.length){
          if(plain&&(e.key==='ArrowDown'||e.key==='ArrowUp')){e.preventDefault();setIndex((at+(e.key==='ArrowDown'?1:rows.length-1))%rows.length);return}
          if(plain&&(e.key==='Enter'||e.key==='Tab')){e.preventDefault();pick(rows[at],e.key==='Tab');return}
        }
        if(open&&e.key==='Escape'){e.preventDefault();e.stopPropagation();close(s.draft);return}
        if(e.key==='Enter'&&!e.shiftKey){e.preventDefault();submit();return}
        if(e.key==='Escape'&&running&&!s.draft){
          // As in the CLIs, Esc stops the turn. A second press confirms it, so a stray key cannot.
          e.preventDefault();
          if(Date.now()-armed.current<2500){armed.current=0;untell(again);void stop(s)}
          else{
            // The offer lasts as long as the second press counts, then the notice goes with it.
            armed.current=Date.now();tell(again);
            window.setTimeout(()=>untell(again),2500);
          }
          return;
        }
        if(plain&&(e.key==='ArrowUp'||e.key==='ArrowDown')){
          const next=recall(s.log,back.current,e.key==='ArrowUp'?1:-1,s.draft);
          if(next){e.preventDefault();back.current=next.at;patch(s.id,{draft:next.text})}
        }
      }}/>
  </>;
}
