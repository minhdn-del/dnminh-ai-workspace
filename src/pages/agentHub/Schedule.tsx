import { useState } from 'react';
import { Button, Field, Select, showToast, ToggleRow } from '../../ui';
import { addReminder, keyOf, kindOfKey, patch, short, useBoard } from './hub';
import { accountName } from './identity';
import { useOps, type Reminder } from './operations';
import { Pop } from './Pop';
import { ReminderRow, repeats } from './Reminders';

/** Sends a message by itself later. Opened from a session it is about that session; elsewhere the person picks one. */
export function Schedule({ id, close }: { id?: string; close: () => void }) {
  const { sessions, accounts } = useBoard(), op = useOps();
  // Antigravity runs one question at a time and cannot be left to send on its own.
  const able = sessions.filter((s) => kindOfKey(s.key) !== 'agy');
  const [target, choose] = useState(id || able[0]?.id || '');
  const s = able.find((x) => x.id === target), a = accounts.find((x) => keyOf(x) === s?.key);
  const [date, setDate] = useState(''), [period, repeat] = useState('0');
  const [visible, show] = useState(false), [resume, setResume] = useState(false), [warn, say] = useState('');
  const again = Number(period) > 0 && a?.kind === 'codex';
  const alarms: Reminder[] = id ? op.alarms?.filter((x) => x.session === id) || [] : [];
  const save = () => {
    if (s && a && addReminder(s, a, new Date(date).getTime(), Number(period), visible, again && resume)) {
      if (!id) { showToast({ message: 'Đã hẹn giờ gửi.' }); close(); return; }
      say(''); setResume(false); setDate('');
    } else say('Viết nội dung, chọn giờ trong tương lai và đợi phiên rảnh. Lịch không kèm tệp.');
  };
  return (
    <Pop title="Hẹn giờ gửi" description="Tin được gửi vào phiên đúng giờ, với quyền hiện tại của phiên. Máy phải đang thức và Workspace đang mở." close={close}
      footer={<><Button variant="quiet" onClick={close}>Đóng</Button><Button variant="primary" disabled={!s} onClick={save}>Hẹn giờ</Button></>}>
      <div className="dn-form">
        {!id && <Field label="Phiên nhận tin"><Select label="Phiên nhận tin" value={target} placeholder="Chưa có phiên nào" onValueChange={(value) => { choose(value); say(''); }}
          options={able.map((x) => ({ value: x.id, label: x.title || accountName(x.key), hint: [accountName(x.key), short(x.folder)].filter(Boolean).join(', ') }))} /></Field>}
        <div className="dn-pair">
          <Field label="Giờ"><input className="l-input" type="datetime-local" value={date} onChange={(e) => setDate(e.target.value)} /></Field>
          <Field label="Lặp lại"><Select label="Lặp lại" value={period} onValueChange={repeat} options={repeats.map(([value, label]) => ({ value: String(value), label }))} /></Field>
        </div>
        <Field label="Nội dung"><textarea className="l-input" rows={2} disabled={!s} value={s?.draft || ''} placeholder="Ví dụ: tóm tắt việc hôm nay" onChange={(e) => patch(target, { draft: e.target.value })} /></Field>
        <div className="l-card">
          <ToggleRow title="Hiện phiên khi bắt đầu" checked={visible} onCheckedChange={show} />
          {again && <ToggleRow title="Chạy tiếp khi mở lại Workspace" subtitle="Mỗi kỳ là một hội thoại mới, nhận kết quả kỳ trước để đối chiếu. Kỳ lỡ thì bỏ qua." checked={resume} onCheckedChange={setResume} />}
        </div>
        {warn && <p role="alert" className="dn-warn">{warn}</p>}
        {alarms.length > 0 && <><h3>Lịch đang có</h3><div className="l-card">{alarms.map((x) => <ReminderRow key={x.id} x={x} />)}</div></>}
      </div>
    </Pop>
  );
}
