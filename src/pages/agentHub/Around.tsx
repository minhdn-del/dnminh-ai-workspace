import { useEffect, useRef, useState } from 'react';
import { Brain, Copy, FolderOpen, FolderSearch, GitBranch, MessageSquarePlus, Plug, StickyNote } from 'lucide-react';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { Popover, Row } from '../../ui';
import { changeView, connections, create, hub, keyOf, maxSessions, short, tell, useBoard, type Identity, type Repo, type Session } from './hub';
import { everyProject } from './control';
import { baseName } from './fileRef';
import { useFileHost } from './files';
import { useOps } from './operations';
import { Line, More, Part } from './panel';
import { placeName, placesIn, placesOf } from './places';
import { useTurns } from './useTurns';

type Found = { places: Repo[]; guides: string[]; connectors: string[] };
/** The last answer for each session, so its panel comes back without filling up again. */
const known = new Map<string, Found>();

/** Asks where the work of this session is: when it moves to another folder, and when a turn ends. */
function useFound(s: Session, a: Identity) {
  const [found, show] = useState(() => known.get(s.id));
  const went = useTurns(s.log, (turn) => placesIn(turn).length, placesOf).join('\n'), busy = !!(s.running || s.job);
  useEffect(() => {
    let left = false;
    const timer = window.setTimeout(() => {
      hub<Found | null>({ action: 'around', kind: a.kind, slot: a.slot, folder: s.folder, paths: [...went.split('\n'), s.folder].filter(Boolean) }).then((now) => {
        if (left || !Array.isArray(now?.places)) return;
        known.set(s.id, now);
        show(now);
      }).catch(() => { /* the panel keeps what it knew */ });
    }, busy ? 500 : 0);
    return () => { left = true; window.clearTimeout(timer); };
  }, [s.id, s.folder, s.repo?.branch, s.repo?.dirty, a.kind, a.slot, went, busy]);
  return found;
}

/** One work folder and the branch it is on. The one the work is in takes a line for each. */
function Place({ s, place, here, main }: { s: Session; place: Repo; here?: string; main?: boolean }) {
  const { sessions } = useBoard();
  const row = useRef<HTMLButtonElement>(null), [open, set] = useState(false);
  const [project, folder] = placeName(place), branch = place.branch || place.head.slice(0, 8);
  const act = (work: () => void) => () => { set(false); work(); };
  return <>
    <Line anchor={row} icon={<FolderOpen />} open={open} title={place.root} pick={() => set(!open)} value={here} tone="good"
      name={<span className="dn-place"><b>{project}</b>{folder && <em>{folder}</em>}</span>}
      more={main ? undefined : branch + (place.dirty ? ' · chưa lưu' : '')} />
    {main && <Line icon={<GitBranch />} name={branch} title={'Nhánh ' + branch} value={place.dirty ? 'chưa lưu' : undefined} tone="warn" open={open} pick={() => set(!open)} />}
    <Popover open={open} onClose={() => set(false)} anchorRef={row} label={'Thư mục ' + (folder || project)} placement="bottom-end" className="dn-menu">
      <p className="dn-hint">{place.root}<br />Nhánh {branch}, {place.dirty ? 'có thay đổi chưa lưu vào Git' : 'đã lưu hết vào Git'}</p>
      <Row leading={<FolderSearch size={16} />} title="Mở thư mục trong máy" onPick={act(() => void revealItemInDir(place.root).catch(() => tell('Không mở được thư mục.')))} />
      <Row leading={<MessageSquarePlus size={16} />} title="Mở phiên mới tại đây" subtitle="Cùng tài khoản với phiên này" disabled={sessions.length >= maxSessions} onPick={act(() => void create([s.key], place.root, place))} />
      <Row leading={<Copy size={16} />} title="Chép đường dẫn" onPick={act(() => void writeText(place.root).then(() => tell('Đã chép đường dẫn.'), () => tell('Không chép được.')))} />
    </Popover>
  </>;
}
/** The instructions the AI reads as it starts. One opens at once; more are listed first. */
function Guides({ files }: { files: string[] }) {
  const host = useFileHost(), row = useRef<HTMLButtonElement>(null), [open, set] = useState(false);
  if (!files.length) return null;
  return <>
    <Line anchor={row} icon={<StickyNote />} name="Hướng dẫn" value={files.length > 1 ? files.length + ' tệp' : baseName(files[0])} title={files.join('\n')} open={files.length > 1 ? open : undefined}
      pick={() => (files.length > 1 ? set(!open) : host?.open({ path: files[0] }))} />
    <Popover open={open} onClose={() => set(false)} anchorRef={row} label="Hướng dẫn AI đọc khi bắt đầu" placement="bottom-end" className="dn-menu">
      {files.map((path) => <Row key={path} leading={<StickyNote size={16} />} title={baseName(path)} subtitle={path.replace(/[\\/][^\\/]+$/, '')} onPick={() => { set(false); host?.open({ path }); }} />)}
    </Popover>
  </>;
}

/** Which folders and branches the work is in, what the AI is told there and what it is connected to. */
export function Around({ s, a }: { s: Session; a: Identity }) {
  const found = useFound(s, a), ops = useOps(), busy = !!(s.running || s.job);
  const [all, show] = useState(false);
  const places = found?.places.length ? found.places : s.repo?.root ? [s.repo] : [];
  // A folder without Git is not in the answer. It is still where the session was opened.
  const plain = !!s.folder && !s.repo && !!found && !places.some((place) => (s.folder.replace(/\//g, '\\') + '\\').toLowerCase().startsWith(place.root.replace(/\//g, '\\').toLowerCase() + '\\'));
  const notes = s.folder ? (ops.notes[s.folder] || '').split('\n').filter((line) => line.trim()).length
    + (ops.shared || []).filter((note) => note.folders.includes(s.folder) || note.folders.includes(everyProject)).length : 0;
  const links = found?.connectors || [], open = () => connections(keyOf(a), s.folder);
  const [first, ...others] = places;
  return <>
    {!!(first || plain || found?.guides.length || s.folder) && <Part name="around" title="Môi trường" note={places.length + Number(plain) > 1 ? places.length + Number(plain) + ' thư mục' : undefined}>
      {first && <Place s={s} place={first} main here={others.length || plain ? (busy ? 'đang làm' : 'vừa làm') : undefined} />}
      {others.map((place) => <Place key={place.root} s={s} place={place} />)}
      {plain && <Line icon={<FolderOpen />} name={short(s.folder)} title={s.folder} more={first ? 'nơi mở phiên' : undefined} pick={() => void revealItemInDir(s.folder).catch(() => tell('Không mở được thư mục.'))} />}
      <Guides files={found?.guides || []} />
      {s.folder && <Line icon={<Brain />} name="Ghi nhớ dự án" value={notes ? notes + ' điều' : 'Chưa có'} title="Những điều AI luôn được nhắc trong dự án này" pick={() => changeView('memory')} />}
    </Part>}
    {found && a.kind !== 'agy' && <Part name="links" title="Trình kết nối" note={links.length || undefined}>
      {(all ? links : links.slice(0, 3)).map((name) => <Line key={name} icon={<span className="dn-letter">{name[0].toUpperCase()}</span>} name={name} title={name + '\nTrình kết nối của phiên này'} pick={open} />)}
      {links.length > 3 && <More count={links.length - 3} all={all} show={show} />}
      {!links.length && <Line icon={<Plug />} name="Thêm trình kết nối" title="Tiện ích và máy chủ MCP" pick={open} />}
    </Part>}
  </>;
}
