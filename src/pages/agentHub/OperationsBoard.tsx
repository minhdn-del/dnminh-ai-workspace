import { useEffect, useRef, useState } from 'react';
import { Archive, BookOpen, ChartNoAxesColumn, DatabaseBackup, Ellipsis, FolderOpen, Gauge, ListRestart, Pause, Play, Plus, Search, Undo2 } from 'lucide-react';
import { Button, confirmAction, foldText, Popover, Row, Select, showToast, SilkStrip } from '../../ui';
import { advance, archiveDone, archiveRows, armQueue, available, changeView, folder as chooseFolder, openPanel, pauseQueue, short, useBoard, type Session } from './hub';
import { ArchivedSessions, CardDetail, columns, NewCard, Performance } from './BoardDialogs';
import { Budget } from './Budget';
import { workerLimit, controls } from './control';
import { accountName } from './identity';
import { useProjects } from './MemoryPage';
import { allowance, dependencies, stages, useOps, type Card } from './operations';
import { useBackup } from './useBackup';
import { when } from './wording';

/** What a card is waiting for, in a line of its own. */
function Waiting({ t, items }: { t: Card; items: Card[] }) {
  if (t.status !== 'pending') return null;
  const before = dependencies(t).map((id) => items.find((x) => x.id === id && x.folder === t.folder)).filter((x) => x?.status !== 'done');
  return <>
    {before.length > 0 && <span className="wk-muted">{before.length > 1 ? 'Đợi ' + before.length + ' việc khác' : 'Đợi việc “' + (before[0]?.goal.split('\n')[0].slice(0, 60) || 'đã xóa') + '”'}</span>}
    {!!t.due && t.due > Date.now() && <span className="wk-muted">Hẹn {when(t.due)}</span>}
    {t.feedback && <span className="wk-muted">Chờ làm lại theo ý bạn</span>}
    {t.priority && <span className="wk-muted">Ưu tiên cao</span>}
  </>;
}

function Tile({ t, items, sessions, all, open }: { t: Card; items: Card[]; sessions: Session[]; all: boolean; open: () => void }) {
  const s = sessions.find((x) => x.id === t.lead), running = t.status === 'running';
  const helpers = running ? sessions.filter((x) => x.job?.owner === t.lead && x.id !== t.lead) : [];
  const about = [all && short(t.folder), s && accountName(s.key)].filter(Boolean).join(', ');
  return (
    <button type="button" className="l-card wk-card" onClick={open}>
      <strong>{t.goal}</strong>
      {about && <span className="wk-muted">{about}</span>}
      {running && <SilkStrip active label="Đang làm" />}
      {running && (s?.ticket ? <span className="wk-warn">{s.question ? 'Cần bạn trả lời' : 'Cần bạn cho phép'}</span> : <span className="wk-muted">{s?.step || 'Đang nhận việc'}</span>)}
      {helpers.length > 0 && <span className="wk-muted">Phiên con xong {helpers.filter((x) => !x.running && x.step === 'Đã trả lời').length}/{helpers.length}</span>}
      <Waiting t={t} items={items} />
      {t.status === 'review' && <span className="wk-warn">Chờ bạn duyệt</span>}
      {t.status === 'blocked' && <span className="wk-warn">Bị ngắt, cần xem lại</span>}
    </button>
  );
}

type Popup = '' | 'new' | 'budget' | 'metrics' | 'archive' | { card: string };

