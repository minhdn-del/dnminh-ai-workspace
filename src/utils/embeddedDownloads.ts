import type { EmbeddedDownload, EmbeddedDownloads } from '../types/embeddedBrowser';

export interface EmbeddedDownloadLedger {
  items: EmbeddedDownload[];
  directory: string | null;
  snapshotRevision: number;
}

export function applyDownloadSnapshot(previous: EmbeddedDownloadLedger, snapshot: EmbeddedDownloads): EmbeddedDownloadLedger {
  if (snapshot.revision < previous.snapshotRevision) return previous;
  // A snapshot is authoritative through its revision. Preserve only events
  // newer than it; missing old rows may have been cleared or evicted natively.
  const newer = previous.items.filter((item) => item.revision > snapshot.revision);
  return { items: mergeEmbeddedDownloads(snapshot.items, newer), directory: snapshot.directory,
    snapshotRevision: snapshot.revision };
}

export function applyDownloadEvent(previous: EmbeddedDownloadLedger, item: EmbeddedDownload): EmbeddedDownloadLedger {
  // A delayed event cannot resurrect an item removed by an acknowledged clear.
  if (item.revision <= previous.snapshotRevision) return previous;
  return { ...previous, items: mergeEmbeddedDownloads(previous.items, [item]) };
}

export function isRetainedDownload(item: EmbeddedDownload): boolean {
  return item.state === 'downloading' || (item.state === 'interrupted' && item.can_resume);
}

/** Merge subscription events with a possibly older async initial snapshot. */
export function mergeEmbeddedDownloads(previous: EmbeddedDownload[], incoming: EmbeddedDownload[]): EmbeddedDownload[] {
  const items = new Map(previous.map((item) => [item.id, item]));
  for (const item of incoming) {
    const old = items.get(item.id);
    if (!old || old.revision < item.revision) items.set(item.id, item);
  }
  const sorted = [...items.values()].sort((a, b) => b.started_at - a.started_at || a.id.localeCompare(b.id));
  const retained = sorted.filter(isRetainedDownload);
  const finished = sorted.filter((item) => !isRetainedDownload(item)).slice(0, Math.max(0, 100 - retained.length));
  const ids = new Set([...retained, ...finished].map((item) => item.id));
  return sorted.filter((item) => ids.has(item.id));
}

export function downloadPercent(item: Pick<EmbeddedDownload, 'total_bytes' | 'received_bytes' | 'state'>): number | undefined {
  if (item.state === 'completed') return 100;
  if (!item.total_bytes || item.total_bytes <= 0 || !Number.isFinite(item.total_bytes)) return undefined;
  if (!Number.isFinite(item.received_bytes)) return 0;
  // A full Content-Length does not prove the engine finished writing/checking.
  return Math.min(99, Math.max(0, Math.floor(item.received_bytes * 100 / item.total_bytes)));
}

export function downloadBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '—';
  if (bytes < 1024) return `${Math.floor(bytes)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(1)} GB`;
}
