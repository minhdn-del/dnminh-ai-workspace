import { memo, useEffect, useRef, useState } from 'react';
import { ChevronRight, Ellipsis, FolderClosed, FolderOpen, Inbox, PanelLeftClose, Pin, Plus, Search, Send, UsersRound } from 'lucide-react';
import { canSend, folder, kindOfKey, openPanel, short, useBoard, type Session } from '../../pages/agentHub/hub';
import { groupOf, phase, projectKey, railOrder, statusLabels } from '../../pages/agentHub/coordination';
import { SessionMark } from '../../pages/agentHub/identity';
import { plain } from '../../pages/agentHub/chatMarkdown';
import { ago } from '../../pages/agentHub/wording';
import { Button, Popover, Row } from '../../ui';

type Status = keyof typeof statusLabels;

const SessionRow = memo(function SessionRow({ id, label, provider, mark, status, line, time, unread, selected, open }: {
  id: string; label: string; provider: string; mark?: 'lead' | 'control';
  status: Status; line: string; time: string; unread: boolean; selected: boolean; open: (id: string) => void;
}) {
  const kind = provider === 'agy' || provider === 'claude' ? provider : 'codex';
  const account = kind === 'codex' ? 'Codex ' + provider.toUpperCase() : kind === 'agy' ? 'Antigravity' : 'Claude Code';
  return (
    <button type="button" className="ws-session" aria-current={selected || undefined}
      onClick={() => open(id)} title={(label || account) + ' · ' + statusLabels[status] + (unread ? ' · Chưa đọc' : '')}>
      <SessionMark kind={kind} busy={status === 'running' || status === 'queued'} alert={status === 'waiting' ? 'ask' : status === 'error' ? 'error' : undefined} />
      <span>
        <strong><span>{label || account}</span>{mark === 'lead' ? <Pin size={12} aria-label="Phiên chính" /> : mark && <Inbox size={12} aria-label="Nơi tổng hợp nhiều dự án" />}</strong>
        <small className={'ws-phase ' + status}><span>{line}</span>{time && <time>{time}</time>}</small>
      </span>
      {unread && <i className="ws-unread" role="img" aria-label="Chưa đọc" />}
    </button>
  );
});

/** The second line of a session: what the AI is doing, what it needs, or how its answer starts. */
function lineOf(s: Session, status: Status): string {
  if (status === 'waiting') return s.question ? 'Chờ trả lời' : statusLabels.waiting;
  if (status === 'running') return s.step || statusLabels.running;
  if (status !== 'reply') return statusLabels[status];
  const answer = [...s.log].reverse().find((row) => row.type === 'reply');
  return (answer && plain(answer.text, 90)) || statusLabels.reply;
}

/** Everything about the sessions as a whole that is not opening one. */
function ListMenu({ hide }: { hide: () => void }) {
  const b = useBoard();
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const act = (run: () => void) => () => { setOpen(false); run(); };
  const drafts = b.sessions.filter((s) => !s.running && !s.job && canSend(s, b.accounts)).length;
  return <>
    <Button ref={button} variant="quiet" iconOnly aria-expanded={open} aria-label="Việc khác với các phiên" title="Việc khác với các phiên" onClick={() => setOpen(!open)}><Ellipsis size={18} /></Button>
    <Popover open={open} onClose={() => setOpen(false)} anchorRef={button} label="Việc khác với các phiên" placement="bottom-end" className="dn-menu">
      <Row leading={<Send size={16} />} title="Gửi song song" subtitle={drafts > 1 ? drafts + ' phiên đang có bản nháp' : 'Cần ít nhất hai phiên có bản nháp'} disabled={drafts < 2} onPick={act(() => openPanel('batch'))} />
      <Row leading={<UsersRound size={16} />} title="Tài khoản trong phiên" onPick={act(() => openPanel('accounts'))} />
      <Row leading={<FolderOpen size={16} />} title="Chọn dự án cho phiên mới" onPick={act(() => void folder())} />
      <Row leading={<PanelLeftClose size={16} />} title="Ẩn danh sách phiên" onPick={act(hide)} />
    </Popover>
  </>;
}

