import { useEffect, useMemo, useRef, useState } from 'react';
import type { UsageRange } from '../../types/unifiedUsage';
import { loadLocalUsage, type LocalUsageChannel, type UsageSourceResult } from '../../services/unifiedUsageService';
import { usageRange } from '../../utils/unifiedUsage';

export const LOCAL_CHANNELS: LocalUsageChannel[] = ['codex', 'claude-code', 'antigravity'];
const DEADLINE_MS = 30_000;

export type SourceFailure = 'error' | 'stopped' | 'timeout';
export interface SourceState { result?: UsageSourceResult; failure?: SourceFailure }

/** Reads each source on its own, so one slow or unreadable source does not hold back the others. */
export function useUsageSources(range: UsageRange) {
  const [refresh, setRefresh] = useState(0);
  const [sources, setSources] = useState<Partial<Record<LocalUsageChannel, SourceState>>>({});
  const stopRef = useRef<(() => void) | null>(null);
  const lastRefreshRef = useRef(0);
  const time = useMemo(() => usageRange(range), [range, refresh]);

  useEffect(() => {
    let cancelled = false;
    const force = refresh !== lastRefreshRef.current;
    lastRefreshRef.current = refresh;
    const pending = new Set(LOCAL_CHANNELS);
    const giveUp = (failure: SourceFailure) => {
      cancelled = true;
      clearTimeout(deadline);
      stopRef.current = null;
      setSources((old) => {
        const next = { ...old };
        for (const channel of pending) next[channel] = { failure };
        return next;
      });
    };
    const deadline = setTimeout(() => giveUp('timeout'), DEADLINE_MS);
    stopRef.current = () => giveUp('stopped');
    setSources({});
    for (const channel of LOCAL_CHANNELS) {
      const settle = (state: SourceState) => {
        if (cancelled) return;
        pending.delete(channel);
        if (pending.size === 0) { clearTimeout(deadline); stopRef.current = null; }
        setSources((old) => ({ ...old, [channel]: state }));
      };
      loadLocalUsage(channel, range, time, force).then((result) => settle({ result }), () => settle({ failure: 'error' }));
    }
    return () => { cancelled = true; clearTimeout(deadline); stopRef.current = null; };
  }, [range, time, refresh]);

  return {
    sources,
    time,
    loading: LOCAL_CHANNELS.some((channel) => !sources[channel]),
    reload: () => setRefresh((old) => old + 1),
    stop: () => stopRef.current?.(),
  };
}
