import { memo, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type KeyboardEvent, type PointerEvent, type ReactNode } from 'react';
import { Bot, Clock3, CodeXml, FileText, History, Image as Picture, ListTree, Package, Pin, X } from 'lucide-react';
import { Button } from '../../ui';
import { available, kindOfKey, nameOf, patch, run, useBoard, zoom, type Identity, type RecordLine, type Session } from './hub';
import { elapsed, helperMoves, helpersOf, setStepsView, stepsView, watchStepsView, type Helper } from './activity';
import { Around } from './Around';
import { standing } from './coordination';
import { baseName, isPicture } from './fileRef';
import { FileHost, useFileHost } from './files';
import { logo } from './identity';
import { Message } from './Message';
import { ReadNote, useLastStop } from './LastStop';
import { editsIn, madeFiles } from './edits';
import { Choice, Line, More, Part } from './panel';
import { resumeMessage } from './resume';
import { changeSide, closeSide, fitSide, floats, narrowest, pickSide, sideWidth, useSide, visible, widest } from './side';
import { PlanSteps, usePlan } from './TurnProgress';
import { useTurns } from './useTurns';
import { ago, since } from './wording';
import './side.css';

/** What a file is, at a glance. */
const iconOf = (path: string) => (isPicture(path) ? <Picture /> : /\.(?:zip|7z|rar|gz|apk|aab|ipa|exe|msix?|dmg|iso)$/i.test(path) ? <Package />
  : /\.(?:pdf|docx?|xlsx?|pptx?|csv|txt|mdx?|mp[34]|mov|wav)$/i.test(path) ? <FileText /> : <CodeXml />);
