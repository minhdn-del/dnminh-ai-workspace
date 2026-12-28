import type { Identity, Session } from './hub';

type Model = NonNullable<Identity['models']>[number];

const claudeEfforts = ['low', 'medium', 'high', 'xhigh', 'max'];
const capital = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

/**
 * Used only when Claude Code could not be asked. It names no version, because
 * the version changes with every Claude Code update, and it offers the fast mode
 * only where every release so far has had one.
 */
export const claudeFallback: Model[] = ['opus', 'sonnet', 'haiku', 'fable'].map((id) => ({
  id,
  label: 'Claude ' + capital(id),
  efforts: claudeEfforts,
  tiers: id === 'fable' ? ['fast'] : [],
}));

/** "claude-opus-5-6" reads "Claude Opus 5.6". A name of another shape is shown as Claude Code gave it. */
export function claudeModelName(m: { id: string; label?: string; resolved?: string }): string {
  const hit = /^claude-([a-z]+)-(\d{1,2})(?:-(\d{1,2}))?(?:-\d{6,8})?(\[[^\]]+\])?$/.exec(m.resolved || '');
  if (hit) return `Claude ${capital(hit[1])} ${hit[2]}${hit[3] ? '.' + hit[3] : ''}${hit[4] ? ' ' + hit[4] : ''}`;
  if (m.id === 'default') return '';
  return /^[a-z]+$/i.test(m.label || '') ? 'Claude ' + capital(m.label!) : m.label || m.id;
}

/** The models of an account: Claude Code's own list when it answered, the fallback otherwise. */
export function modelsOf(a: Pick<Identity, 'kind' | 'models'>): Model[] {
  if (a.kind !== 'claude') return a.models || [];
  const asked = (a.models || []).filter((m) => m && typeof m.id === 'string' && m.id);
  if (!asked.length) return claudeFallback;
  return asked.map((m) => ({
    ...m,
    label: claudeModelName(m),
    efforts: Array.isArray(m.efforts) ? m.efforts : [],
    tiers: Array.isArray(m.tiers) ? m.tiers : [],
  }));
}

/** What this session can be set to, given its account and the model already chosen. */
export function modelChoices(s: Pick<Session, 'model'>, a: Pick<Identity, 'kind' | 'models'>) {
  const claude = a.kind === 'claude';
  const all = modelsOf(a);
  const base = all.find((m) => m.base);
  // Claude Code lists "the account's own choice" as a model of its own. Here it is the first row, not a second one.
  const models = claude ? all.filter((m) => m.id !== 'default') : all;
  const model = s.model ? models.find((m) => m.id === s.model) : base;
  return {
    models,
    model,
    base,
    label: s.model ? model?.label || s.model : 'Tự chọn mô hình',
    efforts: model?.efforts || (claude ? claudeEfforts : []),
    speeds: [...new Set(model?.tiers?.filter((t) => t && t !== 'default' && (t !== 'fast' || !model.tiers?.includes('priority'))) || [])],
  };
}

/**
 * The speed a session really has. A fast mode saved earlier is dropped once the
 * model no longer offers it, so it is neither shown nor sent to Claude Code.
 */
export function speedOf(s: Pick<Session, 'model' | 'speed'>, a: Pick<Identity, 'kind' | 'models'>): string {
  const speed = s.speed || '';
  if (!speed || speed === 'default' || a.kind !== 'claude') return speed;
  return modelChoices(s, a).speeds.includes(speed) ? speed : '';
}

/** How each effort is named on screen, and what it is good for. */
export const efforts: Record<string, [string, string]> = {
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
export const effortName = (value: string) => efforts[value]?.[0] || value;
