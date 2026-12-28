import { useEffect, useRef, useState } from 'react';
import { ArrowRightLeft, FolderOpen, MessageSquareText } from 'lucide-react';
import { Button, Field, foldText, Row, Select, Switch } from '../../ui';
import {
  available, create, createSeparate, folder, keyOf, kindOfKey, labelOf, nameOf, patch, resumeThread, run, savedThreads, selectTree, short, slotLabel, useBoard, zoom,
  type Identity, type Saved, type Session,
} from './hub';
import { matchingSessions } from './control';
import { candidates, leadFor, remaining } from './coordination';
import { usedOf } from './quota';
import { commands } from './compose';
import { logo, SessionMark, state } from './identity';
import { Pop } from './Pop';
import { shortLeft } from './workspace';
import { Worktrees } from './Worktrees';

const ago = (at: number) => {
  const minutes = Math.max(0, Math.round((Date.now() - at) / 60000));
  return minutes < 1 ? 'vừa xong' : minutes < 60 ? minutes + ' phút trước' : minutes < 1440 ? Math.round(minutes / 60) + ' giờ trước'
    : minutes < 43200 ? Math.round(minutes / 1440) + ' ngày trước' : new Date(at).toLocaleDateString('vi-VN');
};
const accountName = (a: Identity) => [nameOf(a.kind), slotLabel(a)].filter(Boolean).join(' ');

/** What `codex resume` and `claude --resume` list: the conversations this CLI saved for the folder. */
export function Resume({ s, a, close }: { s: Session; a: Identity; close: () => void }) {
  const [rows, setRows] = useState<Saved[] | null>(null);
  const [error, setError] = useState('');
  const [term, search] = useState('');
  useEffect(() => {
    let open = true;
    savedThreads(s.id).then((found) => { if (open) setRows(found); })
      .catch((e) => { if (open) { setRows([]); setError(e instanceof Error ? e.message : String(e)); } });
    return () => { open = false; };
  }, [s.id]);
  const query = foldText(term.trim());
  const shown = (rows || []).filter((r) => !query || foldText(r.text).includes(query));
  const locked = !!(s.running || s.job || s.loading);
  return (
    <Pop title="Hội thoại cũ" description={nameOf(a.kind) + ' đã lưu cho ' + (s.folder ? short(s.folder) : 'thư mục trò chuyện') + ', kể cả hội thoại mở trong terminal. Mở lại là làm tiếp đúng chỗ đã dừng.'} close={close}>
      <div className="dn-form">
        <input className="l-input" autoFocus value={term} aria-label="Tìm hội thoại" placeholder="Tìm theo nội dung" onChange={(e) => search(e.target.value)} />
        {shown.length > 0 ? <div className="l-card dn-pick-list dn-saved">
          {shown.map((r) => <Row key={r.id} leading={<MessageSquareText size={15} />} title={r.text} subtitle={[ago(r.at), r.model, r.id === s.thread && 'đang mở'].filter(Boolean).join(', ')}
            current={r.id === s.thread} disabled={locked} onPick={() => { void resumeThread(s.id, r); close(); }} />)}
        </div> : <p className="dn-hint">{rows === null ? 'Đang đọc danh sách…' : error || (query ? 'Không có hội thoại nào khớp.' : 'Chưa có hội thoại nào được lưu cho thư mục này.')}</p>}
      </div>
    </Pop>
  );
}

const keys: [string, string][] = [
  ['Enter', 'Gửi. Khi AI đang làm, tin đi theo cách gửi bạn chọn'], ['Shift Enter', 'Xuống dòng'],
  ['/', 'Xem lệnh'], ['@', 'Nhắc tới tệp, thư mục của dự án'],
  ['↑ ↓', 'Tin đã gửi trước đó, khi ô soạn trống'], ['Esc Esc', 'Dừng lượt đang chạy'],
  ['Ctrl O', 'Mở hoặc gập mọi bước AI đã làm'], ['Ctrl F', 'Tìm trong phiên'],
  ['Ctrl K', 'Tìm nhanh khắp Workspace'], ['Ctrl Shift K', 'Tìm phiên'], ['Ctrl V', 'Dán ảnh, tệp'],
];
export function Shortcuts({ kind, close }: { kind: Identity['kind']; close: () => void }) {
  return (
    <Pop wide title="Lệnh và phím tắt" description="Một tin chỉ là lệnh khi cả tin đúng bằng tên lệnh. Lệnh khác bắt đầu bằng / được gửi nguyên cho CLI." close={close}>
      <div className="dn-pair dn-form dn-keys">
        <section><h3>Gõ trong ô tin nhắn</h3>
          <dl>{commands.map((c) => <div key={c.name}><dt><code>{c.name}</code></dt><dd>{c.hint}{c.name === '/rewind' && kind !== 'codex' ? ' (hiện chỉ có với Codex)' : ''}</dd></div>)}</dl></section>
        <section><h3>Phím tắt</h3>
          <dl>{keys.map(([key, what]) => <div key={key}><dt>{key.split(' ').map((k, i) => <kbd key={i}>{k}</kbd>)}</dt><dd>{what}</dd></div>)}</dl></section>
      </div>
    </Pop>
  );
}

