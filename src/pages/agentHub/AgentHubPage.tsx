import {ControlRoom} from './ControlRoom';
import {approvalTarget,matchingSessions} from './control';
import {TurnProgress} from './TurnProgress';
import { Fragment, memo, useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import {
  Trash2, Activity, ChartNoAxesCombined, ChevronRight, ListChecks, Search, Quote, BookOpen, ChevronUp,
  ArrowUp,
  Check,
  ChevronDown,
  Copy,
  FolderOpen,
  LayoutGrid,
  Maximize2,
  Minimize2,
  PanelsTopLeft,
  Plus,
  RefreshCw,
  ShieldCheck,
  SlidersHorizontal,
  Square,
  UsersRound,
  X,
  Send,
  ArrowRightLeft,
  PencilLine,
  Pin,
  GitBranch, History, Workflow, Star, CircleCheck, Inbox, Monitor, Globe2, Terminal, Crown, BookmarkCheck,
} from 'lucide-react';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { ops, clean, persist, flushed } from './operations';
import { renderPlatformIcon } from '../../utils/platformMeta';
import {
  checkUsage, removeAccount, reconnect,
  available,
  canSend,canCompose,pickFound,newIdentityChat,
  changeView,
  create,
  hasWork, selectTree, type Repo,
  drop,
  folder,
  identityChanged,
  keyOf,
  login,
  nameOf,
  patch,
  refresh,
  run,sendChat,chooseCEO,autoCEO,bootAgentHub,setDirector,restoreCEO,
  same,
  short,
  stop,
  tell,
  useBoard,
  useChecking,
  pinLead,
  alternative, loadHistory, setControl, separate, inspect,
  zoom,
  type Identity,
  type Session,
} from './hub';
import './hub.css';
import { command, budget, labelFor } from './autopilot';
import {Worktrees} from './Worktrees';
import { candidates, focusTarget, leadFor, railOrder, remaining } from './coordination';
import { TeamForm, TeamStatus, Overview } from './Teams';
import { liveOverview } from './continuity';
import { Message } from './Message';
import {DirectorPanel, RecoveryPanel} from './DirectorPanel';
import {Operations,BoardBadge} from './OperationsBoard';
import {ChatBar} from './ChatBar';
import {AttachmentTray,ComposerFrame} from './AttachmentTray';
import {withoutFile} from './attachments';
import {canAttach,addToDraft,hub as invokeHub} from './hub';
const previewImage=(path:string)=>invokeHub<string>({action:'attachmentPreview',path});
import {Connections,DesktopAccounts,BrowserAccounts} from './Connections';

const logo = (a: Identity, size = 20) =>
  renderPlatformIcon(
    a.kind === 'agy' ? 'antigravity' : a.kind === 'claude' ? 'claude_manager' : 'codex',
    size,
  );
const state = (a: Identity) =>
  !a.installed
    ? 'Chưa cài CLI'
    : a.pending
      ? 'Đang đọc…'
      : a.error || (!a.logged ? 'Cần đăng nhập' : a.email || 'Đã kết nối');
const effortLabel=(v:string)=>({minimal:'Tối thiểu',low:'Thấp',medium:'Vừa',high:'Cao',xhigh:'Rất cao',none:'Tắt'} as Record<string,string>)[v]||v;
const duration=(minutes:number)=>minutes===10080?'7 ngày':minutes===300?'5 giờ':minutes?minutes+' phút':'Kỳ này';
const Usage = memo(function Usage({a,context}:{a:Identity;context:Session['context']}) {
  const [detail,set]=useState(false);
  const loading=useChecking(keyOf(a));
  const limits=a.quota?.filter(q=>q!==null && Number.isFinite(q.used)) || [];
  const percent=context?.limit ? Math.round(100*context.used/context.limit) : null;
  const usageText=context ? (percent===null ? context.used.toLocaleString('vi-VN')+' token' : percent+'%') : '—';
  return <div className="ws-usage">
    <button title="Xem mức sử dụng" aria-label="Xem mức sử dụng" onClick={()=>set(true)}>
      {limits.length ? <><span>Còn</span>{limits.map((q,i) => q &&
        <span key={i} className={'dh-limit' + (q.used>=90?' low':'')}>
          {duration(q.minutes)} <progress max={100} value={Math.max(0,100-q.used)} aria-label={'Còn lại trong ' + duration(q.minutes)}/>
          <b>{Math.max(0,100-q.used)}%</b>
        </span>)}</> : a.usage?'Xem hạn mức':'Chưa có hạn mức'}
    </button>
    {(a.kind==='codex'||a.kind==='claude'&&context) && <button className={'tm-context'+(percent!==null&&percent>=80?' high':'')} onClick={()=>set(true)} title="Ước tính từ lượt gần nhất">
      Ngữ cảnh {usageText}
    </button>}
    {a.kind!=='claude' && <button disabled={loading} title="Cập nhật hạn mức" aria-label="Cập nhật hạn mức" onClick={()=>checkUsage(a)}><RefreshCw className={loading?'dh-spin':''}/></button>}
    {detail && <Pop title="Mức sử dụng" close={()=>set(false)}>
      <b>{nameOf(a.kind)} {a.slot.toUpperCase()} · {state(a)}</b>
      {(a.kind==='codex'||a.kind==='claude')&&<div className="tm-info"><b>Ngữ cảnh phiên · {usageText}</b>
        <small>{context ? 'Lần đo gần nhất dùng '+context.used.toLocaleString('vi-VN')+(context.limit?' / '+context.limit.toLocaleString('vi-VN'):'')+' token. Đây là ước tính riêng cho cuộc trò chuyện.' : 'Số liệu sẽ hiện khi công cụ cung cấp.'}</small>
        {context&&typeof context.input==='number'&&typeof context.output==='number'&&<small>Đầu vào {context.input.toLocaleString('vi-VN')} · Đầu ra {context.output.toLocaleString('vi-VN')}</small>}
        {context&&typeof context.cached==='number'&&<small>Trong đầu vào có {context.cached.toLocaleString('vi-VN')} token được dùng lại từ bộ nhớ đệm.</small>}
      </div>}
      {limits.map((q,i)=>q&&<p key={i}>{duration(q.minutes)} · Đã dùng {q.used}% · Còn {Math.max(0,100-q.used)}%<br/>
      {q.reset?<small>Đặt lại lúc {new Date(q.reset*1000).toLocaleString('vi-VN')}</small>:null}</p>)}
      {a.usage&&<pre>{a.usage}</pre>}
      {!limits.length&&!a.usage&&<p>CLI chưa cung cấp hạn mức cho tài khoản này.</p>}
      {a.kind!=='claude' && <button className="outlined" disabled={loading} onClick={()=>checkUsage(a)}><RefreshCw className={loading?'dh-spin':''}/> Làm mới</button>}
    </Pop>}
  </div>
});
function Meter({ a }: { a: Identity }) {
  return (
    <div className="dh-meter">
      {a.quota?.map(
        (q, i) =>
          q && (
            <div
              key={i}
              title={q.reset ? 'Đặt lại ' + new Date(q.reset * 1000).toLocaleString('vi-VN') : ''}
            >
              <small>
                {duration(q.minutes)}
              </small>
              <progress value={Math.max(0, 100 - q.used)} max={100} />
              <b>{Math.max(0, 100 - q.used)}%</b>
            </div>
          ),
      )}
    </div>
  );
}
function Pop({ title, children, close }: { title: string; children: ReactNode; close: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const el = ref.current!;
    el.showModal();
    return () => el.close();
  }, []);
  return (
    <dialog className="dh-dialog" ref={ref} onCancel={close} aria-label={title}>
      <div className="dh-line">
        <h2>{title}</h2>
        <button aria-label="Đóng" onClick={close}>
          <X />
        </button>
      </div>
      {children}
    </dialog>
  );
}
function Accounts({ close }: { close: () => void }) {
  const [tab,selectTab]=useState('cli');
  const { accounts, sessions, refreshing, notice, removed, checking } = useBoard();
  const [target,confirm]=useState<Identity>();
  const [adding,add]=useState(false);
  const [keys, set] = useState<string[]>([]);
  const selection = keys.filter((k) => accounts.some((a) => keyOf(a) === k && available(a)));
  return (
    <Pop title="Tài khoản" close={close}>
      <div className="cx-tabs cx-flex"><button aria-pressed={tab==='cli'} onClick={()=>selectTab('cli')}><Terminal/>Chat CLI</button>
       <button aria-pressed={tab==='desktop'} onClick={()=>selectTab('desktop')}><Monitor/>Desktop</button>
       <button aria-pressed={tab==='web'} onClick={()=>selectTab('web')}><Globe2/>Trình duyệt</button>
      </div>
      {tab==='desktop'?<DesktopAccounts close={close}/>:tab==='web'?<BrowserAccounts close={close}/>:<>
      <div className="dh-line">
        <small>Hạn mức còn lại</small>
        <button onClick={refresh} disabled={refreshing||!!checking.length}>
          <RefreshCw className={refreshing ? 'dh-spin' : ''} /> Làm mới
        </button>
      </div>
      {notice && <p className="dh-note">{notice}</p>}
      <div className="dh-accounts">
        {(['codex','claude','agy'] as const).map(kind=>accounts.some(a=>a.kind===kind)&&<section key={kind}>
         <h3 className="cb-kind">{kind==='codex'?'Codex CLI':kind==='claude'?'Claude Code CLI':'Antigravity CLI'}</h3>
        {accounts.filter(a=>a.kind===kind).map((a) => {
          const k = keyOf(a),
            checked = selection.includes(k),
            dup = accounts.find((b) => b !== a && same(a, b));
          return (
            <div className={'dh-account' + (checked ? ' chosen' : '')} key={k}>
              <label>
                <input
                  type="checkbox"
                  disabled={!available(a)}
                  checked={checked}
                  onChange={() => set(checked ? keys.filter((v) => v !== k) : [...keys, k])}
                />
                {logo(a, 24)}
                <span>
                  <b>
                    {nameOf(a.kind)} {a.slot==='desktop'?'· Hồ sơ mặc định':a.slot.toUpperCase()}
                  </b>{' '}
                  <small>
                    {a.plan?.toUpperCase()} {a.space}
                  </small>
                  <br />
                  {state(a)}
                  {dup && <small className="dh-dup">Cùng email với {dup.slot.toUpperCase()}</small>}
                </span>
              </label>
              {a.usage && (
                <details>
                  <summary>Hạn mức</summary>
                  <pre>{a.usage}</pre>
                </details>
              )}
              {a.installed && a.logged && <Meter a={a} />}
              {!a.installed ? (
                <small>Kiểm tra cài đặt</small>
              ) : (
                !a.pending &&
                !a.logged && a.slot!=='desktop' && (
                  <button
                    className="outlined"
                    disabled={sessions.some((s) => s.key === k && (s.running || s.job || s.loading))}
                    onClick={() => login(a)}
                  >
                    Đăng nhập
                  </button>
                )
              )}
              <button className="ws-delete" aria-label={'Xóa tài khoản '+nameOf(a.kind)+' '+a.slot.toUpperCase()}
                title={sessions.some(s=>s.key===k&&(s.running||s.job||s.loading))?'Phiên đang chạy':'Xóa tài khoản'}
                disabled={refreshing||checking.includes(k)||sessions.some(s=>s.key===k&&(s.running||s.job||s.loading))}
                onClick={()=>confirm(a)}><Trash2/></button>
            </div>
          );
        })}</section>)}
      </div>
      {target && <Pop title="Xóa tài khoản khỏi Agent Hub?" close={()=>confirm(undefined)}>
        <b>{nameOf(target.kind)} {target.slot.toUpperCase()} · {state(target)}</b>
        <p>Phiên trống sẽ đóng. Dữ liệu, đăng nhập CLI và tài khoản gốc vẫn được giữ. Bạn có thể kết nối lại.</p>
        {sessions.some(s=>s.key===keyOf(target)&&(s.running||s.job||s.loading||s.draft||s.thread||s.log.length))?
        <p role="alert">Hãy lưu nội dung và đóng các phiên của tài khoản trước khi xóa.</p>:null}
        <div className="dh-line">
          <button className="outlined" onClick={()=>confirm(undefined)}>Hủy</button>
          <button className="ws-danger" disabled={refreshing||checking.includes(keyOf(target))||sessions.some(s=>s.key===keyOf(target)&&(s.running||s.job||s.loading||s.draft||s.thread||s.log.length))}
            onClick={()=>{removeAccount(target); set(keys.filter(k=>k!==keyOf(target)));confirm(undefined)}}>Xóa tài khoản</button>
        </div>
      </Pop>}
      {adding&&<Pop title="Thêm tài khoản" close={()=>add(false)}>
        <div className="dh-form">
          <button className="primary" onClick={()=>{add(false);void login()}}><Plus/>Đăng nhập Codex mới</button>
          <small>Kết nối lại</small>
          {removed.map(k=><button key={k} className="outlined" disabled={refreshing||!!checking.length} onClick={()=>{add(false);void reconnect(k)}}>{k==='agy'?'Antigravity':k==='claude'?'Claude Code':'Codex '+k.toUpperCase()}</button>)}
        </div>
      </Pop>}
      <div className="dh-line">
        <button className="outlined" onClick={() => removed.length?add(true):void login()}>
          <Plus />
          Thêm tài khoản
        </button>
        <button
          className="primary"
          disabled={!selection.length}
          onClick={() => {
            create(selection);
            close();
          }}
        >
          Mở {selection.length || ''} phiên
        </button>
      </div>
      </>}
    </Pop>
  );
}
function Configure({ s, a, close }: { s: Session; a: Identity; close: () => void }) {
  const { accounts,control,sessions } = useBoard();
  const locked = !!(s.running || s.job || s.loading || s.paused);
  const model = a.models?.find((m) => m.id === s.model);
  const alternatives = accounts.filter((b) => available(b) || keyOf(b) === s.key);
  return (
    <Pop title="Thiết lập phiên" close={close}>
      <div className="dh-form">
        <label>
          Tên phiên
          <input
            maxLength={56}
            value={s.title}
            onChange={(e) => patch(s.id, { title: e.target.value }, true)}
            placeholder="Tên phiên"
          />
        </label>
        <label>
          Tài khoản
          <select
            value={s.key}
            disabled={!!s.thread || locked}
            onChange={(e) =>
              patch(
                s.id,
                {
                  key: e.target.value,
                  model: '',
                  effort: '',
                  mode: 'read',
                  auto: false,
                  network: false,
                },
                true,
              )
            }
          >
            {alternatives.map((b) => (
              <option key={keyOf(b)} value={keyOf(b)}>
                {nameOf(b.kind)} {b.slot.toUpperCase()} · {state(b)}
              </option>
            ))}
          </select>
        </label>
        <label>
          Thư mục
          <button
            className="outlined dh-path"
            disabled={hasWork(s)}
            onClick={() => folder(s.id)}
          >
            <FolderOpen />
            {s.folder || 'Chọn thư mục dự án'}
          </button>
        </label>
        {!hasWork(s)&&<Worktrees path={s.folder} apply={repo=>selectTree(repo,s.id)} purpose="Dùng cho phiên này"/>}
        {hasWork(s) && (
          <small>Mở phiên mới để đổi tài khoản hoặc thư mục.</small>
        )}
        {s.folder && <div className="tm-config">
          <button className="outlined" aria-pressed={control===s.id} onClick={()=>setControl(control===s.id?'':s.id)}>
            <Star/>{control===s.id?'Bỏ vai trò tổng hợp':'Tổng hợp nhiều dự án'}
          </button>
          {s.repo && <button disabled={locked||sessions.length>=12||s.repo.dirty||!s.repo.head} className="outlined" onClick={()=>{void separate(s.id);close()}}>
            <GitBranch/>Tạo thư mục riêng
          </button>}
          {s.repo && <button title="Kiểm tra trạng thái Git" disabled={locked} onClick={()=>inspect(s.folder)}><RefreshCw/></button>}
          {s.repo&&<small>{s.repo.branch||'Bản cố định'} · {s.repo.head.slice(0,8)}{s.repo.dirty?' · Còn thay đổi chưa lưu vào Git':''}</small>}
        </div>}
        {a.kind!=='agy'&&<label className="dh-check"><input type="checkbox" checked={!s.hideSend} onChange={e=>patch(s.id,{hideSend:!e.target.checked},true)}/>Hiện nút cách gửi bên cạnh tin nhắn</label>}
        {a.kind === 'codex' && (
          <div className="dh-pair">
            <label>
              Mô hình
              <select
                value={s.model}
                disabled={locked}
                onChange={(e) => patch(s.id, { model: e.target.value, effort: '' }, true)}
              >
                <option value="">Mặc định</option>
                {a.models?.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.label || m.id}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Mức suy luận
              <select
                disabled={!model || locked}
                value={s.effort}
                onChange={(e) => patch(s.id, { effort: e.target.value }, true)}
              >
                <option value="">Mặc định</option>
                {model?.efforts.map((v) => (
                  <option key={v} value={v}>{effortLabel(v)}</option>
                ))}
              </select>
            </label>
          </div>
        )}
        {s.director?.automatic?<small>CEO tự chọn cách làm theo yêu cầu của bạn. Bạn có thể nhắn “chỉ xem” để giới hạn lần này.</small>:<>
        <label>
          Quyền làm việc
          <select
            value={s.mode}
            disabled={locked||!!s.director}
            onChange={(e) =>
              patch(s.id, { mode: e.target.value as Session['mode'], auto: false, network: false,full:false,server:'' })
            }
          >
            <option value="read">{a.kind === 'agy' ? 'Lập kế hoạch' : 'Chỉ đọc'}</option>
            <option value="write">
              {a.kind === 'codex' ? 'Sửa trong dự án' : 'Cho phép chỉnh tệp'}
            </option>
          </select>
        </label>
        {s.mode === 'write' && a.kind === 'codex' && (
          <>
            <label className="dh-check">
              <input
                type="checkbox"
                disabled={locked}
                checked={s.network}
                onChange={(e) => patch(s.id, { network: e.target.checked })}
              />
              Cho phép lệnh truy cập mạng
            </label>
            <label className="dh-check">
              <input
                type="checkbox"
                disabled={locked}
                checked={s.auto}
                onChange={(e) => patch(s.id, { auto: e.target.checked })}
              />
              Codex tự xét các yêu cầu đủ điều kiện
            </label>
          </>
        )}
        <small>
          {a.kind === 'agy'
            ? 'Chế độ lập kế hoạch của Antigravity không bảo đảm chỉ đọc. Hub dành riêng quyền ghi cho phiên này.'
            : a.kind === 'claude'
              ? 'Claude dùng quyền công cụ của Claude Code. Ở chế độ chỉ đọc, chỉ bật Read, Grep và Glob.'
              : 'Quyền ghi tự tắt khi mở lại ứng dụng. Hub chỉ kiểm soát các phiên do Hub khởi chạy.'}
        </small>
        </>}
        <button className="primary" onClick={close}>
          <Check />
          Xong
        </button>
      </div>
    </Pop>
  );
}
function Relay({ s, text, close }: { s: Session; text: string; close: () => void }) {
  const { sessions } = useBoard();
  const lead = leadFor(sessions, s.folder);
  return (
    <Pop title="Chuyển kết quả" close={close}>
      <p>Chọn phiên nhận. Bạn có thể sửa nội dung trước khi gửi.</p>
      <div className="dh-form">
        {sessions
          .filter((b) => b.id !== s.id)
          .sort((x,y) => Number(y === lead) - Number(x === lead))
          .map((b) => (
            <button
              className="outlined"
              key={b.id}
              onClick={() => {
                patch(b.id, {
                  draft: (
                    b.draft +
                    '\n\nKết quả từ ' +
                    (s.title || s.key) +
                    '\n' +
                    text +
                    '\n'
                  ).trimStart(),
                });
                zoom(b.id);
                close();
              }}
            >
              {b === lead && <><Pin/>Phiên chính · </>}{b.title || b.key.toUpperCase()} · {short(b.folder)}
            </button>
          ))}
      </div>
    </Pop>
  );
}
const views = [
  ['agents', 'Phiên làm việc', PanelsTopLeft],
  ['control', 'Điều hành', Monitor],
  ['activity', 'Hoạt động', Activity],
  ['review', 'Kết quả', ListChecks],
  ['usage', 'Hạn mức', ChartNoAxesCombined],
  ['board', 'Bảng việc', LayoutGrid],
] as const;

