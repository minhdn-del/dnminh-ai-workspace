import { memo, useState } from 'react';
import { MessageSquarePlus, Minimize2, RefreshCw } from 'lucide-react';
import { Button, Meter, Row } from '../../ui';
import { checkUsage, compact, keyOf, nameOf, newConversation, slotLabel, useChecking, type Identity, type Session } from './hub';
import { duration, state } from './identity';
import { Pop } from './Pop';

const count = (value: number) => value.toLocaleString('vi-VN');

/** What is left of the account's quota and of the conversation's room, on one quiet line under the message box. */
export const Usage = memo(function Usage({ a, context, id, idle, thread }: {
  a: Identity; context: Session['context']; id: string; idle: boolean; thread: boolean;
}) {
  const [detail, set] = useState(false);
  const loading = useChecking(keyOf(a));
  const limits = (a.quota || []).flatMap((q) => (q && Number.isFinite(q.used) ? [{ ...q, left: Math.max(0, 100 - q.used) }] : []));
  const percent = context?.limit ? Math.round((100 * context.used) / context.limit) : null;
  const used = context && (percent === null ? count(context.used) + ' token' : percent + '%');
  const open = () => set(true);
  return (
    <div className="ws-usage">
      {limits.map((q, i) => (
        <button key={i} type="button" title="Mức sử dụng" data-low={q.left <= 10 || undefined} onClick={open}>
          {duration(q.minutes)}<Meter value={q.left} label={duration(q.minutes) + ' còn lại'} />còn {q.left}%
        </button>
      ))}
      {!limits.length && a.kind !== 'claude' && <button type="button" onClick={open}>{a.usage ? 'Xem hạn mức' : 'Chưa có hạn mức'}</button>}
      {used && <button type="button" className="tm-context" title="Ước tính từ lượt gần nhất" data-low={(percent !== null && percent >= 80) || undefined} onClick={open}>Ngữ cảnh đã dùng {used}</button>}
      {detail && (
        <Pop title="Mức sử dụng của phiên" description={[nameOf(a.kind), slotLabel(a), a.plan && 'gói ' + a.plan, state(a)].filter(Boolean).join(', ')} wide close={() => set(false)}
          footer={<>
            {a.kind !== 'claude' && <Button variant="quiet" disabled={loading} onClick={() => checkUsage(a)}><RefreshCw size={16} className={loading ? 'dh-spin' : ''} />Làm mới</Button>}
            <span className="dn-gap" />
            {a.kind !== 'agy' && <>
              <Button disabled={!idle || !thread} title="Tóm tắt hội thoại để giải phóng ngữ cảnh. Cũng gõ được /compact" onClick={() => { set(false); void compact(id); }}><Minimize2 size={16} />Nén hội thoại</Button>
              <Button variant="primary" disabled={!idle} title="Giữ phiên, tài khoản và thư mục, bắt đầu hội thoại trống. Cũng gõ được /new" onClick={() => { set(false); newConversation(id); }}><MessageSquarePlus size={16} />Hội thoại mới</Button>
            </>}
          </>}>
          <div className="dn-form">
            {limits.length > 0 && <div className="dn-pair">{limits.map((q, i) => (
              <div className="dn-big" key={i}>
                <strong>{q.left}%<small> còn lại</small></strong>
                <Meter value={q.left} label={duration(q.minutes) + ' còn lại'} />
                <p>{duration(q.minutes)}{q.reset ? ', đầy lại ' + new Date(q.reset * 1000).toLocaleString('vi-VN') : ''}</p>
              </div>
            ))}</div>}
            {!limits.length && (a.usage ? <pre>{a.usage}</pre> : <p className="dn-hint">CLI chưa cung cấp hạn mức cho tài khoản này.</p>)}
            {a.kind !== 'agy' && <div className="l-card">
              <Row title="Ngữ cảnh đã dùng" subtitle={context ? count(context.used) + (context.limit ? ' trên ' + count(context.limit) : '') + ' token, ước tính từ lượt gần nhất' : 'Có số liệu sau lượt đầu tiên'} trailing={used && <b>{used}</b>} />
              {typeof context?.input === 'number' && <Row title="Token vào" trailing={<b>{count(context.input)}</b>} />}
              {typeof context?.output === 'number' && <Row title="Token ra" trailing={<b>{count(context.output)}</b>} />}
              {typeof context?.cached === 'number' && <Row title="Đọc lại từ bộ đệm" subtitle="Đã tính trong token vào, phần này rẻ hơn nhiều" trailing={<b>{count(context.cached)}</b>} />}
            </div>}
          </div>
        </Pop>
      )}
    </div>
  );
});
