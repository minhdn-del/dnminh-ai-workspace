import { useEffect, useRef, useState } from 'react';
import { FolderOpen, GitBranch, LoaderCircle, LockKeyhole, RefreshCw } from 'lucide-react';
import { Button, foldText, Row, Select } from '../../ui';
import { folder, hub, useBoard, type Repo } from './hub';
import { projectKey } from './coordination';
import { Pop } from './Pop';

type Entry = { path: string; branch: string; head: string; locked: boolean; stale: boolean; bare: boolean };
type Registry = { root: string; group: string; rows: Entry[] };
const fold = (value: string) => foldText(value).replace(/\\/g, '/');
const branch = (r: Entry) => r.branch || (r.bare ? 'Kho không có bản làm việc' : 'Bản cố định');
const names = (list: string[] | null) => (list === null ? 'chưa đọc được cấu hình' : list.join(', ') || 'chưa khai báo');
type Picker = {
  path: string;
  /** What to do with the folder picked. Without it the dialog only shows them. */
  apply?: (repo: Repo) => boolean | void;
  purpose?: string;
};

/** The Git folders and branches of a project: pick one, see what is in it, then use it. */
export function WorktreeDialog({ path, apply, purpose = 'Dùng cho phiên mới', close }: Picker & { close: () => void }) {
  const board = useBoard();
  const choices = [...new Set([path, board.folder, ...board.sessions.map((s) => s.folder)].filter(Boolean))];
  const [source, pick] = useState('');
  const [registry, set] = useState<Registry | null>(null);
  const [filter, search] = useState('');
  const [page, more] = useState(40);
  const [busy, wait] = useState(false);
  const [error, say] = useState('');
  const [selected, preview] = useState<{ item: Entry; repo: Repo } | null>(null);
  const serial = useRef(0);

  async function load(dir: string) {
    const seq = ++serial.current;
    pick(dir); search(''); more(40); set(null); preview(null); say(''); wait(true);
    try {
      const data = await hub<Registry | null>({ action: 'worktrees', folder: dir });
      if (serial.current !== seq) return;
      if (data?.rows?.length) set(data);
      else say('Thư mục này chưa có Git. Chọn thư mục khác để xem các nhánh.');
    } catch (e) { if (serial.current === seq) say(String(e)); }
    finally { if (serial.current === seq) wait(false); }
  }
  async function browse() {
    const seq = serial.current;
    const dir = await folder(undefined, true);
    if (dir && seq === serial.current) void load(dir);
  }
  /** Reads the folder again before showing or using it: it may have moved on since the list was made. */
  async function check(item: Entry, commit = false) {
    const seq = ++serial.current;
    wait(true); say('');
    try {
      const repo = await hub<Repo | null>({ action: 'selectWorktree', folder: source, group: registry?.group, path: item.path, branch: item.branch, head: item.head });
      if (seq !== serial.current) return;
      if (!repo || repo.group !== registry?.group || projectKey(repo.root) !== projectKey(item.path) || repo.head !== item.head || repo.branch !== item.branch)
        throw Error('Thư mục hoặc nhánh đã đổi. Hãy làm mới.');
      if (commit && apply) {
        if (selected?.repo.dirty !== repo.dirty || JSON.stringify(selected?.repo.connections) !== JSON.stringify(repo.connections)) {
          preview({ item, repo }); say('Thư mục vừa có thay đổi. Xem lại trước khi chọn.'); return;
        }
        if (apply(repo) !== false) close();
      } else preview({ item, repo });
    } catch (e) { if (seq === serial.current) { preview(null); say(String(e)); } }
    finally { if (seq === serial.current) wait(false); }
  }
  const started = useRef(false);
  useEffect(() => {
    if (!started.current) { started.current = true; if (choices.length) void load(choices[0]); else void browse(); }
    // Opening the dialog reads the first folder; later choices load on their own.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const key = projectKey(registry?.root || source);
  const open = new Map(board.sessions.map((s) => [projectKey(s.folder), s.running || s.job ? 'đang làm' : 'đang mở']));
  const rank = (row: Entry) => (row.stale || row.bare ? 5 : projectKey(row.path) === key ? 0 : open.has(projectKey(row.path)) ? 1 : 2);
  const words = fold(filter).trim().split(/\s+/);
  const rows = (registry?.rows || []).filter((r) => {
    const text = fold(r.branch + ' ' + r.path);
    return words.every((w) => text.includes(w) || r.head.startsWith(w));
  }).sort((x, y) => rank(x) - rank(y));
  const repo = selected?.repo;
  const folders = [...new Set([source, ...choices])].filter(Boolean);
  return (
    <Pop wide title="Thư mục và nhánh" description={apply ? 'Chọn nơi AI làm việc. Git và các phiên đang mở được giữ nguyên.' : 'Các bản làm việc của dự án và máy chủ MCP từng bản khai báo.'} close={close}
      footer={apply && <><Button variant="quiet" onClick={close}>Thôi</Button>
        <Button variant="primary" disabled={busy || !selected} onClick={() => selected && void check(selected.item, true)}>{purpose}</Button></>}>
      <div className="dn-form">
        <div className="dn-beside">
          <Select label="Dự án" value={source} disabled={busy} placeholder="Chọn dự án có Git" onValueChange={(dir) => void load(dir)} options={folders.map((dir) => ({ value: dir, label: dir }))} />
          <Button disabled={busy} onClick={() => void browse()}><FolderOpen size={16} />Duyệt</Button>
          <Button variant="quiet" iconOnly aria-label="Làm mới" title="Làm mới" disabled={busy || !source} onClick={() => void load(source)}>{busy ? <LoaderCircle size={17} className="dh-spin" /> : <RefreshCw size={17} />}</Button>
        </div>
        {error && <p className="dn-note" role="alert">{error}</p>}
        {registry && <div className="dn-pair">
          <div className="dn-form">
            <input className="l-input" autoFocus placeholder="Tìm nhánh, thư mục hoặc mã Git" aria-label="Tìm nhánh" value={filter} onChange={(e) => { search(e.target.value); more(40); }} />
            <div className="l-card dn-pick-list dn-trees">
              {rows.slice(0, page).map((r) => {
                const about = r.stale ? 'không còn trên máy' : projectKey(r.path) === key ? 'đang chọn' : open.get(projectKey(r.path));
                return <Row key={r.path} title={branch(r)} subtitle={r.path + (about ? ', ' + about : '')} leading={r.locked ? <LockKeyhole size={15} /> : <GitBranch size={15} />}
                  current={selected?.item.path === r.path} disabled={busy || r.stale || r.bare} onPick={() => void check(r)} />;
              })}
              {rows.length > page && <Button variant="quiet" onClick={() => more((n) => n + 40)}>Xem thêm</Button>}
              {!rows.length && <p className="dn-hint dn-empty-line">Không có nhánh nào khớp.</p>}
            </div>
          </div>
          {repo && selected ? <div className="l-card">
            <Row title="Nhánh" subtitle={repo.root} trailing={<code>{branch(selected.item)}</code>} />
            <Row title="Lần lưu gần nhất" trailing={<code>{repo.head.slice(0, 10) || 'chưa có'}</code>} />
            <Row title="Thay đổi chưa lưu" tone={repo.dirty ? 'attention' : 'muted'} subtitle={repo.dirty ? 'Có, AI sẽ thấy cả phần này' : 'Không có'} />
            {selected.item.locked && <Row title="Đang khóa trong Git" subtitle="Git không cho xóa thư mục này" />}
            {repo.connections && <Row title="Máy chủ MCP của dự án" subtitle={<>Codex: {names(repo.connections.codex)}<br />Claude Code: {names(repo.connections.claude)}</>} />}
          </div> : <p className="dn-hint dn-empty-line">Bấm một nhánh để xem trước khi dùng.</p>}
        </div>}
      </div>
    </Pop>
  );
}

/** A button that opens the folders and branches of a project. */
export function Worktrees({ label = 'Chọn nhánh', disabled, ...picker }: Picker & { label?: string; disabled?: boolean }) {
  const [visible, show] = useState(false);
  return <>
    <Button disabled={disabled} onClick={() => show(true)}><GitBranch size={16} />{label}</Button>
    {visible && <WorktreeDialog {...picker} close={() => show(false)} />}
  </>;
}
