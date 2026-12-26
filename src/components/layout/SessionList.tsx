import { memo, useState } from 'react';
import { ChevronDown, ChevronRight, Crown, FolderClosed, FolderPlus, Pin } from 'lucide-react';
import { renderPlatformIcon } from '../../utils/platformMeta';
import { folder, kindOfKey, labelOf, short, useBoard, type Session } from '../../pages/agentHub/hub';
import { groupOf, phase, projectKey, railOrder, statusLabels } from '../../pages/agentHub/coordination';
import { Button } from '../../ui';

const SessionRow = memo(function SessionRow({ id, label, provider, lead, leading, status, selected, open }: {
  id: string; label: string; provider: string; lead: boolean; leading: boolean;
  status: keyof typeof statusLabels; selected: boolean; open: (id: string) => void;
}) {
  const kind = provider === 'agy' ? 'antigravity' : provider === 'claude' ? 'claude_manager' : 'codex';
  const account = kind === 'codex' ? 'Codex ' + provider.toUpperCase() : kind === 'antigravity' ? 'Antigravity' : 'Claude Code';
  return (
    <button type="button" className="ws-session" aria-current={selected || undefined}
      onClick={() => open(id)} title={(label || account) + ' · ' + statusLabels[status]}>
      {leading ? <Crown className="ws-crown" /> : renderPlatformIcon(kind, 18)}
      <span>
        <strong>{label || account}</strong>
        <small className={'ws-phase ' + status}>
          <i className={status} /><span>{statusLabels[status]}</span>
          {leading ? <b className="ws-crown">Điều phối</b> : lead && <><Pin size={12} />Chính</>}
        </small>
      </span>
    </button>
  );
});

/** Open sessions grouped by project, with the sessions the AI opened under the one that asked for them. */
export function SessionList({ open }: { open: (id: string) => void }) {
  const b = useBoard();
  const [frozen, freeze] = useState<string[]>();
  const [collapsed, fold] = useState<Record<string, boolean>>({});
  // A Claude session may run on an account whose key is an id: the row is told its provider, not that id.
  const item = (s: Session) => <SessionRow key={s.id} id={s.id} label={s.id === b.control ? '★ ' + (s.title || labelOf(s.key)) : s.title}
    provider={kindOfKey(s.key) === 'claude' ? 'claude' : s.key} status={phase(s)} lead={!!s.lead} leading={s.job?.role === 'lead'}
    selected={b.focus === s.id && b.view === 'agents'} open={open} />;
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
  return (
    <aside className="ws-sessions" aria-label="Phiên theo dự án" onPointerEnter={(e) => { if (e.pointerType === 'mouse') hold(); }}
      onPointerLeave={(e) => { if (!e.currentTarget.querySelector(':focus-visible')) freeze(undefined); }}
      onFocus={(e) => { if (e.target.matches(':focus-visible')) hold(); }}
      onBlur={(e) => {
        if (!e.currentTarget.matches(':hover') && !e.currentTarget.contains(e.relatedTarget)) freeze(undefined);
      }}>
      <div className="ws-sessions__head">
        <span>Dự án</span>
        <Button variant="quiet" iconOnly title="Chọn dự án cho phiên mới" aria-label="Chọn dự án cho phiên mới" onClick={() => folder()}><FolderPlus size={17} /></Button>
      </div>
      {!groups.size && <Button onClick={() => folder()}><FolderClosed size={16} />{b.refreshing ? 'Đang kết nối…' : 'Chọn thư mục'}</Button>}
      {Array.from(groups, ([key, rows]) => {
        const path = rows[0]?.folder ?? b.folder;
        return <section className="ws-project" key={key}>
          <h2 className="ws-project-name" title={path}><span>{rows[0]?.repo?.name || short(path) || 'Chưa chọn dự án'}</span><small>{rows.length}</small></h2>
          {railOrder(rows, frozen).filter((s) => !s.branch || !rows.some((p) => !p.branch && p.id === s.branch?.owner)).map((s) => {
            const children = rows.filter((c) => c.branch?.owner === s.id);
            if (!children.length) return item(s);
            const batches = [...new Set(children.map((c) => c.branch!.batch))].reverse();
            return <div key={s.id} className="ws-tree">{item(s)}{batches.map((batch, index) => {
              const branch = children.filter((c) => c.branch!.batch === batch);
              const attention = branch.some((c) => c.ticket || phase(c) === 'error');
              const reveal = attention || branch.some((c) => c.id === b.focus);
              const closed = collapsed[batch] ?? (index > 0 && !reveal);
              const count = branch.filter((c) => phase(c) === 'accepted' || phase(c) === 'reply').length;
              const label = branch[0].branch!.name;
              return <div key={batch} className={'ws-branch' + (attention ? ' alert' : '')}>
                <button type="button" className="ws-fold" aria-expanded={!closed} title={label} onClick={() => fold((p) => ({ ...p, [batch]: !closed }))}>
                  {closed ? <ChevronRight size={15} /> : <ChevronDown size={15} />}<span>{label}</span><small>{attention ? '! ' : ''}{count}/{branch.length}</small>
                </button>
                {!closed && <div className="ws-children">{railOrder(branch, frozen).map(item)}</div>}
              </div>;
            })}</div>;
          })}
        </section>;
      })}
    </aside>
  );
}
