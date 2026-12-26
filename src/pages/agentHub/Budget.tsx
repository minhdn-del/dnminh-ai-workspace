import { useState } from 'react';
import { Button, Field, Meter, Row, ToggleRow } from '../../ui';
import { available, keyOf, useBoard } from './hub';
import { accountName, logo } from './identity';
import { accountKey, allowance, persist, usedBy, useOps } from './operations';
import { Pop } from './Pop';

const most = 100_000;
const fits = (value: string) => !value || (/^\d+$/.test(value) && Number(value) >= 1 && Number(value) <= most);

/** How many times a day the Workspace may call the AI, in all and per account. */
export function Budget({ close }: { close: () => void }) {
  const { accounts } = useBoard(), op = useOps();
  const [cap, setCap] = useState(op.limit ? String(op.limit) : '');
  const [caps, setCaps] = useState<Record<string, string>>(() =>
    Object.fromEntries(Object.entries(op.caps || {}).flatMap(([key, value]) => (value ? [[key, String(value)]] : []))));
  const [each, split] = useState(Object.keys(caps).length > 0);
  // Two logins of one subscription share its count.
  const people = accounts.filter((a, i, all) => available(a) && all.findIndex((x) => available(x) && accountKey(x) === accountKey(a)) === i);
  const used = allowance();
  const save = () => {
    persist({ limit: Number(cap), caps: each ? Object.fromEntries(Object.entries(caps).flatMap(([key, value]) => (value ? [[key, Number(value)]] : []))) : {} });
    close();
  };
  return (
    <Pop title="Giới hạn lượt mỗi ngày" description="Đếm mỗi lần Workspace gọi AI. Đủ số thì nghỉ tới ngày mai." close={close}
      footer={<><Button variant="quiet" onClick={close}>Thôi</Button>
        <Button variant="primary" disabled={!op.ready || !!op.error || !fits(cap) || (each && !Object.values(caps).every(fits))} onClick={save}>Lưu</Button></>}>
      <div className="dn-form">
        <Field label="Tổng số lượt một ngày" hint={'Để trống là không giới hạn. Hôm nay đã dùng ' + used + ' lượt.'}>
          <input className="l-input" type="number" min={1} max={most} value={cap} placeholder="Không giới hạn" onChange={(e) => setCap(e.target.value)} />
        </Field>
        {!!cap && fits(cap) && <Meter value={100 - (100 * used) / Number(cap)} label="Còn lại hôm nay" />}
        <div className="l-card">
          <ToggleRow title="Giới hạn riêng từng tài khoản" subtitle="Các phiên cùng một tài khoản dùng chung số lượt" checked={each} onCheckedChange={split} />
          {each && people.map((a) => {
            const key = accountKey(a);
            const name = accounts.filter((x) => available(x) && accountKey(x) === key).map((x) => accountName(keyOf(x))).join(', ');
            return <Row key={key} leading={logo(a, 18)} title={name} subtitle={(a.email ? a.email + ', ' : '') + 'hôm nay ' + usedBy(a) + ' lượt'}
              trailing={<input className="l-input wk-count" type="number" min={1} max={most} aria-label={'Giới hạn ' + name} placeholder="Tự do" value={caps[key] || ''} onChange={(e) => setCaps({ ...caps, [key]: e.target.value })} />} />;
          })}
        </div>
      </div>
    </Pop>
  );
}
