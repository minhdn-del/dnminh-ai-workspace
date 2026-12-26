import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import { rankCommands, type CommandItem } from './commandSearch';
import { nextIndex } from './listNavigation';
import { ModalSurface } from './ModalSurface';

interface PaletteSearchProps<T extends CommandItem> {
  items: readonly T[];
  /** Runs after the palette has asked to close; no need to close it again. */
  onRun: (item: T) => void;
  label: string;
  placeholder: string;
  emptyText: string;
  limit?: number;
}

export interface CommandPaletteProps<T extends CommandItem> extends PaletteSearchProps<T> {
  open: boolean;
  onClose: () => void;
}

export function CommandPalette<T extends CommandItem>({
  open,
  onClose,
  label,
  onRun,
  ...search
}: CommandPaletteProps<T>) {
  return (
    <ModalSurface variant="palette" open={open} onClose={onClose} aria-label={label}>
      <PaletteSearch
        {...search}
        label={label}
        onRun={(item) => {
          onClose();
          onRun(item);
        }}
      />
    </ModalSurface>
  );
}

/** Separate so the query and selection start fresh each time the palette opens. */
function PaletteSearch<T extends CommandItem>({
  items,
  onRun,
  label,
  placeholder,
  emptyText,
  limit = 7,
}: PaletteSearchProps<T>) {
  const listId = useId();
  const listRef = useRef<HTMLDivElement>(null);
  const [query, setQuery] = useState('');
  const [chosen, setChosen] = useState(0);
  const results = useMemo(() => rankCommands(items, query, limit), [items, query, limit]);
  // Items can shrink while the palette is open; -1 when nothing matches.
  const active = Math.min(chosen, results.length - 1);

  useEffect(() => {
    listRef.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  }, [active, results]);

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    // Vietnamese input methods use Enter and arrows to finish the word being typed.
    if (event.nativeEvent.isComposing) return;
    if (event.key === 'Enter') {
      event.preventDefault();
      if (active >= 0) onRun(results[active]);
      return;
    }
    if (event.shiftKey || event.ctrlKey || event.altKey || event.metaKey) return;
    const next = nextIndex(event.key, active, results.length, 'vertical');
    if (next === null) return;
    event.preventDefault();
    setChosen(next);
  };

  return (
    <>
      <input
        autoFocus
        type="text"
        role="combobox"
        className="l-palette__input"
        aria-label={label}
        aria-autocomplete="list"
        aria-expanded={results.length > 0}
        aria-controls={listId}
        aria-activedescendant={active >= 0 ? `${listId}-${active}` : undefined}
        autoComplete="off"
        spellCheck={false}
        placeholder={placeholder}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setChosen(0);
        }}
        onKeyDown={onKeyDown}
      />
      <div ref={listRef} id={listId} role="listbox" aria-label={label} className="l-palette__list">
        {results.map((item, index) => (
          <div
            key={item.id}
            id={`${listId}-${index}`}
            role="option"
            aria-selected={index === active}
            className="l-palette__option"
            // Pressing a result must not take the focus out of the search box.
            onMouseDown={(event) => event.preventDefault()}
            onPointerMove={() => setChosen(index)}
            onClick={() => onRun(item)}
          >
            <span className="l-palette__label">{item.label}</span>
            {item.kind && <span className="l-palette__kind">{item.kind}</span>}
          </div>
        ))}
      </div>
      <div role="status" className="l-palette__empty">
        {results.length === 0 && emptyText}
      </div>
    </>
  );
}
