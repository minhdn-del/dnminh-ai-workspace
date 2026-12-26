import { invoke } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';
import { querySessionUsage, syncSessionUsage } from './codexInstanceService';
import { queryAntigravityTokenUsage, syncAntigravityTokenUsage } from './antigravityTokenUsageService';
import type { BrowserUsageRecord, ClaudeUsageReport, ModelUsage, UsageChannel, UsageChannelSummary, UsageRange, UsageTimeline, UsageTimeRange } from '../types/unifiedUsage';
import {
  antigravityModels, antigravityTimeline, claudeModels, claudeTimeline, codexModels, codexTimeline,
  normalizeAntigravityUsage, normalizeClaudeUsage, normalizeCodexUsage, parseBrowserUsageImport,
} from '../utils/unifiedUsage';

export type LocalUsageChannel = Extract<UsageChannel, 'codex' | 'claude-code' | 'antigravity'>;
export interface UsageSourceResult {
  row: UsageChannelSummary;
  models: ModelUsage[];
  timeline: UsageTimeline;
  claude?: ClaudeUsageReport;
  scannedAt: number;
}
export const BROWSER_USAGE_STORAGE_KEY = 'dnminh.unifiedUsage.browser.v1';
const cache = new Map<string, { value: UsageSourceResult; expiresAt: number }>();
const inflight = new Map<string, Promise<UsageSourceResult>>();
let claudeQueue: Promise<unknown> = Promise.resolve();

/** Only opened panels request a scan. Multiple panels share work; no polling timer. */
export async function loadLocalUsage(
  channel: LocalUsageChannel,
  range: UsageRange,
  time: UsageTimeRange,
  force = false,
): Promise<UsageSourceResult> {
  const key = JSON.stringify([channel, range, time.fromTimestamp, new Date().getTimezoneOffset()]);
  const active = inflight.get(key);
  if (active) return active;
  const cached = cache.get(key);
  if (!force && cached && cached.expiresAt > Date.now()) return cached.value;
  const task = (async (): Promise<UsageSourceResult> => {
    let row: UsageChannelSummary;
    let models: ModelUsage[];
    let timeline: UsageTimeline;
    let claude: ClaudeUsageReport | undefined;
    if (channel === 'codex') {
      const query = { ...time, includeProjects: false };
      const result = await syncSessionUsage({ query });
      const report = result.report ?? await querySessionUsage(query);
      row = normalizeCodexUsage(report);
      models = codexModels(report);
      timeline = codexTimeline(report);
      if (result.errors.length > row.warningCount) {
        row = { ...row, status: 'partial', warningCount: result.errors.length };
      }
    } else if (channel === 'antigravity') {
      const bundle = await syncAntigravityTokenUsage(false, { preset: range, pageSize: 20, granularity: 'day' });
      row = normalizeAntigravityUsage(bundle);
      models = antigravityModels(bundle);
      timeline = antigravityTimeline(bundle);
    } else {
      const task = claudeQueue.catch(() => undefined).then(() => invoke<ClaudeUsageReport>('claude_query_session_usage', { query: time }));
      claudeQueue = task;
      claude = await task;
      row = normalizeClaudeUsage(claude);
      models = claudeModels(claude);
      timeline = claudeTimeline(claude);
    }
    const value = { row, models, timeline, claude, scannedAt: Date.now() };
    if (cache.size >= 15) cache.delete(cache.keys().next().value!);
    cache.set(key, { value, expiresAt: Date.now() + 30_000 });
    return value;
  })();
  inflight.set(key, task);
  try { return await task; }
  finally { if (inflight.get(key) === task) inflight.delete(key); }
}

/** The days and hours of one model. The logs were read just before, so this only asks for a narrower report. */
export async function loadModelTimeline(row: ModelUsage, range: UsageRange, time: UsageTimeRange, claude?: ClaudeUsageReport): Promise<UsageTimeline> {
  if (row.channel === 'codex') return codexTimeline(await querySessionUsage({ ...time, model: row.model, includeProjects: false }));
  if (row.channel === 'antigravity') {
    return antigravityTimeline(await queryAntigravityTokenUsage({ preset: range, model: row.model, pageSize: 20, granularity: 'day' }));
  }
  return claude ? claudeTimeline(claude, row.model) : { days: {}, hours: null };
}

export function readBrowserUsage(): BrowserUsageRecord[] {
  if (typeof window === 'undefined') return [];
  let stored: string | null;
  try { stored = window.localStorage.getItem(BROWSER_USAGE_STORAGE_KEY); }
  catch { throw new Error('Không đọc được bộ nhớ thống kê của ứng dụng.'); }
  return stored ? parseBrowserUsageImport(stored) : [];
}

export function writeBrowserUsage(records: BrowserUsageRecord[]): void {
  // Revalidate and discard all unknown fields before persistence or export.
  const clean = parseBrowserUsageImport(JSON.stringify({ version: 1, records }));
  try { window.localStorage.setItem(BROWSER_USAGE_STORAGE_KEY, JSON.stringify({ version: 1, records: clean })); }
  catch { throw new Error('Không lưu được dữ liệu thống kê. Bộ nhớ ứng dụng có thể đã đầy hoặc không có quyền ghi.'); }
}

export function browserUsageJson(records: BrowserUsageRecord[]): string {
  const clean = parseBrowserUsageImport(JSON.stringify({ version: 1, records }));
  return JSON.stringify({ version: 1, records: clean }, null, 2);
}

export async function saveUsageText(filename: string, content: string): Promise<boolean> {
  const path = await save({ defaultPath: filename, filters: [{ name: 'Tệp thống kê', extensions: [filename.endsWith('.csv') ? 'csv' : 'json'] }] });
  if (!path) return false;
  await invoke('save_text_file', { path, content });
  return true;
}
