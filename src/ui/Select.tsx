import { useRef, useState, type ComponentProps, type KeyboardEvent, type ReactNode } from 'react';
import { ChevronDown } from 'lucide-react';
import { foldText } from './commandSearch';
import { cx } from './cx';
import { nextIndex } from './listNavigation';
import { Popover } from './Popover';

export interface SelectOption<T extends string> {
  value: T;
  label: string;
  /** A second line that explains the choice. */
  hint?: ReactNode;
  disabled?: boolean;
}

export interface SelectProps<T extends string>
  extends Omit<ComponentProps<'button'>, 'type' | 'role' | 'value' | 'children' | 'onClick'> {
  label: string;
  options: readonly SelectOption<T>[];
  value: T;
  onValueChange: (value: T) => void;
  /** Shown while no option matches the value. */
  placeholder?: string;
}

/** A list of choices drawn by the app. Arrow keys, Home, End and the first letters all work. */
export function Select<T extends string>({
  label,
  options,
  value,
  onValueChange,
  placeholder = '',
  className,
  onKeyDown,
  ...rest
}: SelectProps<T>) {
  const [open, setOpen] = useState(false);
  const [width, setWidth] = useState(0);
  const button = useRef<HTMLButtonElement>(null);
  const typed = useRef({ text: '', at: 0 });
  const selected = options.findIndex((option) => option.value === value);
  const first = selected >= 0 ? selected : options.findIndex((option) => !option.disabled);

  const show = () => {
    setWidth(button.current?.offsetWidth ?? 0);
    setOpen(true);
  };
  const choose = (option: SelectOption<T>) => {
    setOpen(false);
    if (option.value !== value) onValueChange(option.value);
  };
  /** Letters typed quickly after one another are one word. */
  const search = (key: string, from: number) => {
    const now = Date.now();
    typed.current = { text: (now - typed.current.at < 700 ? typed.current.text : '') + foldText(key), at: now };
    const start = typed.current.text.length > 1 ? from : from + 1;
    for (let step = 0; step < options.length; step += 1) {
      const index = (start + step + options.length) % options.length;
      if (!options[index].disabled && foldText(options[index].label).startsWith(typed.current.text)) return index;
    }
    return null;
  };
  const move = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const next = nextIndex(event.key, index, options.length, 'vertical', (at) => options[at].disabled === true)
      ?? (event.key.length === 1 && event.key !== ' ' ? search(event.key, index) : null);
    if (next === null) return;
    event.preventDefault();
    event.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>('[role="option"]')[next]?.focus();
  };

  return (
    <>
      <button
        {...rest}
        ref={button}
        type="button"
        role="combobox"
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        className={cx('l-input', 'l-select', className)}
        onClick={() => (open ? setOpen(false) : show())}
        onKeyDown={(event) => {
          onKeyDown?.(event);
          if (!open && !event.defaultPrevented && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
            event.preventDefault();
            show();
          }
        }}
      >
        <span>{options[selected]?.label ?? placeholder}</span>
        <ChevronDown size={16} aria-hidden="true" />
      </button>
      <Popover open={open} onClose={() => setOpen(false)} anchorRef={button} label={label} role="listbox"
        className="l-select__list" style={{ minWidth: width }}>
        {options.map((option, index) => (
          <button
            key={option.value}
            type="button"
            role="option"
            className="l-select__option"
            aria-selected={index === selected}
            autoFocus={index === first}
            disabled={option.disabled}
            onClick={() => choose(option)}
            onKeyDown={(event) => move(event, index)}
          >
            <span>{option.label}{option.hint && <small>{option.hint}</small>}</span>
          </button>
        ))}
      </Popover>
    </>
  );
}
