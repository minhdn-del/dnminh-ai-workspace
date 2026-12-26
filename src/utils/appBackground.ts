import type { CSSProperties } from 'react';

/** Offered to everyone, in this order. `default` is the backdrop of the theme itself. */
export const BUILT_IN_BACKGROUNDS = ['black', 'default', 'silk', 'forest', 'sea'] as const;
/** Pastel backdrops of earlier versions: kept for whoever still uses one, no longer offered. */
export const FORMER_BACKGROUNDS = ['mist', 'dusk', 'sand'] as const;
export const BACKGROUND_PRESETS = [...BUILT_IN_BACKGROUNDS, ...FORMER_BACKGROUNDS, 'custom'] as const;
export type BackgroundPreset = typeof BACKGROUND_PRESETS[number];
export type BackgroundPosition = 'center' | 'top' | 'bottom';
export interface AppBackgroundSettings {
  preset: BackgroundPreset;
  strength: number;
  blur: number;
  position: BackgroundPosition;
}
export const DEFAULT_APP_BACKGROUND: AppBackgroundSettings = {
  preset: 'default', strength: 55, blur: 0, position: 'center',
};
const GRADIENTS: Record<Exclude<BackgroundPreset, 'custom' | 'default'>, string> = {
  black: 'linear-gradient(#000, #000)',
  silk: 'linear-gradient(130deg, #2a2150, #8b3f7f 60%, #c8705c)',
  forest: 'linear-gradient(160deg, #294238, #101a16)',
  sea: 'linear-gradient(160deg, #1f3a5c, #0e1622)',
  mist: 'radial-gradient(ellipse at 10% 5%, #86c5dc, transparent 65%), linear-gradient(130deg, #dfeaf5, #9bafe5 65%, #d0d9ed)',
  dusk: 'radial-gradient(ellipse at 15% 10%, #edc2da, transparent 60%), linear-gradient(140deg, #bdb4e5, #8c88c4 60%, #4b688b)',
  sand: 'radial-gradient(ellipse at 85% 5%, #fae5b5, transparent 60%), linear-gradient(130deg, #ecdbcb, #d4ac8c 65%, #a98c87)',
};
/** What a preset looks like on its own, for the picker. */
export const presetPaint = (preset: Exclude<BackgroundPreset, 'custom'>) =>
  preset === 'default' ? 'linear-gradient(160deg, #24262d, #111217)' : GRADIENTS[preset];
/** Dark on purpose, so it needs no veil on the dark theme and a thick one on the light theme. */
const DEEP: readonly BackgroundPreset[] = ['black', 'silk', 'forest', 'sea'];
export const isDeepBackground = (preset: BackgroundPreset): boolean => DEEP.includes(preset);

const clamp = (value: unknown, fallback: number, max: number) =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(max, Math.max(0, value)) : fallback;

export function normalizeAppBackground(value: Partial<AppBackgroundSettings> = {}): AppBackgroundSettings {
  return {
    preset: BACKGROUND_PRESETS.includes(value.preset as BackgroundPreset) ? value.preset! : 'default',
    strength: clamp(value.strength, 55, 100),
    blur: clamp(value.blur, 0, 20),
    position: value.position === 'top' || value.position === 'bottom' ? value.position : 'center',
  };
}

export function appBackgroundStyle(settings: AppBackgroundSettings, imageUrl: string | null): CSSProperties {
  const backgroundImage = settings.preset === 'custom'
    ? imageUrl ? `url("${imageUrl}")` : 'none'
    : settings.preset === 'default' ? 'none' : GRADIENTS[settings.preset];
  return {
    backgroundImage,
    opacity: settings.strength / 100,
    filter: `blur(${settings.blur}px)`,
    backgroundPosition: `center ${settings.position}`,
  };
}
