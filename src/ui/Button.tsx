import type { ComponentProps } from 'react';
import clsx from 'clsx';

export interface ButtonProps extends ComponentProps<'button'> {
  variant?: 'primary' | 'soft' | 'quiet' | 'danger';
  /** Square button holding one icon. Give it an `aria-label`. */
  iconOnly?: boolean;
}

export function Button({
  variant = 'soft',
  iconOnly = false,
  type = 'button',
  className,
  ...rest
}: ButtonProps) {
  return (
    <button
      {...rest}
      type={type}
      className={clsx('l-button', `l-button--${variant}`, iconOnly && 'l-button--icon', className)}
    />
  );
}
