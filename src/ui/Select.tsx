import {
  Fragment,
  useEffect,
  useId,
  useRef,
  useState,
  type ComponentProps,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from 'react';
import { Check, ChevronDown } from 'lucide-react';
import { dropdownLayer } from '../utils/dropdownPlacement';
import { cx } from './cx';
import { nextIndex, typedIndex } from './listNavigation';
import { Popover } from './Popover';
import type { PopoverPlacement } from './popoverPosition';

/** Keys typed closer together than this spell one word. */
const TYPING_PAUSE_MS = 700;

export interface SelectOption<T extends string> {
  value: T;
  label: string;
  /** Second line in the list. */
  hint?: string;
  /** Shown before the label, in the list and in the field. */
  icon?: ReactNode;
  /** Neighbouring options with the same group share one heading. */
  group?: string;
  disabled?: boolean;
}

export interface SelectProps<T extends string>
  extends Omit<ComponentProps<'button'>, 'type' | 'role' | 'value' | 'children' | 'ref'> {
  label: string;
  options: readonly SelectOption<T>[];
  value: T;
  onValueChange: (value: T) => void;
  /** Shown while no option has the current value. */
  placeholder?: string;
  /** `quiet` has no frame until hovered, for toolbars and the message box. */
  variant?: 'field' | 'quiet';
  placement?: PopoverPlacement;
}

export function Select<T extends string>({
  label,
  options,
  value,
  onValueChange,
  placeholder = '',
  variant = 'field',
  placement = 'bottom-start',
  className,
  disabled,
  onClick,
  onKeyDown,
  ...rest
}: SelectProps<T>) {
  const [open, setOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const typed = useRef({ text: '', at: 0 });
  const listId = useId();
  const selected = options.findIndex((option) => option.value === value);
  const current = selected >= 0 ? options[selected] : null;

  const items = (): HTMLElement[] => [
    ...(listRef.current?.querySelectorAll<HTMLElement>('[role="option"]') ?? []),
  ];
  const isDisabled = (index: number) => options[index].disabled === true;

  useEffect(() => {
    if (disabled) setOpen(false);
  }, [disabled]);

  // Popover focuses its panel first; its effects run before this one.
  useEffect(() => {
    if (!open) return;
    typed.current = { text: '', at: 0 };
    const start = selected >= 0 && !isDisabled(selected)
      ? selected
      : nextIndex('Home', -1, options.length, 'vertical', isDisabled);
    if (start === null) return;
    const item = items()[start];
    item?.focus({ preventScroll: true });
    item?.scrollIntoView({ block: 'nearest' });
  }, [open]);

  const moveInList = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const active = items().indexOf(document.activeElement as HTMLElement);
    let next = nextIndex(event.key, active, options.length, 'vertical', isDisabled);
    if (next === null && event.key.length === 1) {
      const continues = event.timeStamp - typed.current.at < TYPING_PAUSE_MS;
      // A space picks the option unless a word is being typed.
      if (event.key === ' ' && !(continues && typed.current.text)) return;
      const text = continues ? typed.current.text + event.key : event.key;
      typed.current = { text, at: event.timeStamp };
      event.preventDefault();
      next = typedIndex(text, active, options.map((option) => option.label), isDisabled);
    }
    if (next === null) return;
    event.preventDefault();
    items()[next]?.focus();
  };

  // Old dialogs sit on their own levels; the list has to be above the one it is in.
  const layer = () => {
    const levels: string[] = [];
    for (let node: Element | null = triggerRef.current; node; node = node.parentElement) {
      levels.push(window.getComputedStyle(node).zIndex);
    }
    return dropdownLayer(levels, 10000);
  };

  // Measured once per opening and kept while closing, so the list does not jump.
  const listStyle = useRef<CSSProperties>({});
  const wasOpen = useRef(false);
  if (open && !wasOpen.current) {
    listStyle.current = { minWidth: triggerRef.current?.offsetWidth, zIndex: layer() };
  }
  wasOpen.current = open;

  return (
    <>
      <button
        {...rest}
        ref={triggerRef}
        type="button"
        role="combobox"
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        disabled={disabled}
        className={cx('l-select', variant === 'quiet' && 'l-select--quiet', className)}
        onClick={(event) => {
          onClick?.(event);
          if (!event.defaultPrevented) setOpen((shown) => !shown);
        }}
        onKeyDown={(event) => {
          onKeyDown?.(event);
          if (event.defaultPrevented || (event.key !== 'ArrowDown' && event.key !== 'ArrowUp')) return;
          event.preventDefault();
          setOpen(true);
        }}
      >
        {current?.icon}
        <span className="l-select__value" data-empty={!current || undefined}>
          {current?.label ?? placeholder}
        </span>
        <ChevronDown size={16} aria-hidden="true" className="l-select__arrow" />
      </button>
      <Popover
        open={open}
        onClose={() => setOpen(false)}
        anchorRef={triggerRef}
        label={label}
        placement={placement}
        role="listbox"
        id={listId}
        className="l-select__list"
        style={listStyle.current}
        onKeyDown={moveInList}
      >
        <div ref={listRef} role="presentation">
          {options.map((option, index) => (
            <Fragment key={option.value}>
              {option.group && option.group !== options[index - 1]?.group && (
                <div role="presentation" className="l-select__group">{option.group}</div>
              )}
              <button
                type="button"
                role="option"
                tabIndex={-1}
                aria-selected={index === selected}
                disabled={option.disabled}
                className="l-select__option"
                onClick={() => {
                  setOpen(false);
                  if (index !== selected) onValueChange(option.value);
                }}
              >
                {option.icon}
                <span className="l-select__text">
                  <span>{option.label}</span>
                  {option.hint && <span className="l-select__hint">{option.hint}</span>}
                </span>
                <Check size={16} aria-hidden="true" className="l-select__check" />
              </button>
            </Fragment>
          ))}
        </div>
      </Popover>
    </>
  );
}
