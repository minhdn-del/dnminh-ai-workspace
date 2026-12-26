import { RefreshCw } from 'lucide-react';
import { Button, Card, Meter, Row, ToggleRow } from '../../ui';
import { available, keyOf, listed, refresh, setSwitchEverywhere, tell, useBoard, type Identity } from './hub';
import { remaining } from './coordination';
import { controls } from './control';
import { accountName, duration, logo, state } from './identity';
import { useOps } from './operations';
import { planName, refillClock } from '../../components/accounts/accountMeters';

/** Below this the account is named at the top of the page. */
const short = 15;

const windows = (a: Identity) => (a.quota || []).flatMap((q) => (q && Number.isFinite(q.used) ? [q] : []));

/** What every account has left, the one closest to its limit first. */
export function Quotas({ manage }: { manage: () => void }) {
  const { accounts, refreshing, checking } = useBoard(), op = useOps();
  const known = listed(accounts);
  const metered = known.filter((a) => available(a) && windows(a).length).sort((a, b) => (remaining(a) ?? 100) - (remaining(b) ?? 100));
  const others = known.filter((a) => !metered.includes(a));
  const care = [
    ...others.filter((a) => a.installed && !a.pending && !available(a)).map((a) => accountName(keyOf(a)) + ' cần đăng nhập'),
    ...metered.filter((a) => (remaining(a) ?? 100) < short).map((a) => accountName(keyOf(a)) + ' chỉ còn ' + remaining(a) + '%'),
  ];
  const busy = refreshing || checking.length > 0;
  return (
    <section className="ws-page" aria-label="Hạn mức">
      <div className="wk">
        {care.length > 0 && <div className="wk-note" role="status"><span><b>{care.length} tài khoản cần bạn để ý.</b> {care.join(', ')}.</span><Button onClick={manage}>Xem</Button></div>}
        <Card title="Còn lại bao nhiêu" subtitle="Tài khoản sắp hết xếp trước"
          action={<Button variant="quiet" disabled={busy} onClick={() => void refresh()}><RefreshCw size={16} className={busy ? 'dh-spin' : undefined} />Làm mới</Button>}>
          {metered.map((a) => <Row key={keyOf(a)} className="wk-account" onPick={manage} leading={logo(a, 18)} title={accountName(keyOf(a))} subtitle={[a.plan && planName(a.plan), a.email].filter(Boolean).join(', ')}
            trailing={windows(a).map((q, i) => {
              const left = Math.max(0, Math.round(100 - q.used));
              return <span className="wk-window" key={i} data-low={left < short || undefined}><Meter value={left} label={duration(q.minutes) + ' còn lại'} />{duration(q.minutes)} {left}%{refillClock(q.reset) && ', đầy ' + refillClock(q.reset)}</span>;
            })} />)}
          {!metered.length && <div className="wk-blank"><strong>{busy ? 'Đang đọc…' : 'Chưa có số liệu'}</strong><span>Phần còn lại do từng CLI báo về.</span></div>}
        </Card>
        {others.length > 0 && <Card title="Không tính theo giờ">
          {others.map((a) => <Row key={keyOf(a)} leading={logo(a, 18)} title={accountName(keyOf(a))} subtitle={state(a)} tone={a.installed && !a.pending && !available(a) ? 'attention' : 'muted'}
            trailing={<Button variant={a.installed && !a.pending && !available(a) ? 'primary' : 'quiet'} onClick={manage}>{a.installed && !a.pending && !available(a) ? 'Đăng nhập' : 'Xem'}</Button>}>
            {a.usage && <span className="wk-said wk-usage">{a.usage}</span>}
          </Row>)}
        </Card>}
        <div className="wk-two"><Card><ToggleRow title="Tự đổi tài khoản khi sắp hết" subtitle="Chuyển sang tài khoản còn nhiều nhất. Áp dụng cho mọi phiên đang mở và phiên mở sau này; từng phiên vẫn đổi riêng được trong nút +." checked={controls(op.controls).autoSwitch} disabled={!op.ready || !!op.error} onCheckedChange={setSwitchEverywhere} /></Card>
          <Card><Row title="Báo khi sắp hết" subtitle={`Dưới ${short}% thì hiện lên đầu trang này. Báo ở góc màn hình bật riêng cho từng nơi trong Cài đặt.`}
            trailing={<Button variant="quiet" onClick={() => tell(`Thử: Codex A chỉ còn ${short - 1}%.`)}>Thử</Button>} /></Card></div>
      </div>
    </section>
  );
}
