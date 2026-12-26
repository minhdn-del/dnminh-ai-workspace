import type { ComponentProps, CSSProperties, KeyboardEvent, ReactNode } from 'react';
import { cx } from './cx';
import { nextIndex } from './listNavigation';

export interface SegmentedOption<T extends string> {
  value: T;
  label: ReactNode;
  disabled?: boolean;
}

export interface SegmentedProps<T extends string>
  extends Omit<ComponentProps<'div'>, 'role' | 'children'> {
  label: string;
  options: readonly SegmentedOption<T>[];
  value: T;
  onValueChange: (value: T) => void;
  /** Items only as wide as the longest label, for toolbars and narrow panels. */
  compact?: boolean;
}

export function Segmented<T extends string>({
  label,
  options,
  value,
  onValueChange,
  compact = false,
  className,
  style,
  ...rest
}: SegmentedProps<T>) {
  const selected = options.findIndex((option) => option.value === value);
  // With nothing usable selected the group still needs one entry point for Tab.
  const tabStop = selected >= 0 && !options[selected].disabled
    ? selected
    : options.findIndex((option) => !option.disabled);

  const move = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const next = nextIndex(
      event.key, index, options.length, 'both', (at) => options[at].disabled === true,
    );
    if (next === null) return;
    event.preventDefault();
    event.currentTarget.parentElement
      ?.querySelectorAll<HTMLButtonElement>('[role="radio"]')[next]
      ?.focus();
    if (options[next].value !== value) onValueChange(options[next].value);
  };

  return (
    <div
      {...rest}
      role="radiogroup"
      aria-label={label}
      className={cx('l-segmented', compact && 'l-segmented--compact', className)}
      style={{ ...style, '--l-count': options.length, '--l-index': Math.max(selected, 0) } as CSSProperties}
    >
      {selected >= 0 && <span aria-hidden="true" className="l-segmented__marker" />}
      {options.map((option, index) => (
        <button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={index === selected}
          tabIndex={index === tabStop ? 0 : -1}
          disabled={option.disabled}
          className="l-segmented__item"
          onClick={() => {
            if (index !== selected) onValueChange(option.value);
          }}
          onKeyDown={(event) => move(event, index)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}