function Face({ mood }: {mood: 'idle'|'busy'|'ask'|'done'|'error'}) {
  return <svg className={'ws-face '+mood} width="54" height="46" viewBox="0 0 48 40" fill="none" aria-hidden="true">
    <path d="M24 9V5" stroke="currentColor" strokeWidth="2.5" />
    <circle className="ws-beacon" cx="24" cy="4" r="3" fill="currentColor"/>
    <rect x="2" y="17" width="44" height="11" rx="4" fill="currentColor" opacity=".48"/>
    <rect x="6" y="9" width="36" height="27" rx="11" fill="currentColor"/>
    <rect x="10" y="13" width="28" height="19" rx="8" fill="#1b142d"/>
    <g className="ws-eyes" stroke="currentColor" strokeWidth="3" strokeLinecap="round">
      <path d={mood==='done'?'M15 22q3-6 6 0 M27 22q3-6 6 0':mood==='error'?'M16 19l3 2 M32 19l-3 2':'M18 19v3 M30 19v3'}/>
    </g>
    <path stroke="currentColor" strokeLinecap="round" strokeWidth="1.7" d={mood==='error'?'M21 28q3-3 6 0':mood==='ask'?'M23 27a1 1 0 1 0 2 0a1 1 0 1 0-2 0':'M21 26q3 3 6 0'}/>
  </svg>
}

