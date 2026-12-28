import type { ReactNode } from 'react';
import { ArrowLeftRight, Clock3 } from 'lucide-react';
import { Button } from '../../ui';
import { alternative, dropMove, goalLabel, hurryMove, keyOf, labelOf, resumeWhenBack, type Identity, type Session } from './hub';
import { usedOf } from './quota';
import { remaining } from './coordination';
import { shortLeft, spent } from './workspace';
import { clock } from './identity';

function Dock({ title, detail, icon = <Clock3 />, children }: { title: string; detail?: string; icon?: ReactNode; children: ReactNode }) {
  return (
    <section className="dn-dock dn-ask-dock dn-low" role="status">
      <div className="dn-dock-head"><i>{icon}</i><div><strong>{title}</strong>{detail && <small>{detail}</small>}</div></div>
      <div className="dn-dock-acts">{children}</div>
    </section>
  );
}

/** The session goes to another AI as soon as the one at work has finished its step. */
export const MoveDock = ({ s }: { s: Session }) => s.moving ? (
  <Dock icon={<ArrowLeftRight />} title={'Sắp chuyển sang ' + goalLabel(s.moving)} detail={labelOf(s.key) + ' đang làm nốt bước dở và ghi lại chỗ đang làm.'}>
    <Button variant="quiet" onClick={() => dropMove(s.id)}>Thôi</Button>
    <Button title="Dừng AI đang làm. Phần đã viết vẫn được bàn giao." onClick={() => hurryMove(s.id)}>Chuyển ngay</Button>
  </Dock>
) : null;

/** Says when an account runs low, and offers the way on: another account, or later. */
export function QuotaDock({ s, a, suggestion, onAccounts }: { s: Session; a: Identity; suggestion?: Identity; onAccounts: () => void }) {
  const idle = !s.running && !s.job, back = s.quotaBack;
  if (s.moving) return null;
  if (suggestion) {
    const name = labelOf(keyOf(suggestion)), used = 'đã dùng ' + usedOf(shortLeft(suggestion) ?? remaining(suggestion) ?? 100) + '%';
    return <Dock title={labelOf(s.key) + (spent(a) ? ' đã hết hạn mức' : ' sắp hết hạn mức 5 giờ')} detail={s.autoSwitch ? 'Phiên sẽ tự chuyển sang ' + name + ' (' + used + ') khi cần.' : name + ' mới ' + used + '.'}>
      {back && back.at > Date.now() && idle && !s.autoSwitch && <Later s={s} at={back.at} />}
      <Button variant="primary" title="Mở ngay một phiên riêng trên tài khoản này" onClick={() => alternative(s, suggestion)}>Mở phiên trên {name}</Button>
    </Dock>;
  }
  if (back && back.at > Date.now() && idle) {
    return <Dock title={(s.autoSwitch ? 'Mọi tài khoản' : labelOf(back.key)) + ' đã hết hạn mức'} detail={(s.autoSwitch ? labelOf(back.key) + ' có lại hạn mức lúc ' : 'Có lại hạn mức lúc ') + clock(back.at) + '.'}>
      <Later s={s} at={back.at} />
    </Dock>;
  }
  if (!back && !s.job && a.kind === 'codex' && (remaining(a) ?? 100) <= 10) {
    return <Dock title={labelOf(s.key) + ' đã dùng ' + usedOf(remaining(a) ?? 100) + '% hạn mức ' + ((shortLeft(a) ?? 100) <= 10 ? '5 giờ' : 'tuần')}>
      <Button variant="quiet" onClick={onAccounts}>Xem tài khoản</Button>
    </Dock>;
  }
  return null;
}

const Later = ({ s, at }: { s: Session; at: number }) => (
  <Button className="tm-low" title="Workspace gửi tin đang soạn, hoặc lời nhắn làm tiếp, khi có lại hạn mức" onClick={() => resumeWhenBack(s.id)}>Hẹn làm tiếp lúc {clock(at)}</Button>
);
