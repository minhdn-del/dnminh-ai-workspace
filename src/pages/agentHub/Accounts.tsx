import { useRef, useState } from 'react';
import { Plus, RefreshCw, Trash2, UserRound } from 'lucide-react';
import { Button, Popover, Row, Segmented } from '../../ui';
import {
  available, create, keyOf, kindOfKey, labelOf, listed, login, nameOf, openClaudeAccounts, reconnect, refresh, removeAccount, same, slotLabel, useBoard,
  type Identity,
} from './hub';
import { BrowserAccounts, DesktopAccounts } from './Connections';
import { logo, Quota, state } from './identity';
import { Pop } from './Pop';

const kinds = [['codex', 'Codex'], ['claude', 'Claude Code'], ['agy', 'Antigravity']] as const;

/** The accounts sessions can run on: tick some to open a session on each. */
export function Accounts({ close }: { close: () => void }) {
  const [tab, select] = useState<'cli' | 'desktop' | 'web'>('cli');
  const { accounts, sessions, refreshing, notice, removed, checking } = useBoard();
  const [target, confirm] = useState<Identity>();
  const [adding, add] = useState(false);
  const [keys, set] = useState<string[]>([]);
  const adder = useRef<HTMLButtonElement>(null);
  const chosen = keys.filter((k) => accounts.some((a) => keyOf(a) === k && available(a)));
  // Claude Code: the accounts of the app's own account page, and the computer's login only while it is signed in.
  const shown = listed(accounts);
  const busy = refreshing || !!checking.length;
  const running = (k: string) => sessions.some((s) => s.key === k && (s.running || s.job || s.loading));
  const holding = (k: string) => sessions.some((s) => s.key === k && (s.running || s.job || s.loading || s.draft || s.thread || s.log.length));
  const removedName = (k: string) => {
    if (k === 'agy') return 'Antigravity';
    if (kindOfKey(k) !== 'claude') return 'Codex ' + k.toUpperCase();
    return k === 'claude' || labelOf(k) === 'Claude Code' ? 'Claude Code' : 'Claude Code ' + labelOf(k);
  };
  const where = (a: Identity) => (a.slot === 'desktop' ? 'hồ sơ mặc định' : a.kind === 'claude' && !a.slot && a.logged ? 'đăng nhập sẵn trên máy' : slotLabel(a));
  const signIn = (a: Identity) => { if (a.kind === 'claude') { close(); openClaudeAccounts(); } else void login(a); };
  return (
    <Pop drawer wide title="Tài khoản trong phiên" close={close} footer={tab === 'cli' && <>
      <Button variant="quiet" disabled={busy} onClick={() => void refresh()}><RefreshCw size={16} className={refreshing ? 'dh-spin' : ''} />Làm mới</Button>
      <Button ref={adder} variant="quiet" aria-expanded={adding} onClick={() => add(!adding)}><Plus size={16} />Thêm tài khoản</Button>
      <span className="dn-gap" />
      <Button variant="primary" disabled={!chosen.length} onClick={() => { create(chosen); close(); }}>Mở {chosen.length > 1 ? chosen.length + ' ' : ''}phiên</Button>
    </>}>
      <div className="dn-form">
        <Segmented compact label="Loại tài khoản" value={tab} onValueChange={select}
          options={[{ value: 'cli', label: 'Trong phiên' }, { value: 'desktop', label: 'App máy tính' }, { value: 'web', label: 'Trình duyệt' }]} />
        {notice && <p className="dn-note">{notice}</p>}
        {tab !== 'cli' && <div className="dh dh-in">{tab === 'desktop' ? <DesktopAccounts close={close} /> : <BrowserAccounts close={close} />}</div>}
        {tab === 'cli' && kinds.map(([kind, name]) => shown.some((a) => a.kind === kind) && <section key={kind} className="dn-form">
          <h3>{name}</h3>
          <div className="l-card">
            {shown.filter((a) => a.kind === kind).map((a) => {
              const k = keyOf(a), ready = available(a), twin = accounts.find((b) => b !== a && same(a, b));
              return (
                <div className="dn-acc" key={k}>
                  <label>
                    <input className="dn-check" type="checkbox" disabled={!ready} checked={chosen.includes(k)} onChange={(e) => set(e.target.checked ? [...keys, k] : keys.filter((v) => v !== k))} />
                    {logo(a, 22)}
                    <span className="l-row__main">
                      <span className="l-row__title">{[nameOf(a.kind), where(a)].filter(Boolean).join(' ')}</span>
                      <span className="l-row__subtitle">{[state(a), a.plan && 'gói ' + a.plan, a.space, a.current && 'app đang dùng'].filter(Boolean).join(', ')}</span>
                      {twin && <span className="l-row__subtitle" data-tone="attention">Cùng email với {twin.kind === 'claude' ? (twin.slot ? 'một tài khoản đã lưu trong app' : 'đăng nhập sẵn trên máy') : twin.slot.toUpperCase()}</span>}
                    </span>
                  </label>
                  {ready && a.quota?.some(Boolean) && <Quota a={a} />}
                  {a.installed && !a.pending && !a.logged && a.slot !== 'desktop' && <Button variant="primary" disabled={a.kind !== 'claude' && running(k)} onClick={() => signIn(a)}>{a.kind === 'claude' && !a.slot ? 'Thêm tài khoản' : 'Đăng nhập'}</Button>}
                  <Button variant="quiet" iconOnly aria-label={'Bỏ tài khoản ' + [nameOf(a.kind), slotLabel(a) || a.email].filter(Boolean).join(' ')} title={running(k) ? 'Phiên đang chạy' : 'Bỏ khỏi danh sách'}
                    disabled={refreshing || checking.includes(k) || running(k)} onClick={() => confirm(a)}><Trash2 size={16} /></Button>
                  {!a.quota?.some(Boolean) && a.usage && <pre>{a.usage}</pre>}
                </div>
              );
            })}
          </div>
        </section>)}
        {tab === 'cli' && !shown.length && <p className="dn-hint">{refreshing ? 'Đang đọc tài khoản…' : 'Chưa có tài khoản nào. Bấm Thêm tài khoản để bắt đầu.'}</p>}
      </div>
      <Popover open={adding} onClose={() => add(false)} anchorRef={adder} label="Thêm tài khoản" placement="top-start" className="dn-menu">
        <Row leading={<UserRound size={16} />} title="Đăng nhập Codex mới" onPick={() => { add(false); void login(); }} />
        <Row leading={<UserRound size={16} />} title="Thêm tài khoản Claude" onPick={() => { add(false); close(); openClaudeAccounts(); }} />
        {removed.map((k) => <Row key={k} leading={<RefreshCw size={16} />} title={'Dùng lại ' + removedName(k)} subtitle="Đã bỏ khỏi danh sách" disabled={busy} onPick={() => { add(false); void reconnect(k); }} />)}
      </Popover>
      {target && <Pop title="Bỏ tài khoản khỏi phiên?" close={() => confirm(undefined)} footer={<>
        <Button variant="quiet" onClick={() => confirm(undefined)}>Thôi</Button>
        <Button variant="danger" disabled={refreshing || checking.includes(keyOf(target)) || holding(keyOf(target))}
          onClick={() => { removeAccount(target); set(keys.filter((k) => k !== keyOf(target))); confirm(undefined); }}>Bỏ tài khoản</Button>
      </>}>
        <div className="dn-form">
          <p>{[nameOf(target.kind), slotLabel(target), state(target)].filter(Boolean).join(', ')}</p>
          <p className="dn-hint">Phiên trống của tài khoản này sẽ đóng. Đăng nhập và dữ liệu vẫn giữ nguyên, lúc nào cũng dùng lại được.</p>
          {holding(keyOf(target)) && <p role="alert" className="dn-note">Tài khoản này còn phiên có nội dung. Hãy lưu và đóng các phiên đó trước.</p>}
        </div>
      </Pop>}
    </Pop>
  );
}
