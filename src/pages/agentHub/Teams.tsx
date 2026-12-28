import { useState } from 'react';
import { ChevronRight, Layers3, Square } from 'lucide-react';
import { Button } from '../../ui';
import { cancelTeam, keyOf, kindOfKey, labelOf, patch, session, short, useBoard, zoom, type Session } from './hub';
import { remaining } from './coordination';
import { usedOf } from './quota';
import { accessLabel } from './workspace';
import { Approval } from './Approval';
import { SessionMark } from './identity';
import { effortLabel } from './ModelMenu';
import { Pop } from './Pop';
import './teams.css';

const done = (s: Session) => s.step === 'Đã trả lời';

/** Sessions the AI opened for the work it handed out, shown inside the chat that asked for them. */
export function TeamStatus({ s }: { s: Session }) {
  const { sessions, accounts } = useBoard();
  if (!s.job) return null;
  const { id, owner } = s.job;
  const lead = session(owner);
  if (s.id !== owner) return <Button variant="quiet" className="dn-to-lead" onClick={() => zoom(owner)}><Layers3 size={16} />Về phiên chính{lead && ' trên ' + labelOf(lead.key)}</Button>;
  const rows = sessions.filter((r) => r.job?.id === id && r.id !== owner);
  return (
    <section className="dn-team">
      <div className="dn-team-head">
        <strong>{rows.length ? rows.length + ' phiên con đang giúp' : s.step}</strong>
        {rows.length > 0 && <>
          <span className="dn-track" aria-hidden="true">{rows.map((r) => <i key={r.id} data-state={r.ticket ? 'ask' : done(r) ? 'done' : r.running ? 'busy' : undefined} />)}</span>
          <small>xong {rows.filter(done).length}/{rows.length}</small>
        </>}
        <span className="dn-gap" />
        <Button variant="quiet" onClick={() => cancelTeam(id)}><Square size={14} />Dừng cả nhóm</Button>
      </div>
      {rows.filter((r) => r.ticket).map((r) => <Approval key={r.ticket} s={r} who={r.title + ', ' + labelOf(r.key)} />)}
      {rows.map((r) => {
        const account = accounts.find((x) => keyOf(x) === r.key);
        const left = account && remaining(account);
        return (
          <button type="button" className="l-row l-row--pick" key={r.id} onClick={() => zoom(r.id)}>
            <SessionMark kind={kindOfKey(r.key)} busy={r.running && !r.ticket} alert={r.ticket ? 'ask' : undefined} />
            <span className="l-row__main"><span className="l-row__title">{r.title}</span>
              <span className="l-row__subtitle">{[labelOf(r.key), left != null && 'đã dùng ' + usedOf(left) + '%', accessLabel(r.assigned || r.access).toLowerCase(), r.routedModel,
                r.routedEffort && 'suy luận ' + effortLabel(r.routedEffort).toLowerCase()].filter(Boolean).join(', ')}</span></span>
            <small>{r.step}</small><ChevronRight size={15} />
          </button>
        );
      })}
    </section>
  );
}

/** Gathers the answers of other sessions into one draft here. */
export function Overview({ current, close }: { current: Session; close: () => void }) {
  const { sessions } = useBoard();
  const sources = sessions.filter((s) => s.id !== current.id);
  const [ids, select] = useState<string[]>([]);
  const answered = (s: Session) => !s.running && !s.job && s.log[s.log.length - 1]?.type === 'reply';
  const reports = sources.filter((s) => ids.includes(s.id) && answered(s));
  const gather = () => {
    const text = reports.map((s) => [short(s.folder) + ', ' + (s.title || labelOf(s.key)), s.log[s.log.length - 1]!.text].join('\n')).join('\n\n');
    patch(current.id, { draft: [current.draft, 'Tổng hợp các báo cáo sau:', text].filter(Boolean).join('\n\n') });
    zoom(current.id); close();
  };
  return (
    <Pop title="Tổng hợp nhiều dự án" description={'Chọn kết quả gửi về ' + (current.title || labelOf(current.key)) + '. Bạn xem lại bản nháp trước khi gửi.'} close={close}
      footer={<><Button variant="quiet" onClick={close}>Thôi</Button><Button variant="primary" disabled={!reports.length || !!current.job || current.running} onClick={gather}>Tạo bản nháp</Button></>}>
      {sources.length ? <div className="l-card">{sources.map((s) => (
        <label className="dn-tick" key={s.id}>
          <input className="dn-check" type="checkbox" checked={ids.includes(s.id)} disabled={!answered(s)} onChange={(e) => select(e.target.checked ? [...ids, s.id] : ids.filter((k) => k !== s.id))} />
          <span className="l-row__main"><span className="l-row__title">{s.title || labelOf(s.key)}</span>
            <span className="l-row__subtitle">{[short(s.folder), labelOf(s.key), s.accepted ? 'đã nghiệm thu' : answered(s) ? 'đã trả lời' : 'chưa có kết quả'].filter(Boolean).join(', ')}</span></span>
        </label>
      ))}</div> : <p className="dn-hint">Chưa có phiên nào khác để gom kết quả.</p>}
    </Pop>
  );
}
