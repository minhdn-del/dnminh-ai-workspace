import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { LoaderCircle, MoreHorizontal } from 'lucide-react';
import { Button } from './Button';
import { nextIndex } from './listNavigation';
import { Popover } from './Popover';
import type { PopoverPlacement } from './popoverPosition';

export interface MenuAction {
  key: string;
  label: string;
  /** Second line, such as the reason why the action is off. */
  hint?: string;
  icon?: ReactNode;
  onSelect: () => void;
  disabled?: boolean;
  danger?: boolean;
  /** Starts a new block, with a line above it. */
  divided?: boolean;
}

/** Falsy entries are skipped, so an action can be written as `condition && {...}`. */
export type MenuActions = readonly (MenuAction | false | null | undefined)[];

export interface ActionMenuProps {
  /** Name of the button and of the list. */
  label: string;
  items: MenuActions;
  /** Turns the dots into a spinner while one of the actions is running. */
  busy?: boolean;
  placement?: PopoverPlacement;
  className?: string;
}

/** The "..." button that holds everything a card or row can do besides its main action. */
export function ActionMenu({
  label,
  items,
  busy = false,
  placement = 'bottom-end',
  className,
}: ActionMenuProps) {
  const [open, setOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const actions = items.filter((item): item is MenuAction => Boolean(item));

  const buttons = (): HTMLElement[] => [
    ...(listRef.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? []),
  ];
  const isDisabled = (index: number) => actions[index].disabled === true;

  // Popover focuses its panel first; its effects run before this one.
  useEffect(() => {
    if (!open) return;
    const first = nextIndex('Home', -1, actions.length, 'vertical', isDisabled);
    if (first !== null) buttons()[first]?.focus({ preventScroll: true });
  }, [open]);

  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const active = buttons().indexOf(document.activeElement as HTMLElement);
    const next = nextIndex(event.key, active, actions.length, 'vertical', isDisabled);
    if (next === null) return;
    event.preventDefault();
    buttons()[next]?.focus();
  };

  return (
    <>
      <Button
        ref={triggerRef}
        variant="quiet"
        iconOnly
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-busy={busy || undefined}
        title={label}
        className={className}
        onClick={(event) => {
          event.stopPropagation();
          setOpen((shown) => !shown);
        }}
      >
        {busy
          ? <LoaderCircle size={18} aria-hidden="true" className="l-spin" />
          : <MoreHorizontal size={18} aria-hidden="true" />}
      </Button>
      <Popover
        open={open}
        onClose={() => setOpen(false)}
        anchorRef={triggerRef}
        label={label}
        placement={placement}
        role="menu"
        className="l-menu"
        onKeyDown={move}
      >
        <div ref={listRef} role="presentation">
          {actions.map((action) => (
            <button
              key={action.key}
              type="button"
              role="menuitem"
              tabIndex={-1}
              disabled={action.disabled}
              data-divided={action.divided || undefined}
              data-danger={action.danger || undefined}
              className="l-menu__item"
              onClick={() => {
                setOpen(false);
                action.onSelect();
              }}
            >
              <span aria-hidden="true" className="l-menu__icon">{action.icon}</span>
              <span className="l-menu__text">
                <span>{action.label}</span>
                {action.hint && <span className="l-menu__hint">{action.hint}</span>}
              </span>
            </button>
          ))}
        </div>
      </Popover>
    </>
  );
}