function mood(s: Session) {
  return s.ticket?'ask':s.running?'busy':s.log[s.log.length-1]?.type==='error'?'error':s.log.length?'done':'idle';
}

function WorkspaceView({openAccounts}:{openAccounts:()=>void}) {
  const {sessions,view,accounts,refreshing,checking}=useBoard();
  const [relay,pass]=useState<{session:Session,text:string}>();
  const review=view==='review';
  const rows=railOrder(sessions.filter(s=>!review||s.log.some(item=>item.type==='reply')));
  if(view==='usage')return <div className="ws-page">
    <div className="ws-heading"><h2>Hạn mức còn lại</h2><button className="outlined" onClick={refresh} disabled={refreshing||!!checking.length}><RefreshCw className={refreshing?'dh-spin':''}/> Làm mới</button></div>
    {accounts.map(a=><div className="ws-row" key={keyOf(a)}>
      {logo(a,22)}<div><b>{nameOf(a.kind)} {a.slot.toUpperCase()}</b><small>{state(a)}</small></div>
      {available(a) && a.quota?.some(Boolean) ? <Meter a={a}/> : a.usage ? <pre>{a.usage}</pre> : <button className="outlined" onClick={openAccounts}>{a.logged?'Chi tiết':'Tài khoản'}</button>}
    </div>)}
  </div>;
  return <div className="ws-page">
    <div className="ws-heading"><h2>{review?'Kết quả gần nhất':'Hoạt động theo phiên'}</h2>
      <button className="outlined" onClick={()=>zoom('')}><LayoutGrid/>Về lưới</button>
    </div>
    {!rows.length && <div className="ws-blank"><Face mood="idle"/>{review?'Chưa có kết quả':'Chưa có phiên'}</div>}
    {rows.map(s=>{
      const result=[...s.log].reverse().find(line=>line.type==='reply');
      const final=!!result && result===s.log[s.log.length-1] && !s.running && !s.job && !s.paused;
      const a=accounts.find(x=>keyOf(x)===s.key);
      return <article className="ws-result" key={s.id}>
        <div className="ws-row">
          {a&&logo(a,21)}
          <div><b>{s.title||s.key.toUpperCase()}</b><small>{short(s.folder)||'Chưa chọn dự án'}</small></div>
          <button className={s.ticket?'primary':'outlined'} onClick={()=>zoom(s.id)}>{s.ticket?'Duyệt yêu cầu':'Xem phiên'}<ChevronRight/></button>
        </div>
        {review && result ? <>
          {!final && <small>Phản hồi trước hoặc chưa hoàn chỉnh</small>}
          <Message text={result.text}/>
          {final && <button className="outlined" aria-pressed={!!s.accepted} onClick={()=>patch(s.id,{accepted:!s.accepted})}><CircleCheck/>{s.accepted?'Đã nghiệm thu':'Xác nhận đã kiểm tra'}</button>}
          {sessions.length>1 && <button className="outlined" onClick={()=>pass({session:s,text:result.text})}><ArrowRightLeft/>Chuyển kết quả</button>}
        </> : <>
          {s.goal&&<div className="tm-goal">{s.goal}</div>}
          <div className="ws-stage"><Face mood={mood(s)}/>{s.step||(s.draft?'Đang soạn':s.thread?'Đã lưu phiên':'Sẵn sàng')}</div>
          {s.log.slice(-4).map((line,index)=><details key={index}><summary>{line.type==='you'?'Yêu cầu':line.type==='reply'?'Phản hồi':'Lỗi'} · {line.text.slice(0,90)}</summary><pre>{line.text}</pre></details>)}
        </>}
      </article>
    })}
    {relay&&<Relay s={relay.session} text={relay.text} close={()=>pass(undefined)}/>}
  </div>;
}

