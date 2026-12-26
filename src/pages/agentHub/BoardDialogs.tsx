import { useState } from 'react';
import { Check, RotateCcw, Square, Trash2 } from 'lucide-react';
import { Button, Field, Row, Select, showToast, SilkStrip, ToggleRow } from '../../ui';
import { acceptCard, advance, maxSessions, reopenWorker, short, stopCard, useBoard, zoom } from './hub';
import { accountName } from './identity';
import { dependencies, editCard, enqueue, ops, persist, removeCard, stages, useOps, type Card } from './operations';
import { Pop } from './Pop';
import { metrics } from './teamwork';
import { when } from './wording';
import { Worktrees } from './Worktrees';

export const columns = ['Chờ làm', 'Đang làm', 'Cần xem', 'Đã xong'];
const line = (goal: string, length = 90) => goal.trim().split('\n')[0].slice(0, length);

/** A new card, empty or with the words of an earlier one. */
export function NewCard({ seed, folder, projects, name, close }: {
  seed?: Card; folder: string; projects: string[]; name: (folder: string) => string;
  /** Told the project when a card was added. */
  close: (added?: string) => void;
}) {
  const op = useOps();
  const [goal, setGoal] = useState(seed?.goal || ''), [project, pick] = useState(folder);
  const [first, prefer] = useState(false), [timed, plan] = useState(false), [due, setDue] = useState('');
  const [wait, waitFor] = useState<string[]>([]);
  const others = op.items.filter((t) => t.folder === project && t.status !== 'done');
  const move = (to: string) => { pick(to); waitFor([]); };
  const at = timed && due ? new Date(due).getTime() : undefined;
  const add = () => {
    const [after, ...extra] = wait;
    if (enqueue(project, goal, after, at, first, extra)) close(project);
    else showToast({ message: 'Chưa thêm được việc. Kiểm tra nội dung và giờ hẹn.', tone: 'danger' });
  };
  return (
    <Pop title="Thêm việc" description={op.armed ? 'AI tự nhận khi có tài khoản rảnh.' : 'Bấm Chạy hàng đợi để AI bắt đầu nhận việc.'} close={() => close()}
      footer={<><Button variant="quiet" onClick={() => close()}>Thôi</Button><Button variant="primary" disabled={!goal.trim() || !project || (timed && !due)} onClick={add}>Thêm việc</Button></>}>
      <div className="dn-form">
        <Field label="Việc cần làm"><textarea className="l-input" autoFocus rows={4} value={goal} placeholder="Viết như đang giao cho một người" onChange={(e) => setGoal(e.target.value)} /></Field>
        <Field label="Dự án"><span className="dn-beside">
          <Select label="Dự án" value={project} onValueChange={move} options={[...new Set([project, ...projects].filter(Boolean))].map((f) => ({ value: f, label: name(f), hint: f }))} />
          <Worktrees path={project} purpose="Dùng cho việc này" apply={(repo) => move(repo.root)} />
        </span></Field>
        <div className="l-card">
          <ToggleRow title="Ưu tiên cao" subtitle="Làm trước các việc đang chờ" checked={first} onCheckedChange={prefer} />
          <ToggleRow title="Hẹn giờ" subtitle="Không hẹn thì làm ngay khi rảnh" checked={timed} onCheckedChange={plan} />
          {timed && <Row title="Bắt đầu lúc" subtitle="Cần giữ Workspace mở" trailing={<input className="l-input wk-date" type="datetime-local" aria-label="Bắt đầu lúc" value={due} onChange={(e) => setDue(e.target.value)} />} />}
        </div>
        {others.length > 0 && <details className="wk-fold"><summary>Đợi việc khác xong trước{wait.length > 0 && ' (' + wait.length + ')'}</summary>
          <div className="l-card">{others.map((t) => <label className="dn-tick" key={t.id}>
            <input className="dn-check" type="checkbox" checked={wait.includes(t.id)} disabled={!wait.includes(t.id) && wait.length >= 8} onChange={(e) => waitFor(e.target.checked ? [...wait, t.id] : wait.filter((id) => id !== t.id))} />
            <span className="l-row__main"><span className="l-row__title">{line(t.goal)}</span><span className="l-row__subtitle">{columns[stages(t)]}</span></span>
          </label>)}</div>
          <p className="dn-hint">Chỉ bắt đầu khi bạn đã duyệt kết quả của các việc này. Chọn được nhiều nhất 8 việc.</p>
        </details>}
      </div>
    </Pop>
  );
}

