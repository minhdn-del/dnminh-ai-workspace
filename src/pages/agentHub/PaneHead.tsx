import { useRef, useState } from 'react';
import {
  ChevronLeft, CircleHelp, Download, Ellipsis, FolderOpen, GitBranch, History, Inbox, Maximize2, Minimize2, PencilLine, Pin, Search, SlidersHorizontal, X,
} from 'lucide-react';
import { Button, confirmAction, Popover, Row } from '../../ui';
import {
  available, drop, exportChat, folder, nameOf, pinLead, selectTree, session as sessionOf, setControl, short, slotLabel, zoom, type Identity, type Session,
} from './hub';
import { activeControls } from './operations';
import { effectiveAccess } from './control';
import { accessDetail, accessLabel } from './workspace';
import { SessionMark } from './identity';
import { WorktreeDialog } from './Worktrees';

/** Which session this is and where it works, with everything else behind one button. */
export function PaneHead({ s, a, title, small, multiple, focus, searching, search, settings, older, help, gather }: {
  s: Session; a: Identity; title: string;
  /** One of several sessions in view: only the name and two buttons. */
  small: boolean;
  multiple: boolean; focus: boolean; searching: boolean;
  search: () => void; settings: () => void; older: () => void; help: () => void; gather: () => void;
}) {
  const [menu, open] = useState(false), [trees, showTrees] = useState(false);
  const more = useRef<HTMLButtonElement>(null);
  const locked = !!(s.running || s.job || s.loading), empty = !s.log.length;
  const real = effectiveAccess(s.access, activeControls());
  const last = s.log[s.log.length - 1];
  const owner = s.branch && sessionOf(s.branch.owner);
  const act = (run: () => void) => () => { open(false); run(); };
  const pickFolder = () => (s.repo ? showTrees(true) : void folder(s.id));
  const leave = async () => {
    const work = !empty || s.draft || s.thread || s.files?.length || s.queuedMessages?.length;
    if (!work || await confirmAction({ title: s.draft ? 'Đóng phiên và bỏ tin đang soạn?' : 'Đóng phiên này?', text: 'Hội thoại vẫn được giữ, mở lại được trong Hội thoại cũ.', action: 'Đóng phiên' })) drop(s.id);
  };
  return (
    <header className="dh-head">
      <SessionMark kind={a.kind} busy={!!(s.running || s.job) && !s.ticket} alert={s.ticket ? 'ask' : last?.type === 'error' ? 'error' : undefined} />
      <div className="dn-name">
        <button type="button" className="dh-title" title="Thiết lập phiên" onClick={settings}>{title}</button>
        <div className="dn-where">
          {small ? <span>{[nameOf(a.kind), slotLabel(a)].filter(Boolean).join(' ')}{s.folder && ', ' + short(s.folder)}</span> : <>
            <button type="button" disabled={locked} title={s.folder || 'Chọn thư mục dự án. Cũng có thể nhờ AI tìm và mở dự án.'} onClick={() => void folder(s.id)}><FolderOpen /><span>{short(s.folder) || 'Chưa chọn dự án'}</span></button>
            {s.repo && <button type="button" disabled={locked} title="Đổi nhánh" onClick={() => showTrees(true)}><GitBranch /><span>{s.repo.branch || s.repo.head.slice(0, 8)}</span></button>}
            {s.repo?.dirty && <span title="Có thay đổi chưa lưu vào Git"><PencilLine />Chưa lưu</span>}
            {s.lead && <span title="Phiên chính của dự án, chia việc cho các phiên con"><Pin />Phiên chính</span>}
          </>}
        </div>
      </div>
      {s.assigned ? <span className="dn-tag" title={'AI ở phiên chính chọn quyền này cho phần việc. ' + accessDetail(s.assigned)}>{small ? '' : 'AI giao: '}{accessLabel(s.assigned)}</span>
        : real === 'full' && <span className="dn-tag" data-tone="warn" title={accessDetail(real)}>Toàn quyền</span>}
      {owner && !small && <Button variant="quiet" onClick={() => zoom(owner.id)}><ChevronLeft size={16} />Về phiên chính</Button>}
      {!small && <>
        {!empty && <Button variant="quiet" iconOnly aria-pressed={searching} aria-label="Tìm trong phiên" title="Tìm trong phiên · Ctrl F" onClick={search}><Search size={18} /></Button>}
        <Button variant="quiet" iconOnly aria-label="Thiết lập" title="Thiết lập phiên" onClick={settings}><SlidersHorizontal size={18} /></Button>
      </>}
      {multiple && <Button variant="quiet" iconOnly aria-label={focus ? 'Về lưới' : 'Phóng to'} title={focus ? 'Xem mọi phiên cạnh nhau' : 'Phóng to phiên này'} onClick={() => zoom(focus ? '' : s.id)}>{focus ? <Minimize2 size={17} /> : <Maximize2 size={17} />}</Button>}
      <Button ref={more} variant="quiet" iconOnly className="dn-session-menu" aria-expanded={menu} aria-label="Việc khác với phiên này" title="Việc khác với phiên này" onClick={() => open(!menu)}><Ellipsis size={18} /></Button>
      <Popover open={menu} onClose={() => open(false)} anchorRef={more} label="Việc khác với phiên này" placement="bottom-end" className="dn-menu">
        {s.folder && <Row leading={<Pin size={16} />} title={s.lead ? 'Bỏ phiên chính' : 'Đặt làm phiên chính'} subtitle="Phiên chính giao việc cho các phiên con" disabled={!!s.job} onPick={act(() => pinLead(s.id, !s.lead))} />}
        {s.folder && <Row leading={<Inbox size={16} />} title="Tổng hợp nhiều dự án" subtitle="Phiên này nhận kết quả từ các phiên khác" onPick={act(() => { setControl(s.id); gather(); })} />}
        {a.kind !== 'agy' && <Row leading={<History size={16} />} title="Tiếp tục hội thoại cũ" disabled={locked || !available(a)} onPick={act(older)} />}
        <Row leading={<GitBranch size={16} />} title={s.repo ? 'Thư mục và nhánh' : 'Chọn thư mục'} disabled={locked} onPick={act(pickFolder)} />
        <Row leading={<Download size={16} />} title="Lưu hội thoại ra tệp" className="dh-export" disabled={empty} onPick={act(() => void exportChat(s.id))} />
        {small && <Row leading={<SlidersHorizontal size={16} />} title="Thiết lập phiên" onPick={act(settings)} />}
        <Row leading={<CircleHelp size={16} />} title="Lệnh và phím tắt" onPick={act(help)} />
        <hr />
        <Row leading={<X size={16} />} title="Đóng phiên" disabled={locked} onPick={act(leave)} />
      </Popover>
      {trees && <WorktreeDialog path={s.folder} apply={(repo) => selectTree(repo, s.id)} purpose="Dùng cho phiên này" close={() => showTrees(false)} />}
    </header>
  );
}
