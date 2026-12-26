import type { ReactNode } from 'react';
import { cx } from './cx';

export interface FieldProps {
  label: string;
  hint?: ReactNode;
  className?: string;
  children: ReactNode;
}

/** A named input. Give native inputs inside it the class `l-input`. */
export function Field({ label, hint, className, children }: FieldProps) {
  return (
    <label className={cx('l-field', className)}>
      <span>{label}</span>
      {children}
      {hint && <small>{hint}</small>}
    </label>
  );
}
