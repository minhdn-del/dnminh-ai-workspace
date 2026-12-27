import { useRef, useState } from 'react';
import { ArrowUp, CalendarClock, ChevronDown, Clock3, EyeOff, Paperclip, Plug, Plus, Square, X } from 'lucide-react';
import { Button, Popover, Row, ToggleRow } from '../../ui';
import {
  allowsSwitch, attach, canAttach, connections, keyOf, nameOf, patch, sendQueued, setAccess, setAutoSwitch, stop,
  type Identity, type Session,
} from './hub';
import { activeControls, useOps } from './operations';
import { effectiveAccess } from './control';
import { Schedule } from './Schedule';
import './chatbar.css';

/** What happens to a message sent while the AI is working. */
const ways = [
  ['', 'Đưa vào lượt đang chạy', 'AI đọc ngay rồi làm tiếp'],
  ['wait', 'Xếp sau lượt này', 'Gửi khi AI trả lời xong'],
  ['interrupt', 'Ngắt rồi gửi', 'Dừng việc đang làm'],
] as const;

type Menu = '' | 'more' | 'send';

/** Inside the message box: what can be added on one side, one button that sends or stops on the other. */
export function ChatBar({ s, a, small, can, waiting, submit }: {
  s: Session; a: Identity;
  /** Several sessions share the window, so only the essentials have words. */
  small: boolean;
  can: boolean;
  /** There is something to send although the AI is still working. */
  waiting: boolean;
  submit: () => void;
}) {
  const [menu, open] = useState<Menu>('');
  const [scheduling, schedule] = useState(false);
  const more = useRef<HTMLButtonElement>(null), send = useRef<HTMLButtonElement>(null);
  const alarms = useOps().alarms?.filter((x) => x.session === s.id) || [];
  const running = !!(s.job || s.running), agy = a.kind === 'agy';
  const close = () => open('');
  const toggle = (name: Menu) => open(menu === name ? '' : name);
  const way = ways.find(([value]) => value === (s.sendMode || ''))!;
  const stops = running && !waiting;
  return (
    <div className="dn-bar">
      {!agy && <Button ref={more} variant="quiet" iconOnly className="dn-plus" data-on={allowsSwitch(s) || alarms.length > 0 || undefined} aria-expanded={menu === 'more'}
          aria-label="Thêm tệp, tiện ích, hẹn giờ, tự đổi tài khoản"
          title={'Thêm tệp, tiện ích, hẹn giờ, tự đổi tài khoản' + (allowsSwitch(s) ? '\nĐang tự đổi tài khoản khi hết hạn mức' : '') + (alarms.length ? '\nĐã hẹn ' + alarms.length + ' tin' : '')}
          onClick={() => toggle('more')}><Plus size={19} /></Button>}
      <span className="dn-gap" />
      {running && !agy && !s.hideSend && <Button ref={send} variant="quiet" className="cb-send" iconOnly={small} aria-expanded={menu === 'send'}
        aria-label={'Cách gửi khi AI đang làm: ' + way[1]} title="Cách gửi khi AI đang làm" onClick={() => toggle('send')}>
        {small ? <Clock3 size={17} /> : <><span>{way[1]}</span><ChevronDown size={14} /></>}
      </Button>}
      {running && waiting && <Button variant="quiet" iconOnly className="dh-stop" aria-label="Dừng" title="Dừng" onClick={() => void stop(s)}><Square size={16} /></Button>}
      <button type="button" className={'dn-go ' + (stops ? 'dh-stop' : 'dh-send')} data-stop={stops || undefined} disabled={!stops && !can && !waiting}
        aria-label={stops ? 'Dừng' : 'Gửi'} title={stops ? 'Dừng · Esc hai lần' : waiting ? way[1] : 'Gửi · Enter'} onClick={() => (stops ? void stop(s) : submit())}>
        <ArrowUp size={19} /><Square size={15} />
      </button>

      <Popover open={menu === 'more'} onClose={close} anchorRef={more} label="Thêm vào phiên" placement="top-start" className="dn-menu">
        <Row leading={<Paperclip size={16} />} title="Đính kèm tệp" subtitle="Dán ảnh bằng Ctrl V hoặc kéo thả cũng được" disabled={!canAttach(s)} onPick={() => { close(); void attach(s.id); }} />
        <ToggleRow title="Tự đổi tài khoản" subtitle="Khi hết hạn mức thì chuyển sang tài khoản còn nhiều nhất. Phiên con làm theo." checked={allowsSwitch(s)} onCheckedChange={(on) => setAutoSwitch(s.id, on)} />
        <hr />
        <Row leading={<Plug size={16} />} title="Tiện ích và máy chủ MCP" subtitle={'Dùng chung với ' + nameOf(a.kind) + ' trên máy'} onPick={() => { close(); connections(keyOf(a), s.folder); }} />
        <Row leading={<CalendarClock size={16} />} title="Hẹn giờ gửi" subtitle={alarms.length ? 'Đã hẹn ' + alarms.length + ' tin' : 'Một lần hoặc lặp lại'} onPick={() => { close(); schedule(true); }} />
      </Popover>
      <Popover open={menu === 'send'} onClose={close} anchorRef={send} label="Cách gửi khi AI đang làm" placement="top-end" className="dn-menu">
        {ways.map(([value, label, hint]) => <Row key={value} title={label} subtitle={hint} current={(s.sendMode || '') === value} onPick={() => { patch(s.id, { sendMode: value || undefined }, true); close(); }} />)}
        <hr />
        <ToggleRow title="Gửi từng tin một" subtitle="Nhiều tin chờ thì AI làm xong tin này mới nhận tin sau. Tắt thì gộp thành một tin." checked={!!s.sendEach} onCheckedChange={(on) => patch(s.id, { sendEach: on || undefined }, true)} />
        <Row leading={<EyeOff size={16} />} title="Ẩn nút này" subtitle="Bật lại trong bảng của phiên" onPick={() => { patch(s.id, { hideSend: true }, true); close(); }} />
      </Popover>
      {scheduling && <Schedule id={s.id} close={() => schedule(false)} />}
    </div>
  );
}

