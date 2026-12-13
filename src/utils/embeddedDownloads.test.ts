import assert from 'node:assert/strict';
import test from 'node:test';
import type { EmbeddedDownload } from '../types/embeddedBrowser';
import { applyDownloadEvent, applyDownloadSnapshot, downloadBytes, downloadPercent, mergeEmbeddedDownloads, type EmbeddedDownloadLedger } from './embeddedDownloads';

function item(id: string, changes: Partial<EmbeddedDownload> = {}): EmbeddedDownload {
  return { id, profile_id: 'profile', file_name: 'report.html', path: 'C:\\Downloads\\report.html',
    state: 'downloading', received_bytes: 1024, total_bytes: null, can_resume: false, reason: null,
    started_at: 1, revision: 1, ...changes };
}

test('a delayed initial snapshot cannot undo a completed native download', () => {
  const complete = item('a', { state: 'completed', revision: 20 });
  const result = mergeEmbeddedDownloads([complete], [item('a', { revision: 19 })]);
  assert.deepEqual(result, [complete]);
});

test('history remains bounded while preserving a slow or resumable download', () => {
  const active = item('slow');
  const paused = item('paused', { state: 'interrupted', can_resume: true });
  const many = Array.from({ length: 200 }, (_, n) => item(`done${n}`, { state: 'completed', started_at: n + 2 }));
  const result = mergeEmbeddedDownloads([active, paused], many);
  assert.equal(result.length, 100);
  assert(result.some((entry) => entry.id === active.id));
  assert(result.some((entry) => entry.id === paused.id));
  assert(!result.some((entry) => entry.id === 'done0'));
});

test('unknown length is indeterminate and 100 percent requires native completion', () => {
  assert.equal(downloadPercent(item('a')), undefined);
  assert.equal(downloadPercent(item('a', { total_bytes: -1 })), undefined);
  assert.equal(downloadPercent(item('a', { received_bytes: 200, total_bytes: 100 })), 99);
  assert.equal(downloadPercent(item('a', { state: 'completed' })), 100);
  assert.equal(downloadPercent(item('a', { received_bytes: -1, total_bytes: 100 })), 0);
});

test('large downloads format without buffering their contents', () => {
  assert.equal(downloadBytes(1536), '1.5 KB');
  assert.equal(downloadBytes(5 * 1024 ** 3), '5.0 GB');
  assert.equal(downloadBytes(Number.NaN), '—');
});

test('acknowledged clear rejects delayed completion events and the old initial snapshot', () => {
  const completed = item('old', { state: 'completed', revision: 10 });
  const initial: EmbeddedDownloadLedger = { items: [completed], directory: 'C:\\Downloads', snapshotRevision: 0 };
  const cleared = applyDownloadSnapshot(initial, { items: [], directory: 'C:\\Downloads', revision: 11 });
  assert.equal(cleared.items.length, 0);
  assert.equal(applyDownloadEvent(cleared, completed), cleared);
  assert.equal(applyDownloadSnapshot(cleared, { items: [completed], directory: null, revision: 10 }), cleared);
  const fresh = item('new', { revision: 12 });
  assert.deepEqual(applyDownloadEvent(cleared, fresh).items, [fresh]);
});

test('a clear snapshot preserves ongoing downloads and events which arrived after its revision', () => {
  const active = item('slow', { revision: 7 });
  const newer = item('new', { revision: 12 });
  const previous: EmbeddedDownloadLedger = { items: [item('old', { state: 'completed', revision: 8 }), active, newer], directory: null, snapshotRevision: 0 };
  const cleared = applyDownloadSnapshot(previous, { items: [active], directory: 'D:\\Downloads', revision: 11 });
  assert.deepEqual(new Set(cleared.items.map((entry) => entry.id)), new Set(['slow', 'new']));
  assert.equal(cleared.directory, 'D:\\Downloads');
  assert.equal(cleared.snapshotRevision, 11);
});

test('first profile download folder metadata wins over an older async initial response', () => {
  const initial: EmbeddedDownloadLedger = { items: [], directory: null, snapshotRevision: 0 };
  const configured = applyDownloadSnapshot(initial, { items: [], directory: 'D:\\Actual folder', revision: 2 });
  assert.equal(applyDownloadSnapshot(configured, { items: [], directory: 'C:\\Default', revision: 1 }), configured);
});
