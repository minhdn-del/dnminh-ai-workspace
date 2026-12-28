import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  ChevronUp, ArrowDown, ChevronDown, FolderOpen, Plus, SlidersHorizontal, UsersRound, X, History, Workflow,
} from 'lucide-react';
import { Button, confirmAction, foldText, Segmented, showToast } from '../../ui';
import { HeadingActions } from '../../components/layout/HeadingActions';
import {
  available, addToDraft, bootAgentHub, canAttach, canCompose, canSend, folder, keyOf, kindOfKey, labelOf, loadHistory, nameOf, openPanel, patch, review, reviewerOf, rewind, run, same, sendChat, short, slotLabel, tell, useBoard, zoom, session as sessionOf, type Identity, type Session,
} from './hub';
import { flushed, ops, persist } from './operations';
import { candidates, focusTarget, remaining } from './coordination';
import { shortLeft, spent } from './workspace';
import { commandOf } from './compose';
import { setStepsView, stepsView } from './activity';
import { shownAs, withoutFile } from './attachments';
import { Accounts } from './Accounts';
import { Activity } from './ActivityPage';
import { Approval } from './Approval';
import { AttachmentTray, ComposerFrame } from './AttachmentTray';
import { Business } from './Business';
import { ChatBar, Queue } from './ChatBar';
import { Connections } from './Connections';
import { Conversation, previewImage, type RowActions } from './Conversation';
import { Dispatch } from './Dispatch';
import { FileHost } from './files';
import { logo } from './identity';
import { Memory } from './MemoryPage';
import { LastStop } from './LastStop';
import { LiveAnswer } from './LiveAnswer';
import { NextStep } from './NextStep';
import { Operations } from './OperationsBoard';
import { PaneHead } from './PaneHead';
import { Plans } from './Plans';
import { Prompt } from './Prompt';
import { MoveDock, QuotaDock } from './QuotaDock';
import { Quotas } from './Quotas';
import { Results } from './Results';
import { Jump, OpenSession, Relay, Resume, SendTogether, Shortcuts } from './SessionDialogs';
import { changeSide, pickSide, useShown } from './side';
import { Stage } from './SidePanel';
import { Overview, TeamStatus } from './Teams';
import { PinnedPlan } from './TurnProgress';
import { UnderBar, type Chip } from './UnderBar';
import { useChatScroll } from './useChatScroll';
import './hub.css';
import './chat.css';
import './work.css';

/** A notice that floats over the page and leaves on its own, so it never pushes the conversation down. */
function Toast({text}:{text:string}){
  const [held,hold]=useState(false);
  useEffect(()=>{
    if(held)return;
    // A path or an error is read, not glanced at: longer text stays longer.
    const timer=window.setTimeout(()=>tell(''),Math.min(15000,4500+text.length*50));
    return ()=>window.clearTimeout(timer);
  },[text,held]);
  return <div className="dh-note dh-toast" role="status" onMouseEnter={()=>hold(true)} onMouseLeave={()=>hold(false)}>
    <span>{text}</span>
    <button aria-label="Đóng thông báo" onClick={()=>tell('')}><X/></button>
  </div>;
}
/** The tabs of the Work section. */
const work={activity:Activity,board:Operations,review:Results,plans:Plans,memory:Memory,shop:Business} as const;