function Results({ log }: { log: RecordLine[] }) {
  const files = useTurns(log, (turn) => editsIn(turn).length, madeFiles), host = useFileHost();
  const [all, show] = useState(false);
  if (!files.length) return null;
  return (
    <Part name="files" title="Kết quả đầu ra" note={files.length + ' tệp'}>
      {(all ? files : files.slice(0, 3)).map((file) => (
        <Line key={file.path} icon={iconOf(file.path)} name={baseName(file.path)} title={file.path}
          value={file.gone ? 'Đã xóa' : isPicture(file.path) ? 'Ảnh' : <>{file.added > 0 && <ins>+{file.added}</ins>}{file.removed > 0 && <del>−{file.removed}</del>}</>}
          pick={() => host?.open({ path: file.path })} />
      ))}
      {files.length > 3 && <More count={files.length - 3} all={all} show={show} />}
    </Part>
  );
}
const Plan = memo(function Plan({ log, waiting }: { log: RecordLine[]; waiting: boolean }) {
  const steps = usePlan(log);
  if (!steps?.length) return null;
  const done = steps.filter((step) => step.status === 'done').length;
  return <Part name="plan" title={done === steps.length ? 'Đã làm' : 'Đang làm'} note={done + '/' + steps.length}><PlanSteps steps={steps} waiting={waiting} /></Part>;
});
const helperSays: Record<Helper['state'], [string, string?]> = { working: ['Đang làm'], done: ['Xong', 'good'], failed: ['Lỗi', 'warn'], stopped: ['Đã dừng'] };
/** A helper the AI opened by itself: what it is doing now, and what it reported once opened. */
function HelperLine({ helper }: { helper: Helper }) {
  const [open, set] = useState(false), [label, tone] = helperSays[helper.state];
  const did = [helper.did > 0 && helper.did + ' bước', helper.end && elapsed(helper.end - helper.at)].filter(Boolean).join(', ');
  return <>
    <Line icon={<Bot />} name={helper.name} more={helper.now} title={helper.name} value={label} tone={tone} open={open} pick={() => set(!open)} />
    {open && <div className="dn-line-more dn-report">{helper.report ? <Message text={helper.report} /> : helper.state === 'working' ? 'Đang làm, xong sẽ có báo cáo ở đây.' : 'Không để lại báo cáo.'}{did && <small>{did}</small>}</div>}
  </>;
}
/** The sessions the AI opened from this one, and the helpers its CLI runs by itself. */
function Helpers({ id, log }: { id: string; log: RecordLine[] }) {
  const { sessions } = useBoard(), own = useTurns(log, helperMoves, helpersOf);
  const [all, show] = useState(false);
  const rows = sessions.filter((r) => r.branch?.owner === id), working = own.filter((helper) => helper.state === 'working').length;
  if (!rows.length && !own.length) return null;
  const few = Math.max(4, working), count = rows.length + own.length;
  return (
    <Part name="helpers" title="Phiên con" note={working ? working + ' đang làm' : count}>
      {rows.map((r) => {
        const { group, label } = standing(r), asks = r.step === 'Đang hỏi phiên chính';
        return <Line key={r.id} icon={logo({ kind: kindOfKey(r.key) }, 17)} name={r.title || r.branch!.name} title={r.title}
          value={asks ? 'Hỏi AI chính' : group === 'done' && label === 'đã trả lời' ? 'Xong' : label[0].toUpperCase() + label.slice(1)}
          tone={asks || group === 'ask' ? 'warn' : group === 'done' ? 'good' : undefined} pick={() => zoom(r.id)} />;
      })}
      {(all ? own : own.slice(0, few)).map((helper) => <HelperLine key={helper.id + helper.at} helper={helper} />)}
      {own.length > few && <More count={own.length - few} all={all} show={show} />}
    </Part>
  );
}
/** Where the last work on the project stopped, opened in place. */
function Stopped({ s, a, send }: { s: Session; a: Identity; send: (text: string) => void }) {
  const note = useLastStop(s.folder);
  const [open, set] = useState(false);
  if (!note) return null;
  const { stop } = note;
  return <>
    <Line icon={<History />} name="Lần trước dừng ở đâu" title={'Ghi ' + since(note.at)} value={ago(note.at)} open={open} pick={() => set(!open)} />
    {open && <div className="dn-line-more">
      {stop.summary && <p>{stop.summary}</p>}
      {stop.lines.length > 0 && <ul>{stop.lines.map((line) => <li key={line}>{line}</li>)}</ul>}
      <div><Button variant="primary" disabled={!available(a) || !!(s.running || s.job || s.loading)} title="AI đọc ghi chép, nói lại chỗ đang dở rồi mới làm tiếp"
        onClick={() => { set(false); send(resumeMessage(note.path)); }}>Làm tiếp</Button><ReadNote path={note.path} /></div>
    </div>}
  </>;
}

const drag = (element: Element, width: number) => element.closest<HTMLElement>('.dh-stage')?.style.setProperty('--side', width + 'px');
/** The edge of the pinned panel. The page follows the pointer on its own; React hears about it at the end. */
function Edge({ width }: { width: number }) {
  const at = (event: PointerEvent) => sideWidth(event.currentTarget.parentElement!.getBoundingClientRect().right - event.clientX);
  const end = (event: PointerEvent) => {
    if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
    event.currentTarget.releasePointerCapture(event.pointerId);
    changeSide((side) => ({ ...side, width: at(event) }));
  };
  const key = (event: KeyboardEvent) => {
    const step = event.key === 'ArrowLeft' ? 16 : event.key === 'ArrowRight' ? -16 : 0;
    if (!step) return;
    event.preventDefault();
    changeSide((side) => ({ ...side, width: sideWidth(side.width + step) }));
  };
  return <div className="dn-side-edge" role="separator" tabIndex={0} aria-orientation="vertical" aria-label="Kéo để đổi độ rộng bảng" aria-valuemin={narrowest} aria-valuemax={widest} aria-valuenow={width}
    onPointerDown={(event) => { event.preventDefault(); event.currentTarget.setPointerCapture(event.pointerId); }}
    onPointerMove={(event) => { if (event.currentTarget.hasPointerCapture(event.pointerId)) drag(event.currentTarget, at(event)); }}
    onPointerUp={end} onPointerCancel={end} onKeyDown={key} />;
}

