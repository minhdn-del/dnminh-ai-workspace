import type { CodexSessionUsageReport } from '../types/codex';
import type { DashboardBundleResponse } from '../types/antigravityTokenUsage';
import type {
  BrowserUsageChannel, BrowserUsageRecord, ClaudeUsageBucket, ClaudeUsageReport, ModelUsage,
  UsageChannelSummary, UsageRange, UsageTimeline, UsageTimeRange, UsageTokens,
} from '../types/unifiedUsage';

export const MAX_BROWSER_USAGE_RECORDS = 5_000;
export const MAX_BROWSER_USAGE_BYTES = 2 * 1024 * 1024;

function count(value: unknown): number {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) {
    throw new Error('Số token phải là số nguyên không âm, trong giới hạn an toàn.');
  }
  return value;
}

function sum(...values: number[]): number {
  return count(values.reduce((total, value) => total + count(value), 0));
}

function tokens(input: number, output: number, cached = 0, written: number | null = null, thinking: number | null = null): UsageTokens {
  if (count(cached) > count(input) || (written !== null && sum(cached, written) > input)
    || (thinking !== null && count(thinking) > count(output))) {
    throw new Error('Số token bộ nhớ đệm hoặc suy nghĩ vượt tổng tương ứng.');
  }
  return { inputTokens: input, outputTokens: output, cachedInputTokens: cached,
    cacheWriteTokens: written, thinkingTokens: thinking, totalTokens: sum(input, output) };
}

export function usageRange(range: UsageRange, now = new Date()): UsageTimeRange {
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  if (range === '7d') start.setDate(start.getDate() - 6);
  else if (range === '30d') start.setDate(start.getDate() - 29);
  else if (range === 'month') start.setDate(1);
  return { fromTimestamp: range === 'all' ? null : Math.floor(start.getTime() / 1000), toTimestamp: Math.floor(now.getTime() / 1000) };
}

export function normalizeCodexUsage(report: CodexSessionUsageReport): UsageChannelSummary {
  const known = report.eventCount > 0;
  const totals = report.totals;
  const reported = known ? tokens(totals.inputTokens, totals.outputTokens, totals.cachedInputTokens) : null;
  const warningCount = (report.lastErrorCount || 0) + (report.deferredFiles || 0)
    + (reported && reported.totalTokens !== totals.totalTokens ? 1 : 0);
  return { channel: 'codex', status: warningCount ? 'partial' : known ? 'ready' : 'unavailable',
    reported, estimated: null, requestCount: known ? count(totals.requestCount) : null,
    sessionCount: null, source: 'local-codex', warningCount };
}

export function normalizeAntigravityUsage(bundle: DashboardBundleResponse): UsageChannelSummary {
  const { kpi, scan } = bundle.summary;
  const known = scan.dataDirExists && (kpi.exactTurns > 0 || kpi.estimatedTurns > 0);
  const e = kpi.exact;
  const reported = known && kpi.exactTurns > 0 ? tokens(sum(e.inputTokens, e.cacheReadTokens, e.cacheWriteTokens),
    sum(e.outputTokens, e.thinkingTokens), e.cacheReadTokens, e.cacheWriteTokens, e.thinkingTokens) : null;
  const estimated = known && kpi.estimatedTurns > 0
    ? tokens(kpi.estimated.inputTokens, kpi.estimated.outputTokens) : null;
  const warningCount = scan.warnings.length + (reported && reported.totalTokens !== e.totalTokens ? 1 : 0);
  return { channel: 'antigravity', status: warningCount ? 'partial' : known ? 'ready' : 'unavailable',
    reported, estimated, requestCount: known ? sum(kpi.exactTurns, kpi.estimatedTurns) : null,
    sessionCount: known ? count(kpi.totalConversations) : null, source: 'local-antigravity', warningCount };
}

export function normalizeClaudeUsage(report: ClaudeUsageReport): UsageChannelSummary {
  const known = report.rootsFound > 0 && (report.recordsFound ?? report.requestCount) > 0;
  const value = report.totals;
  return { channel: 'claude-code', status: report.partial ? 'partial' : known ? 'ready' : 'unavailable',
    reported: known ? tokens(value.inputTokens, value.outputTokens, value.cachedInputTokens, value.cacheWriteTokens) : null,
    estimated: null, requestCount: known ? report.requestCount : null, sessionCount: known ? report.sessionCount : null,
    source: 'local-claude', warningCount: report.warningCount };
}