/** One card: what was asked, what came back, and what can be done with it at this stage. */
export function CardDetail({ t, close, open, reuse }: { t: Card; close: () => void; open: (id: string) => void; reuse: () => void }) {
  const { sessions } = useBoard(), op = useOps();
  const [feedback, write] = useState(''), [busy, wait] = useState(false);
  const stage = stages(t), s = sessions.find((x) => x.id === t.lead);
  const before = dependencies(t).flatMap((id) => op.items.find((x) => x.id === id && x.folder === t.folder) || []);
  const drop = () => {
    if (!removeCard(t.id)) { showToast({ message: 'Còn việc khác đang đợi việc này. Xử lý việc đó trước.', tone: 'attention' }); return; }
    close();
    advance();
    showToast({ message: 'Đã xóa việc.', action: { label: 'Hoàn tác', onAction: () => persist({ items: [...ops().items, t] }) } });
  };
  const again = () => {
    editCard(t.id, { status: 'pending', feedback: feedback.trim(), history: [...t.history || [], t.result || ''].slice(-5), result: '', due: undefined });
    close();
    advance();
  };
  const accept = async () => { wait(true); if (await acceptCard(t)) close(); else wait(false); };
  return (
    <Pop title={line(t.goal)} description={[short(t.folder), columns[stage].toLowerCase(), t.priority && 'ưu tiên cao'].filter(Boolean).join(', ')} close={close} footer={<>
      {t.status !== 'running' && <Button variant="quiet" onClick={drop}><Trash2 size={16} />Xóa</Button>}
      <span className="dn-gap" />
      {s && <Button variant="quiet" onClick={() => zoom(s.id)}>Mở phiên</Button>}
      {stage === 0 && !t.priority && <Button onClick={() => { editCard(t.id, { priority: true }); advance(); }}>Làm trước</Button>}
      {stage === 1 && <Button onClick={() => { stopCard(t); close(); }}><Square size={15} />Dừng</Button>}
      {stage === 2 && <Button disabled={t.status === 'review' && !feedback.trim()} title={t.status === 'review' ? 'Viết điều muốn sửa rồi giao lại' : undefined} onClick={again}><RotateCcw size={16} />Giao lại</Button>}
      {t.status === 'review' && <Button variant="primary" disabled={busy || op.saving || !!op.error} onClick={() => void accept()}><Check size={16} />Duyệt</Button>}
      {stage === 3 && <Button onClick={reuse}>Làm lại việc này</Button>}
    </>}>
      <div className="dn-form">
        {t.goal.trim() !== line(t.goal) && <p className="wk-goal">{t.goal}</p>}
        {before.length > 0 && <div className="l-card">{before.map((x) => <Row key={x.id} title={line(x.goal, 70)} subtitle={x.status === 'done' ? 'Việc trước, đã duyệt' : 'Phải xong trước, ' + columns[stages(x)].toLowerCase()} trailing={<Button variant="quiet" onClick={() => open(x.id)}>Xem</Button>} />)}</div>}
        {!!t.due && t.due > Date.now() && <p className="dn-hint">Hẹn {when(t.due)}</p>}
        {t.feedback && <p className="dn-hint">Bạn muốn sửa: {t.feedback}</p>}
        {stage === 1 && <><SilkStrip active label="Đang làm" /><p className="dn-hint">{s?.step || 'Đang nhận việc'}</p></>}
        {t.result && <section className="l-card l-card--padded wk-outcome"><span className="wk-muted">{['Kết quả' + (t.history?.length ? ' lần ' + (t.history.length + 1) : ''), s && accountName(s.key), when(t.at)].filter(Boolean).join(', ')}</span><div>{t.result}</div></section>}
        {t.reports?.map((r, i) => <details className="wk-fold" key={'r' + i}><summary>Báo cáo của {accountName(r.key)}: {r.name}</summary><pre>{r.text}</pre></details>)}
        {t.history?.map((r, i) => <details className="wk-fold" key={'h' + i}><summary>Kết quả lần {i + 1}</summary><pre>{r}</pre></details>)}
        {stage === 2 && <Field label="Muốn sửa gì?" hint={t.status === 'review' ? 'Chỉ cần khi giao lại.' : undefined}><textarea className="l-input" rows={2} value={feedback} placeholder="Ví dụ: câu mở đầu ngắn hơn" onChange={(e) => write(e.target.value)} /></Field>}
      </div>
    </Pop>
  );
}

