import { useSyncExternalStore, type ComponentProps } from 'react';
import clsx from 'clsx';

function subscribeToVisibility(notify: () => void): () => void {
  document.addEventListener('visibilitychange', notify);
  return () => document.removeEventListener('visibilitychange', notify);
}

export interface SilkStripProps extends Omit<ComponentProps<'div'>, 'role' | 'children'> {
  /** False leaves a still hairline of the same height, so nothing moves around it. */
  active: boolean;
  label: string;
}

export function SilkStrip({ active, label, className, ...rest }: SilkStripProps) {
  const hidden = useSyncExternalStore(subscribeToVisibility, () => document.hidden, () => false);
  if (!active) {
    return <div {...rest} aria-hidden="true" className={clsx('l-silk', 'l-silk--idle', className)} />;
  }
  return (
    <div
      {...rest}
      role="img"
      aria-label={label}
      data-paused={hidden || undefined}
      className={clsx('l-silk', className)}
    >
      <span className="l-silk__flow" />
    </div>
  );
}