const foldVietnamese=(value:string)=>value.toLocaleLowerCase('vi').normalize('NFD').replace(/\p{M}/gu,'').replace(/đ/g,'d');
function LiveNotice({s}:{s:Session}){
  const rows=useBoard().sessions.filter(r=>r.job?.id===s.job?.id&&r.job?.owner===s.id&&r.id!==s.id&&r.folder===s.folder);
  return <div className="dh-msg reply" role="status" style={{whiteSpace:'pre-line'}}>
    {s.localNotice==='status'?liveOverview(rows):s.localNotice}
  </div>;
}
const Pane = memo(function Pane({ s, a, onAccounts, multiple, focus, suggestion, control }: {
  s: Session; a: Identity; onAccounts: () => void; multiple: boolean; focus: boolean;
  suggestion?:Identity;control:boolean;
}) {
  const [overview,setOverview] = useState(false);
  const [director,manage]=useState(false);
  const request=command(s.draft);
  const hint=a.kind!=='agy'&&!!s.folder&&!s.paused&&!s.job&&!s.running&&
    (request.start||s.director&&s.draft.trim())?
    request.issue||labelFor(budget(request,s.director?.budget))+(request.read?' · Chỉ đọc':''):undefined;
  const [resume,recover]=useState(false);
  const [search,find]=useState<string|null>(null);
  const [position,move]=useState(0);
  const query=foldVietnamese(search?.trim()||'');
  const matches=query?s.log.flatMap((item,index)=>foldVietnamese(item.text).includes(query)?[index]:[]):[];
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
    if(!window.confirm('Thêm vào ghi nhớ của '+short(s.folder)+'? CEO có thể dùng khi bạn bật ghi nhớ.\n\n'+text))return;
    if(!persist({notes:{...ops().notes,[s.folder]:next}})||!await flushed())return tell('Chưa lưu được ghi nhớ.');
    tell('Đã thêm vào ghi nhớ của '+short(s.folder)+'.');
  };
  const [options, set] = useState(false),
    [relay, pass] = useState('');
  const bottom = useRef<HTMLDivElement>(null),
    stick = useRef(true);
  const [away,setAway]=useState(false);
  const follow=useCallback(()=>{
    const el=bottom.current;
    if(stick.current&&el&&search===null)el.scrollTop=el.scrollHeight;
  },[search]);
  useEffect(follow,[follow,s.output,s.log,s.ticket,s.step,s.localNotice,focus]);
  const title = s.title || nameOf(a.kind);
  const changed = identityChanged(s, a);
  const empty = !s.log.length;
  const can = canCompose(s,a);
  const waiting=!!(s.running||s.job)&&a.kind!=='agy'&&(!s.job||s.job.role==='lead')&&!s.full&&!s.server&&!s.ticket&&!s.paused&&!!s.draft.trim();
  const choose = () => set(true);
  return (
    <article className={'dh-pane ' + (s.ticket ? 'ask' : s.running ? 'busy' : '')} data-lead={!!s.lead}
      onKeyDown={e=>{
        if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='f'&&!empty){
          e.preventDefault();find('');move(0);e.currentTarget.querySelector<HTMLInputElement>('.dh-find input')?.focus();
        }
      }}>
      <div className="dh-top">
        <button className="dh-title" title="Thiết lập phiên" onClick={choose}>
          {logo(a, 23)}
          <span>
            <b>
              {title} {a.slot && <em>{a.slot.toUpperCase()}</em>}
            </b>
            <small>{changed ? 'Tài khoản đã thay đổi' : [nameOf(a.kind)+' CLI',state(a),a.plan?.toUpperCase(),a.space].filter(Boolean).join(' · ')}</small>
          </span>
        </button>
        {s.log.length>0 && <span className="ws-mood" title={s.step}><Face mood={mood(s)}/></span>}
        {!empty&&<button title="Tìm trong phiên · Ctrl F" aria-label="Tìm trong phiên" onClick={()=>{find(search===null?'':null);move(0)}}><Search/></button>}
        <button title="Thiết lập phiên" aria-label="Thiết lập" onClick={choose}>
          <SlidersHorizontal />
        </button>
        {multiple && (
          <button title={focus ? 'Về lưới' : 'Phóng to'} onClick={() => zoom(focus ? '' : s.id)}>
            {focus ? <Minimize2 /> : <Maximize2 />}
          </button>
        )}
        <button
          disabled={s.running||!!s.job||s.loading}
          title="Đóng phiên"
          onClick={() => {
            if (
              (!s.paused && !s.log.length && !s.draft && !s.thread&&!s.files?.length&&!s.queuedMessages?.length) ||
              window.confirm(s.paused?'Đóng phiên và xóa điểm lưu trên máy?':'Đóng phiên và bỏ bản nháp?')
            )
              drop(s.id);
          }}
        >
          <X />
        </button>
      </div>
      <div className="dh-strip">
        {s.folder?<button disabled={hasWork(s)} title={s.folder} onClick={() => folder(s.id)}>
          {s.repo?<GitBranch/>:<FolderOpen />}<span>{s.repo?.branch||short(s.folder)}{s.repo?.dirty?' •':''}</span>
        </button>:<span/>}
        {s.folder && <button className="dh-pin" disabled={!!s.job||!!s.director} aria-pressed={!!s.lead}
          title={s.lead ? 'Bỏ ghim phiên chính' : 'Ghim làm phiên chính của dự án'}
          onClick={() => pinLead(s.id, !s.lead)}>
          <Pin/>{s.lead ? 'Phiên chính' : 'Ghim'}
        </button>}
        {control&&<button title="Tổng hợp nhiều dự án" aria-label="Tổng hợp nhiều dự án" className="tm-overview" onClick={()=>setOverview(true)}><Inbox/></button>}
        {s.director?.automatic||s.pausedCEO||s.lead&&s.ceoHome?<span className="ceo-auto" title="CEO có thể giao sửa tệp theo yêu cầu. Bạn có thể chặn lượt sửa trong Điều hành."><ShieldCheck/>{s.pausedCEO?'CEO tạm dừng':'CEO tự điều phối'}</span>:<button className={s.mode==='write'||a.kind==='agy'?'write-access':''} onClick={choose}>
          {s.mode === 'read' ? <ShieldCheck /> : <PencilLine />}
          {s.director?.write?'Một phiên sửa':s.full?'Toàn quyền':s.mode === 'write' ? 'Được sửa' : a.kind === 'agy' ? 'Lập kế hoạch' : 'Chỉ đọc'}
          <ChevronDown />
        </button>}
      </div>
      {search!==null&&<div className="dh-find">
        <input autoFocus value={search} aria-label="Tìm trong tin đã tải" placeholder="Gõ có dấu hoặc không dấu…" onChange={e=>{find(e.target.value);move(0)}}
          onKeyDown={e=>{if(e.key==='Escape')find(null);if(e.key==='Enter')jump(e.shiftKey?-1:1)}}/>
        <small>{matches.length?position+1+'/'+matches.length:query?'0 kết quả':''}</small>
        <button aria-label="Kết quả trước" disabled={!matches.length} onClick={()=>jump(-1)}><ChevronUp/></button>
        <button aria-label="Kết quả sau" disabled={!matches.length} onClick={()=>jump(1)}><ChevronDown/></button>
        <button aria-label="Đóng tìm kiếm" onClick={()=>find(null)}><X/></button>
      </div>}
      <div
        className="dh-chat"
        ref={bottom}
        onScroll={(e) => {
          const t = e.currentTarget;
          stick.current = t.scrollHeight - t.scrollTop - t.clientHeight < 48;
          setAway(!stick.current);
        }}
      >
        {empty && !s.job && (
          <div className="dh-empty">
            <Face mood={mood(s)}/>
            {s.folder && <strong>{s.director||s.ceoHome&&s.lead?'Giao mục tiêu cho CEO':s.thread?'Tiếp tục hội thoại':'Bạn muốn làm gì?'}</strong>}
            {s.thread ? (
              a.kind==='codex'&&!changed ? <button className="outlined" disabled={s.loading||!available(a)} onClick={()=>loadHistory(s.id)}><History/>{s.loading?'Đang tải…':'Xem 8 lượt gần đây'}</button> : <small>Gửi yêu cầu để tiếp tục.</small>
            ) : !s.folder ? (
              <>{a.kind!=='agy'&&<><strong>Hỏi {a.kind==='claude'?'Claude':'Codex'} hoặc tìm lại công việc</strong><small>Nhắn “Tiếp tục” để tìm điểm lưu gần nhất.</small></>}
              <button className="outlined" onClick={() => folder(s.id)}>
                <FolderOpen /> Chọn thư mục
              </button></>
            ) : (
              s.mode === 'read' && (
                <div className="dh-ideas">
                  {['Tóm tắt dự án', 'Rà soát thay đổi', 'Lập kế hoạch'].map((t, i) => (
                    <button
                      key={t}
                      disabled={!!s.draft}
                      onClick={() =>
                        patch(s.id, {
                          draft: [
                            'Đọc cấu trúc dự án và tóm tắt các phần chính bằng tiếng Việt.',
                            'Rà soát thay đổi hiện tại, nêu rủi ro và dẫn chứng tệp, dòng. Chỉ đọc, không sửa.',
                            'Đề xuất kế hoạch kiểm thử các thay đổi hiện tại. Chỉ lập kế hoạch.',
                          ][i],
                        })
                      }
                    >
                      {t}
                    </button>
                  ))}
                </div>
              )
            )}
          </div>
        )}
        {s.log.map((row, i) => (
          <Fragment key={i}>
          <div data-match={i===hit} className={'dh-msg ' + row.type}>
            {s.lastFiles?.prompt===row&&<AttachmentTray media={s.lastFiles.media} read={previewImage}/>}
            {row.type === 'reply' ? <Message text={row.text}/> : <div>{row.text}</div>}
            {row.detail && <details className="tm-prompt"><summary>Xem nội dung đã gửi</summary>{row.detail}</details>}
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
                {!s.paused&&!s.job&&<button title="Bôi đen đoạn cần trích hoặc dùng cả câu trả lời" onMouseDown={e=>e.preventDefault()} onClick={e=>{
                  const text=excerpt(e.currentTarget.closest('.dh-msg')!,row.text);
                  if(text.length+s.draft.length>7500)return tell('Hãy bôi đen đoạn ngắn hơn rồi bấm Trích dẫn.');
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
          {row.type==='you'&&<TurnProgress prompt={row} follow={follow}/>}
          </Fragment>
        ))}
        {!s.job&&!s.running&&s.step.startsWith('Kiểm tra MCP ')&&<div className="dh-step" role="status"><RefreshCw className="dh-spin"/>{s.step}</div>}
        {s.loading&&s.step==='Đang tìm dự án và điểm lưu'&&<div className="dh-step" role="status"><RefreshCw className="dh-spin"/>{s.step}</div>}
        {!!s.found?.rows.length&&!s.job&&!s.running&&<div className="dn-found" aria-label="Công việc tìm được">
          {s.found.rows.map((item,i)=><div className="dn-result" key={item.folder}>
            <div className="dn-caption"><FolderOpen/><strong>{s.found!.rows.length>1?(i+1)+'. ':''}{item.name}</strong>
              <span>{item.busy?'Đang làm':item.linked?'Đúng phiên':item.checkpoint?'Có điểm lưu':'Lịch sử'}</span></div>
            {s.found!.rows.length>1&&<small>{item.folder.split(/[\\/]/).slice(-2).join(' › ')} · {new Date(item.at).toLocaleString('vi-VN',{dateStyle:'short',timeStyle:'short'})}</small>}
            <details><summary>Vị trí và nguồn</summary>
              <code>{item.folder}</code>{item.checkpoint&&<code>{item.checkpoint}</code>}
              {item.provider&&<small>{item.provider}{item.ref?' · '+item.ref:''}{item.session?' · '+item.session:''}{!item.linked&&!item.row?' · Phiên gần nhất cùng thư mục':''}</small>}
            </details>
            {item.busy&&item.row?<button onClick={()=>zoom(item.row!)}>Xem phiên đang chạy</button>:
            !item.invalid&&!s.found!.partial&&<button disabled={s.loading} onClick={()=>void pickFound(s.id,i)}>
              {s.found!.rows.length===1?<><Crown/>Tiếp tục trong dự án</>:'Chọn dự án '+(i+1)}<ChevronRight/></button>}
          </div>)}
        </div>}
        {s.job && <TeamStatus s={s}/>}
        {s.job && s.localNotice && <LiveNotice s={s}/>}
        {s.output && <div className="dh-msg reply"><Message text={s.output} follow={follow}/></div>}
      </div>
      {away&&search===null&&<button type="button" className="dn-jump" onClick={()=>{
        stick.current=true;setAway(false);follow();
      }}><ChevronDown/>Về mới nhất</button>}
      {s.paused&&s.pausedCEO?<div className="ceo-resume">
        <button disabled={s.running||!!s.job||s.loading} onClick={()=>changed||!available(a)||a.kind==='codex'&&(remaining(a)??0)<=5?recover(true):void restoreCEO(s)}>
          <Crown/>{s.loading?'Đang lưu…':'Tiếp tục với CEO'}
        </button>
        <button className="ceo-saved" disabled={s.running||!!s.job||s.loading} onClick={()=>recover(true)}>
          <BookmarkCheck/>{s.temporary?'Xem bản tạm':'Xem điểm lưu'}<ChevronRight/>
        </button>
      </div>:s.paused?<button className="tm-low ceo-saved" disabled={s.running||!!s.job||s.loading} onClick={()=>recover(true)}>
        <BookmarkCheck/>{s.loading?'Đang lưu…':s.temporary?'Tạm dừng · Xem bản tạm':'Đã tạm dừng · Tiếp tục từ điểm lưu'}<ChevronRight/>
      </button>:suggestion&&<button className="tm-low" onClick={()=>alternative(s,suggestion)} title={'Mở phiên riêng · '+suggestion.email}>
        Sắp hết hạn mức · Mở {suggestion.slot.toUpperCase()} còn {remaining(suggestion)}% <ChevronRight/>
      </button>}
      {!suggestion&&!s.paused&&!s.job&&a.kind==='codex'&&(remaining(a)??100)<=10&&<button className="tm-low" onClick={onAccounts}>
        Còn {remaining(a)}% · Xem tài khoản <ChevronRight/>
      </button>}
      {available(a)&&!changed&&<Usage a={a} context={s.context}/>}
      {(hint||s.dispatchError||s.distribution||s.director)&&<div className="ceo-route" role="status">
        <Crown/><span>{s.dispatchError||hint||s.distribution||'Giao mục tiêu ở đây. CEO tự chia việc trong dự án này.'}</span>
      </div>}
      {s.ticket && (
        <div className="dh-approval">
          <b>Yêu cầu thêm quyền</b>
          <pre>{s.request || 'Kiểm tra quyền trước khi cho phép.'}</pre>
          <button onClick={() => stop(s, false)}>Từ chối</button>
          {!!s.request?.trim() && <button onClick={() => stop(s, true)}>Cho phép một lần</button>}
        </div>
      )}
      {changed || (!a.pending && !available(a)) ? (
        <button className="outlined dh-sign" onClick={changed&&a.kind!=='agy'&&available(a)?()=>newIdentityChat(s,a):onAccounts}>
          {changed ? 'Mở phiên mới với tài khoản hiện tại' : 'Kiểm tra tài khoản'}
        </button>
      ) : (
        <ComposerFrame key={s.id} enabled={canAttach(s)} busy={s.addingImages} notice={tell}
          onBusy={addingImages=>patch(s.id,{addingImages})}
          onPaths={paths=>addToDraft(s,paths)} onClips={clips=>addToDraft(s,[],clips)}>
          <AttachmentTray media={s} read={previewImage} remove={path=>patch(s.id,withoutFile(s,path))}/>
          {!!s.files?.length&&s.director&&<small>Chỉ gửi tệp cho phiên này, không chuyển cho phiên con.</small>}
          {!s.folder&&a.kind!=='agy'&&!!s.draft.trim()&&!s.running&&!s.loading&&!can&&<small>Nhắn “Tiếp tục” để tìm đúng dự án trước khi giao việc.</small>}
          <textarea
            value={s.draft}
            aria-label={'Yêu cầu cho ' + title}
            rows={2}
            placeholder={s.paused?'Mở điểm lưu ở trên để tiếp tục…':s.running || s.job ? 'Soạn tiếp trong lúc chờ…' : a.kind!=='agy'?'Hỏi bất kỳ điều gì hoặc nhắn “Tiếp tục việc trước”…':'Nhập yêu cầu…'}
            readOnly={!!s.paused||s.loading}
            onChange={(e) => patch(s.id, { draft: e.target.value, dispatchError:undefined })}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                if (can||waiting) {
                  stick.current = true;
                  sendChat(s,a);
                }
              }
            }}
          />
          <div className="dh-line cb-line">
           <ChatBar s={s} a={a}>
            {a.kind==='agy'&&<button className="dh-model" onClick={choose}><Terminal/>Antigravity<ChevronDown/></button>}
            {a.kind!=='agy'&&!!s.folder&&!s.paused&&<div className="ceo-controls">
              <button className="ceo-switch" aria-label={s.director?'Tắt điều phối tự động':'CEO tự điều phối'}
                aria-pressed={!!s.director} disabled={!available(a)||changed||!!s.job||s.running||s.loading}
                title={s.director?'Tắt CEO':'Tự chia việc trong dự án này'} onClick={()=>s.director?setDirector(s.id):autoCEO(s,a,true)}><Crown/>CEO</button>
              {a.kind==='codex'&&<button className="ceo-more" aria-label="Chế độ CEO" title="Thiết lập CEO nâng cao" aria-pressed={!!s.director&&!s.director.automatic}
                disabled={!available(a)||changed||!!s.job||s.running||s.loading} onClick={()=>manage(true)}><SlidersHorizontal/></button>}
            </div>}
           </ChatBar>
            {s.running && s.job?.role!=='lead' && (
              <button className="dh-stop" onClick={() => stop(s)}>
                <Square /> Dừng
              </button>
            )}
            {(!s.running||waiting||s.job?.role==='lead')&&(
              <button
                className="primary dh-send"
                title={waiting?(s.sendMode==='interrupt'?'Ngắt và gửi':'Xếp hàng'):'Gửi · Enter'}
                disabled={!can&&!waiting}
                onClick={() => {
                  stick.current = true;
                  sendChat(s,a);
                }}
              >
                <ArrowUp />
              </button>
            )}
          </div>
        </ComposerFrame>
      )}
      {options && <Configure s={s} a={a} close={() => set(false)} />}
      {director&&<Pop title="CEO · Nâng cao" close={()=>manage(false)}><DirectorPanel s={s} a={a} close={()=>manage(false)}/></Pop>}
      {resume&&s.paused&&<Pop title="Tiếp tục từ điểm lưu" close={()=>recover(false)}><RecoveryPanel s={s} close={()=>recover(false)}/></Pop>}
      {overview && <Pop title="Tổng hợp nhiều dự án" close={()=>setOverview(false)}><Overview current={s} close={()=>setOverview(false)}/></Pop>}
      {relay && <Relay text={relay} s={s} close={() => pass('')} />}
    </article>
  );
});
function Jump({close}:{close:()=>void}){
  const {sessions}=useBoard();
  const [term,search]=useState('');
  const [index,setIndex]=useState(0);
  const rows=matchingSessions(sessions,term);
  const selected=rows[Math.min(index,rows.length-1)];
  useEffect(()=>{document.getElementById('jump-'+selected?.id)?.scrollIntoView({block:'nearest'})},[selected?.id]);
  const openRow=(id:string)=>{zoom(id);close()};
  return <Pop title="Tìm phiên" close={close}>
    <label className="cr-search"><Search/><input autoFocus aria-label="Tìm phiên" placeholder="Tên, dự án, nhánh hoặc nội dung gần đây" value={term}
      role="combobox" aria-expanded="true" aria-controls="jump-list" aria-activedescendant={selected?'jump-'+selected.id:undefined}
      onChange={e=>{search(e.target.value);setIndex(0)}} onKeyDown={e=>{
        if(e.nativeEvent.isComposing||!rows.length)return;
        if(e.key==='Enter'&&selected){e.preventDefault();openRow(selected.id)}
        if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();setIndex((index+(e.key==='ArrowDown'?1:-1)+rows.length)%rows.length)}
      }}/></label>
    <div role="listbox" id="jump-list" aria-label="Phiên đang mở">
      {rows.map(s=><button className="cr-jump" role="option" aria-selected={s===selected} id={'jump-'+s.id} key={s.id} onClick={()=>openRow(s.id)}>
        <span><b>{s.title||s.key.toUpperCase()}</b><small>{[s.key.toUpperCase(),s.folder,s.repo?.branch].filter(Boolean).join(' · ')}</small></span>
        {s.ticket?'Chờ duyệt':s.running?'Đang làm':s.paused?'Đã lưu':''}<ChevronRight/>
      </button>)}
    </div>
    {!rows.length&&<p>Không tìm thấy phiên đang mở.</p>}
  </Pop>
}

