import { useState } from 'react';
import { MessageSquare, Trash2 } from 'lucide-react';
import { Button, Row, showToast, Switch } from '../../ui';
import { changeReminder, stoppingReminder, zoom } from './hub';
import { ops, persist, type Reminder } from './operations';
import { Pop } from './Pop';
import { when } from './wording';

export const repeats = [[0, 'Một lần'], [3_600_000, 'Mỗi giờ'], [86_400_000, 'Mỗi ngày'], [604_800_000, 'Mỗi tuần']] as const;

function status(x: Reminder) {
  if (x.claimed) return stoppingReminder(x) ? 'Đang gửi, xong lượt này thì tạm dừng' : 'Đang gửi';
  return x.reason || (x.last ? 'Lần trước xong lúc ' + when(x.last) : '');
}

/** A message that sends itself later, with its switch. */
export function ReminderRow({ x, open }: { x: Reminder; /** The row stands away from its session, so it offers the way there. */ open?: boolean }) {
  const [report, read] = useState(false);
  const name = x.text.trim().split('\n')[0].slice(0, 90);
  const repeat = repeats.find(([value]) => value === x.interval)?.[1] || 'Một lần';
  const drop = () => {
    changeReminder(x.id);
    showToast({ message: 'Đã xóa lịch.', action: { label: 'Hoàn tác', onAction: () => {
      persist({ alarms: [...ops().alarms || [], { ...x, active: false, claimed: false }] });
      if (x.active) changeReminder(x.id, true);
    } } });
  };
  return <>
    <Row title={name} subtitle={[repeat + ', ' + (x.interval ? 'kỳ tới ' : '') + when(x.due), status(x)].filter(Boolean).join('. ')}
      trailing={<>
        {x.lastReport && <Button variant="quiet" onClick={() => read(true)}>Kết quả</Button>}
        {open && <Button variant="quiet" iconOnly aria-label={'Mở phiên của lịch ' + name} title="Mở phiên" onClick={() => zoom(x.session)}><MessageSquare size={16} /></Button>}
        <Switch label={'Bật lịch ' + name} checked={x.active} disabled={x.claimed} onCheckedChange={(on) => changeReminder(x.id, on)} />
        <Button variant="quiet" iconOnly aria-label={'Xóa lịch ' + name} title="Xóa lịch" onClick={drop}><Trash2 size={16} /></Button>
      </>} />
    {report && <Pop title="Kết quả kỳ trước" description={name} close={() => read(false)}><div className="dn-form"><pre>{x.lastReport}</pre></div></Pop>}
  </>;
}
