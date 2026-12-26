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
