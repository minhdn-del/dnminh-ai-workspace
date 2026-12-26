import { createContext, useContext, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

/** The place in the heading that the open page may fill with its own buttons. */
export const HeadingSlot = createContext<HTMLElement | null>(null);

/** The place right after the title, for one short line about the page. */
export const HeadingNoteSlot = createContext<HTMLElement | null>(null);

export function HeadingNote({ children }: { children: ReactNode }) {
  const slot = useContext(HeadingNoteSlot);
  return slot && createPortal(children, slot);
}

/** Buttons of the open page, shown in the heading so that they do not cost the page a row. */
export function HeadingActions({ children }: { children: ReactNode }) {
  const slot = useContext(HeadingSlot);
  return slot && createPortal(children, slot);
}

/** Pages that stay mounted while hidden must not leave their buttons in the heading. */
export function HeadingScope({ active, children }: { active: boolean; children: ReactNode }) {
  const slot = useContext(HeadingSlot);
  const note = useContext(HeadingNoteSlot);
  return (
    <HeadingSlot.Provider value={active ? slot : null}>
      <HeadingNoteSlot.Provider value={active ? note : null}>{children}</HeadingNoteSlot.Provider>
    </HeadingSlot.Provider>
  );
}
