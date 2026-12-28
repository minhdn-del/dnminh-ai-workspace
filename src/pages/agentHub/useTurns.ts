import { useMemo, useSyncExternalStore } from 'react';
import { progressOf, type Snapshot } from './activity';
import type { RecordLine } from './hub';

/** Reads a whole session, and reads it again when `size` of a turn grows, not at every step of the AI. */
export function useTurns<T>(log: RecordLine[], size: (turn: Snapshot) => number, read: (log: RecordLine[]) => T): T {
  const feeds = useMemo(() => log.flatMap((line) => progressOf(line) ?? []), [log]);
  const watch = useMemo(() => (notify: () => void) => {
    const off = feeds.map((feed) => feed.subscribe(notify));
    return () => off.forEach((stop) => stop());
  }, [feeds]);
  const total = useSyncExternalStore(watch, () => feeds.reduce((sum, feed) => sum + size(feed.snapshot()), 0));
  // eslint-disable-next-line react-hooks/exhaustive-deps
  return useMemo(() => read(log), [log, total]);
}
