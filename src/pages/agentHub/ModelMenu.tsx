import { useState } from 'react';
import { UserRound } from 'lucide-react';
import { Meter, Row, Segmented, StepSlider } from '../../ui';
import { available, keyOf, nameOf, patch, slotLabel, useBoard, type Identity, type Session } from './hub';
import { remaining } from './coordination';
import { shortLeft } from './workspace';
import { logo, state } from './identity';
import { modelChoices, speedOf } from './modelChoices';

const efforts: Record<string, [string, string]> = {
  '': ['Mặc định', 'Để mô hình tự quyết'],
  none: ['Tắt', 'Trả lời thẳng, không suy luận'],
  minimal: ['Tối thiểu', 'Trả lời gần như ngay'],
  low: ['Thấp', 'Nhanh, cho việc quen tay'],
  medium: ['Vừa', 'Cân bằng giữa nhanh và kỹ'],
  high: ['Cao', 'Nghĩ kỹ, hợp việc khó'],
  xhigh: ['Rất cao', 'Nghĩ lâu, tốn hạn mức hơn'],
  max: ['Tối đa', 'Kỹ nhất và chậm nhất'],
  ultra: ['Cực cao', ''],
  persistent: ['Bền bỉ', ''],
};
export const effortLabel = (value: string) => efforts[value]?.[0] || value;
const speedName = (tier: string) => (tier === 'fast' || tier === 'priority' ? 'Nhanh' : tier);

export { modelChoices };

export function EffortSlider({ s, a, disabled }: { s: Session; a: Identity; disabled?: boolean }) {
  const { efforts: offered } = modelChoices(s, a);
  if (!offered.length) return <p className="dn-hint">Mô hình này tự quyết mức suy luận.</p>;
  const steps = ['', ...offered].map((value) => ({ value, label: effortLabel(value), hint: efforts[value]?.[1] || undefined }));
  return <StepSlider label="Mức suy luận" steps={steps} value={s.effort} disabled={disabled} onValueChange={(effort) => patch(s.id, { effort }, true)} />;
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
        onValueChange={(speed) => patch(s.id, { speed }, true)} />
      <small data-warn={speeds.includes(value) || undefined}>{hint}</small>
    </div>
  );
}

/** The account, the model, how long it thinks and how fast it answers, in one place. */
export function ModelMenu({ s, a, running, manage }: { s: Session; a: Identity;
  /** The AI is working: its account stays, a new model counts from the next message. */
  running?: boolean; manage: () => void }) {
  const { accounts } = useBoard();
  const { models, model, base } = modelChoices(s, a);
  const [query, find] = useState('');
  const [custom, type] = useState(s.model && !model ? s.model : '');
  const [typing, open] = useState(!!s.model && !model);
  const claude = a.kind === 'claude', agy = a.kind === 'agy';
  const pick = (id: string) => { open(false); patch(s.id, { model: id, effort: '', speed: '' }, true); };
  const usable = accounts.filter((b) => available(b) || keyOf(b) === s.key);
  const shown = models.filter((m) => (m.id + ' ' + m.label).toLowerCase().includes(query.trim().toLowerCase()));
  return (
    <div className="dn-model">
      <section>
        <h3>Tài khoản</h3>
        {usable.map((b) => {
          const left = shortLeft(b) ?? remaining(b);
          return (
            <Row key={keyOf(b)} leading={logo(b, 18)} title={[nameOf(b.kind), slotLabel(b)].filter(Boolean).join(' ')} current={keyOf(b) === s.key} disabled={running && keyOf(b) !== s.key}
              subtitle={left === null ? state(b) : <span className="dn-left"><Meter value={left} label="Hạn mức còn lại" /><span>còn {left}%</span></span>}
              onPick={() => { if (keyOf(b) !== s.key) patch(s.id, { key: keyOf(b) }, true); }} />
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
            if (/^[a-z0-9][\w.:[\]-]{1,99}$/i.test(id)) patch(s.id, { model: id, effort: '', speed: '' }, true);
          }}>
            <input className="l-input" autoFocus value={custom} placeholder="Mã mô hình, rồi Enter" aria-label="Mã mô hình" onChange={(e) => type(e.target.value)} />
          </form>}
        </>}
        {running && <p className="dn-hint">AI đang làm: mô hình và mức suy luận mới áp dụng từ lượt kế tiếp, tài khoản đổi được khi lượt này xong.</p>}
      </section>
      {(!agy || !!s.model) && <footer>
        <EffortSlider s={s} a={a} />
        {!agy && <SpeedPicker s={s} a={a} />}
      </footer>}
    </div>
  );
}
