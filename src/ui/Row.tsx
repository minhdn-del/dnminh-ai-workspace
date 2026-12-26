import type { HTMLAttributes, ReactNode } from 'react';
import { cx } from './cx';

export interface RowProps extends Omit<HTMLAttributes<HTMLElement>, 'title'> {
  title: ReactNode;
  subtitle?: ReactNode;
  /** Colour of the subtitle. It only reinforces what the subtitle already says. */
  tone?: 'muted' | 'active' | 'attention';
  /** Short avatar text or icon. Decorative, so hidden from screen readers. */
  leading?: ReactNode;
  /** Controls or a value at the end. Must not hold controls when `onPick` is set. */
  trailing?: ReactNode;
  /** Makes the whole row one button, for lists you choose from. */
  onPick?: () => void;
  current?: boolean;
  /** Only for a row with `onPick`. */
  disabled?: boolean;
}

export function Row({
  title,
  subtitle,
  tone = 'muted',
  leading,
  trailing,
  onPick,
  current = false,
  disabled,
  className,
  children,
  ...rest
}: RowProps) {
  const content = (
    <>
      {leading && <span aria-hidden="true" className="l-row__leading">{leading}</span>}
      <span className="l-row__main">
        <span className="l-row__title">{title}</span>
        {subtitle && <span className="l-row__subtitle" data-tone={tone}>{subtitle}</span>}
        {children}
      </span>
      {trailing}
    </>
  );

  if (onPick) {
    return (
      <button
        {...rest}
        type="button"
        disabled={disabled}
        aria-current={current || undefined}
        className={cx('l-row', 'l-row--pick', className)}
        onClick={onPick}
      >
        {content}
      </button>
    );
  }
  return (
    <div
      {...rest}
      aria-current={current || undefined}
      className={cx('l-row', 'l-row--plain', className)}
    >
      {content}
    </div>
  );
}
