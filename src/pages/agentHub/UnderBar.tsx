import { useRef, useState, type ReactNode } from 'react';
import { ArrowLeftRight, FolderOpen, FolderSearch, GitBranch, GitFork, MessageSquarePlus, Minimize2, RefreshCw, ShieldAlert, ShieldCheck } from 'lucide-react';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { Meter, Popover, Row, type PopoverProps } from '../../ui';
import {
  checkUsage, compact, folder, inspect, keyOf, maxSessions, nameOf, newConversation, patch, selectTree, separate, short, slotLabel, tell, useBoard, useChecking,
  type Identity, type Session,
} from './hub';
import { AccessRows } from './ChatBar';
import { effectiveAccess } from './control';
import { clock, duration, logo, state } from './identity';
import { effortLabel, ModelMenu, modelChoices } from './ModelMenu';
import { activeControls } from './operations';
import { accessDetail } from './workspace';
import { WorktreeDialog } from './Worktrees';

export type Chip = '' | 'folder' | 'branch' | 'access' | 'model' | 'left';
const count = (value: number) => value.toLocaleString('vi-VN');

/** One thing about the session under the message box. Pressing it opens what it can be changed to. */
function Pill({ name, now, open, className, label, title, warn, disabled, wide, menu, children }: {
  name: Chip; now: Chip; open: (chip: Chip) => void; className?: string; label: string; title: string; warn?: boolean; disabled?: boolean;
  wide?: PopoverProps['className']; menu: ReactNode; children: ReactNode;
}) {
  const button = useRef<HTMLButtonElement>(null), shown = now === name;
  return <>
    <button ref={button} type="button" className={'dn-pill ' + (className || '')} aria-label={label} title={title} aria-expanded={shown} data-warn={warn || undefined} disabled={disabled}
      onClick={() => open(shown ? '' : name)}>{children}</button>
    <Popover open={shown} onClose={() => open('')} anchorRef={button} label={label} placement={name === 'folder' || name === 'branch' ? 'top-start' : 'top-end'} className={'dn-menu ' + (wide || '')}>{menu}</Popover>
  </>;
}

/** What is left of the account's quota and of the conversation's room. */
function Left({ s, a, close }: { s: Session; a: Identity; close: () => void }) {
  const loading = useChecking(keyOf(a)), { context } = s;
  const idle = !s.running && !s.job && !s.loading;
  const limits = limitsOf(a), used = context?.limit ? Math.round((100 * context.used) / context.limit) : null;
  return <div className="dn-room">
    <h3>{[nameOf(a.kind), slotLabel(a), a.plan && 'gói ' + a.plan].filter(Boolean).join(' ')}</h3>
    {limits.map((limit, i) => <p key={i} data-low={limit.left <= 10 || undefined}><span>{duration(limit.minutes)}</span><Meter value={limit.left} label={duration(limit.minutes) + ' còn lại'} /><b>còn {limit.left}%</b>
      {limit.reset && <small>đầy lại {when(limit.reset * 1000)}</small>}</p>)}
    {!limits.length && (a.usage ? <pre>{a.usage}</pre> : <p className="dn-hint">CLI chưa cho biết hạn mức của tài khoản này.</p>)}
    {a.kind !== 'agy' && (context ? <p data-low={(used ?? 0) >= 80 || undefined} title="Ước tính từ lượt gần nhất"><span>Ngữ cảnh</span>{used !== null && <Meter value={used} label="Ngữ cảnh đã dùng" />}<b>đã dùng {used === null ? count(context.used) + ' token' : used + '%'}</b>
      <small>{[context.limit && count(context.used) + ' trên ' + count(context.limit) + ' token', typeof context.input === 'number' && 'vào ' + count(context.input), typeof context.output === 'number' && 'ra ' + count(context.output),
        typeof context.cached === 'number' && 'đọc lại từ bộ đệm ' + count(context.cached)].filter(Boolean).join(', ')}</small></p>
      : <p className="dn-hint">Ngữ cảnh có số liệu sau lượt đầu tiên.</p>)}
    <hr />
    {a.kind !== 'agy' && <>
      <Row leading={<Minimize2 size={16} />} title="Nén hội thoại cho nhẹ" subtitle="AI tóm tắt phần cũ. Cũng gõ được /compact" disabled={!idle || !s.thread} onPick={() => { close(); void compact(s.id); }} />
      <Row leading={<MessageSquarePlus size={16} />} title="Hội thoại mới" subtitle="Giữ tài khoản và thư mục. Cũng gõ được /new" disabled={!idle} onPick={() => { close(); newConversation(s.id); }} />
    </>}
    {a.kind !== 'claude' && <Row leading={<RefreshCw size={16} className={loading ? 'dh-spin' : ''} />} title="Xem lại hạn mức" disabled={loading} onPick={() => checkUsage(a)} />}
  </div>;
}
const limitsOf = (a: Identity) => (a.quota || []).flatMap((q) => (q && Number.isFinite(q.used) ? [{ ...q, left: Math.max(0, 100 - q.used) }] : []));
const when = (at: number) => new Date(at).toDateString() === new Date().toDateString() ? 'lúc ' + clock(at) : clock(at) + ' ngày ' + new Date(at).toLocaleDateString('vi-VN', { day: 'numeric', month: 'numeric' });