export default function AgentHubPage() {
  const b = useBoard();
  const [jump,setJump]=useState(false);
  const root=useRef<HTMLElement>(null);
  useEffect(()=>{
    const handle=(e:KeyboardEvent)=>{
      if(e.defaultPrevented||e.isComposing||e.altKey||!e.shiftKey||!(e.ctrlKey||e.metaKey)||e.key.toLowerCase()!=='k'||
         !root.current?.getClientRects().length||document.querySelector('dialog[open]'))return;
      e.preventDefault();setJump(true);
    };
    window.addEventListener('keydown',handle);
    return ()=>window.removeEventListener('keydown',handle);
  },[]);
  const [leadPicker,chooseLead]=useState(false);
  const [picker,showPicker]=useState(false);
  const [pickedRepo,chooseRepo]=useState<Repo>();
  const [team,showTeam]=useState(false);
  const [accounts, show] = useState(false),
    [batch, setBatch] = useState<string[]>([]);
  useEffect(() => {
    bootAgentHub();
  }, []);
  const running = b.sessions.filter((s) => s.running && !s.ticket).length;
  const ready = b.sessions.filter((s) => !s.director&&!s.full&&!s.server && canSend(s, b.accounts));
  const visible = b.focus ? b.sessions.filter((s) => s.id === b.focus) : b.sessions;
  const distinct = b.accounts.filter(
    (a, i, all) =>
      a.kind === 'codex' && available(a) && !all.slice(0, i).some((x) => same(x, a) && available(x)),
  ).length;
  const openAccounts = useCallback(() => show(true), []);
  const target = focusTarget(b.sessions, b.focusProject ?? b.folder);
  const currentFolder = b.view !== 'agents' ? b.folder : b.focus ? visible[0]?.folder : target?.folder ?? b.folder;
  const destination = b.focus ? currentFolder||b.folder : b.focusProject||b.folder||currentFolder||'';
  const matches = candidates(b.accounts,b.sessions);
  const start = b.view==='agents' && !!visible.length && visible.length<=2 && !b.focus && visible.every(s=>!s.folder&&!s.thread&&!s.log.length&&!s.job);
  return (
    <section ref={root} className={'dh'+(start?' tm-start':'')}>
      {jump&&<Jump close={()=>setJump(false)}/>}
      <div className="dh-bar">
        <div className="dh-brand">
          <button title="Tìm phiên (Ctrl+Shift+K)" aria-label="Tìm phiên (Ctrl+Shift+K)" aria-keyshortcuts="Control+Shift+k" onClick={()=>setJump(true)}><Search/></button>
          <h1 title={currentFolder}>{short(currentFolder || '') || 'Không gian làm việc'}</h1>
          {running>0 && <span className="ws-live">{running} đang chạy</span>}
        </div>
        <div className="dh-buttons">
          {b.view==='agents' && b.sessions.length > 1 && (
            <button aria-label="Chế độ xem" title={b.focus ? 'Về lưới' : 'Mở ' + (target.title || target.key.toUpperCase())}
              onClick={() => zoom(b.focus ? '' : target.id)}>
              {b.focus ? <LayoutGrid /> : <Maximize2 />}
              {b.focus ? 'Lưới' : 'Tập trung'}
            </button>
          )}
          {b.view==='agents'&&<button className="dh-ceo-pick" onClick={async()=>{
            if(!destination&&!await folder())return;
            chooseLead(true)
          }} title="Chọn Codex hoặc Claude điều phối dự án">
            <Crown/>Chọn CEO
          </button>}
          <button className="outlined" onClick={openAccounts}>
            <UsersRound />
            Tài khoản <span title="Email Codex đã kết nối">{distinct || ''}</span>
          </button>
          <button className="primary" onClick={()=>{chooseRepo(undefined);showPicker(true)}}>
            <Plus /> Mở phiên
          </button>
          <button className="tm-launch" onClick={()=>showTeam(true)}><Workflow/>Giao việc</button>
        </div>
      </div>
      <div className="dh-navigation">
      <div className="ws-tabs" role="group" aria-label="Góc nhìn">
        {views.map(([id,label,Icon])=><button key={id} aria-pressed={b.view===id} onClick={()=>changeView(id)}>
          <Icon/>{label}
          {id==='agents' && b.sessions.length>0 && <small>{b.sessions.length}</small>}
          {id==='board'&&<BoardBadge/>}
        </button>)}
      </div>
      {b.view==='agents' && <div className="dh-tools">
        <button title={'Thư mục cho phiên mới' + (b.folder ? ' · ' + b.folder : '')} onClick={() => folder()}>
          <FolderOpen />
          <span>{b.folder && b.folder !== currentFolder ? 'Phiên mới · ' + short(b.folder) : b.folder || 'Chọn dự án'}</span>
          <ChevronDown />
        </button>
        <Worktrees path={b.folder||currentFolder||''} apply={repo=>selectTree(repo)}/>
        {b.sessions.some(s=>s.ticket) && <button className="ws-alert" onClick={()=>zoom(approvalTarget(b.sessions,b.sessions.find(s=>s.ticket)!))}>Chờ duyệt</button>}
        <button
          title="Gửi các bản nháp cùng lúc"
          disabled={ready.length < 2}
          onClick={() => setBatch(ready.map((s) => s.id))}
        >
          <Send /> Gửi song song {ready.length > 1 ? '(' + ready.length + ')' : ''}
        </button>
      </div>}
      </div>
      {b.notice && (
        <div className="dh-note dh-line" role="status">
          {b.notice}
          <button onClick={() => tell('')}>
            <X />
          </button>
        </div>
      )}
      {start && <div className="tm-welcome">
        <div className="tm-orbit"><svg className="tm-map" viewBox="0 0 260 108" fill="none" aria-hidden="true">
          <g stroke="currentColor" strokeWidth="1.5">
            <path d="M6 52H66Q85 52 98 39L130 7M66 52Q85 52 98 65L130 97M254 52H196Q175 52 162 39L130 7M196 52Q175 52 162 65L130 97" opacity=".27"/>
            <path d="M6 52H254" opacity=".6"/><path d="M30 52H106M150 52H230" strokeDasharray="4 15" className="tm-signal"/>
            <rect x="95" y="20" width="70" height="66" rx="22" fill="#25213d" stroke="#7f67bf"/>
          </g>
          <g fill="#baa2ff"><circle cx="35" cy="52" r="4"/><circle cx="225" cy="52" r="4"/><circle cx="130" cy="7" r="3"/><circle cx="130" cy="97" r="3"/></g>
        </svg><Face mood="idle"/></div>
        <div><h2>Hôm nay bạn muốn làm gì?</h2><p>Hỏi Codex ngay hoặc nhắn “Tiếp tục” để tìm lại dự án.</p></div>
        <button className="primary" onClick={()=>folder()}><FolderOpen/>Chọn thư mục</button>
      </div>}
      {b.view==='agents' && b.focus && (
        <div className="dh-tabs">
          {b.sessions.map((s) => (
            <button
              key={s.id}
              className={b.focus === s.id ? 'outlined' : ''}
              onClick={() => zoom(s.id)}
            >
              {s.ticket ? 'Cần duyệt · ' : s.running ? '● ' : ''}
              {s.title || s.key.toUpperCase()}
            </button>
          ))}
        </div>
      )}
      {b.view==='control'?<ControlRoom/>:b.view==='connections'?<Connections/>:b.view==='board'?<Operations/>:b.view!=='agents'? <WorkspaceView openAccounts={openAccounts}/> : visible.length ? (
        <div className={'dh-grid ' + (visible.length === 1 ? 'one' : visible.length > 2 ? 'many' : '')}>
          {visible.map((s) => {
            const a = b.accounts.find((x) => keyOf(x) === s.key) || {
              kind: s.key === 'agy' ? 'agy' : s.key === 'claude' ? 'claude' : 'codex',
              slot: s.key,
              installed: true,
              pending: b.refreshing,
              error: 'Không tìm thấy hồ sơ',
            };
            const suggested=(remaining(a)??100)<=10 && !s.job && !s.running && !identityChanged(s,a)
              ? matches.find(x=>!same(x,a)&&(remaining(x)??0)>10):undefined;
            return <Pane key={s.id} s={s} a={a} onAccounts={openAccounts} control={s.id===b.control} suggestion={suggested}
              multiple={b.sessions.length > 1} focus={!!b.focus} />;
          })}
        </div>
      ) : (
        <div className="dh-empty dh-welcome">
          <div className="dh-buttons">
            {renderPlatformIcon('codex', 32)}
            {renderPlatformIcon('claude_manager', 32)}
            {renderPlatformIcon('antigravity', 32)}
          </div>
          <strong>{b.refreshing ? 'Đang kết nối…' : 'Mở phiên đầu tiên'}</strong>

          <button className="primary" onClick={openAccounts}>
            <Plus />
            Chọn tài khoản
          </button>
        </div>
      )}
      {team && <Pop title="Giao việc cho nhóm" close={()=>showTeam(false)}>
        <TeamForm initial={destination} close={()=>showTeam(false)} onAccounts={()=>{showTeam(false);openAccounts()}}/>
      </Pop>}
      {leadPicker&&<Pop title="Chọn CEO" close={()=>chooseLead(false)}>
        <div className="dh-form dh-lead-list">
          <small title={destination}><FolderOpen/>{short(destination)}</small>
          {(['codex','claude'] as const).map(kind=><section key={kind}>
            <h3 className="cb-kind">{kind==='codex'?'Codex':'Claude'}</h3>
            {b.accounts.filter(a=>a.kind===kind&&available(a)).map(a=>{
              const active=b.sessions.some(s=>s.folder===destination&&s.key===keyOf(a)&&(s.director||s.ceoHome)&&!identityChanged(s,a));
              return <button key={keyOf(a)} className="outlined tm-pick" disabled={!a.email||!active&&kind==='codex'&&(remaining(a)??100)<=5}
                onClick={()=>{chooseLead(false);chooseCEO(a,destination,b.sessions.find(x=>x.folder===destination&&x.repo)?.repo)}}>
                {logo(a)}<span>{a.slot&&<b>{a.slot.toUpperCase()} · </b>}{a.email||'Cần xác minh tài khoản'}</span>
                {active?<em>Đang là CEO</em>:remaining(a)!==null&&<small>Còn {remaining(a)}%</small>}
              </button>
            })}
            {!b.accounts.some(a=>a.kind===kind&&available(a))&&<button onClick={()=>{chooseLead(false);show(true)}}>Kết nối {nameOf(kind)}</button>}
          </section>)}
          <small>Mỗi dự án có một CEO. Nhắn trực tiếp để giao việc và giới hạn số tài khoản.</small>
        </div>
      </Pop>}
      {picker && <Pop title="Mở phiên" close={()=>showPicker(false)}>
        <div className="dh-form">
        <div className="wt-destination"><small>{pickedRepo?.branch&&<b>{pickedRepo.branch} · </b>}{pickedRepo?.root||b.folder||'Chưa chọn thư mục'}</small>
          <Worktrees path={pickedRepo?.root||b.folder||currentFolder||''} apply={repo=>chooseRepo(repo)} purpose="Chọn cho phiên mới"/>
        </div>
        {b.accounts.filter(available).map(a=><button key={keyOf(a)} className="outlined tm-pick" onClick={()=>{create([keyOf(a)],pickedRepo?.root||b.folder,pickedRepo);showPicker(false)}}>
          {logo(a)}<span>{nameOf(a.kind)} {a.slot.toUpperCase()} · {state(a)}</span>
          {a===matches[0]&&<em>Gợi ý</em>}
          {remaining(a)!==null&&<small>Còn {remaining(a)}%</small>}
        </button>)}
        <button onClick={()=>{showPicker(false);show(true)}}><UsersRound/>Quản lý tài khoản</button>
        </div>
      </Pop>}
      {accounts && <Accounts close={() => show(false)} />}
      {batch.length > 0 && (
        <Pop title="Gửi song song" close={() => setBatch([])}>

          <div className="dh-form">
            {ready
              .filter((s) => batch.includes(s.id))
              .map((s) => (
                <div key={s.id}>
                  <b>
                    {s.key.toUpperCase()} · {short(s.folder)} ·{' '}
                    {s.mode === 'write' ? 'Được sửa' : s.key === 'agy' ? 'Lập kế hoạch' : 'Chỉ đọc'}
                  </b>
                  <pre>{s.draft}</pre>
                </div>
              ))}
            <button
              className="primary"
              disabled={batch.some(id=>!ready.some(s=>s.id===id))}
              onClick={() => {
                batch.forEach((id) => void run(id));
                setBatch([]);
              }}
            >
              Gửi các bản nháp
            </button>
          </div>
        </Pop>
      )}
    </section>
  );
}
