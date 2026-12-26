import { useState } from 'react';
import { Pause, Play, Plus } from 'lucide-react';
import { Button, Card, Row } from '../../ui';
import { connections, haltedWork, pauseAutomation, resumeAutomation, stoppingReminder, useBoard, zoom } from './hub';
import { accountName } from './identity';
import { useOps } from './operations';
import { ReminderRow } from './Reminders';
import { Schedule } from './Schedule';

/** What will happen without anyone pressing Send: reminders, the queue, and messages waiting for a turn to end. */
export function Plans() {
  const { sessions } = useBoard(), op = useOps();
  const [adding, add] = useState(false);
  const alarms = [...op.alarms || []].sort((a, b) => a.due - b.due);
  const on = alarms.filter((x) => x.active).length;
  const taking = !!op.armed || on > 0 || alarms.some((x) => x.claimed && !stoppingReminder(x));
  const halted = !taking && haltedWork();
  const waiting = sessions.flatMap((s) => (s.queuedMessages || []).map((message, i) => ({ s, text: message.text, key: s.id + i })));
  return (
    <section className="ws-page" aria-label="Lịch">
      <div className="wk">
        <div className="wk-note" data-tone="plain" role="status">
          <span>{taking ? <><b>{op.armed ? 'Hàng đợi đang nhận việc' : 'Hàng đợi đang nghỉ'}</b>, {on ? on + ' lịch đang bật.' : 'không có lịch nào đang bật.'}</>
            : halted ? <><b>Đang dừng nhận việc.</b> Việc đang làm vẫn chạy tới khi xong.</> : 'Hàng đợi đang nghỉ và không có lịch nào đang bật.'}</span>
          {halted ? <Button onClick={resumeAutomation}><Play size={16} />Nhận việc lại</Button>
            : <Button disabled={!taking} onClick={pauseAutomation}><Pause size={16} />Dừng nhận việc và lịch mới</Button>}
        </div>
        <Card title="Lịch đã hẹn" subtitle="Tự gửi khi tới giờ" action={<Button variant="quiet" disabled={!op.ready || !!op.error} onClick={() => add(true)}><Plus size={16} />Hẹn giờ</Button>}>
          {alarms.map((x) => <ReminderRow key={x.id} x={x} open={sessions.some((s) => s.id === x.session)} />)}
          {!alarms.length && <div className="wk-blank"><strong>Chưa có lịch nào</strong></div>}
        </Card>
        <Card title="Đang chờ gửi" subtitle="Tin xếp hàng trong các phiên">
          {waiting.map(({ s, text, key }) => <Row key={key} title={text.slice(0, 160)} subtitle={'Phiên ' + (s.title || accountName(s.key))} trailing={<Button variant="quiet" onClick={() => zoom(s.id)}>Mở</Button>} />)}
          {!waiting.length && <div className="wk-blank"><strong>Không có tin nào đang chờ</strong></div>}
        </Card>
        <Card><Row title="Kết nối" subtitle="Mỗi phiên dùng đúng máy chủ MCP, tiện ích và skill của CLI trên máy" trailing={<Button variant="quiet" onClick={() => connections()}>Mở màn Tiện ích</Button>} /></Card>
      </div>
      {adding && <Schedule close={() => add(false)} />}
    </section>
  );
}