/** Where the session works and with what, on one line under the message box. */
export function UnderBar({ s, a, chip, open, manage }: { s: Session; a: Identity; chip: Chip; open: (chip: Chip) => void; manage: () => void }) {
  const { sessions } = useBoard();
  const [trees, showTrees] = useState(false);
  const agy = a.kind === 'agy', running = !!(s.running || s.job), locked = running || !!s.loading;
  const { repo, context } = s, close = () => open('');
  const act = (work: () => void) => () => { close(); work(); };
  const real = effectiveAccess(s.access, activeControls()), chosen = modelChoices(s, a);
  const permission = real === 'full' ? 'Toàn quyền' : s.auto ? 'AI tự xét' : 'Trong dự án';
  const left = limitsOf(a).map((limit) => limit.left), used = context?.limit ? Math.round((100 * context.used) / context.limit) : null;
  const lowest = left.length ? Math.min(...left) : null, room = used === null ? null : Math.max(0, 100 - used);
  // The line speaks up when the account or the conversation is nearly full; the bar shows the tighter of the two.
  const low = lowest !== null && lowest <= 20 ? 'còn ' + lowest + '%' : used !== null && used >= 80 ? 'ngữ cảnh ' + used + '%' : '';
  const level = lowest === null ? room : used !== null && used >= 80 ? Math.min(lowest, room!) : lowest;
  const pill = { now: chip, open };
  return (
    <div className="dn-under">
      <Pill {...pill} name="folder" className="dn-pill-folder" label="Thư mục của phiên" title={s.folder || 'Chọn thư mục dự án. Cũng có thể nhờ AI tìm và mở dự án.'} disabled={!!s.loading}
        menu={<>
          {s.folder && <p className="dn-hint">{s.folder}</p>}
          <Row leading={<FolderOpen size={16} />} title={s.folder ? 'Đổi thư mục khác' : 'Chọn thư mục dự án'} disabled={locked} onPick={act(() => void folder(s.id))} />
          {s.folder && <Row leading={<FolderSearch size={16} />} title="Mở thư mục trong máy" onPick={act(() => void revealItemInDir(s.folder).catch(() => tell('Không mở được thư mục.')))} />}
        </>}><FolderOpen /><span>{short(s.folder) || 'Chọn dự án'}</span></Pill>
      {repo && <Pill {...pill} name="branch" className="dn-pill-branch" label={'Nhánh ' + (repo.branch || 'cố định') + (repo.dirty ? ', có thay đổi chưa lưu vào Git' : '')} title={repo.dirty ? 'Có thay đổi chưa lưu vào Git' : 'Nhánh của dự án'}
        menu={<>
          <p className="dn-hint">Bản {repo.head.slice(0, 8)}{repo.dirty ? ', có thay đổi chưa lưu vào Git' : ', đã lưu hết vào Git'}</p>
          <Row leading={<ArrowLeftRight size={16} />} title="Đổi nhánh" disabled={locked} onPick={act(() => showTrees(true))} />
          <Row leading={<GitFork size={16} />} title="Làm trong thư mục riêng" subtitle={repo.dirty ? 'Lưu thay đổi vào Git trước rồi mới tách được' : 'Mở phiên mới trên một bản sao, không đụng bản này'}
            disabled={locked || sessions.length >= maxSessions || repo.dirty || !repo.head} onPick={act(() => void separate(s.id))} />
          <Row leading={<RefreshCw size={16} />} title="Kiểm lại Git" disabled={locked} onPick={act(() => void inspect(s.folder))} />
        </>}><GitBranch /><span>{repo.branch || repo.head.slice(0, 8)}{repo.dirty && <em> · chưa lưu</em>}</span></Pill>}
      <span className="dn-gap" />
      {!agy && <Pill {...pill} name="access" className="cb-access" label={'Quyền của AI: ' + permission} title={accessDetail(real)} warn={real === 'full'} disabled={!!s.loading} wide="dn-menu--access"
        menu={<>
          <AccessRows s={s} a={a} />
          {!!s.allowed?.length && <><hr /><Row title="Đã cho phép cả phiên" subtitle={s.allowed.join(', ')} trailing={<button type="button" className="dn-undo" onClick={() => patch(s.id, { allowed: [] }, true)}>Bỏ</button>} /></>}
          <p className="dn-hint">{running ? 'Thay đổi áp dụng từ lượt kế tiếp.' : 'Khi chia việc cho tài khoản khác, AI tự chọn quyền cho từng phần việc.'}</p>
        </>}>{real === 'full' ? <ShieldAlert /> : <ShieldCheck />}<span>{permission}</span></Pill>}
      <Pill {...pill} name="model" className="dn-pick" label="Tài khoản, mô hình, mức suy luận, tốc độ" disabled={locked} wide="dn-menu--model"
        title={[nameOf(a.kind), slotLabel(a)].filter(Boolean).join(' ') + (running ? '\nĐổi được khi lượt này xong' : '\nTài khoản, mô hình, mức suy luận, tốc độ')}
        menu={<ModelMenu s={s} a={a} manage={act(manage)} />}>
        {logo(a, 17)}{slotLabel(a) && <i>{slotLabel(a)}</i>}{!agy && <b>{chosen.label}</b>}{!agy && s.effort && <span>{effortLabel(s.effort)}</span>}{agy && <b>{nameOf(a.kind)}</b>}</Pill>
      {(level !== null || !agy || a.usage) && <Pill {...pill} name="left" className="dn-pill-left" label={'Hạn mức' + (low ? ' ' + low : '')} title={'Hạn mức và ngữ cảnh, ' + state(a)} warn={!!low} wide="dn-menu--left"
        menu={<Left s={s} a={a} close={close} />}>{low && <span>{low}</span>}<Meter value={level ?? 100} label={lowest === null ? 'Ngữ cảnh còn lại' : 'Hạn mức còn lại'} /></Pill>}
      {trees && <WorktreeDialog path={s.folder} apply={(tree) => selectTree(tree, s.id)} purpose="Dùng cho phiên này" close={() => showTrees(false)} />}
    </div>
  );
}
