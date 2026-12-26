import { Fragment, memo, useCallback, useEffect, useRef, useState } from 'react';
import {
  Copy, CornerUpLeft, Undo2, ChevronRight, Quote, BookOpen, ChevronUp, ArrowDown, ChevronDown, FolderOpen, LayoutGrid, Maximize2, Plus, RefreshCw, UsersRound, X, Send, ArrowRightLeft, History, Workflow, CircleCheck,
} from 'lucide-react';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { Button, foldText, showToast } from '../../ui';
import { HeadingActions } from '../../components/layout/HeadingActions';
import {
  available, addToDraft, bootAgentHub, canAttach, canCompose, canSend, folder, keyOf, kindOfKey, labelOf, listed, loadHistory, nameOf, patch, refresh, rewind, run, same, sendChat, short, slotLabel, tell, useBoard, zoom, hub as invokeHub, session as sessionOf, type Identity, type Session,
} from './hub';
import { clean, flushed, ops, persist } from './operations';
import { candidates, focusTarget, railOrder, remaining } from './coordination';
import { shortLeft, spent } from './workspace';
import { commandOf } from './compose';
import { setStepsView, stepsView } from './activity';
import { plain } from './chatMarkdown';
import { withoutFile } from './attachments';
import { Accounts } from './Accounts';
import { Approval } from './Approval';
import { AttachmentTray, ComposerFrame } from './AttachmentTray';
import { ChatBar, Queue } from './ChatBar';
import { Connections } from './Connections';
import { ControlRoom } from './ControlRoom';
import { FileHost } from './files';
import { logo, Quota, state } from './identity';
import { Message } from './Message';
import { NextStep } from './NextStep';
import { Operations } from './OperationsBoard';
import { PaneHead } from './PaneHead';
import { Prompt } from './Prompt';
import { QuotaDock } from './QuotaDock';
import { Jump, OpenSession, Relay, Resume, SendTogether, Shortcuts } from './SessionDialogs';
import { SessionSettings } from './SessionSettings';
import { Overview, TeamStatus } from './Teams';
import { PinnedPlan, TurnDigest, TurnProgress } from './TurnProgress';
import { Usage } from './Usage';
import { useChatScroll } from './useChatScroll';
import './hub.css';
import './chat.css';

const previewImage=(path:string)=>invokeHub<string>({action:'attachmentPreview',path});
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
function Face({ mood }: {mood: 'idle'|'busy'|'ask'|'done'|'error'}) {
  return <svg className={'ws-face '+mood} width="54" height="46" viewBox="0 0 48 40" fill="none" aria-hidden="true">
    <path d="M24 9V5" stroke="currentColor" strokeWidth="2.5" />
    <circle className="ws-beacon" cx="24" cy="4" r="3" fill="currentColor"/>
    <rect x="2" y="17" width="44" height="11" rx="4" fill="currentColor" opacity=".48"/>
    <rect x="6" y="9" width="36" height="27" rx="11" fill="currentColor"/>
    <rect x="10" y="13" width="28" height="19" rx="8" fill="var(--bg-secondary)"/>
    <g className="ws-eyes" stroke="currentColor" strokeWidth="3" strokeLinecap="round">
      <path d={mood==='done'?'M15 22q3-6 6 0 M27 22q3-6 6 0':mood==='error'?'M16 19l3 2 M32 19l-3 2':'M18 19v3 M30 19v3'}/>
    </g>
    <path stroke="currentColor" strokeLinecap="round" strokeWidth="1.7" d={mood==='error'?'M21 28q3-3 6 0':mood==='ask'?'M23 27a1 1 0 1 0 2 0a1 1 0 1 0-2 0':'M21 26q3 3 6 0'}/>
  </svg>
}

const filters=[['all','Tất cả'],['busy','Đang làm'],['ask','Cần bạn'],['done','Đã xong']] as const;
/** Where a session stands, for the pages that list sessions. */
function standing(s: Session) {
  if(s.ticket)return {mood:'ask',label:s.question?'Chờ trả lời':'Chờ duyệt'} as const;
  if(s.running||s.job||s.loading)return {mood:'busy',label:'Đang làm'} as const;
  const last=s.log[s.log.length-1];
  if(last?.type==='error')return {mood:'error',label:'Lỗi'} as const;
  if(last?.type==='reply')return {mood:'done',label:'Đã trả lời'} as const;
  return {mood:'idle',label:s.draft?'Đang soạn':'Sẵn sàng'} as const;
}

