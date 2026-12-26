import { foldText } from './commandSearch.ts';

export type NavigationAxis = 'horizontal' | 'vertical' | 'both';

function arrowStep(key: string, axis: NavigationAxis): -1 | 0 | 1 {
  if (axis !== 'vertical') {
    if (key === 'ArrowLeft') return -1;
    if (key === 'ArrowRight') return 1;
  }
  if (axis !== 'horizontal') {
    if (key === 'ArrowUp') return -1;
    if (key === 'ArrowDown') return 1;
  }
  return 0;
}

/**
 * Index an arrow, Home or End key moves to, wrapping at both ends and skipping
 * disabled entries. Null means the key is not ours and must keep its default.
 * `current` may be -1 when nothing is selected yet.
 */
export function nextIndex(
  key: string,
  current: number,
  count: number,
  axis: NavigationAxis,
  isDisabled: (index: number) => boolean = () => false,
): number | null {
  const enabled: number[] = [];
  for (let index = 0; index < count; index += 1) {
    if (!isDisabled(index)) enabled.push(index);
  }
  if (enabled.length === 0) return null;

  const first = enabled[0];
  const last = enabled[enabled.length - 1];
  if (key === 'Home') return first;
  if (key === 'End') return last;

  const step = arrowStep(key, axis);
  if (step === 0) return null;
  if (step > 0) return enabled.find((index) => index > current) ?? first;
  const before = enabled.filter((index) => index < current);
  return before.length > 0 ? before[before.length - 1] : last;
}

/**
 * Index of the label the typed text points to. A single letter, also when repeated,
 * steps through the labels that start with it; more letters look for the whole text.
 */
export function typedIndex(
  typed: string,
  current: number,
  labels: readonly string[],
  isDisabled: (index: number) => boolean = () => false,
): number | null {
  const text = foldText(typed);
  if (!text.trim()) return null;
  const repeats = [...text].every((letter) => letter === text[0]);
  const wanted = repeats ? text[0] : text;
  const start = repeats ? current + 1 : Math.max(current, 0);
  for (let step = 0; step < labels.length; step += 1) {
    const index = (start + step) % labels.length;
    if (!isDisabled(index) && foldText(labels[index]).startsWith(wanted)) return index;
  }
  return null;
}
