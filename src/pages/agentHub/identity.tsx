import { renderPlatformIcon } from '../../utils/platformMeta';
import { Meter } from '../../ui';
import { kindOfKey, labelOf, type Identity } from './hub';
import { usedOf } from './quota';
import './identity.css';

/** How an account or a session is shown wherever the hub names one. */
export const logo = (a: Pick<Identity, 'kind'>, size = 20) =>
  renderPlatformIcon(a.kind === 'agy' ? 'antigravity' : a.kind === 'claude' ? 'claude_manager' : 'codex', size);

/** An account in a sentence: which app it belongs to, and which login of it. */
export function accountName(key: string) {
  const kind = kindOfKey(key);
  return kind === 'codex' ? 'Codex ' + key.toUpperCase() : kind === 'agy' ? 'Antigravity' : key === 'claude' ? 'Claude Code' : labelOf(key);
}

export const state = (a: Identity) =>
  !a.installed ? 'Chưa cài CLI'
    : a.pending ? 'Đang đọc…'
      : a.error || (!a.logged ? 'Cần đăng nhập' : a.email || 'Đã kết nối');

export const duration = (minutes: number) =>
  minutes === 10080 ? '7 ngày' : minutes === 300 ? '5 giờ' : minutes ? minutes + ' phút' : 'Kỳ này';

export const clock = (at: number) => new Date(at).toLocaleTimeString('vi-VN', { hour: '2-digit', minute: '2-digit' });

/** The app a session runs on. Silk runs around it while the AI works; a dot says it needs you. */
export function SessionMark({ kind, busy, alert }: { kind: Identity['kind']; busy?: boolean; alert?: 'ask' | 'error' }) {
  return (
    <span className="dn-app" data-busy={busy || undefined} aria-hidden="true">
      <span>{logo({ kind }, 18)}</span>{alert && <i data-tone={alert} />}
    </span>
  );
}

/** The quota windows an account reports, each with what has been used. */
export function Quota({ a }: { a: Identity }) {
  return (
    <div className="dn-quota">
      {a.quota?.map((q, i) => {
        if (!q) return null;
        const used = usedOf(100 - q.used);
        return (
          <div key={i} title={q.reset ? 'Đầy lại ' + new Date(q.reset * 1000).toLocaleString('vi-VN') : ''}>
            <span>{duration(q.minutes)}</span><Meter value={used} label={duration(q.minutes) + ' đã dùng'} /><b>đã dùng {used}%</b>
          </div>
        );
      })}
    </div>
  );
}