function shortText(value: unknown, name: string, max = 160): string {
  if (typeof value !== 'string' || !value.trim() || value.length > max || /[\u0000-\u001f]/.test(value)) {
    throw new Error(`${name} phải có nội dung và không quá ${max} ký tự.`);
  }
  return value.trim();
}

/** Import only numeric usage metadata. Extra fields, including chat text or credentials, are discarded. */
export function parseBrowserUsageImport(text: string): BrowserUsageRecord[] {
  if (new TextEncoder().encode(text).byteLength > MAX_BROWSER_USAGE_BYTES) throw new Error('Tệp thống kê quá lớn (tối đa 2 MB).');
  let parsed: { version?: unknown; records?: unknown } | null;
  try { parsed = JSON.parse(text) as typeof parsed; }
  catch { throw new Error('Tệp JSON chưa hợp lệ. Hãy kiểm tra dấu ngoặc, dấu phẩy và dấu nháy.'); }
  if (parsed?.version !== 1 || !Array.isArray(parsed.records) || parsed.records.length > MAX_BROWSER_USAGE_RECORDS) {
    throw new Error('Cần tệp version: 1 với records, tối đa 5.000 dòng.');
  }
  const records: BrowserUsageRecord[] = parsed.records.map((item: unknown) => {
    if (!item || typeof item !== 'object') throw new Error('Dòng thống kê không hợp lệ.');
    const value = item as Record<string, unknown>;
    if (value.channel !== 'chatgpt-web' && value.channel !== 'claude-web') throw new Error('Tệp nhập chỉ nhận ChatGPT web hoặc Claude web.');
    if (value.confidence !== 'reported' && value.confidence !== 'estimated') throw new Error('Cần phân biệt reported và estimated.');
    const measurement = value.measurement ?? 'request-usage';
    if (measurement !== 'request-usage' && measurement !== 'loaded-content') throw new Error('Loại đo token không hợp lệ.');
    if (value.unit !== undefined && value.unit !== 'tokens') throw new Error('Đơn vị phải là tokens.');
    const evidence = value.evidence ?? 'user-report';
    if (evidence !== 'local-dom' && evidence !== 'provider-report' && evidence !== 'user-report') throw new Error('Loại bằng chứng không hợp lệ.');
    if (measurement === 'loaded-content' && (value.confidence !== 'estimated' || evidence !== 'local-dom')) {
      throw new Error('Nội dung đã tải chỉ là ước tính từ trang đang mở (estimated, local-dom).');
    }
    if (evidence === 'local-dom' && measurement !== 'loaded-content') throw new Error('Dữ liệu từ trang đang mở không phải token yêu cầu thực tế.');
    const timestamp = shortText(value.timestamp, 'Thời điểm');
    if (!/^\d{4}-\d{2}-\d{2}T.*(?:Z|[+-]\d{2}:\d{2})$/.test(timestamp) || !Number.isFinite(Date.parse(timestamp))) {
      throw new Error('Thời điểm cần theo ISO 8601 và có múi giờ.');
    }
    const inputTokens = count(value.inputTokens);
    const outputTokens = count(value.outputTokens);
    const cachedInputTokens = value.cachedInputTokens === undefined ? 0 : count(value.cachedInputTokens);
    tokens(inputTokens, outputTokens, cachedInputTokens);
    if (measurement === 'loaded-content' && cachedInputTokens !== 0) throw new Error('Không thể suy ra token bộ nhớ đệm từ nội dung đã tải.');
    const method = value.method === undefined ? undefined : shortText(value.method, 'Phương pháp đếm');
    if (measurement === 'loaded-content' && !method) throw new Error('Ước tính nội dung đã tải cần ghi phương pháp đếm.');
    return { id: shortText(value.id, 'Mã yêu cầu'), channel: value.channel,
      sessionId: shortText(value.sessionId, 'Mã phiên'), timestamp: new Date(timestamp).toISOString(),
      inputTokens, outputTokens, cachedInputTokens, confidence: value.confidence,
      provenance: shortText(value.provenance, 'Nguồn số liệu'), measurement, method, unit: 'tokens', evidence };
  });
  return mergeBrowserUsage([], records);
}