/** What the session is doing, what came out of it and its few settings, beside the conversation. */
const SidePanel = memo(function SidePanel({ s, a, title, floating }: { s: Session; a: Identity; floating: boolean;
  /** Several sessions are in view, so the panel says which one it is about. */
  title?: string;
}) {
  const side = useSide();
  const full = useSyncExternalStore(watchStepsView, stepsView) === 'full';
  const close = () => changeSide(closeSide);
  return (
    <aside className="dn-side" aria-label="Bảng của phiên" onKeyDown={(event) => { if (event.key === 'Escape' && floating) { event.stopPropagation(); close(); } }}>
      {!floating && <Edge width={side.width} />}
      <header>
        <strong title={title}>{title || 'Phiên này'}</strong>
        {!side.tight && <Button variant="quiet" iconOnly className="dn-side-pin" aria-pressed={side.pinned} aria-label={side.pinned ? 'Bỏ ghim' : 'Ghim cố định'} title={side.pinned ? 'Bỏ ghim, để bảng nổi trên hội thoại' : 'Ghim cố định bên phải'}
          onClick={() => changeSide((now) => ({ ...now, pinned: !now.pinned }))}><Pin size={16} /></Button>}
        <Button variant="quiet" iconOnly aria-label="Đóng bảng" title="Đóng bảng" onClick={close}><X size={16} /></Button>
      </header>
      <FileHost folder={s.folder}><div className="dn-side-body">
        <textarea className="dn-goal" rows={1} maxLength={300} value={s.goal || ''} aria-label="Mục tiêu của phiên" placeholder="Mục tiêu: xong nghĩa là gì?"
          onChange={(event) => patch(s.id, { goal: event.target.value || undefined }, true)} />
        <Helpers key={'helpers' + s.id} id={s.id} log={s.log} />
        <Around key={'around' + s.id} s={s} a={a} />
        <Plan log={s.log} waiting={!!s.ticket} />
        <Results key={'files' + s.id} log={s.log} />
        <Part name="settings" title="Thiết lập">
          <Stopped key={s.folder + s.id} s={s} a={a} send={(text) => void run(s.id, { text })} />
          <Choice icon={<ListTree />} name="Hiện đủ các bước" on={full} set={(on) => setStepsView(on ? 'full' : 'brief')} />
          {a.kind !== 'agy' && <Choice icon={<Clock3 />} name="Hiện nút cách gửi" on={!s.hideSend} set={(on) => patch(s.id, { hideSend: !on }, true)} />}
        </Part>
      </div></FileHost>
    </aside>
  );
});

/** The sessions in view with the panel beside them, or over them while there is no room for both. */
export function Stage({ sessions, alone, first, identity, children }: {
  sessions: Session[];
  /** Only one session is in view. */
  alone: boolean;
  /** The session the panel starts with. */
  first: string;
  identity: (s: Session) => Identity;
  children: ReactNode;
}) {
  const side = useSide(), stage = useRef<HTMLDivElement>(null);
  const { width } = side;
  useLayoutEffect(() => {
    const node = stage.current!, look = () => changeSide((now) => fitSide(now, node.clientWidth, alone));
    look();
    const watch = new ResizeObserver(look);
    watch.observe(node);
    return () => watch.disconnect();
  }, [alone, width]);
  const s = (alone ? undefined : sessions.find((x) => x.id === side.at)) ?? sessions.find((x) => x.id === first) ?? sessions[0];
  useEffect(() => { if (s) changeSide((now) => pickSide(now, s.id)); }, [s?.id]);
  const shown = visible(side) && !!s, floating = floats(side);
  return (
    <div ref={stage} className="dh-stage" data-alone={alone || undefined} data-side={!shown ? undefined : floating ? 'floating' : 'pinned'} data-ask={!!s?.ticket || undefined} style={{ '--side': side.width + 'px' } as CSSProperties}>
      <div className="dh-room">{children}</div>
      {shown && <SidePanel s={s} a={identity(s)} floating={floating} title={alone ? undefined : s.title || nameOf(kindOfKey(s.key))} />}
    </div>
  );
}