function WorkspaceView({openAccounts}:{openAccounts:()=>void}) {
  const {sessions,view,accounts,refreshing,checking}=useBoard();
  const [relay,pass]=useState<{session:Session,text:string}>();
  const [only,filter]=useState<typeof filters[number][0]>('all');
  const review=view==='review';
  if(view==='usage')return <div className="ws-page">
    <div className="ws-heading"><div><h2>Hạn mức</h2><p>Phần còn lại do từng CLI báo về. Muốn app tự đổi tài khoản thì tích “Tự đổi tk” dưới ô soạn tin của phiên.</p></div>
      <button className="outlined" onClick={refresh} disabled={refreshing||!!checking.length}><RefreshCw className={refreshing?'dh-spin':''}/> Làm mới</button></div>
    <div className="ws-list">{listed(accounts).map(a=><div className="ws-row" key={keyOf(a)}>
      {logo(a,22)}<div><b>{nameOf(a.kind)} {slotLabel(a)}</b><small>{state(a)}</small></div>
      {available(a) && a.quota?.some(Boolean) ? <Quota a={a}/> : a.usage ? <pre>{a.usage}</pre> : <button className="outlined" onClick={openAccounts}>{a.logged?'Chi tiết':'Tài khoản'}</button>}
    </div>)}</div>
  </div>;
  const all=railOrder(sessions.filter(s=>!review||s.log.some(item=>item.type==='reply')));
  const stands=new Map(all.map(s=>[s.id,standing(s)]));
  const matches=(s:Session,id:typeof only)=>id==='all'||(id==='done'?stands.get(s.id)!.mood==='done'||stands.get(s.id)!.mood==='error':stands.get(s.id)!.mood===id);
  const rows=review?all:all.filter(s=>matches(s,only));
  return <div className="ws-page">
    <div className="ws-heading">
      <div><h2>{review?'Kết quả':'Hoạt động'}</h2>
        <p>{review?'Câu trả lời cuối của từng phiên, để bạn kiểm tra hoặc chuyển cho phiên khác.':'Mỗi phiên đang làm gì: yêu cầu gần nhất, các bước AI vừa làm và câu trả lời.'}</p></div>
      {!review&&all.length>0&&<div className="ws-filter" role="group" aria-label="Lọc phiên">
        {filters.map(([id,label])=>{
          const n=all.filter(s=>matches(s,id)).length;
          return <button key={id} aria-pressed={only===id} disabled={!n&&only!==id} onClick={()=>filter(id)}>{label}<small>{n}</small></button>;
        })}
      </div>}
    </div>
    {!rows.length && <div className="ws-blank"><Face mood="idle"/>{review?'Chưa có kết quả':all.length?'Không có phiên nào ở mục này':'Chưa có phiên'}</div>}
    {rows.map(s=>{
      const result=[...s.log].reverse().find(line=>line.type==='reply');
      const final=!!result && result===s.log[s.log.length-1] && !s.running && !s.job;
      const a=accounts.find(x=>keyOf(x)===s.key);
      const stand=stands.get(s.id)!;
      const open=<button className={s.ticket?'primary':'outlined'} onClick={()=>zoom(s.id)}>{s.question?'Trả lời câu hỏi':s.ticket?'Duyệt yêu cầu':'Xem phiên'}<ChevronRight/></button>;
      if(review&&result)return <article className="ws-result" key={s.id}>
        <div className="ws-row">
          {a&&logo(a,21)}
          <div><b>{s.title||labelOf(s.key)}</b><small>{short(s.folder)||'Chưa chọn dự án'}</small></div>
          {open}
        </div>
        {!final && <small>Phản hồi trước hoặc chưa hoàn chỉnh</small>}
        <Message text={result.text}/>
        {final && <button className="outlined" aria-pressed={!!s.accepted} onClick={()=>patch(s.id,{accepted:!s.accepted})}><CircleCheck/>{s.accepted?'Đã nghiệm thu':'Xác nhận đã kiểm tra'}</button>}
        {sessions.length>1 && <button className="outlined" onClick={()=>pass({session:s,text:result.text})}><ArrowRightLeft/>Chuyển kết quả</button>}
      </article>;
      // The last thing asked, what the AI did about it, and how it ended.
      let at=-1;
      for(let n=s.log.length-1;n>=0;n--)if(s.log[n].type==='you'){at=n;break}
      const asked=s.log[at];
      const ended=stand.mood==='busy'||stand.mood==='ask'?undefined:s.log.slice(at+1).reverse().find(line=>line.type==='reply'||line.type==='error');
      return <article className="ws-result ws-feed" data-mood={stand.mood} key={s.id}>
        <div className="ws-row">
          {a&&logo(a,21)}
          <div><b>{s.title||labelOf(s.key)}</b><small>{labelOf(s.key)} · {short(s.folder)||'Chưa chọn dự án'}{s.lead?' · phiên chính':''}</small></div>
          <span className="ws-chip" data-mood={stand.mood}><i/>{stand.label}</span>
          {open}
        </div>
        {s.goal&&s.goal!==asked?.text&&<p className="ws-said"><b>Mục tiêu</b><span>{plain(s.goal,260)}</span></p>}
        {asked&&<p className="ws-said"><b>Bạn</b><span>{plain(asked.text,260)}</span></p>}
        {asked&&<TurnDigest prompt={asked}/>}
        {ended&&<p className={'ws-said'+(ended.type==='error'?' bad':'')}><b>{ended.type==='error'?'Lỗi':a?nameOf(a.kind):'AI'}</b><span>{plain(ended.text,320)}</span></p>}
        {!asked&&<p className="ws-quiet">{s.draft?'Đang soạn: '+plain(s.draft,160):s.thread?'Hội thoại đã lưu, chưa mở lại nội dung.':'Chưa có tin nhắn nào.'}</p>}
      </article>
    })}
    {relay&&<Relay s={relay.session} text={relay.text} close={()=>pass(undefined)}/>}
  </div>;
}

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
  const matches=query?s.log.flatMap((item,index)=>foldText(item.text).includes(query)?[index]:[]):[];
  const hit=matches[position];
  useEffect(()=>{
    if(hit===undefined)return;
    bottom.current?.querySelector('[data-match="true"]')?.scrollIntoView({block:'nearest'});
  },[hit,search]);
  const jump=(step:number)=>{if(matches.length)move(i=>(i+step+matches.length)%matches.length)};
  const excerpt=(el:HTMLElement,text:string)=>{
    const selection=window.getSelection();
    const selected=selection?.rangeCount&&!selection.isCollapsed&&el.contains(selection.anchorNode)&&el.contains(selection.focusNode)?selection.toString():'';
    return clean((selected||text).trim());
  };
  const remember=async(text:string)=>{
    const old=ops().notes[s.folder]||'';
    const next=[old,text].filter(Boolean).join('\n');
    if(next.length>3000)return tell('Ghi nhớ tối đa 3.000 ký tự. Bôi đen đoạn ngắn hơn rồi thử lại.');
    if(!window.confirm('Thêm vào ghi nhớ của '+short(s.folder)+'? AI sẽ thấy ghi nhớ này ở các lượt sau trong dự án.\n\n'+text))return;
    if(!persist({notes:{...ops().notes,[s.folder]:next}})||!await flushed())return tell('Chưa lưu được ghi nhớ.');
    tell('Đã thêm vào ghi nhớ của '+short(s.folder)+'.');
  };
  const [options, set] = useState(false),
    [relay, pass] = useState('');
  const {box:bottom,flow,away,follow,onScroll,begin,toEnd}=useChatScroll(search!==null,!!(s.running||s.job));
  useEffect(follow,[follow,s.output,s.log,s.ticket,s.step,s.steering,focus]);
  const title = s.title || nameOf(a.kind);
  const empty = !s.log.length && !s.job && !s.output;
  const small = multiple && !focus;
  const account = [nameOf(a.kind), slotLabel(a)].filter(Boolean).join(' ');
  const can = canCompose(s,a);
  const waiting=!!(s.running||s.job)&&!!s.draft.trim()&&!s.files?.length;
  const settings = () => set(true);
  const idle=!s.running&&!s.job&&!s.loading;
  /** Sends what is in the box, or `text` in its place. Commands that open something are handled here. */
  const submit=(text?:string)=>{
    const word=commandOf(text??s.draft);
    if(word?.where==='window'&&!s.files?.length){
      patch(s.id,{draft:''});
      if(word.name==='/model')set(true);else if(word.name==='/help')setHelp(true);else setResuming(true);
      return;
    }
    if(text!==undefined)patch(s.id,{draft:text});
    else if(!word&&!can&&!waiting)return;
    begin();
    sendChat(s,a);
  };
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
    <article className="dh-pane" data-state={s.ticket ? 'ask' : s.running || s.job ? 'busy' : undefined} data-empty={empty || undefined}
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
        search={()=>{find(search===null?'':null);move(0)}} settings={settings} older={()=>setResuming(true)} help={()=>setHelp(true)} gather={()=>setOverview(true)}/>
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
        {s.log.map((row, i) => (
          <Fragment key={i}>
          <div data-match={i===hit} className={'dh-msg ' + row.type} data-answer={row===last&&row.type==='reply'?'':undefined}>
            {s.lastFiles?.prompt===row&&<AttachmentTray media={s.lastFiles.media} read={previewImage}/>}
            {row.type === 'reply' ? <Message text={row.text}/> : <div>{row.text}</div>}
            {row.detail && <details className="tm-prompt"><summary>{row.type==='you'?'Xem nội dung đã gửi':row.type==='note'?'Xem nội dung Workspace gửi cho AI':'Xem lệnh AI gửi Workspace'}</summary>{row.detail}</details>}
            {row.type==='you'&&<div className="dh-buttons dh-mine">
              <button title="Sao chép tin nhắn" aria-label="Sao chép tin nhắn" onClick={()=>void writeText(row.text).then(()=>tell('Đã sao chép.')).catch(e=>tell(String(e)))}><Copy/></button>
              <button title="Soạn lại tin này" aria-label="Soạn lại tin này" onClick={()=>{
                patch(s.id,{draft:row.text});bottom.current?.closest('article')?.querySelector('textarea')?.focus();
              }}><CornerUpLeft/></button>
              {row.turn&&a.kind==='codex'&&idle&&<button title="Đưa hội thoại về trước tin này để sửa và gửi lại. Tệp đã sửa vẫn giữ nguyên." aria-label="Sửa từ đây"
                onClick={()=>{if(window.confirm('Bỏ tin này và mọi lượt sau nó khỏi hội thoại?\nAI sẽ không còn nhớ các lượt đó. Tệp đã sửa vẫn giữ nguyên.'))void rewind(s.id,row)}}><Undo2/></button>}
            </div>}
            {row.type === 'reply' && (
              <div className="dh-buttons">
                <button
                  title="Sao chép toàn bộ câu trả lời" aria-label="Sao chép toàn bộ câu trả lời"
                  onClick={() =>
                    void writeText(row.text)
                      .then(() => tell('Đã sao chép.'))
                      .catch((e) => tell(String(e)))
                  }
                >
                  <Copy />
                </button>
                {<button title="Bôi đen đoạn cần trích hoặc dùng cả câu trả lời" onMouseDown={e=>e.preventDefault()} onClick={e=>{
                  const text=excerpt(e.currentTarget.closest('.dh-msg')!,row.text);
                  patch(s.id,{draft:(s.draft?s.draft+'\n\n':'')+'Trích dẫn để tham khảo\n> '+text.replace(/\n/g,'\n> ')+'\n\n'});
                  bottom.current?.closest('article')?.querySelector('textarea')?.focus();
                }}><Quote/>Trích dẫn</button>}
                {s.folder&&<button title="Thêm đoạn đang chọn hoặc cả câu trả lời vào ghi nhớ dự án" onMouseDown={e=>e.preventDefault()} onClick={e=>void remember(excerpt(e.currentTarget.closest('.dh-msg')!,row.text))}><BookOpen/>Ghi nhớ</button>}
                {multiple && (
                  <button onClick={() => pass(row.text)}>
                    <ArrowRightLeft /> Chuyển kết quả
                  </button>
                )}
              </div>
            )}
          </div>
          {(row.type==='you'||row.type==='note')&&<TurnProgress prompt={row} follow={follow} pinned/>}
          </Fragment>
        ))}
        {s.job && <TeamStatus s={s}/>}
        {s.output && <div className="dh-msg reply" data-answer=""><Message text={s.output} follow={follow}/></div>}
        {s.steering?.map((text,i)=><div key={'steer'+i} className="dh-msg you tm-steering" title="AI nhận tin này ở bước kế tiếp của lượt đang chạy">
          <div>{text}</div><small>Đang đưa vào lượt đang chạy…</small></div>)}
        </div></FileHost>
      </div>
      <div className="dn-jump" data-shown={away&&search===null}>
        <button type="button" tabIndex={away&&search===null?0:-1} title="Xuống cuối" aria-label="Xuống cuối" onClick={toEnd}><ArrowDown/></button>
      </div>
      {(s.dispatchError||s.distribution)&&<div className="dh-route" role="status">
        <Workflow/><span>{s.dispatchError||s.distribution}</span>
      </div>}
      {(s.running||s.job)&&<PinnedPlan log={s.log} waiting={!!s.ticket} small={multiple&&!focus}/>}
      {s.ticket && <Approval key={s.ticket} s={s}/>}
      {next&&<NextStep next={next} hide={hideNext} send={text=>{begin();void run(s.id,{text})}}/>}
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
          <ChatBar s={s} a={a} small={small} can={can} waiting={waiting} submit={()=>submit()} manage={onAccounts}/>
        </ComposerFrame>
      )}
      {empty && !small && <div className="dn-ideas">
        {s.thread ? a.kind!=='agy' && <Button disabled={s.loading||!available(a)} onClick={()=>loadHistory(s.id)}><History size={16}/>{s.loading?'Đang tải…':'Xem lại hội thoại'}</Button>
          : s.folder ? ideas.map(([label,draft])=><Button key={label} disabled={!!s.draft} onClick={()=>{
              patch(s.id,{draft});bottom.current?.closest('article')?.querySelector('textarea')?.focus();
            }}>{label}</Button>)
          : <Button onClick={()=>void folder(s.id)}><FolderOpen size={16}/>Chọn thư mục</Button>}
        {!s.thread&&a.kind!=='agy'&&available(a)&&<Button variant="quiet" onClick={()=>setResuming(true)}><History size={16}/>Tiếp tục hội thoại cũ</Button>}
      </div>}
      {!empty && !small && available(a)&&<Usage a={a} context={s.context} id={s.id} idle={idle} thread={!!s.thread}/>}
      {options && <SessionSettings s={s} a={a} close={() => set(false)} older={()=>{set(false);setResuming(true)}} />}
      {help && <Shortcuts kind={a.kind} close={()=>setHelp(false)}/>}
      {resuming && <Resume s={s} a={a} close={()=>setResuming(false)}/>}
      {overview && <Overview current={s} close={()=>setOverview(false)}/>}
      {relay && <Relay text={relay} s={s} close={() => pass('')} />}
    </article>
  );
});
export default function AgentHubPage() {
  const b = useBoard();
  const [jump,setJump]=useState(false);
  const root=useRef<HTMLElement>(null);
  useEffect(()=>{
    const handle=(e:KeyboardEvent)=>{
      if(e.defaultPrevented||e.isComposing||e.altKey||!e.shiftKey||!(e.ctrlKey||e.metaKey)||e.key.toLowerCase()!=='k'||
         !root.current?.getClientRects().length||document.querySelector('dialog[open],[aria-modal="true"]'))return;
      e.preventDefault();setJump(true);
    };
    window.addEventListener('keydown',handle);
    return ()=>window.removeEventListener('keydown',handle);
  },[]);
  const [picker,showPicker]=useState(false);
  const [accounts, show] = useState(false),
    [batch, setBatch] = useState(false);
  useEffect(() => {
    bootAgentHub();
  }, []);
  const ready = b.sessions.filter((s) => !s.running && !s.job && canSend(s, b.accounts));
  const visible = b.focus ? b.sessions.filter((s) => s.id === b.focus) : b.sessions;
  const distinct = b.accounts.filter(
    (a, i, all) =>
      a.kind === 'codex' && available(a) && !all.slice(0, i).some((x) => same(x, a) && available(x)),
  ).length;
  const openAccounts = useCallback(() => show(true), []);
  const target = focusTarget(b.sessions, b.focusProject ?? b.folder);
  const currentFolder = b.view !== 'agents' ? b.folder : b.focus ? visible[0]?.folder : target?.folder ?? b.folder;
  const matches = candidates(b.accounts,b.sessions);
  return (
    <section ref={root} className="dh">
      {jump&&<Jump close={()=>setJump(false)}/>}
      {b.view==='agents' && <HeadingActions>
        {ready.length>1 && <Button title="Gửi các bản nháp cùng lúc" onClick={() => setBatch(true)}>
          <Send size={16}/>Gửi song song ({ready.length})
        </Button>}
        {b.sessions.length > 1 && <Button variant="quiet" iconOnly aria-label="Chế độ xem"
          title={b.focus ? 'Xem mọi phiên cạnh nhau' : 'Chỉ xem ' + (target.title || labelOf(target.key))} onClick={() => zoom(b.focus ? '' : target.id)}>
          {b.focus ? <LayoutGrid size={18}/> : <Maximize2 size={18}/>}
        </Button>}
        <Button variant="quiet" title="Tài khoản dùng cho phiên" onClick={openAccounts}>
          <UsersRound size={18}/><span className="ws-head__label">Tài khoản{distinct ? ' ' + distinct : ''}</span>
        </Button>
        <Button variant="primary" onClick={()=>showPicker(true)}><Plus size={17}/>Mở phiên</Button>
      </HeadingActions>}
      {b.notice && <Toast text={b.notice}/>}
      {b.view==='agents' && b.sessions.length>1 && (
        <div className="dh-tabs" role="tablist" aria-label="Phiên đang mở">
          {b.sessions.map((s) => (
            <button key={s.id} role="tab" aria-selected={b.focus === s.id} title={s.folder||undefined}
              className={(b.focus === s.id ? 'current ' : '')+(s.ticket ? 'ask' : s.running||s.job ? 'busy' : '')} onClick={() => zoom(s.id)}>
              <i/>{s.question ? 'Cần trả lời · ' : s.ticket ? 'Cần duyệt · ' : ''}
              <span>{s.title || labelOf(s.key)}</span>
            </button>
          ))}
        </div>
      )}
      {b.view==='control'?<ControlRoom/>:b.view==='connections'?<Connections/>:b.view==='board'?<Operations/>:b.view!=='agents'? <WorkspaceView openAccounts={openAccounts}/> : visible.length ? (
        <div className={'dh-grid ' + (visible.length === 1 ? 'one' : visible.length > 2 ? 'many' : '')}>
          {visible.map((s) => {
            const a = b.accounts.find((x) => keyOf(x) === s.key) || {
              kind: kindOfKey(s.key),
              slot: s.key,
              installed: true,
              pending: b.refreshing,
              error: 'Không tìm thấy hồ sơ',
            };
            const suggested=((shortLeft(a)??100)<=10||spent(a)) && !s.job && !s.running
              ? matches.find(x=>!same(x,a)&&(remaining(x)??0)>0&&(shortLeft(x)??100)>10):undefined;
            return <Pane key={s.id} s={s} a={a} onAccounts={openAccounts} suggestion={suggested}
              multiple={b.sessions.length > 1} focus={!!b.focus} own={b.commands?.[a.kind]} />;
          })}
        </div>
      ) : (
        <div className="dh-empty dh-welcome">
          <div className="dh-buttons">{logo({kind:'codex'},32)}{logo({kind:'claude'},32)}{logo({kind:'agy'},32)}</div>
          <strong>{b.refreshing ? 'Đang kết nối…' : 'Mở phiên đầu tiên'}</strong>
          <p>Chọn một tài khoản, rồi giao việc như nhắn tin.</p>
          <Button variant="primary" onClick={openAccounts}><Plus size={17}/>Chọn tài khoản</Button>
        </div>
      )}
      {picker && <OpenSession start={currentFolder||''} manage={()=>{showPicker(false);show(true)}} close={()=>showPicker(false)}/>}
      {accounts && <Accounts close={() => show(false)} />}
      {batch && <SendTogether ready={ready} close={()=>setBatch(false)}/>}
    </section>
  );
}
