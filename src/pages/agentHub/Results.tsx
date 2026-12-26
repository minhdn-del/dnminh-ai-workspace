import { useState } from 'react';
import { ArrowRightLeft, Check, Copy } from 'lucide-react';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { Button, Card, showToast } from '../../ui';
import { kindOfKey, patch, short, useBoard, zoom, type Session } from './hub';
import { approvalTarget } from './control';
import { railOrder } from './coordination';
import { accountName, logo } from './identity';
import { Message } from './Message';
import { Relay } from './SessionDialogs';

async function copy(text: string) {
  try { await writeText(text); showToast({ message: 'Đã chép câu trả lời.' }); }
  catch { showToast({ message: 'Chưa chép được. Hãy bôi đen để chép.', tone: 'danger' }); }
}

/** The last answer of every session, to check, hand on or copy. */
export function Results() {
  const { sessions } = useBoard();
  const [relay, pass] = useState<{ session: Session; text: string }>();
  const rows = railOrder(sessions).flatMap((s) => {
    const last = [...s.log].reverse().find((line) => line.type === 'reply');
    return last ? [{ s, last, final: last === s.log[s.log.length - 1] && !s.running && !s.job }] : [];
  });
  return (
    <section className="ws-page" aria-label="Kết quả">
      <div className="wk">
        {rows.map(({ s, last, final }) => (
          <Card key={s.id} className="wk-result">
            <div className="l-card__head">
              <span className="l-row__leading" aria-hidden="true">{logo({ kind: kindOfKey(s.key) }, 18)}</span>
              <div className="l-card__heading">
                <div className="l-card__title">{s.title || accountName(s.key)}</div>
                <div className="l-card__subtitle">{(short(s.folder) || 'Chưa chọn dự án') + (final ? '' : ', câu trả lời trước đó, việc chưa xong hẳn')}</div>
              </div>
              <Button variant="quiet" onClick={() => zoom(approvalTarget(sessions, s))}>{s.question ? 'Trả lời câu hỏi' : s.ticket ? 'Duyệt yêu cầu' : 'Xem phiên'}</Button>
            </div>
            <div className="wk-body">
              <Message text={last.text} />
              <div className="wk-line">
                {final && <Button variant={s.accepted ? 'soft' : 'primary'} aria-pressed={!!s.accepted} onClick={() => patch(s.id, { accepted: !s.accepted })}><Check size={16} />{s.accepted ? 'Đã nghiệm thu' : 'Tôi đã kiểm, đạt'}</Button>}
                {sessions.length > 1 && <Button variant="quiet" onClick={() => pass({ session: s, text: last.text })}><ArrowRightLeft size={16} />Chuyển kết quả</Button>}
                <Button variant="quiet" onClick={() => void copy(last.text)}><Copy size={16} />Chép</Button>
              </div>
            </div>
          </Card>
        ))}
        {!rows.length && <Card><div className="wk-blank"><strong>Chưa có kết quả</strong><span>Khi AI trả lời xong, kết quả hiện ở đây.</span></div></Card>}
      </div>
      {relay && <Relay s={relay.session} text={relay.text} close={() => pass(undefined)} />}
    </section>
  );
}
