import type { ComponentProps, CSSProperties, KeyboardEvent, ReactNode } from 'react';
import clsx from 'clsx';
import { nextIndex } from './listNavigation';

export interface RailItem<T extends string> {
  id: T;
  label: string;
  icon: ReactNode;
  /** Shows the warning dot and says why, for example what is waiting for an answer. */
  attention?: string;
}

export interface RailProps<T extends string> extends Omit<ComponentProps<'nav'>, 'children'> {
  label: string;
  items: readonly RailItem<T>[];
  /** Pinned to the bottom, apart from the main entries. */
  footerItems?: readonly RailItem<T>[];
  value: T;
  onValueChange: (id: T) => void;
  brand?: ReactNode;
}

export function Rail<T extends string>({
  label,
  items,
  footerItems = [],
  value,
  onValueChange,
  brand,
  className,
  ...rest
}: RailProps<T>) {
  const selected = items.findIndex((item) => item.id === value);
  const count = items.length + footerItems.length;

  const moveFocus = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const next = nextIndex(event.key, index, count, 'vertical');
    if (next === null) return;
    event.preventDefault();
    event.currentTarget.closest('nav')
      ?.querySelectorAll<HTMLButtonElement>('.l-rail__item')[next]
      ?.focus();
  };

  const renderItem = (item: RailItem<T>, index: number) => (
    <button
      key={item.id}
      type="button"
      className="l-rail__item"
      aria-current={item.id === value ? 'page' : undefined}
      title={item.attention}
      onClick={() => onValueChange(item.id)}
      onKeyDown={(event) => moveFocus(event, index)}
    >
      {item.icon}
      <span>{item.label}</span>
      {item.attention && <span aria-hidden="true" className="l-rail__dot" />}
    </button>
  );

  return (
    <nav {...rest} aria-label={label} className={clsx('l-rail', className)}>
      {brand && <div className="l-rail__brand">{brand}</div>}
      <div className="l-rail__items">
        <span
          aria-hidden="true"
          className="l-rail__marker"
          data-visible={selected >= 0}
          style={{ '--l-index': Math.max(selected, 0) } as CSSProperties}
        />
        {items.map(renderItem)}
      </div>
      {footerItems.length > 0 && (
        <div className="l-rail__footer">
          {footerItems.map((item, index) => renderItem(item, items.length + index))}
        </div>
      )}
    </nav>
  );
}
