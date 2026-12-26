import type { ReactNode } from 'react';
import { Clock3 } from 'lucide-react';
import { Button } from '../../ui';
import { alternative, keyOf, labelOf, resumeWhenBack, type Identity, type Session } from './hub';
import { remaining } from './coordination';
import { shortLeft, spent } from './workspace';
import { clock } from './identity';

function Dock({ title, detail, children }: { title: string; detail?: string; children: ReactNode }) {
  return (
    <section className="dn-dock dn-ask-dock dn-low" role="status">
      <div className="dn-dock-head"><i><Clock3 /></i><div><strong>{title}</strong>{detail && <small>{detail}</small>}</div></div>
      <div className="dn-dock-acts">{children}</div>
    </section>
  );
}

/** Says when an account runs low, and offers the way on: another account, or later. */
export function QuotaDock({ s, a, suggestion, onAccounts }: { s: Session; a: Identity; suggestion?: Identity; onAccounts: () => void }) {
  const idle = !s.running && !s.job, back = s.quotaBack;
  if (suggestion) {
    const name = labelOf(keyOf(suggestion)), left = 'còn ' + (shortLeft(suggestion) ?? remaining(suggestion)) + '%';
    return <Dock title={labelOf(s.key) + (spent(a) ? ' đã hết hạn mức' : ' sắp hết hạn mức 5 giờ')} detail={s.autoSwitch ? 'Phiên sẽ tự chuyển sang ' + name + ' (' + left + ') khi cần.' : name + ' ' + left + '.'}>
      {back && back.at > Date.now() && idle && !s.autoSwitch && <Later s={s} at={back.at} />}
      <Button variant="primary" title="Mở ngay một phiên riêng trên tài khoản này" onClick={() => alternative(s, suggestion)}>Mở phiên trên {name}</Button>
    </Dock>;
  }
  if (back && back.at > Date.now() && idle) {
    return <Dock title={(s.autoSwitch ? 'Mọi tài khoản' : labelOf(back.key)) + ' đã hết hạn mức'} detail={(s.autoSwitch ? labelOf(back.key) + ' đầy lại lúc ' : 'Đầy lại lúc ') + clock(back.at) + '.'}>
      <Later s={s} at={back.at} />
    </Dock>;
  }
  if (!back && !s.job && a.kind === 'codex' && (remaining(a) ?? 100) <= 10) {
    return <Dock title={labelOf(s.key) + ' chỉ còn ' + remaining(a) + '% hạn mức ' + ((shortLeft(a) ?? 100) <= 10 ? '5 giờ' : 'tuần')}>
      <Button variant="quiet" onClick={onAccounts}>Xem tài khoản</Button>
    </Dock>;
  }
  return null;
}

const Later = ({ s, at }: { s: Session; at: number }) => (
  <Button className="tm-low" title="Workspace gửi tin đang soạn, hoặc lời nhắn làm tiếp, khi có lại hạn mức" onClick={() => resumeWhenBack(s.id)}>Hẹn làm tiếp lúc {clock(at)}</Button>
);
