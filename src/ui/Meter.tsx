import type { ComponentProps } from 'react';
import clsx from 'clsx';
import { clampPercent } from './percent';

export interface MeterProps extends Omit<ComponentProps<'div'>, 'role' | 'children'> {
  /** 0 to 100; anything outside is clamped. */
  value: number;
  label: string;
  /** What screen readers say instead of the bare number. */
  valueText?: string;
}

export function Meter({ value, label, valueText, className, ...rest }: MeterProps) {
  const percent = clampPercent(value);
  return (
    <div
      {...rest}
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent}
      aria-valuetext={valueText}
      className={clsx('l-meter', className)}
    >
      <span className="l-meter__fill" style={{ width: `${percent}%` }} />
    </div>
  );
}
