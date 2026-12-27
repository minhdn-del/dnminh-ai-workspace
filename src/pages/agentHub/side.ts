import { useSyncExternalStore } from 'react';

/** The panel beside the conversation. One for every session: several panes share it. */
export type Side = {
  open: boolean;
  /** Fixed beside the conversation, or floating over it. */
  pinned: boolean;
  width: number;
  /** The parts that are folded. */
  folded: string[];
  /** The session it is about while several are in view: the one last touched. */
  at: string;
  /** The window cannot hold a pinned panel and the conversations too. */
  tight: boolean;
  /** It was asked for in such a window, so it lies over the page. */
  over: boolean;
};
export const narrowest = 270, widest = 460;
const usual = 312;
export const sideWidth = (width: number) => Number.isFinite(width) ? Math.round(Math.min(widest, Math.max(narrowest, width))) : usual;

export function readSide(saved: string | null): Side {
  let old: Partial<Record<keyof Side, unknown>> = {};
  try { old = JSON.parse(saved || '{}') || {}; } catch { /* Damaged settings start afresh. */ }
  return {
    open: old.open !== false,
    pinned: old.pinned !== false,
    width: sideWidth(typeof old.width === 'number' ? old.width : NaN),
    folded: Array.isArray(old.folded) ? old.folded.filter((name): name is string => typeof name === 'string') : [],
    at: '',
    tight: false,
    over: false,
  };
}
/** A pinned panel in a small window waits for its button instead of covering the conversation on its own. */
const forced = (side: Side) => side.pinned && side.tight;
export const visible = (side: Side) => (forced(side) ? side.over : side.open);
const turn = (side: Side, on: boolean): Side => (forced(side) ? { ...side, over: on } : { ...side, open: on });
export const closeSide = (side: Side) => turn(side, false);
/** Whether the panel is on the screen and about this session. `alone`: it is the only session in view. */
export const shows = (side: Side, id: string, alone: boolean) => visible(side) && (alone || side.at === id);
/** The panel's button in the head of a session. */
export const toggleSide = (side: Side, id: string, alone = false): Side => ({ ...turn(side, !shows(side, id, alone)), at: id });
export const pickSide = (side: Side, id: string): Side => (side.at === id ? side : { ...side, at: id });

/** Whether it lies over the page: by choice, or for lack of room. */
export const floats = (side: Side) => !side.pinned || side.tight;
export function fitSide(side: Side, room: number, alone: boolean): Side {
  const tight = room > 0 ? room - side.width < (alone ? 440 : 640) : side.tight;
  return tight === side.tight ? side : { ...side, tight, over: false };
}

const KEY = 'dnminh.agentHub.side.v1';
let side = readSide((() => { try { return localStorage.getItem(KEY); } catch { return null; } })());
const watchers = new Set<() => void>();
const watch = (notify: () => void) => { watchers.add(notify); return () => { watchers.delete(notify); }; };
const kept = ({ open, pinned, width, folded }: Side) => JSON.stringify({ open, pinned, width, folded });
export function changeSide(change: (now: Side) => Side) {
  const next = change(side), before = kept(side);
  if (next === side) return;
  side = next;
  try { if (kept(next) !== before) localStorage.setItem(KEY, kept(next)); } catch { /* It still holds until the app closes. */ }
  watchers.forEach((notify) => notify());
}
export const useSide = () => useSyncExternalStore(watch, () => side);
/** Changes only when this session gains or loses the panel, so touching one pane does not draw the others again. */
export const useShown = (id: string, alone: boolean) => useSyncExternalStore(watch, () => shows(side, id, alone));