/** How the work went, for the person to read. Nothing here steers the AI. */
export function Performance({ close }: { close: () => void }) {
  const op = useOps(), samples = op.measures || [], rows = [...metrics(samples)];
  const done = op.items.filter((t) => t.status === 'done'), redone = op.items.filter((t) => t.history?.length).length;
  const total = rows.reduce((sum, [, v]) => ({ n: sum.n + v.n, ms: sum.ms + v.ms }), { n: 0, ms: 0 });
  const spent = (ms: number) => (ms < 90_000 ? Math.max(1, Math.round(ms / 1000)) + ' giây' : Math.round(ms / 60_000) + ' phút');
  const figures = [
    ['Việc đã duyệt', String(done.length)],
    ['Duyệt ngay lần đầu', done.length ? Math.round((100 * done.filter((t) => !t.history?.length).length) / done.length) + '%' : '…'],
    ['Phải làm lại', String(redone)],
    ['Mỗi lượt giao', total.n ? spent(total.ms / total.n) : '…'],
  ];
  return (
    <Pop title="Hiệu suất" description="Việc trên bảng và các lượt giao cho phiên con trong 90 ngày, lưu trên máy này." wide close={close}>
      <div className="dn-form">
        <div className="wk-tiles">{figures.map(([label, value]) => <div key={label}><span className="wk-muted">{label}</span><div className="wk-big">{value}</div></div>)}</div>
        {rows.length ? <div className="l-card wk-scroll"><table className="wk-table">
          <thead><tr><th>Tài khoản</th><th>Loại việc</th><th>Mô hình</th><th data-end="">Lượt</th><th data-end="">Đạt</th><th data-end="">Mỗi lượt</th><th data-end="">Token mỗi lượt</th></tr></thead>
          <tbody>{rows.map(([key, v]) => <tr key={key}><td>{accountName(v.slot)}</td><td>{v.kind}</td><td>{v.model}</td><td data-end="">{v.n}</td><td data-end="">{Math.round((100 * v.ok) / v.n)}%</td><td data-end="">{spent(v.ms / v.n)}</td>
            <td data-end="">{v.measured ? Math.round(v.tokens / v.measured).toLocaleString('vi-VN') : 'chưa đo'}</td></tr>)}</tbody>
        </table></div> : <p className="dn-hint">Chưa giao lượt nào cho phiên con.</p>}
      </div>
    </Pop>
  );
}

/** Finished sessions that were put away. */
export function ArchivedSessions({ close }: { close: () => void }) {
  const rows = useOps().archive || [];
  return (
    <Pop title="Phiên đã cất" description={'Phiên con đã xong tự được cất khi sắp đầy ' + maxSessions + ' chỗ. Đưa trở lại lúc nào cũng được.'} close={close}>
      {rows.length ? <div className="l-card">{[...rows].reverse().map((r) => <Row key={r.id} title={r.title || accountName(r.key)} subtitle={[short(r.folder), accountName(r.key)].filter(Boolean).join(', ')} trailing={<Button onClick={() => { close(); reopenWorker(r.id); }}>Đưa trở lại</Button>} />)}</div>
        : <div className="wk-blank"><strong>Chưa cất phiên nào</strong></div>}
    </Pop>
  );
}