/** Hands an answer to another session, as a draft the person reads before sending. */
export function Relay({ s, text, close }: { s: Session; text: string; close: () => void }) {
  const { sessions } = useBoard();
  const lead = leadFor(sessions, s.folder);
  const others = sessions.filter((b) => b.id !== s.id).sort((x, y) => Number(y === lead) - Number(x === lead));
  const [target, choose] = useState(others[0]?.id || '');
  const [word, write] = useState('');
  const send = () => {
    const to = sessions.find((b) => b.id === target);
    if (!to) return;
    patch(to.id, { draft: [to.draft, word.trim(), 'Kết quả từ ' + (s.title || labelOf(s.key)) + ':\n' + text].filter(Boolean).join('\n\n') + '\n' });
    zoom(to.id); close();
  };
  return (
    <Pop title="Chuyển kết quả sang phiên khác" close={close} footer={<><Button variant="quiet" onClick={close}>Thôi</Button>
      <Button variant="primary" disabled={!target} onClick={send}><ArrowRightLeft size={16} />Đưa vào ô soạn</Button></>}>
      <div className="dn-form">
        <Field label="Phiên nhận"><Select label="Phiên nhận" value={target} placeholder="Chưa có phiên khác" onValueChange={choose}
          options={others.map((b) => ({ value: b.id, label: (b.title || labelOf(b.key)) + (b === lead ? ' (phiên chính)' : ''), hint: [labelOf(b.key), short(b.folder)].filter(Boolean).join(', ') }))} /></Field>
        <Field label="Lời dặn"><textarea className="l-input" rows={2} value={word} placeholder="Ví dụ: dựa vào kết quả này, viết lại trang giới thiệu" onChange={(e) => write(e.target.value)} /></Field>
        <pre>{text}</pre>
      </div>
    </Pop>
  );
}

/** Finds an open session by name, project, branch or what was said last. */
export function Jump({ close }: { close: () => void }) {
  const { sessions } = useBoard();
  const [term, search] = useState('');
  const [index, setIndex] = useState(0);
  const rows = matchingSessions(sessions, term);
  const selected = rows[Math.min(index, rows.length - 1)];
  useEffect(() => { document.getElementById('jump-' + selected?.id)?.scrollIntoView({ block: 'nearest' }); }, [selected?.id]);
  const go = (id: string) => { zoom(id); close(); };
  return (
    <Pop title="Tìm phiên" close={close}>
      <div className="dn-form">
        <input className="l-input" autoFocus aria-label="Tìm phiên" placeholder="Tên, dự án, nhánh hoặc nội dung gần đây" value={term}
          role="combobox" aria-expanded="true" aria-controls="jump-list" aria-activedescendant={selected ? 'jump-' + selected.id : undefined}
          onChange={(e) => { search(e.target.value); setIndex(0); }} onKeyDown={(e) => {
            if (e.nativeEvent.isComposing || !rows.length) return;
            if (e.key === 'Enter' && selected) { e.preventDefault(); go(selected.id); }
            if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); setIndex((index + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length); }
          }} />
        <div role="listbox" id="jump-list" aria-label="Phiên đang mở" className="dn-saved">
          {rows.map((s) => {
            const busy = !!(s.running || s.job) && !s.ticket;
            return (
              <button type="button" className="l-row l-row--pick" role="option" aria-selected={s === selected} aria-current={s === selected || undefined} id={'jump-' + s.id} key={s.id} onClick={() => go(s.id)}>
                <SessionMark kind={kindOfKey(s.key)} busy={busy} alert={s.ticket ? 'ask' : undefined} />
                <span className="l-row__main"><span className="l-row__title">{s.title || labelOf(s.key)}</span>
                  <span className="l-row__subtitle">{[labelOf(s.key), short(s.folder), s.repo?.branch].filter(Boolean).join(', ')}</span></span>
                {s.ticket ? <span className="dn-tag" data-tone="warn">{s.question ? 'Chờ trả lời' : 'Chờ duyệt'}</span> : busy && <span className="dn-tag">Đang làm</span>}
              </button>
            );
          })}
        </div>
        {!rows.length && <p className="dn-hint">Không có phiên nào khớp.</p>}
      </div>
    </Pop>
  );
}