/** What the AI may do without asking. */
export function AccessRows({ s, a }: { s: Session; a: Identity }) {
  const policy = activeControls(), real = effectiveAccess(s.access, policy);
  return <>
    <ToggleRow title="Toàn quyền" checked={s.access === 'full'} disabled={!!s.loading || (policy.blockFull && s.access !== 'full')}
      subtitle={policy.blockFull ? 'Bạn đang khóa toàn quyền trong Điều phối' : 'AI sửa tệp và chạy lệnh ở mọi nơi mà không hỏi'}
      onCheckedChange={(on) => setAccess(s.id, on ? 'full' : 'agent')} />
    {a.kind === 'codex' && real !== 'full' && <ToggleRow title="Cho dùng mạng" subtitle="Khi AI chạy lệnh, chỉ có ở Codex" checked={s.network} onCheckedChange={(network) => patch(s.id, { network }, true)} />}
    {real !== 'full' && <ToggleRow title="Để AI tự xét" subtitle="Việc an toàn thì làm luôn, việc khác mới hỏi" checked={s.auto} onCheckedChange={(auto) => patch(s.id, { auto }, true)} />}
  </>;
}

/** Messages waiting for the turn to end, one small line each on the message box. */
export function Queue({ s }: { s: Session }) {
  const pending = s.queuedMessages || [], idle = !s.running && !s.job && !s.loading;
  const without = (at: number) => pending.filter((_, i) => i !== at);
  return <>{pending.map((message, i) => (
    <div className="dn-queued" key={i + message.text}>
      <Clock3 size={15} /><span>{message.text}</span><small>chờ gửi</small>
      {idle && i === 0 && <Button variant="quiet" onClick={() => void sendQueued(s.id)}>{pending.length > 1 && !s.sendEach ? 'Gửi cả ' + pending.length + ' tin' : 'Gửi'}</Button>}
      <Button variant="quiet" onClick={() => patch(s.id, { draft: [message.text, s.draft].filter(Boolean).join('\n\n'), queuedMessages: without(i) }, true)}>Sửa</Button>
      <Button variant="quiet" iconOnly aria-label="Bỏ tin này" title="Bỏ tin này" onClick={() => patch(s.id, { queuedMessages: without(i) }, true)}><X size={15} /></Button>
    </div>
  ))}</>;
}