const ideas=[
  ['Tóm tắt dự án','Đọc cấu trúc dự án và tóm tắt các phần chính.'],
  ['Xem lại thay đổi','Rà soát thay đổi hiện tại, nêu rủi ro kèm tệp và dòng.'],
  ['Chia việc cho nhiều phiên','Chia việc cho các tài khoản khác để kiểm tra song song các thay đổi hiện tại, rồi tổng hợp kết quả cho tôi.'],
] as const;
const Pane = memo(function Pane({ s, a, onAccounts, multiple, focus, suggestion, own }: {
  s: Session; a: Identity; onAccounts: () => void; multiple: boolean; focus: boolean;
  suggestion?:Identity;
  /** Commands this account's CLI offers on its own. */
  own?:string[];
}) {
  const [overview,setOverview] = useState(false);
  const [help,setHelp]=useState(false),[resuming,setResuming]=useState(false);
  const [search,find]=useState<string|null>(null);
  const [position,move]=useState(0);
  const query=foldText(search?.trim()||'');
  const matches=useMemo(()=>query?s.log.flatMap((item,index)=>foldText(item.text).includes(query)?[index]:[]):[],[query,s.log]);
  const hit=matches[position];
  useEffect(()=>{
    if(hit===undefined)return;
    bottom.current?.querySelector('[data-match="true"]')?.scrollIntoView({block:'nearest'});
  },[hit,search]);
  const jump=(step:number)=>{if(matches.length)move(i=>(i+step+matches.length)%matches.length)};
  const remember=async(text:string)=>{
    const old=ops().notes[s.folder]||'';
    const next=[old,text].filter(Boolean).join('\n');
    if(next.length>3000)return tell('Ghi nhớ tối đa 3.000 ký tự. Bôi đen đoạn ngắn hơn rồi thử lại.');
    if(!await confirmAction({title:'Thêm vào ghi nhớ của '+short(s.folder)+'?',text:<>AI sẽ thấy ghi nhớ này ở các lượt sau trong dự án.<br/><br/>{text.length>400?text.slice(0,400)+'…':text}</>,action:'Thêm'}))return;
    if(!persist({notes:{...ops().notes,[s.folder]:next}})||!await flushed())return tell('Chưa lưu được ghi nhớ.');
    tell('Đã thêm vào ghi nhớ của '+short(s.folder)+'.');
  };
  const [chip, set] = useState<Chip>(''), [relay, pass] = useState('');
  const {box:bottom,flow,away,follow,onScroll,begin,toEnd}=useChatScroll(search!==null,!!(s.running||s.job));
  useEffect(follow,[follow,s.log,s.ticket,s.step,s.steering,focus]);
  const title = s.title || nameOf(a.kind);
  const empty = !s.log.length && !s.job;
  const small = multiple && !focus;
  const account = [nameOf(a.kind), slotLabel(a)].filter(Boolean).join(' ');
  const can = canCompose(s,a);
  const waiting=!!(s.running||s.job)&&(!!s.draft.trim()||!!s.files?.length)&&!s.addingImages;
  const shown = useShown(s.id, !small);
  /** The panel follows the session that is touched. Its own button decides for itself. */
  const touch = (event: { target: EventTarget }) => {
    if (!(event.target as Element).closest('.dn-side-toggle')) changeSide(side => pickSide(side, s.id));
  };
  const idle=!s.running&&!s.job&&!s.loading;
  /** Sends what is in the box, or `text` in its place. Commands that open something are handled here. */
  const submit=(text?:string)=>{
    const word=commandOf(text??s.draft);
    if(word?.where==='window'&&!s.files?.length){
      patch(s.id,{draft:''});
      if(word.name==='/model')set('model');else if(word.name==='/help')setHelp(true);else setResuming(true);
      return;
    }
    if(text!==undefined)patch(s.id,{draft:text});
    else if(!word&&!can&&!waiting)return;
    begin();
    sendChat(s,a);
  };
  // The conversation is drawn again when its rows change, not at every letter typed below it:
  // what its buttons do stays the same object and reads the session as it is at that moment.
  const said=useRef({s,remember,edit:(_:string)=>{}});
  said.current={s,remember,edit:text=>{patch(s.id,{draft:text});bottom.current?.closest('article')?.querySelector('textarea')?.focus()}};
  const actions=useMemo<RowActions>(()=>({
    edit:text=>said.current.edit(text),
    quote:text=>{
      const draft=said.current.s.draft;
      said.current.edit((draft?draft+'\n\n':'')+'Trích dẫn để tham khảo\n> '+text.replace(/\n/g,'\n> ')+'\n\n');
    },
    remember:text=>void said.current.remember(text),
    relay:pass,
    review:()=>void review(said.current.s.id),
    back:row=>void confirmAction({title:'Sửa từ tin này?',text:'Tin này và mọi lượt sau nó rời khỏi hội thoại, AI không còn nhớ nữa. Tệp đã sửa vẫn giữ nguyên.',action:'Sửa từ đây',danger:true})
      .then(yes=>{if(yes)void rewind(said.current.s.id,row)}),
  }),[]);
  const last=s.log[s.log.length-1];
  const next=idle&&!s.ticket&&last?.type==='reply'?last.next:undefined;
  const settle=(value:typeof next)=>patch(s.id,{log:s.log.map(row=>row===last?{...row,next:value}:row)},true);
  const hideNext=()=>{
    settle(undefined);
    showToast({message:'Đã ẩn. Bạn vẫn nhắn tiếp như thường.',action:{label:'Hoàn tác',onAction:()=>{
      // Only while that answer is still the last word: the box belongs to it.
      const now=sessionOf(s.id),at=now?.log[now.log.length-1];
      if(now&&at?.type==='reply'&&at.text===last?.text)patch(s.id,{log:[...now.log.slice(0,-1),{...at,next}]},true);
    }}});
  };
  return (
    <article className="dh-pane" data-state={s.ticket ? 'ask' : s.running || s.job ? 'busy' : undefined} data-empty={empty || undefined} data-picked={shown && small || undefined}
      onPointerDownCapture={touch} onFocusCapture={touch}
      onKeyDown={e=>{
        if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='f'&&!empty){
          e.preventDefault();find('');move(0);e.currentTarget.querySelector<HTMLInputElement>('.dh-find input')?.focus();
        }
        if((e.ctrlKey||e.metaKey)&&!e.shiftKey&&!e.altKey&&e.key.toLowerCase()==='o'){
          // As in Claude Code: one key between the full transcript and the short one.
          e.preventDefault();
          const next=stepsView()==='full'?'brief':'full';
          setStepsView(next);tell(next==='full'?'Hiện đầy đủ các bước AI làm.':'Chỉ hiện tóm tắt các bước. Ctrl O để hiện lại.');
        }
      }}>
      <PaneHead s={s} a={a} title={title} small={small} multiple={multiple} focus={focus} searching={search!==null}
        search={()=>{find(search===null?'':null);move(0)}} older={()=>setResuming(true)} help={()=>setHelp(true)} gather={()=>setOverview(true)}/>
      {search!==null&&<div className="dh-find">
        <input className="l-input" autoFocus value={search} aria-label="Tìm trong tin đã tải" placeholder="Tìm trong phiên này" onChange={e=>{find(e.target.value);move(0)}}
          onKeyDown={e=>{if(e.key==='Escape')find(null);if(e.key==='Enter')jump(e.shiftKey?-1:1)}}/>
        <small>{matches.length?position+1+'/'+matches.length:query?'Không thấy':''}</small>
        <Button variant="quiet" iconOnly aria-label="Chỗ trước" title="Chỗ trước" disabled={!matches.length} onClick={()=>jump(-1)}><ChevronUp size={18}/></Button>
        <Button variant="quiet" iconOnly aria-label="Chỗ sau" title="Chỗ sau" disabled={!matches.length} onClick={()=>jump(1)}><ChevronDown size={18}/></Button>
        <Button variant="quiet" iconOnly aria-label="Đóng tìm kiếm" title="Đóng tìm kiếm" onClick={()=>find(null)}><X size={17}/></Button>
      </div>}
      <div
        className="dh-chat"
        ref={bottom}
        onScroll={onScroll}
      >
        <FileHost folder={s.folder}><div className="dh-flow" ref={flow}>
        {empty && <div className="dh-empty">
          <strong>{s.thread?'Tiếp tục hội thoại':'Hôm nay bạn muốn làm gì?'}</strong>
          <p>{s.thread?'Nhắn tiếp là AI nhớ phần đã trao đổi.':s.folder?'Phiên này chạy trong '+short(s.folder)+' bằng '+account+'.'
            :a.kind==='agy'?'Chọn thư mục dự án rồi giao việc.':'Chưa cần chọn thư mục. Có thể nhờ AI tìm và mở dự án.'}</p>
        </div>}
        <Conversation log={s.log} sent={s.lastFiles} hit={hit} searching={search!==null} follow={follow} box={bottom}
          back={a.kind==='codex'&&idle} keepsake={!!s.folder} relay={multiple} reviewer={idle&&!s.ticket&&!s.branch&&a.kind!=='agy'?reviewerOf(s):''} actions={actions}/>
        {s.job && <TeamStatus s={s}/>}
        <LiveAnswer id={s.id} follow={follow}/>
        {s.steering?.map((message,i)=><div key={'steer'+i} className="dh-msg you tm-steering" title="AI nhận tin này ở bước kế tiếp của lượt đang chạy">
          <div>{shownAs(message)}</div><small>Đang đưa vào lượt đang chạy…</small></div>)}
        </div></FileHost>
      </div>
      <div className="dn-jump" data-shown={away&&search===null}>
        <button type="button" tabIndex={away&&search===null?0:-1} title="Xuống cuối" aria-label="Xuống cuối" onClick={toEnd}><ArrowDown/></button>
      </div>
      {(s.dispatchError||s.distribution)&&<div className="dh-route" role="status">
        <Workflow/><span>{s.dispatchError||s.distribution}</span>
      </div>}
      {(s.running||s.job)&&!shown&&<PinnedPlan log={s.log} waiting={!!s.ticket} small={multiple&&!focus}/>}
      {s.ticket && <Approval key={s.ticket} s={s}/>}
      {next&&<NextStep next={next} hide={hideNext} send={text=>{begin();void run(s.id,{text})}}/>}
      {empty&&!s.thread&&!!s.folder&&!small&&<LastStop key={s.folder} folder={s.folder} disabled={!available(a)||!!s.loading} send={text=>{begin();void run(s.id,{text})}}/>}
      <MoveDock s={s}/>
      <QuotaDock s={s} a={a} suggestion={suggestion} onAccounts={onAccounts}/>
      <Queue s={s}/>
      {!a.pending && !available(a) ? <Button className="dh-sign" onClick={onAccounts}><UsersRound size={17}/>Kiểm tra tài khoản</Button> : (
        <ComposerFrame key={s.id} enabled={canAttach(s)} busy={s.addingImages} running={!!(s.running||s.job)} notice={tell}
          onBusy={addingImages=>patch(s.id,{addingImages})}
          onPaths={paths=>addToDraft(s,paths)} onClips={clips=>addToDraft(s,[],clips)}>
          <AttachmentTray media={s} read={previewImage} remove={path=>patch(s.id,withoutFile(s,path))}/>
          <Prompt s={s} a={a} label={'Yêu cầu cho ' + title} own={own} submit={submit}
            placeholder={s.ticket?'Hoặc dặn AI làm khác đi…':s.running||s.job?'Dặn thêm trong lúc AI làm…':next?'Hoặc trả lời theo ý bạn…'
              :small||a.kind==='agy'?'Giao việc…':'Giao việc… gõ / để xem lệnh, @ để nhắc tới tệp'}/>
          <ChatBar s={s} a={a} small={small} can={can} waiting={waiting} submit={()=>submit()}/>
        </ComposerFrame>
      )}
      <UnderBar s={s} a={a} chip={chip} open={set} manage={onAccounts}/>
      {empty && !small && <div className="dn-ideas">
        {s.thread ? a.kind!=='agy' && <Button disabled={s.loading||!available(a)} onClick={()=>loadHistory(s.id)}><History size={16}/>{s.loading?'Đang tải…':'Xem lại hội thoại'}</Button>
          : s.folder ? ideas.map(([label,draft])=><Button key={label} disabled={!!s.draft} onClick={()=>{
              patch(s.id,{draft});bottom.current?.closest('article')?.querySelector('textarea')?.focus();
            }}>{label}</Button>)
          : <Button onClick={()=>void folder(s.id)}><FolderOpen size={16}/>Chọn thư mục</Button>}
        {!s.thread&&a.kind!=='agy'&&available(a)&&<Button variant="quiet" onClick={()=>setResuming(true)}><History size={16}/>Tiếp tục hội thoại cũ</Button>}
      </div>}
      {help && <Shortcuts kind={a.kind} close={()=>setHelp(false)}/>}
      {resuming && <Resume s={s} a={a} close={()=>setResuming(false)}/>}
      {overview && <Overview current={s} close={()=>setOverview(false)}/>}
      {relay && <Relay text={relay} s={s} close={() => pass('')} />}
    </article>
  );
});
export default function AgentHubPage() {
  const b = useBoard();
  const root=useRef<HTMLElement>(null);
  useEffect(()=>{
    const handle=(e:KeyboardEvent)=>{
      if(e.defaultPrevented||e.isComposing||e.altKey||!e.shiftKey||!(e.ctrlKey||e.metaKey)||e.key.toLowerCase()!=='k'||
         !root.current?.getClientRects().length||document.querySelector('dialog[open],[aria-modal="true"]'))return;
      e.preventDefault();openPanel('jump');
    };
    window.addEventListener('keydown',handle);
    return ()=>window.removeEventListener('keydown',handle);
  },[]);
  useEffect(() => {
    bootAgentHub();
  }, []);
  const ready = b.sessions.filter((s) => !s.running && !s.job && canSend(s, b.accounts));
  const visible = b.focus ? b.sessions.filter((s) => s.id === b.focus) : b.sessions;
  const openAccounts = useCallback(() => openPanel('accounts'), []);
  const close = () => openPanel();
  const target = focusTarget(b.sessions, b.focusProject ?? b.folder);
  const currentFolder = b.view !== 'agents' ? b.folder : b.focus ? visible[0]?.folder : target?.folder ?? b.folder;
  const matches = candidates(b.accounts,b.sessions);
  const identity = (s: Session): Identity => b.accounts.find((x) => keyOf(x) === s.key) || {
    kind: kindOfKey(s.key),
    slot: s.key,
    installed: true,
    pending: b.refreshing,
    error: 'Không tìm thấy hồ sơ',
  };
  const Work = b.view in work ? work[b.view as keyof typeof work] : undefined;
  return (
    <section ref={root} className="dh">
      {b.panel==='jump' && <Jump close={close}/>}
      {b.view==='agents' && b.sessions.length>0 && <HeadingActions>
        <Segmented label="Cách xem" value={b.focus?'one':'many'} options={[{value:'one',label:'Một phiên'},{value:'many',label:'Nhiều phiên'}]}
          onValueChange={value=>zoom(value==='one'?target.id:'')}/>
      </HeadingActions>}
      {Work && <HeadingActions><Button variant="quiet" onClick={()=>openPanel('controls')}><SlidersHorizontal size={17}/>Điều phối</Button></HeadingActions>}
      {b.notice && <Toast text={b.notice}/>}
      {b.view==='agents' && b.sessions.length>1 && (
        <div className="dh-tabs" role="tablist" aria-label="Phiên đang mở">
          {b.sessions.map((s) => (
            <button key={s.id} role="tab" aria-selected={b.focus === s.id} title={s.folder||undefined}
              className={(b.focus === s.id ? 'current ' : '')+(s.ticket ? 'ask' : s.running||s.job ? 'busy' : s.unread ? 'fresh' : '')} onClick={() => zoom(s.id)}>
              <i/>{s.question ? 'Cần trả lời · ' : s.ticket ? 'Cần duyệt · ' : s.unread ? 'Mới · ' : ''}
              <span>{s.title || labelOf(s.key)}</span>
            </button>
          ))}
        </div>
      )}
      {Work ? <Work/> : b.view==='connections' ? <Connections/> : b.view==='usage' ? <Quotas manage={openAccounts}/> : visible.length ? (
        <Stage sessions={visible} alone={visible.length===1} first={target.id} identity={identity}><div className={'dh-grid ' + (visible.length === 1 ? 'one' : visible.length > 2 ? 'many' : '')}>
          {visible.map((s) => {
            const a = identity(s);
            const suggested=((shortLeft(a)??100)<=10||spent(a)) && !s.job && !s.running
              ? matches.find(x=>!same(x,a)&&(remaining(x)??0)>0&&(shortLeft(x)??100)>10):undefined;
            return <Pane key={s.id} s={s} a={a} onAccounts={openAccounts} suggestion={suggested}
              multiple={b.sessions.length > 1} focus={!!b.focus} own={b.commands?.[a.kind]} />;
          })}
        </div></Stage>
      ) : (
        <div className="dh-empty dh-welcome">
          <div className="dh-buttons">{logo({kind:'codex'},32)}{logo({kind:'claude'},32)}{logo({kind:'agy'},32)}</div>
          <strong>{b.refreshing ? 'Đang kết nối…' : 'Mở phiên đầu tiên'}</strong>
          <p>Chọn một tài khoản, rồi giao việc như nhắn tin.</p>
          <Button variant="primary" onClick={openAccounts}><Plus size={17}/>Chọn tài khoản</Button>
        </div>
      )}
      {b.panel==='open' && <OpenSession start={currentFolder||''} manage={openAccounts} close={close}/>}
      {b.panel==='controls' && <Dispatch close={close}/>}
      {b.panel==='accounts' && <Accounts close={close} />}
      {b.panel==='batch' && <SendTogether ready={ready} close={close}/>}
    </section>
  );
}