/** Work for the AI on cards. Each card goes to a session of its project as an ordinary message. */
export function Operations() {
  const b = useBoard(), op = useOps(), backup = useBackup();
  const { all: projects, name } = useProjects();
  const [choice, select] = useState(projects.length > 1 ? '*' : '');
  const path = choice === '*' || projects.includes(choice) ? choice : projects[0] || '';
  const all = path === '*';
  const [search, find] = useState('');
  const [popup, show] = useState<Popup>(''), [seed, plant] = useState<Card>();
  const [menu, open] = useState(false), more = useRef<HTMLButtonElement>(null);
  const close = () => show('');
  const start = (from?: Card) => { plant(from); show('new'); };
  const usable = !!path && op.ready && !op.error;
  useEffect(() => {
    if (b.panel !== 'newCard' || !op.ready) return;
    openPanel();
    if (usable) start();
    else showToast({ message: 'Chọn một dự án rồi thêm việc.' });
  }, [b.panel, op.ready]);

  const rows = op.items.filter((t) => all || t.folder === path);
  const cards = rows.filter((t) => foldText([t.goal, t.result, t.feedback, t.folder].join(' ')).includes(foldText(search.trim())));
  const workers = b.accounts.filter((a) => a.kind !== 'agy' && available(a)).length;
  const active = rows.some((t) => t.status === 'running'), left = rows.some((t) => t.status === 'pending');
  const done = archiveRows().filter((s) => all || s.folder === path);
  const used = allowance();
  const launch = async () => {
    if (all && !await confirmAction({ title: 'Chạy hàng đợi của mọi dự án?', text: 'Mỗi việc được gửi cho một phiên trong dự án của nó, với quyền của phiên đó.', action: 'Chạy' })) return;
    armQueue(all ? '*' : path);
  };
  const putAway = async () => {
    const count = done.length;
    for (const f of new Set(done.map((s) => s.folder))) await archiveDone(f);
    showToast({ message: 'Đã cất ' + count + ' phiên con.' });
  };
  const pick = (run: () => void) => () => { open(false); run(); };
  const selected = typeof popup === 'object' ? op.items.find((t) => t.id === popup.card) : undefined;
  return (
    <section className="ws-page" aria-label="Bảng việc">
      <div className="wk" data-wide="">
        <div className="wk-line">
          {projects.length ? <Select label="Dự án trên bảng" value={path} onValueChange={select}
            options={[...(projects.length > 1 ? [{ value: '*', label: 'Tất cả dự án' }] : []), ...projects.map((f) => ({ value: f, label: name(f), hint: f }))]} />
            : <Button onClick={() => void chooseFolder()}><FolderOpen size={16} />Chọn dự án</Button>}
          <label className="wk-search"><Search size={16} /><input className="l-input" type="search" placeholder="Tìm việc" aria-label="Tìm việc" value={search} onChange={(e) => find(e.target.value)} /></label>
          <span className="dn-gap" />
          <span className="wk-muted" role="status">{op.error ? 'Chưa lưu' : op.saving ? 'Đang lưu…' : op.ready ? 'Đã lưu' : 'Đang mở…'}</span>
          {op.armed ? <Button onClick={() => pauseQueue()}><Pause size={16} />Tạm dừng hàng đợi</Button>
            : <Button disabled={!usable || !workers || !left || active} onClick={() => void launch()}><Play size={16} />Chạy hàng đợi</Button>}
          <Button ref={more} variant="quiet" iconOnly aria-label="Việc khác với bảng" title="Việc khác với bảng" aria-expanded={menu} onClick={() => open(!menu)}><Ellipsis size={18} /></Button>
          <Button variant="primary" disabled={!usable} onClick={() => start()}><Plus size={17} />Thêm việc</Button>
        </div>
        {op.error ? <div className="wk-note" role="alert"><span>{op.error}</span>{backup.canRestore && <Button onClick={() => void backup.restore()}>Khôi phục bản sao</Button>}</div>
          : <p className="wk-muted">{workers ? workers + ' tài khoản sẵn sàng, chạy cùng lúc nhiều nhất ' + Math.min(workerLimit(b.parallel, controls(op.controls)), 3) + ' việc.' : 'Cần một tài khoản Codex hoặc Claude đã đăng nhập.'}
            {' Hôm nay đã dùng ' + used + (op.limit ? '/' + op.limit : '') + ' lượt.'}
            {!op.armed && left && <span className="wk-warn"> Hàng đợi đang nghỉ, bấm Chạy hàng đợi để AI nhận việc.</span>}
            {op.notice && ' ' + op.notice}</p>}
        <div className="wk-board">{columns.map((label, i) => {
          const tasks = cards.filter((t) => stages(t) === i).sort((x, y) => Number(!!y.priority) - Number(!!x.priority) || (i ? y.at - x.at : x.at - y.at));
          return <section className="wk-column" key={label}>
            <h3>{label} {tasks.length}</h3>
            {tasks.map((t) => <Tile key={t.id} t={t} items={op.items} sessions={b.sessions} all={all} open={() => show({ card: t.id })} />)}
            {!tasks.length && <p className="wk-hollow">{search ? 'Không có kết quả' : 'Chưa có việc'}</p>}
          </section>;
        })}</div>
      </div>
      <Popover open={menu} onClose={() => open(false)} anchorRef={more} label="Việc khác với bảng" placement="bottom-end" className="dn-menu">
        <Row leading={<Gauge size={16} />} title="Giới hạn lượt mỗi ngày" subtitle={op.limit ? op.limit + ' lượt' : 'Chưa giới hạn'} onPick={pick(() => show('budget'))} />
        <Row leading={<ChartNoAxesColumn size={16} />} title="Hiệu suất" subtitle="90 ngày qua" onPick={pick(() => show('metrics'))} />
        <Row leading={<BookOpen size={16} />} title="Ghi nhớ của dự án" onPick={pick(() => changeView('memory'))} />
        <hr />
        <Row leading={<Archive size={16} />} title="Cất các phiên con đã xong" subtitle={done.length ? done.length + ' phiên' : 'Không có phiên nào'} disabled={!done.length} onPick={pick(() => void putAway())} />
        <Row leading={<ListRestart size={16} />} title="Phiên đã cất" subtitle={(op.archive?.length || 0) + ' phiên'} onPick={pick(() => show('archive'))} />
        <hr />
        <Row leading={<DatabaseBackup size={16} />} title="Sao lưu bảng việc" disabled={!backup.canSave} onPick={pick(() => void backup.save())} />
        <Row leading={<Undo2 size={16} />} title="Khôi phục bảng việc" subtitle={backup.blocked || backup.about} disabled={!backup.canRestore} onPick={pick(() => void backup.restore())} />
      </Popover>
      {popup === 'new' && <NewCard seed={seed} folder={seed?.folder || (all ? projects[0] : path)} projects={projects} name={name} close={(added) => {
        close();
        if (!added) return;
        if (!all) select(added);
        find('');
        advance();
        showToast({ message: op.armed ? 'Đã thêm việc.' : 'Đã thêm vào Chờ làm.' });
      }} />}
      {popup === 'budget' && <Budget close={close} />}
      {popup === 'metrics' && <Performance close={close} />}
      {popup === 'archive' && <ArchivedSessions close={close} />}
      {selected && <CardDetail key={selected.id} t={selected} close={close} open={(id) => show({ card: id })} reuse={() => start(selected)} />}
    </section>
  );
}
