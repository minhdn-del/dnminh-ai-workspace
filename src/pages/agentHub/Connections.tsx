import { useEffect, useState } from 'react';
import { Activity, ArrowUpRight, Blocks, KeyRound, LogOut, Plug, Plus, RefreshCw, Search, Trash2 } from 'lucide-react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { ActionMenu, Button, Card, confirmAction, Field, foldText, Row, Segmented, Select, showToast, Switch } from '../../ui';
import { available, connectionFolder, connectionTarget, hub, keyOf, kindOfKey, useBoard, type Repo } from './hub';
import { accountName } from './identity';
import { Pop } from './Pop';
import { Worktrees } from './Worktrees';

type List = { plugins: Record<string, boolean>; servers: Record<string, boolean>; missing?: string[] };
type Tab = 'mcp' | 'plugins';
type Change = 'add' | 'remove' | 'login' | 'logout' | 'install' | 'uninstall' | 'enable' | 'disable';

const empty: List = { plugins: {}, servers: {} };
const guide = 'https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop';
const done: Record<Change, string> = {
  add: 'Đã thêm', remove: 'Đã gỡ', login: 'Đã gửi yêu cầu đăng nhập', logout: 'Đã đăng xuất', install: 'Đã cài', uninstall: 'Đã gỡ', enable: 'Đã bật', disable: 'Đã tắt',
};
/** Long catalogues are narrowed by searching instead of drawn whole. */
const most = 60;

/** MCP servers over HTTPS, or over HTTP when they run on this computer. */
function usableAddress(value: string) {
  try {
    const { protocol, hostname } = new URL(value);
    return protocol === 'https:' || (protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(hostname));
  } catch { return false; }
}

