import { useState } from 'react';
import { UserRound } from 'lucide-react';
import { Meter, Row, Segmented, StepSlider } from '../../ui';
import { available, keyOf, nameOf, patch, slotLabel, useBoard, type Identity, type Session } from './hub';
import { remaining } from './coordination';
import { shortLeft } from './workspace';
import { logo, state } from './identity';

const efforts: Record<string, [string, string]> = {
  '': ['Mặc định', 'Để mô hình tự quyết'],
  none: ['Tắt', 'Trả lời thẳng, không suy luận'],
  minimal: ['Tối thiểu', 'Trả lời gần như ngay'],
  low: ['Thấp', 'Nhanh, cho việc quen tay'],
  medium: ['Vừa', 'Cân bằng giữa nhanh và kỹ'],
  high: ['Cao', 'Nghĩ kỹ, hợp việc khó'],
  xhigh: ['Rất cao', 'Nghĩ lâu, tốn hạn mức hơn'],
  max: ['Tối đa', 'Kỹ nhất và chậm nhất'],
};
export const effortLabel = (value: string) => efforts[value]?.[0] || value;
const claudeModels = ['opus', 'sonnet', 'haiku', 'fable'].map((id) => ({
  id,
  label: 'Claude ' + id[0].toUpperCase() + id.slice(1),
  efforts: id === 'haiku' ? [] : id === 'sonnet' ? ['low', 'medium', 'high'] : ['low', 'medium', 'high', 'xhigh', 'max'],
  tiers: ['opus', 'fable'].includes(id) ? ['fast'] : [],
}));
const speedName = (tier: string) => (tier === 'fast' || tier === 'priority' ? 'Nhanh' : tier);

/** What this session can be set to, given its account and the model already chosen. */
export function modelChoices(s: Session, a: Identity) {
  const claude = a.kind === 'claude';
  const models: NonNullable<Identity['models']> = claude ? claudeModels : a.models || [];
  const model = s.model ? models.find((m) => m.id === s.model) : models.find((m) => m.base);
  return {
    models,
    model,
    label: s.model ? model?.label || s.model : 'Tự chọn mô hình',
    efforts: model?.efforts || (claude ? ['low', 'medium', 'high', 'xhigh', 'max'] : []),
    speeds: [...new Set(model?.tiers?.filter((t) => t && t !== 'default' && (t !== 'fast' || !model.tiers?.includes('priority'))) || [])],
  };
}

export function EffortSlider({ s, a, disabled }: { s: Session; a: Identity; disabled?: boolean }) {
  const { efforts: offered } = modelChoices(s, a);
  if (!offered.length) return <p className="dn-hint">Mô hình này tự quyết mức suy luận.</p>;
  const steps = ['', ...offered].map((value) => ({ value, label: effortLabel(value), hint: efforts[value]?.[1] }));
  return <StepSlider label="Mức suy luận" steps={steps} value={s.effort} disabled={disabled} onValueChange={(effort) => patch(s.id, { effort }, true)} />;
}

export function SpeedPicker({ s, a }: { s: Session; a: Identity }) {
  const { speeds } = modelChoices(s, a);
  const value = s.speed || '';
  const hint = !value ? (speeds.length ? 'Theo thiết lập của công cụ' : 'Mô hình này chưa có chế độ nhanh')
    : value === 'default' ? 'Tốc độ bình thường' : 'Nhanh hơn nhưng tốn hạn mức hơn';
  return (
    <div className="dn-speed">
      <span>Tốc độ</span>
      <Segmented compact label="Tốc độ" value={value}
        options={[{ value: '', label: 'Tự động' }, { value: 'default', label: 'Vừa' }, ...speeds.map((tier) => ({ value: tier, label: speedName(tier) }))]}
        onValueChange={(speed) => {
          if (speeds.includes(speed) && !window.confirm('Tốc độ này có thể tính phí thêm hoặc sử dụng hạn mức nhanh hơn. Bật cho phiên hiện tại?')) return;
          patch(s.id, { speed }, true);
        }} />
      <small data-warn={speeds.includes(value) || undefined}>{hint}</small>
    </div>
  );
}

/** The account, the model, how long it thinks and how fast it answers, in one place. */
export function ModelMenu({ s, a, manage }: { s: Session; a: Identity; manage: () => void }) {
  const { accounts } = useBoard();
  const { models, model } = modelChoices(s, a);
  const [query, find] = useState('');
  const [custom, type] = useState(s.model && !model ? s.model : '');
  const [typing, open] = useState(!!s.model && !model);
  const claude = a.kind === 'claude';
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
            <Row key={keyOf(b)} leading={logo(b, 18)} title={[nameOf(b.kind), slotLabel(b)].filter(Boolean).join(' ')} current={keyOf(b) === s.key}
              subtitle={left === null ? state(b) : <span className="dn-left"><Meter value={left} label="Hạn mức còn lại" /><span>còn {left}%</span></span>}
              onPick={() => { if (keyOf(b) !== s.key) patch(s.id, { key: keyOf(b) }, true); }} />
          );
        })}
        <Row leading={<UserRound size={16} />} title="Quản lý tài khoản" onPick={manage} />
      </section>
      <section>
        <h3>Mô hình</h3>
        {a.kind === 'agy' ? <p className="dn-hint">Antigravity tự chọn mô hình theo thiết lập trong app của nó.</p> : <>
          {models.length > 8 && <input className="l-input" value={query} placeholder="Tìm mô hình" aria-label="Tìm mô hình" onChange={(e) => find(e.target.value)} />}
          <div className="dn-models">
            <Row title="Theo tài khoản" subtitle={models.find((m) => m.base)?.label || 'Để tài khoản tự chọn'} current={!s.model && !typing} onPick={() => pick('')} />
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
      </section>
      {a.kind !== 'agy' && <footer>
        <EffortSlider s={s} a={a} />
        <SpeedPicker s={s} a={a} />
      </footer>}
    </div>
  );
}
