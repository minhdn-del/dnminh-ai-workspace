import type { ComponentProps, ReactNode } from 'react';
import clsx from 'clsx';

export interface CardProps extends Omit<ComponentProps<'div'>, 'title'> {
  title?: ReactNode;
  subtitle?: ReactNode;
  /** Shown at the end of the heading. */
  action?: ReactNode;
  /** Inner spacing for free content. Leave it off when the card holds `Row`s. */
  padded?: boolean;
}

export function Card({
  title,
  subtitle,
  action,
  padded = false,
  className,
  children,
  ...rest
}: CardProps) {
  return (
    <div {...rest} className={clsx('l-card', padded && 'l-card--padded', className)}>
      {(title || action) && (
        <div className="l-card__head">
          <div className="l-card__heading">
            {title && <div className="l-card__title">{title}</div>}
            {subtitle && <div className="l-card__subtitle">{subtitle}</div>}
          </div>
          {action}
        </div>
      )}
      {children}
    </div>
  );
}