function Add({ tab, label, blocked, submit, catalog, close }: {
  tab: Tab; label: string; blocked: boolean;
  /** Answers with what went wrong, or nothing when it worked. */
  submit: (op: 'add' | 'install', name: string, url?: string) => Promise<string>;
  catalog: () => Promise<string[]>;
  close: () => void;
}) {
  const server = tab === 'mcp';
  const [name, setName] = useState(''), [url, setUrl] = useState('');
  const [store, open] = useState<string[]>(), [busy, wait] = useState(false), [error, warn] = useState('');
  const found = store?.filter((item) => foldText(item).includes(foldText(name.trim()))) || [];
  const run = async (work: () => Promise<string>) => { wait(true); warn(''); const problem = await work(); wait(false); if (problem) warn(problem); };
  const add = () => run(async () => {
    const problem = await submit(server ? 'add' : 'install', name.trim(), server ? url.trim() : undefined);
    if (!problem) close();
    return problem;
  });
  const browse = () => run(async () => { try { open(await catalog()); return ''; } catch (e) { return String(e); } });
  return (
    <Pop title={server ? 'Thêm máy chủ MCP' : 'Thêm tiện ích'} description={'Cho ' + label} close={close}
      footer={<><Button variant="quiet" onClick={close}>Thôi</Button>
        <Button variant="primary" disabled={busy || blocked || !name.trim() || (server && !usableAddress(url.trim()))} onClick={() => void add()}>{busy ? 'Đang xử lý…' : 'Thêm'}</Button></>}>
      <div className="dn-form">
        <Field label={server ? 'Tên' : 'Tên tiện ích'}><input className="l-input" autoFocus maxLength={200} value={name} placeholder={server ? 'Ví dụ: tai-lieu' : 'tên-tiện-ích@kho'} onChange={(e) => setName(e.target.value)} /></Field>
        {server && <Field label="Địa chỉ" hint={url && !usableAddress(url.trim()) ? <span className="wk-bad">Địa chỉ phải bắt đầu bằng https://, trừ máy chủ chạy ngay trên máy này.</span> : 'Máy chủ cần đăng nhập thì bấm Đăng nhập sau khi thêm. Đừng dán khóa hay mật khẩu vào đây.'}>
          <input className="l-input" type="url" value={url} placeholder="https://…/mcp" onChange={(e) => setUrl(e.target.value)} /></Field>}
        {!server && !store && <div><Button disabled={busy} onClick={() => void browse()}>Xem kho tiện ích</Button></div>}
        {store && (found.length ? <><div className="l-card dn-pick-list dn-trees">{found.slice(0, most).map((item) => <Row key={item} title={item} current={item === name} onPick={() => setName(item)} />)}</div>
          {found.length > most && <p className="dn-hint">Đang hiện {most} mục đầu trên {found.length}. Gõ tên để thu hẹp.</p>}</>
          : <p className="dn-hint">{store.length ? 'Không có tiện ích nào khớp.' : 'Kho chưa có danh mục. Bạn vẫn nhập tên để cài được.'}</p>)}
        <p className="dn-hint">Chỉ thêm từ nơi bạn tin. {server ? 'Máy chủ MCP đọc được những gì AI gửi cho nó.' : 'Tiện ích chạy được lệnh trên máy này.'}</p>
        {blocked && <p className="dn-warn">Chờ phiên đang chạy xong rồi mới thêm được.</p>}
        {error && <p role="alert" className="dn-note">{error}</p>}
      </div>
    </Pop>
  );
}

/** MCP servers and plugins, read from and written to the configuration of each CLI. */
export function Connections() {
  const { accounts, sessions, folder: current, focus } = useBoard();
  const [target, select] = useState(connectionTarget() || 'desktop');
  const [scope, pick] = useState<Repo>();
  const [tab, choose] = useState<Tab>('mcp');
  const [data, set] = useState<List>(empty), [error, warn] = useState('');
  const [busy, spin] = useState(''), [query, find] = useState(''), [adding, add] = useState(false);

  const origin = connectionFolder() || sessions.find((s) => s.id === focus)?.folder || current || '';
  const path = scope?.root || origin;
  const desktop = target === 'claude-desktop', kind = target === 'claude' ? 'claude' : 'codex';
  const base = { action: 'connections', kind, slot: kind === 'claude' ? '' : target };
  // Every Claude login shares one configuration, whichever account a session runs on.
  const running = sessions.some((s) => (target === 'claude' ? kindOfKey(s.key) === 'claude' : s.key === target) && (s.running || s.job));
  const server = tab === 'mcp', locked = running || !!busy;
  const rows = Object.entries(server ? data.servers : data.plugins).filter(([name]) => foldText(name).includes(foldText(query.trim())));
  const targets = [
    { value: 'desktop', label: 'Codex mặc định', hint: 'Cấu hình .codex chung của máy' },
    { value: 'claude-desktop', label: 'Claude Desktop', hint: 'Chỉ xem' },
    ...accounts.filter((a, i) => (a.kind === 'codex' && a.slot !== 'desktop') || (a.kind === 'claude' && accounts.findIndex((b) => b.kind === 'claude') === i))
      .map((a) => (a.kind === 'claude' ? { value: 'claude', label: 'Claude Code', hint: 'Chung cho mọi tài khoản Claude' }
        : { value: keyOf(a), label: accountName(keyOf(a)), hint: available(a) ? a.email || 'Đã đăng nhập' : 'Cần đăng nhập' })),
  ];
  const label = targets.find((t) => t.value === target)?.label || accountName(target);

  /** Runs one thing at a time and says what went wrong, or nothing when it worked. */
  async function work(name: string, action: () => Promise<void>): Promise<string> {
    spin(name); warn('');
    try { await action(); return ''; }
    catch (e) { const problem = e instanceof Error ? e.message : String(e); warn(problem); return problem; }
    finally { spin(''); }
  }
  const load = () => work('list', async () => {
    if (!desktop) { set(await hub<List>({ ...base, op: 'list' })); return; }
    const found = await hub<{ servers: string[]; extensions: string[] }>({ action: 'desktopAccounts' });
    const all = (names?: string[]) => Object.fromEntries((names || []).map((name) => [name, true]));
    set({ servers: all(found.servers), plugins: all(found.extensions) });
  });
  const change = (op: Change, key: string, url?: string) => work(key, async () => {
    set(await hub<List>({ ...base, op, key, url: url ?? '', confirm: true }));
    showToast({ message: done[op] + ' ' + key + '. Phiên mở từ giờ dùng cấu hình mới.' });
  });
  const probe = async (key: string) => {
    if (!await confirmAction({
      title: 'Kiểm tra ' + key + '?', action: 'Kiểm tra',
      text: (kind === 'claude' && path ? 'Kiểm tra trong ' + path + '. ' : '') + 'CLI có thể khởi động máy chủ này trên máy bạn. Chỉ tiếp tục nếu bạn tin nó.',
    })) return;
    await work(key, async () => {
      if (kind === 'claude' && scope) await hub({ action: 'selectWorktree', folder: path, path, branch: scope.branch, group: scope.group, head: scope.head });
      const result = await hub<{ connected: boolean; tools?: number }>({ ...base, op: 'probe', key, url: '', confirm: true, ...(kind === 'claude' && path ? { folder: path } : {}) });
      showToast(result.connected ? { message: key + ' kết nối tốt' + (result.tools !== undefined ? ', có ' + result.tools + ' công cụ.' : '.') }
        : { message: key + ' chưa kết nối được.', tone: 'attention' });
    });
  };
  const remove = async (key: string) => {
    if (await confirmAction({ title: 'Gỡ ' + key + '?', text: 'Chỉ gỡ khỏi ' + label + '.', action: 'Gỡ', danger: true })) await change(server ? 'remove' : 'uninstall', key);
  };
  const aim = (key: string) => { select(key); set(empty); find(''); pick(undefined); };
  useEffect(() => { void load(); }, [target]);

  const about = (name: string, enabled: boolean) => {
    if (busy === name) return 'Đang xử lý…';
    if (server && data.missing?.includes(name)) return 'Thiếu tệp khởi động trên máy';
    if (desktop) return 'Có trên máy';
    if (!enabled) return 'Đang tắt';
    return server ? 'Đã khai báo' : 'Đang bật';
  };
  return (
    <section className="ws-page" aria-label="Tiện ích và MCP">
      <div className="wk">
        <div className="wk-line">
          <Select label="Cài cho" value={target} disabled={!!busy} onValueChange={aim} options={targets} />
          <Segmented compact label="Loại" value={tab} onValueChange={(next) => { choose(next); find(''); }} options={[
            { value: 'mcp', label: 'Máy chủ MCP ' + Object.keys(data.servers).length }, { value: 'plugins', label: 'Tiện ích ' + Object.keys(data.plugins).length }]} />
          <label className="wk-search"><Search size={16} /><input className="l-input" type="search" placeholder="Tìm" aria-label="Tìm theo tên" value={query} onChange={(e) => find(e.target.value)} /></label>
          <span className="dn-gap" />
          <Button variant="quiet" disabled={!!busy} onClick={() => void load()}><RefreshCw size={16} className={busy === 'list' ? 'dh-spin' : undefined} />Làm mới</Button>
          {!desktop && <Button variant="primary" disabled={locked} onClick={() => add(true)}><Plus size={17} />Thêm</Button>}
        </div>
        <p className="wk-muted">{server ? 'Máy chủ MCP cho AI dùng thêm công cụ và dữ liệu, ví dụ đọc bảng tính.' : 'Tiện ích thêm lệnh và cách làm việc có sẵn cho AI.'}</p>
        {running && <div className="wk-note" data-tone="plain" role="status"><span>Có phiên đang chạy với {label}. Chờ xong rồi mới thay đổi được.</span></div>}
        {error && !adding && <div className="wk-note" role="alert"><span>{error}</span></div>}
        {desktop && <Card title="Claude Desktop tự quản lý phần này" subtitle="Workspace chỉ xem được, không sửa thay"><div className="wk-body">
          <p>Mở Claude Desktop, vào Cài đặt, Tiện ích để thêm hoặc bỏ.</p>
          <div className="wk-line"><Button onClick={() => void openUrl(guide).catch(() => showToast({ message: 'Không mở được trình duyệt.', tone: 'danger' }))}>Hướng dẫn chính thức<ArrowUpRight size={16} /></Button></div>
        </div></Card>}
        <Card>
          {rows.map(([name, enabled]) => <Row key={name} title={name} subtitle={about(name, enabled)} tone={server && data.missing?.includes(name) ? 'attention' : 'muted'}
            leading={server ? <Plug size={18} /> : <Blocks size={18} />}
            trailing={!desktop && <>
              <ActionMenu label={'Việc khác với ' + name} busy={busy === name} items={[
                server && { key: 'probe', label: 'Kiểm tra', hint: 'Xem có kết nối được không', icon: <Activity size={16} />, disabled: locked || !enabled || data.missing?.includes(name), onSelect: () => void probe(name) },
                server && { key: 'login', label: 'Đăng nhập', icon: <KeyRound size={16} />, disabled: locked, onSelect: () => void change('login', name) },
                server && { key: 'logout', label: 'Đăng xuất', icon: <LogOut size={16} />, disabled: locked, onSelect: () => void change('logout', name) },
                { key: 'remove', label: 'Gỡ', icon: <Trash2 size={16} />, danger: true, divided: server, disabled: locked, onSelect: () => void remove(name) },
              ]} />
              {!server && kind === 'claude' && <Switch label={'Bật ' + name} checked={enabled} disabled={locked} onCheckedChange={(on) => void change(on ? 'enable' : 'disable', name)} />}
            </>} />)}
          {!rows.length && <div className="wk-blank"><strong>{busy === 'list' ? 'Đang đọc…' : query ? 'Không thấy mục nào khớp' : 'Chưa có gì ở đây'}</strong></div>}
        </Card>
        {!desktop && server && <Card><Row title="Theo dự án" subtitle={kind === 'claude' ? (path ? 'Kiểm tra máy chủ trong ' + path : 'Chọn một dự án để kiểm tra máy chủ ở đó') : 'Xem máy chủ mà từng dự án khai báo thêm'} trailing={<>
          {scope && <Button variant="quiet" disabled={!!busy} onClick={() => pick(undefined)}>Đặt lại</Button>}
          <Worktrees path={(kind === 'claude' ? path : origin) || sessions.find((s) => s.folder)?.folder || ''} disabled={!!busy} label="Chọn dự án"
            apply={kind === 'claude' ? (repo) => { pick(repo); } : undefined} purpose="Kiểm tra ở đây" />
        </>} /></Card>}
      </div>
      {adding && <Add tab={tab} label={label} blocked={running} submit={change} catalog={() => hub<string[]>({ ...base, op: 'catalog', key: '', url: '', confirm: false })}
        close={() => { warn(''); add(false); }} />}
    </section>
  );
}
