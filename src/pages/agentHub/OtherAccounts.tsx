import { useEffect, useState } from 'react';
import { Globe2 } from 'lucide-react';
import { aiBrowserService } from '../../services/aiBrowserService';
import { Button, Card, Row } from '../../ui';
import { connectDefault, connections, hub } from './hub';
import { logo } from './identity';

type Desktop = { codex: { email: string; current: boolean; plan?: string }[]; claude: { email: string; current: boolean }[] };
const go = (page: string) => window.dispatchEvent(new CustomEvent('dn-hub-account-page', { detail: page }));

/** Accounts saved for the desktop apps. Sessions use the CLI, so these are shown for comparison. */
export function DesktopAccounts({ close }: { close: () => void }) {
  const [data, save] = useState<Desktop>(), [error, warn] = useState(''), [opening, wait] = useState(false);
  useEffect(() => {
    let alive = true;
    hub<Desktop>({ action: 'desktopAccounts' }).then((found) => { if (alive) save(found); }).catch(() => { if (alive) warn('Chưa đọc được danh sách đã lưu.'); });
    return () => { alive = false; };
  }, []);
  const chat = async () => { wait(true); if (await connectDefault()) close(); wait(false); };
  return <>
    {(['codex', 'claude'] as const).map((kind) => <Card key={kind} title={kind === 'codex' ? 'Codex Desktop' : 'Claude Desktop'}
      action={<><Button variant="quiet" onClick={() => { close(); connections(kind === 'codex' ? 'desktop' : 'claude-desktop'); }}>Tiện ích</Button><Button onClick={() => { close(); go(kind); }}>Quản lý</Button></>}>
      {data?.[kind]?.map((account, i) => <Row key={i} leading={logo({ kind }, 18)} title={account.email} subtitle={account.current ? 'Đang dùng' : undefined} tone="active" />)}
      {!data?.[kind]?.length && <p className="dn-empty-line">{error || (data ? 'Chưa lưu tài khoản nào trong Workspace.' : 'Đang đọc…')}</p>}
      {kind === 'codex' && <Row title="Chat bằng hồ sơ mặc định" subtitle="Có thể khác tài khoản trong cửa sổ Codex, hãy đối chiếu email trên phiên" trailing={<Button disabled={opening} onClick={() => void chat()}>{opening ? 'Đang kết nối…' : 'Mở'}</Button>} />}
    </Card>)}
  </>;
}

/** Names of the browser profiles, each with its own logins. */
export function BrowserAccounts({ close }: { close: () => void }) {
  const [names, save] = useState<string[]>([]);
  useEffect(() => { aiBrowserService.listProfiles().then((all) => save(all.filter((p) => !p.archived).map((p) => p.name))).catch(() => {}); }, []);
  return (
    <Card title="Hồ sơ trình duyệt" subtitle="Đăng nhập trên web tách riêng với ứng dụng Desktop và CLI" action={<Button onClick={() => { close(); go('ai-browser'); }}>Quản lý</Button>}>
      {names.map((name, i) => <Row key={i} leading={<Globe2 size={17} />} title={name} />)}
      {!names.length && <p className="dn-empty-line">Chưa có hồ sơ nào.</p>}
    </Card>
  );
}
