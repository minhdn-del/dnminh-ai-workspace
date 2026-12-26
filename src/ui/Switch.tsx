import type { ComponentProps } from 'react';
import clsx from 'clsx';

export interface SwitchProps
  extends Omit<ComponentProps<'button'>, 'type' | 'role' | 'onClick' | 'children'> {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  label: string;
}

export function Switch({ checked, onCheckedChange, label, className, ...rest }: SwitchProps) {
  return (
    <button
      {...rest}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className={clsx('l-switch', className)}
      onClick={() => onCheckedChange(!checked)}
    />
  );
}
