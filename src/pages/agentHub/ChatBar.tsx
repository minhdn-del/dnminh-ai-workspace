import { useRef, useState } from 'react';
import { ArrowUp, CalendarClock, ChevronDown, Clock3, EyeOff, Paperclip, Plug, Plus, ShieldCheck, Square, Trash2, X } from 'lucide-react';
import { Button, Field, Popover, Row, Select, Switch, ToggleRow } from '../../ui';
import {
  addReminder, allowsSwitch, attach, canAttach, changeReminder, connections, keyOf, nameOf, patch, setAccess, setAutoSwitch, slotLabel, stop,
  type Identity, type Session,
} from './hub';
import { activeControls, useOps } from './operations';
import { effectiveAccess } from './control';
import { accessDetail } from './workspace';
import { effortLabel, ModelMenu, modelChoices } from './ModelMenu';
import { logo } from './identity';
import { Pop } from './Pop';
import './chatbar.css';

/** What happens to a message sent while the AI is working. */
const ways = [
  ['', 'Đưa vào lượt đang chạy', 'AI đọc ngay rồi làm tiếp'],
  ['wait', 'Xếp sau lượt này', 'Gửi khi AI trả lời xong'],
  ['interrupt', 'Ngắt rồi gửi', 'Dừng việc đang làm'],
] as const;

type Menu = '' | 'more' | 'model' | 'access' | 'send';