/** Opens one session: which project, which account, and whether it works on a copy of its own. */
export function OpenSession({ start, manage, close }: { start: string; manage: () => void; close: () => void }) {
  const b = useBoard();
  const folders = [...new Set([b.folder, start, ...b.sessions.map((s) => s.folder)].filter(Boolean))];
  const [path, choose] = useState(b.folder || start || '');
  const [apart, separate] = useState(false), [busy, wait] = useState(false);
  const usable = b.accounts.filter(available);
  const best = candidates(b.accounts, b.sessions)[0];
  const [key, use] = useState('');
  const picked = usable.find((a) => keyOf(a) === key) || best || usable[0];
  const browse = async () => { const dir = await folder(undefined, true); if (dir) choose(dir); };
  const open = async () => {
    if (!picked) return;
    if (!apart || !path) {
      const [id] = create([keyOf(picked)], path) || [];
      if (id) zoom(id);
      return close();
    }
    wait(true);
    if (await createSeparate(keyOf(picked), path)) close(); else wait(false);
  };
  const about = (a: Identity) => {
    const week = remaining(a), short = shortLeft(a);
    return [state(a), a.plan && 'gói ' + a.plan, short !== null ? '5 giờ đã dùng ' + usedOf(short) + '%' : week !== null && 'đã dùng ' + usedOf(week) + '%'].filter(Boolean).join(', ');
  };
  return (
    <Pop wide title="Phiên mới" close={close} footer={<>
      <Button variant="quiet" onClick={manage}>Quản lý tài khoản</Button><span className="dn-gap" />
      <Button variant="primary" disabled={!picked || busy} onClick={() => void open()}>{busy ? 'Đang tạo thư mục…' : 'Mở phiên'}</Button></>}>
      <div className="dn-form">
        <div className="dn-beside">
          <Select label="Dự án" value={path} onValueChange={choose}
            options={[{ value: '', label: 'Chưa chọn dự án', hint: 'Trò chuyện được ngay, hoặc nhờ AI tìm dự án' }, ...[...new Set([path, ...folders])].filter(Boolean).map((dir) => ({ value: dir, label: short(dir), hint: dir }))]} />
          <Button onClick={() => void browse()}><FolderOpen size={16} />Thư mục khác</Button>
          {path && <Worktrees path={path} label="Nhánh" apply={(repo) => { choose(repo.root); return selectTree(repo); }} purpose="Dùng cho phiên mới" />}
        </div>
        {path && <div className="l-card"><Row title="Làm trong thư mục riêng" subtitle="AI sửa trên một bản sao của dự án, không đụng phần bạn đang làm. Dự án cần có Git và đã lưu hết thay đổi."
          trailing={<Switch label="Làm trong thư mục riêng" checked={apart} onCheckedChange={separate} />} /></div>}
        <h3>Dùng tài khoản</h3>
        {usable.length > 0 ? <div className="l-card dn-pick-list">{usable.map((a) => (
          <Row key={keyOf(a)} leading={logo(a, 18)} current={a === picked} title={<>{accountName(a)}{a === best && <> <span className="dn-tag" data-tone="on">Nên dùng</span></>}</>} subtitle={about(a)} onPick={() => use(keyOf(a))} />
        ))}</div> : <p className="dn-hint">Chưa có tài khoản nào dùng được. Bấm Quản lý tài khoản để đăng nhập.</p>}
      </div>
    </Pop>
  );
}

/** Sends the drafts waiting in several sessions at the same time. */
export function SendTogether({ ready, close }: { ready: Session[]; close: () => void }) {
  const [skip, leave] = useState<string[]>([]);
  const chosen = ready.filter((s) => !skip.includes(s.id));
  const sent = useRef(false);
  return (
    <Pop wide title="Gửi song song" description="Mỗi phiên làm riêng tin đang soạn của mình, kết quả về màn Việc." close={close} footer={<>
      <span className="dn-hint">Sẽ gửi ở {chosen.length} phiên</span><span className="dn-gap" />
      <Button variant="quiet" onClick={close}>Thôi</Button>
      <Button variant="primary" disabled={!chosen.length} onClick={() => { if (sent.current) return; sent.current = true; chosen.forEach((s) => void run(s.id)); close(); }}>Gửi</Button></>}>
      <div className="l-card">{ready.map((s) => (
        <label className="dn-tick" key={s.id}>
          <input className="dn-check" type="checkbox" checked={!skip.includes(s.id)} onChange={(e) => leave(e.target.checked ? skip.filter((id) => id !== s.id) : [...skip, s.id])} />
          <span className="l-row__main"><span className="l-row__title">{s.title || labelOf(s.key)}</span>
            <span className="l-row__subtitle">{[labelOf(s.key), short(s.folder), s.access === 'full' && 'toàn quyền'].filter(Boolean).join(', ')}</span>
            <span className="dn-draft">{s.draft}</span></span>
        </label>
      ))}</div>
    </Pop>
  );
}
