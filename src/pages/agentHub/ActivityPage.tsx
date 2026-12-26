import { useState, type ReactNode } from 'react';
import { Button, Card, RollingText, Row, Segmented, SilkStrip } from '../../ui';
import { available, changeView, kindOfKey, listed, openPanel, short, stop, useBoard, zoom, type RecordLine, type Session } from './hub';
import { approvalTarget } from './control';
import { railOrder, standing } from './coordination';
import { plain } from './chatMarkdown';
import { Budget } from './Budget';
import { accountName, SessionMark } from './identity';
import { allowance, useOps } from './operations';
import { useMachine } from './useMachine';
import { amount, gigabytes } from './wording';

type Stand = ReturnType<typeof standing>;
const groups = [['ask', 'Cần bạn'], ['busy', 'Đang làm'], ['done', 'Đã xong'], ['idle', 'Chưa bắt đầu']] as const;

/** One session: what was asked, where it is now, how it ended, and the one thing to do about it. */
function Work({ s, stand, open }: { s: Session; stand: Stand; open: () => void }) {
  let at = s.log.length - 1;
  while (at >= 0 && s.log[at].type !== 'you') at--;
  const asked: RecordLine | undefined = s.log[at];
  const ended = stand.group === 'busy' || s.ticket ? undefined
    : s.log.slice(at + 1).reverse().find((line) => line.type === 'reply' || line.type === 'error');
  return (
    <Row className="wk-work"
      leading={<SessionMark kind={kindOfKey(s.key)} busy={stand.group === 'busy'} alert={s.ticket ? 'ask' : stand.group === 'ask' ? 'error' : undefined} />}
      title={s.title || accountName(s.key)}
      subtitle={[accountName(s.key), short(s.folder) || 'chưa chọn dự án', s.lead && 'phiên chính', stand.label].filter(Boolean).join(', ')}
      trailing={s.ticket && !s.question ? <>
        <Button variant="primary" onClick={() => void stop(s, 'once')}>Cho phép</Button>
        <Button variant="quiet" onClick={open}>Xem</Button>
      </> : <Button variant={s.question ? 'primary' : 'quiet'} onClick={open}>{s.question ? 'Trả lời' : 'Mở phiên'}</Button>}
    >
      {s.goal && s.goal !== asked?.text && <span className="wk-said wk-muted">Mục tiêu: {plain(s.goal, 260)}</span>}
      {asked ? <span className="wk-said"><i>Bạn:</i> {plain(asked.text, 260)}</span>
        : <span className="wk-said wk-muted">{s.draft ? 'Đang soạn: ' + plain(s.draft, 160) : s.thread ? 'Hội thoại đã lưu. Mở phiên để đọc lại.' : 'Chưa có tin nhắn nào.'}</span>}
      {s.ticket && s.request && <span className="wk-said wk-request"><i>{s.question ? 'AI hỏi:' : 'AI xin' + (s.tool ? ' dùng ' + s.tool : '') + ':'}</i> {s.question ? plain(s.request, 260) : <code>{s.request.slice(0, 400)}</code>}</span>}
      {stand.group === 'busy' && <span className="wk-step"><SilkStrip active label="Đang làm" />{s.step || 'Đang nghĩ'}</span>}
      {ended && <span className={'wk-said' + (ended.type === 'error' ? ' wk-bad' : '')}><i>{ended.type === 'error' ? 'Lỗi:' : 'AI:'}</i> {plain(ended.text, 320)}</span>}
    </Row>
  );
}

function Tile({ name, value, note, open }: { name: string; value: ReactNode; note: ReactNode; open: () => void }) {
  return (
    <button type="button" className="l-card l-card--padded wk-tile" onClick={open}>
      <span className="wk-muted">{name}</span><span className="wk-big">{value}</span><span className="wk-muted">{note}</span>
    </button>
  );
}

/** Everything going on: four numbers, then each session under what it needs. */
export function Activity() {
  const { sessions, accounts } = useBoard(), op = useOps();
  const machine = useMachine();
  const [only, filter] = useState<'all' | 'ask' | 'busy' | 'done'>('all');
  const [budget, limit] = useState(false);
  const rows = railOrder(sessions).map((s) => ({ s, stand: standing(s) }));
  const of = (group: Stand['group']) => rows.filter((row) => row.stand.group === group);
  const known = listed(accounts), out = known.filter((a) => a.installed && !a.pending && !available(a)).length;
  const today = new Date().toDateString();
  const tokens = (op.measures || []).reduce((sum, m) => sum + (new Date(m.at).toDateString() === today ? m.tokens || 0 : 0), 0);
  const shown = groups.filter(([group]) => (only === 'all' || only === group) && of(group).length);
  return (
    <section className="ws-page" aria-label="Hoạt động">
      <div className="wk">
        <div className="wk-tiles">
          <Tile name="Đang chạy" value={<><RollingText>{of('busy').length}</RollingText><small> phiên</small></>} open={() => filter('busy')}
            note={of('ask').length ? <span className="wk-warn">{of('ask').length} việc chờ bạn</span> : 'Không có gì chờ bạn'} />
          <Tile name="Tài khoản sẵn sàng" value={<><RollingText>{accounts.filter(available).length}</RollingText><small> / {known.length}</small></>} open={() => changeView('usage')}
            note={out ? out + ' cần đăng nhập' : 'Đều dùng được'} />
          <Tile name="Lượt AI hôm nay" value={<><RollingText>{allowance()}</RollingText>{op.limit > 0 && <small> / {op.limit}</small>}</>} open={() => limit(true)}
            note={tokens ? amount(tokens) + ' token ở phiên con' : 'Chưa đo token ở phiên con'} />
          <Tile name="Máy này" value={machine?.cpu == null ? '…' : <><RollingText>{Math.round(machine.cpu) + '%'}</RollingText><small> CPU</small></>} open={() => openPanel('controls')}
            note={machine ? 'Còn trống ' + gigabytes(machine.available) + ' GB bộ nhớ' : 'Đang đo'} />
        </div>
        {rows.length > 0 && <Segmented compact className="wk-filter" label="Lọc phiên" value={only} onValueChange={filter} options={[
          { value: 'all', label: 'Tất cả ' + rows.length },
          ...groups.slice(0, 3).map(([value, label]) => ({ value: value as typeof only, label: label + ' ' + of(value).length })),
        ]} />}
        {shown.map(([group, name]) => <section className="wk-group" key={group}>
          <h3>{name}</h3>
          <Card>{of(group).map(({ s, stand }) => <Work key={s.id} s={s} stand={stand} open={() => zoom(approvalTarget(sessions, s))} />)}</Card>
        </section>)}
        {!shown.length && <Card><div className="wk-blank">
          <strong>{rows.length ? 'Không có việc nào ở đây' : 'Chưa có phiên nào'}</strong>
          {!rows.length && <Button onClick={() => changeView('agents')}>Sang màn Phiên</Button>}
        </div></Card>}
      </div>
      {budget && <Budget close={() => limit(false)} />}
    </section>
  );
}