/** Open sessions grouped by project, with the sessions the AI opened under the one that asked for them. */
export function SessionList({ open, hide }: { open: (id: string) => void; hide: () => void }) {
  const b = useBoard();
  const [frozen, freeze] = useState<string[]>();
  const [collapsed, fold] = useState<Record<string, boolean>>({});
  const [now, tick] = useState(Date.now);
  useEffect(() => {
    const timer = window.setInterval(() => tick(Date.now()), 60_000);
    return () => window.clearInterval(timer);
  }, []);
  // A Claude session may run on an account whose key is an id: the row is told its provider, not that id.
  const item = (s: Session) => {
    const status = phase(s);
    return <SessionRow key={s.id} id={s.id} label={s.title} mark={s.id === b.control ? 'control' : s.lead ? 'lead' : undefined}
      provider={kindOfKey(s.key) === 'claude' ? 'claude' : s.key} status={status} line={lineOf(s, status)}
      time={s.updated && status !== 'running' && status !== 'queued' ? ago(s.updated, Math.max(now, s.updated)) : ''}
      unread={!!s.unread && status !== 'running'} selected={b.focus === s.id && b.view === 'agents'} open={open} />;
  };
  const groups = new Map<string, Session[]>();
  for (const s of b.sessions) {
    const path = groupOf(s);
    const rows = groups.get(path) || [];
    rows.push(s);
    groups.set(path, rows);
  }
  if (b.folder && !b.sessions.some((s) => s.folder === b.folder) && !groups.has(projectKey(b.folder))) groups.set(projectKey(b.folder), []);
  // The order follows what needs attention, but never moves a row from under the pointer or the focus.
  const hold = () => freeze((order) => order ?? railOrder(b.sessions).map((s) => s.id));
  const toggle = (key: string, closed: boolean) => () => fold((p) => ({ ...p, [key]: !closed }));
  return (
    <aside className="ws-sessions" aria-label="Các phiên" onPointerEnter={(e) => { if (e.pointerType === 'mouse') hold(); }}
      onPointerLeave={(e) => { if (!e.currentTarget.querySelector(':focus-visible')) freeze(undefined); }}
      onFocus={(e) => { if (e.target.matches(':focus-visible')) hold(); }}
      onBlur={(e) => {
        if (!e.currentTarget.matches(':hover') && !e.currentTarget.contains(e.relatedTarget)) freeze(undefined);
      }}>
      <div className="ws-sessions__head">
        <Button className="ws-new" onClick={() => openPanel('open')}><Plus size={17} />Phiên mới</Button>
        <Button variant="quiet" iconOnly aria-label="Tìm phiên" title="Tìm phiên · Ctrl Shift K" onClick={() => openPanel('jump')}><Search size={17} /></Button>
        <ListMenu hide={hide} />
      </div>
      <div className="ws-sessions__rows">
        {!groups.size && <Button onClick={() => folder()}><FolderClosed size={16} />{b.refreshing ? 'Đang kết nối…' : 'Chọn thư mục'}</Button>}
        {Array.from(groups, ([key, rows]) => {
          const path = rows[0]?.folder ?? b.folder;
          const shut = !!collapsed[key];
          return <section className="ws-project" key={key}>
            <button type="button" className="ws-fold" aria-expanded={!shut} title={path || undefined} onClick={toggle(key, shut)}>
              <span>{rows[0]?.repo?.name || short(path) || 'Chưa chọn dự án'}</span><small>{rows.length}</small><ChevronRight size={14} />
            </button>
            {!shut && railOrder(rows, frozen).filter((s) => !s.branch || !rows.some((p) => !p.branch && p.id === s.branch?.owner)).map((s) => {
              const children = rows.filter((c) => c.branch?.owner === s.id);
              if (!children.length) return item(s);
              const batches = [...new Set(children.map((c) => c.branch!.batch))].reverse();
              return <div key={s.id} className="ws-tree">{item(s)}{batches.map((batch, index) => {
                const branch = children.filter((c) => c.branch!.batch === batch);
                const attention = branch.some((c) => c.ticket || phase(c) === 'error');
                const reveal = attention || branch.some((c) => c.id === b.focus);
                const closed = collapsed[batch] ?? (index > 0 && !reveal);
                const count = branch.filter((c) => phase(c) === 'accepted' || phase(c) === 'reply').length;
                return <div key={batch} className={'ws-branch' + (attention ? ' alert' : '')}>
                  <button type="button" className="ws-fold" aria-expanded={!closed} title={branch[0].branch!.name} onClick={toggle(batch, closed)}>
                    <span>{branch.length} phiên con, xong {count}</span><ChevronRight size={14} />
                  </button>
                  {!closed && railOrder(branch, frozen).map(item)}
                </div>;
              })}</div>;
            })}
          </section>;
        })}
      </div>
    </aside>
  );
}