/** Everything under the message: files, tools, the account and its model, permissions, and one button that sends or stops. */
export function ChatBar({ s, a, small, can, waiting, submit, manage }: {
  s: Session; a: Identity;
  /** Several sessions share the window, so only the essentials have words. */
  small: boolean;
  can: boolean;
  /** There is something to send although the AI is still working. */
  waiting: boolean;
  submit: () => void;
  manage: () => void;
}) {
  const [menu, open] = useState<Menu>('');
  const [scheduling, schedule] = useState(false);
  const more = useRef<HTMLButtonElement>(null), model = useRef<HTMLButtonElement>(null);
  const access = useRef<HTMLButtonElement>(null), send = useRef<HTMLButtonElement>(null);
  const alarms = useOps().alarms?.filter((x) => x.session === s.id) || [];
  const running = !!(s.job || s.running), agy = a.kind === 'agy';
  const policy = activeControls(), real = effectiveAccess(s.access, policy);
  const close = () => open('');
  const toggle = (name: Menu) => open(menu === name ? '' : name);
  const chosen = modelChoices(s, a);
  const name = [nameOf(a.kind), slotLabel(a)].filter(Boolean).join(' ');
  const about = agy ? '' : chosen.label + (s.effort && !small ? ', ' + effortLabel(s.effort).toLowerCase() : '');
  const permission = real === 'full' ? 'Toàn quyền' : s.auto ? 'AI tự xét' : 'Trong dự án';
  const way = ways.find(([value]) => value === (s.sendMode || ''))!;
  const stops = running && !waiting;
  return (
    <div className="dn-bar">
      {!agy && <>
        <Button variant="quiet" iconOnly aria-label="Đính kèm tệp" title="Đính kèm tệp. Dán ảnh bằng Ctrl+V hoặc kéo thả cũng được" disabled={!canAttach(s)} onClick={() => void attach(s.id)}><Paperclip size={18} /></Button>
        <Button ref={more} variant="quiet" iconOnly className="dn-plus" data-on={allowsSwitch(s) || alarms.length > 0 || undefined} aria-expanded={menu === 'more'}
          aria-label="Tiện ích, hẹn giờ, tự đổi tài khoản"
          title={'Tiện ích, hẹn giờ, tự đổi tài khoản' + (allowsSwitch(s) ? '\nĐang tự đổi tài khoản khi hết hạn mức' : '') + (alarms.length ? '\nĐã hẹn ' + alarms.length + ' tin' : '')}
          onClick={() => toggle('more')}><Plus size={19} /></Button>
      </>}
      <Button ref={model} variant="quiet" className="dn-pick" aria-expanded={menu === 'model'} disabled={!!s.loading || running}
        aria-label="Tài khoản, mô hình, mức suy luận, tốc độ" title={running ? 'Đổi được khi lượt này xong' : 'Tài khoản, mô hình, mức suy luận, tốc độ'} onClick={() => toggle('model')}>
        {logo(a, 17)}{!small && <span>{name}</span>}{about && <span className="dn-about">{about}</span>}<ChevronDown size={14} />
      </Button>
      {!agy && <Button ref={access} variant="quiet" className="cb-access" iconOnly={small} aria-expanded={menu === 'access'} disabled={!!s.loading}
        aria-label={'Quyền của AI: ' + permission} title={accessDetail(real)} data-warn={real === 'full' || undefined} onClick={() => toggle('access')}>
        <ShieldCheck size={17} />{!small && <><span>{permission}</span><ChevronDown size={14} /></>}
      </Button>}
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
        <ToggleRow title="Tự đổi tài khoản" subtitle="Khi hết hạn mức thì chuyển sang tài khoản còn nhiều nhất. Phiên con làm theo." checked={allowsSwitch(s)} onCheckedChange={(on) => setAutoSwitch(s.id, on)} />
        <hr />
        <Row leading={<Plug size={16} />} title="Tiện ích và máy chủ MCP" subtitle={'Dùng chung với ' + nameOf(a.kind) + ' trên máy'} onPick={() => { close(); connections(keyOf(a), s.folder); }} />
        <Row leading={<CalendarClock size={16} />} title="Hẹn giờ gửi" subtitle={alarms.length ? 'Đã hẹn ' + alarms.length + ' tin' : 'Một lần hoặc lặp lại'} onPick={() => { close(); schedule(true); }} />
      </Popover>
      <Popover open={menu === 'model'} onClose={close} anchorRef={model} label="Tài khoản và mô hình" placement="top-start" className="dn-menu dn-menu--model">
        <ModelMenu s={s} a={a} manage={() => { close(); manage(); }} />
      </Popover>
      <Popover open={menu === 'access'} onClose={close} anchorRef={access} label="Quyền của AI" placement="top-start" className="dn-menu dn-menu--access">
        <AccessRows s={s} a={a} />
        {!!s.allowed?.length && <><hr /><Row title="Đã cho phép cả phiên" subtitle={s.allowed.join(', ')} trailing={<Button variant="quiet" onClick={() => patch(s.id, { allowed: [] }, true)}>Bỏ</Button>} /></>}
        {running && <p className="dn-hint">Thay đổi áp dụng từ lượt kế tiếp.</p>}
      </Popover>
      <Popover open={menu === 'send'} onClose={close} anchorRef={send} label="Cách gửi khi AI đang làm" placement="top-end" className="dn-menu">
        {ways.map(([value, label, hint]) => <Row key={value} title={label} subtitle={hint} current={(s.sendMode || '') === value} onPick={() => { patch(s.id, { sendMode: value || undefined }, true); close(); }} />)}
        <hr />
        <Row leading={<EyeOff size={16} />} title="Ẩn nút này" subtitle="Bật lại trong Thiết lập phiên" onPick={() => { patch(s.id, { hideSend: true }, true); close(); }} />
      </Popover>
      {scheduling && <Schedule s={s} a={a} close={() => schedule(false)} />}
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
  const pending = s.queuedMessages || [];
  const without = (at: number) => pending.filter((_, i) => i !== at);
  return <>{pending.map((message, i) => (
    <div className="dn-queued" key={i + message.text}>
      <Clock3 size={15} /><span>{message.text}</span><small>chờ gửi</small>
      <Button variant="quiet" onClick={() => patch(s.id, { draft: [message.text, s.draft].filter(Boolean).join('\n\n'), queuedMessages: without(i) }, true)}>Sửa</Button>
      <Button variant="quiet" iconOnly aria-label="Bỏ tin này" title="Bỏ tin này" onClick={() => patch(s.id, { queuedMessages: without(i) }, true)}><X size={15} /></Button>
    </div>
  ))}</>;
}

const repeats = [['0', 'Một lần'], ['3600000', 'Mỗi giờ'], ['86400000', 'Mỗi ngày'], ['604800000', 'Mỗi tuần']] as const;
function Schedule({ s, a, close }: { s: Session; a: Identity; close: () => void }) {
  const alarms = useOps().alarms?.filter((x) => x.session === s.id) || [];
  const [date, setDate] = useState(''), [period, repeat] = useState('0');
  const [visible, show] = useState(false), [resume, setResume] = useState(false), [warn, say] = useState('');
  const again = Number(period) > 0 && a.kind === 'codex';
  const save = () => {
    if (addReminder(s, a, new Date(date).getTime(), Number(period), visible, again && resume)) { say(''); setResume(false); setDate(''); }
    else say('Viết nội dung, chọn giờ trong tương lai và đợi phiên rảnh. Lịch không kèm tệp.');
  };
  return (
    <Pop title="Hẹn giờ gửi" description="Tin được gửi vào phiên này đúng giờ, với quyền hiện tại của phiên. Máy phải đang thức và Workspace đang mở." close={close}
      footer={<><Button variant="quiet" onClick={close}>Đóng</Button><Button variant="primary" onClick={save}>Hẹn giờ</Button></>}>
      <div className="dn-form">
        <div className="dn-pair">
          <Field label="Giờ"><input className="l-input" type="datetime-local" value={date} onChange={(e) => setDate(e.target.value)} /></Field>
          <Field label="Lặp lại"><Select label="Lặp lại" value={period} onValueChange={repeat} options={repeats.map(([value, label]) => ({ value, label }))} /></Field>
        </div>
        <Field label="Nội dung"><textarea className="l-input" rows={2} value={s.draft} placeholder="Ví dụ: tóm tắt việc hôm nay" onChange={(e) => patch(s.id, { draft: e.target.value })} /></Field>
        <div className="l-card">
          <ToggleRow title="Hiện phiên khi bắt đầu" checked={visible} onCheckedChange={show} />
          {again && <ToggleRow title="Chạy tiếp khi mở lại Workspace" subtitle="Mỗi kỳ là một hội thoại mới, nhận kết quả kỳ trước để đối chiếu. Kỳ lỡ thì bỏ qua." checked={resume} onCheckedChange={setResume} />}
        </div>
        {warn && <p role="alert" className="dn-warn">{warn}</p>}
        {alarms.length > 0 && <><h3>Lịch đang có</h3><div className="l-card">{alarms.map((x) => (
          <Row key={x.id} title={x.text.slice(0, 90)} subtitle={(repeats.find(([value]) => value === String(x.interval))?.[1] || 'Một lần') + ', ' + new Date(x.due).toLocaleString('vi-VN') + (x.claimed ? ', đang xử lý' : '')}
            trailing={<><Switch label={'Bật lịch ' + x.text.slice(0, 40)} checked={x.active} disabled={x.claimed} onCheckedChange={(on) => changeReminder(x.id, on)} />
              <Button variant="quiet" iconOnly aria-label="Xóa lịch" title="Xóa lịch" onClick={() => changeReminder(x.id)}><Trash2 size={16} /></Button></>} />
        ))}</div></>}
      </div>
    </Pop>
  );
}
