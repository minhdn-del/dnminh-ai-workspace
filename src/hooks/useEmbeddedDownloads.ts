import { listen } from '@tauri-apps/api/event';
import { useEffect, useRef, useState } from 'react';
import { embeddedBrowserService as service } from '../services/embeddedBrowserService';
import type { EmbeddedDownload, EmbeddedDownloadAction } from '../types/embeddedBrowser';
import { applyDownloadEvent, applyDownloadSnapshot, type EmbeddedDownloadLedger } from '../utils/embeddedDownloads';

export function useEmbeddedDownloads(supported: boolean | null) {
  const [state, setState] = useState<EmbeddedDownloadLedger>({ items: [], directory: null, snapshotRevision: 0 });
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const alive = useRef(false);
  const working = useRef(false);

  useEffect(() => {
    if (supported !== true) return;
    let disposed = false;
    const unsubscribers: Array<() => void> = [];
    alive.current = true;
    const refresh = async () => {
      const snapshot = await service.downloads();
      if (!disposed) setState((previous) => applyDownloadSnapshot(previous, snapshot));
    };
    const failed = (cause: unknown) => { if (!disposed) setError(cause); };
    const retain = (unlisten: () => void) => { if (disposed) unlisten(); else unsubscribers.push(unlisten); };
    // Subscribe before the initial snapshot. Directory configuration can finish
    // during a first cold profile open, after the initial metadata query.
    void Promise.all([
      listen<EmbeddedDownload>('ai-browser:download', ({ payload }) => {
        if (!disposed) setState((previous) => applyDownloadEvent(previous, payload));
      }).then(retain),
      listen('ai-browser:download-directory', () => { if (!disposed) void refresh().catch(failed); }).then(retain),
    ]).then(() => { if (!disposed) return refresh(); }).catch(failed);
    return () => { disposed = true; alive.current = false; unsubscribers.forEach((unlisten) => unlisten()); };
  }, [supported]);

  async function action(actionName: EmbeddedDownloadAction, id?: string) {
    if (working.current || supported !== true) return;
    working.current = true;
    setBusy(true); setError(null);
    try {
      const snapshot = await service.downloadAction(actionName, id);
      if (alive.current) setState((previous) => applyDownloadSnapshot(previous, snapshot));
    } catch (cause) { if (alive.current) setError(cause); }
    finally { working.current = false; if (alive.current) setBusy(false); }
  }

  return { items: state.items, directory: state.directory, error, busy, action };
}