export function mergeBrowserUsage(previous: BrowserUsageRecord[], incoming: BrowserUsageRecord[]): BrowserUsageRecord[] {
  const map = new Map<string, BrowserUsageRecord>();
  for (const row of [...previous, ...incoming]) {
    const key = JSON.stringify([row.channel, row.sessionId, row.measurement ?? 'request-usage', row.measurement === 'loaded-content' ? 'snapshot' : row.id]);
    const old = map.get(key);
    if (row.measurement !== 'loaded-content' || !old || row.timestamp >= old.timestamp) map.set(key, row);
  }
  if (map.size > MAX_BROWSER_USAGE_RECORDS) throw new Error('Tổng dữ liệu nhập vượt 5.000 dòng; hãy xuất và xoá dữ liệu cũ trước.');
  const rows = [...map.values()].sort((a, b) => a.timestamp.localeCompare(b.timestamp));
  sum(...rows.map((row) => sum(row.inputTokens, row.outputTokens)));
  return rows;
}

export function summarizeBrowserUsage(records: BrowserUsageRecord[], channel: BrowserUsageChannel, range: UsageTimeRange): UsageChannelSummary {
  const all = records.filter((row) => row.channel === channel);
  const selected = all.filter((row) => {
    const timestamp = Math.floor(Date.parse(row.timestamp) / 1000);
    return (range.fromTimestamp == null || timestamp >= range.fromTimestamp) && timestamp <= range.toTimestamp;
  });
  const totalFor = (confidence: BrowserUsageRecord['confidence'], loaded = false): UsageTokens | null => {
    const rows = selected.filter((row) => row.confidence === confidence && (row.measurement === 'loaded-content') === loaded);
    if (!rows.length) return null;
    return tokens(sum(...rows.map((row) => row.inputTokens)), sum(...rows.map((row) => row.outputTokens)), sum(...rows.map((row) => row.cachedInputTokens)));
  };
  return { channel, status: selected.length ? 'ready' : 'unavailable', reported: totalFor('reported'), estimated: totalFor('estimated'),
    loadedContent: totalFor('estimated', true),
    requestCount: selected.filter((row) => row.measurement !== 'loaded-content').length || null, sessionCount: selected.length ? new Set(selected.map((row) => row.sessionId)).size : null,
    source: 'user-import', warningCount: 0 };
}

const byTotal = (rows: ModelUsage[]) => rows.sort((a, b) => b.tokens.totalTokens - a.tokens.totalTokens);

export function codexModels(report: CodexSessionUsageReport): ModelUsage[] {
  return byTotal((report.byModel ?? []).filter((row) => row.totalTokens > 0).map((row) => ({
    channel: 'codex', model: row.key, label: row.label || row.key,
    tokens: tokens(row.inputTokens, row.outputTokens, Math.min(row.cachedInputTokens, row.inputTokens)),
    requestCount: row.requestCount, costUsd: row.estimatedCostUsd ?? null, savingsUsd: null,
  })));
}

export function antigravityModels(bundle: DashboardBundleResponse): ModelUsage[] {
  return byTotal((bundle.summary.byModel ?? []).filter((row) => row.exact.totalTokens > 0).map((row) => {
    const e = row.exact;
    return {
      channel: 'antigravity', model: row.modelId, label: row.modelDisplayName || row.modelId,
      tokens: tokens(sum(e.inputTokens, e.cacheReadTokens, e.cacheWriteTokens), sum(e.outputTokens, e.thinkingTokens),
        e.cacheReadTokens, e.cacheWriteTokens, e.thinkingTokens),
      requestCount: row.exactTurnCount, costUsd: row.estimatedCostUsd, savingsUsd: row.cacheSavingsUsd,
    };
  }));
}

/** `claude-haiku-4-5-20251001` reads as `Haiku 4.5`. Names that do not follow the pattern stay as they are. */
export function claudeModelLabel(model: string): string {
  const found = /(?:^|\.)claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?:-\d{8})?(?:\[.*\])?$/i.exec(model);
  return found ? `${found[1][0].toUpperCase()}${found[1].slice(1)} ${found[2]}${found[3] ? `.${found[3]}` : ''}` : model;
}

export function claudeModels(report: ClaudeUsageReport): ModelUsage[] {
  return byTotal((report.byModel ?? []).map((row) => ({
    channel: 'claude-code', model: row.model, label: claudeModelLabel(row.model),
    tokens: tokens(row.totals.inputTokens, row.totals.outputTokens, row.totals.cachedInputTokens, row.totals.cacheWriteTokens),
    requestCount: row.requestCount, costUsd: row.estimatedCostUsd, savingsUsd: row.cacheSavingsUsd,
  })));
}

