import { useState } from 'react';
import { UserRound } from 'lucide-react';
import { Meter, Row, Segmented, StepSlider } from '../../ui';
import { available, called, chooseAccount, keyOf, patch, useBoard, type Identity, type Session } from './hub';
import { usedOf } from './quota';
import { remaining } from './coordination';
import { shortLeft } from './workspace';
import { logo, state } from './identity';
import { effortName as effortLabel, efforts, modelChoices, speedOf } from './modelChoices';

const speedName = (tier: string) => (tier === 'fast' || tier === 'priority' ? 'Nhanh' : tier);

export { effortLabel, modelChoices };

/** Sets what the session runs with, or, when it is about to go to another AI, what it will run with there. */
function choose(s: Session, change: { model?: string; effort?: string; speed?: string }) {
  if (!s.moving) return patch(s.id, change, true);
  const { model = s.moving.model, effort = s.moving.effort } = change;
  patch(s.id, { moving: { ...s.moving, model, effort } });
}

export function EffortSlider({ s, a, disabled }: { s: Session; a: Identity; disabled?: boolean }) {
  const { efforts: offered } = modelChoices(s, a);
  if (!offered.length) return <p className="dn-hint">Mô hình này tự quyết mức suy luận.</p>;
  const steps = ['', ...offered].map((value) => ({ value, label: effortLabel(value), hint: efforts[value]?.[1] || undefined }));
  return <StepSlider label="Mức suy luận" steps={steps} value={s.effort} disabled={disabled} onValueChange={(effort) => choose(s, { effort })} />;
}

export function SpeedPicker({ s, a }: { s: Session; a: Identity }) {
  const { speeds } = modelChoices(s, a);
  const value = speedOf(s, a);
  const hint = !value ? (speeds.length ? 'Theo thiết lập của công cụ' : 'Mô hình này chưa có chế độ nhanh')
    : value === 'default' ? 'Tốc độ bình thường' : 'Nhanh hơn nhưng tốn hạn mức hơn';
  return (
    <div className="dn-speed">
      <span>Tốc độ</span>
      <Segmented compact label="Tốc độ" value={value}
        options={[{ value: '', label: 'Tự động' }, { value: 'default', label: 'Vừa' }, ...speeds.map((tier) => ({ value: tier, label: speedName(tier) }))]}
        onValueChange={(speed) => choose(s, { speed })} />
      <small data-warn={speeds.includes(value) || undefined}>{hint}</small>
    </div>
  );
}

/** The account, the model, how long it thinks and how fast it answers, in one place. */
export function ModelMenu({ s: now, a: mine, running, manage }: { s: Session; a: Identity;
  /** The AI is working: another account takes over after its step, a new model counts from the next message. */
  running?: boolean; manage: () => void }) {
  const { accounts } = useBoard();
  // A session about to move is set up for where it goes.
  const next = now.moving && accounts.find((b) => keyOf(b) === now.moving!.key);
  const s = next ? { ...now, key: now.moving!.key, model: now.moving!.model, effort: now.moving!.effort, speed: '' } : now, a = next || mine;
  const { models, model, base } = modelChoices(s, a);
  const [query, find] = useState('');
  const [custom, type] = useState(s.model && !model ? s.model : '');
  const [typing, open] = useState(!!s.model && !model);
  const claude = a.kind === 'claude', agy = a.kind === 'agy';
  const pick = (id: string) => { open(false); choose(s, { model: id, effort: '', speed: '' }); };
  const usable = accounts.filter((b) => available(b) || keyOf(b) === s.key);
  // What to type for the same move: the account by its name, the model and the effort only when wanted.
  const other = usable.find((b) => keyOf(b) !== s.key), example = other ? called(other) + (other.kind === 'claude' ? ' Opus mức cao' : '') : 'Claude Opus mức cao';
  const shown = models.filter((m) => (m.id + ' ' + m.label).toLowerCase().includes(query.trim().toLowerCase()));
  return (
    <div className="dn-model">
      <section>
        <h3>Tài khoản</h3>
        {usable.map((b) => {
          const left = shortLeft(b) ?? remaining(b);
          return (
            <Row key={keyOf(b)} leading={logo(b, 18)} title={called(b)} current={keyOf(b) === s.key}
              subtitle={left === null ? state(b) : <span className="dn-left"><Meter value={usedOf(left)} label="Hạn mức đã dùng" /><span>đã dùng {usedOf(left)}%</span></span>}
              onPick={() => { if (keyOf(b) !== s.key) void chooseAccount(s.id, keyOf(b)); }} />
          );
        })}
        <Row leading={<UserRound size={16} />} title="Quản lý tài khoản" onPick={manage} />
      </section>
      <section>
        <h3>Mô hình</h3>
        {agy && !models.length ? <p className="dn-hint">Chưa đọc được danh sách mô hình của Antigravity. Phiên vẫn chạy bằng mô hình đang chọn trong app đó. Bấm Làm mới ở trang tài khoản để đọc lại.</p> : <>
          {models.length > 8 && <input className="l-input" value={query} placeholder="Tìm mô hình" aria-label="Tìm mô hình" onChange={(e) => find(e.target.value)} />}
          <div className="dn-models">
            <Row title="Theo tài khoản" subtitle={agy ? 'Mô hình đang chọn trong Antigravity' : base?.label || 'Để tài khoản tự chọn'} current={!s.model && !typing} onPick={() => pick('')} />
            {shown.map((m) => <Row key={m.id} title={m.label || m.id} subtitle={m.label && m.label !== m.id ? m.id : undefined} current={!typing && s.model === m.id} onPick={() => pick(m.id)} />)}
            {claude && <Row title="Gõ mã khác" current={typing} onPick={() => open(true)} />}
          </div>
          {typing && <form className="dn-custom" onSubmit={(e) => {
            e.preventDefault();
            const id = custom.trim();
            if (/^[a-z0-9][\w.:[\]-]{1,99}$/i.test(id)) choose(s, { model: id, effort: '', speed: '' });
          }}>
            <input className="l-input" autoFocus value={custom} placeholder="Mã mô hình, rồi Enter" aria-label="Mã mô hình" onChange={(e) => type(e.target.value)} />
          </form>}
        </>}
        <p className="dn-hint">{!running ? 'Nhắn “chuyển sang ' + example + '” cũng đổi được. Thêm “làm tiếp” để AI mới làm luôn.'
          : next ? 'AI đang làm xong bước dở thì phiên sang đây và làm tiếp.'
          : 'AI đang làm: chọn tài khoản khác thì nó xong bước dở rồi bàn giao. Mô hình mới của tài khoản này tính từ lượt kế tiếp.'}</p>
      </section>
      {(!agy || !!s.model) && <footer>
        <EffortSlider s={s} a={a} />
        {!agy && !next && <SpeedPicker s={s} a={a} />}
      </footer>}
    </div>
  );
}