function added(rows: Array<{ key: string; totalTokens: number }>): Record<string, number> {
  const total: Record<string, number> = {};
  for (const row of rows) if (row.key) total[row.key] = (total[row.key] ?? 0) + row.totalTokens;
  return total;
}

export function codexTimeline(report: CodexSessionUsageReport): UsageTimeline {
  return { days: added(report.byDay ?? []), hours: added(report.byHour ?? []) };
}

export function antigravityTimeline(bundle: DashboardBundleResponse): UsageTimeline {
  return { days: added((bundle.summary.timeSeries ?? []).map((row) => ({ key: row.bucketKey, totalTokens: row.exact.totalTokens }))), hours: null };
}

export function claudeTimeline(report: ClaudeUsageReport, model = ''): UsageTimeline {
  const of = (rows?: ClaudeUsageBucket[]) => added((rows ?? []).filter((row) => !model || row.model === model));
  return { days: of(report.byDay), hours: of(report.byHour) };
}

export interface UsageColumn { label: string; tokens: number }

const dayKey = (date: Date) => `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
const dayLabel = (date: Date) => `${date.getDate()}/${date.getMonth() + 1}`;
const WEEKDAYS = ['CN', 'T2', 'T3', 'T4', 'T5', 'T6', 'T7'];

/** The columns of the chart: hours of today, days, groups of days, or the last twelve months. */
export function usageColumns(range: UsageRange, timelines: UsageTimeline[], now = new Date()): UsageColumn[] {
  const total = (key: string) => timelines.reduce((all, line) => all + (line.days[key] ?? 0), 0);
  if (range === 'today') {
    const slots = Array.from({ length: 8 }, (_, i) => ({ label: `${i * 3}h`, tokens: 0 }));
    const today = dayKey(now);
    for (const line of timelines) for (const [key, value] of Object.entries(line.hours ?? {})) {
      const at = new Date(Number(key) * 1000);
      if (dayKey(at) === today) slots[Math.floor(at.getHours() / 3)].tokens += value;
    }
    return slots;
  }
  if (range === 'all') {
    return Array.from({ length: 12 }, (_, i) => {
      const month = new Date(now.getFullYear(), now.getMonth() - 11 + i, 1);
      const prefix = dayKey(month).slice(0, 8);
      return { label: `T${month.getMonth() + 1}`, tokens: timelines.reduce((all, line) => all
        + Object.entries(line.days).reduce((part, [key, value]) => part + (key.startsWith(prefix) ? value : 0), 0), 0) };
    });
  }
  const length = range === '7d' ? 7 : range === '30d' ? 30 : now.getDate();
  const days = Array.from({ length }, (_, i) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - length + 1 + i));
  if (range === '7d') return days.map((day) => ({ label: WEEKDAYS[day.getDay()], tokens: total(dayKey(day)) }));
  const step = length > 10 ? 3 : 1;
  return Array.from({ length: Math.ceil(length / step) }, (_, i) => {
    const group = days.slice(i * step, (i + 1) * step);
    return { label: dayLabel(group[0]), tokens: group.reduce((all, day) => all + total(dayKey(day)), 0) };
  });
}

export interface UsageSum { input: number; cached: number; output: number; total: number; requests: number; costUsd: number | null; savingsUsd: number | null; priced: boolean }

/** Adds rows up. `priced` is false when some row has no known price, so the cost is a lower bound. */
export function sumModels(rows: ModelUsage[]): UsageSum {
  const known = (values: Array<number | null>) => values.some((value) => value !== null) ? values.reduce<number>((all, value) => all + (value ?? 0), 0) : null;
  return {
    input: sum(...rows.map((row) => row.tokens.inputTokens - row.tokens.cachedInputTokens)),
    cached: sum(...rows.map((row) => row.tokens.cachedInputTokens)),
    output: sum(...rows.map((row) => row.tokens.outputTokens)),
    total: sum(...rows.map((row) => row.tokens.totalTokens)),
    requests: sum(...rows.map((row) => row.requestCount)),
    costUsd: known(rows.map((row) => row.costUsd)),
    savingsUsd: known(rows.map((row) => row.savingsUsd)),
    priced: rows.every((row) => row.costUsd !== null),
  };
}
