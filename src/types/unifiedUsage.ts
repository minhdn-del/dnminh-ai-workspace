export type UsageChannel = 'codex' | 'chatgpt-web' | 'claude-code' | 'claude-web' | 'antigravity';
export type UsageRange = 'today' | '7d' | '30d' | 'month' | 'all';
export type BrowserUsageChannel = 'chatgpt-web' | 'claude-web';

/** Input includes cache read/write; output includes thinking. Subsets are never added again. */
export interface UsageTokens {
  inputTokens: number;
  outputTokens: number;
  cachedInputTokens: number;
  cacheWriteTokens: number | null;
  thinkingTokens: number | null;
  totalTokens: number;
}

export interface UsageChannelSummary {
  channel: UsageChannel;
  status: 'ready' | 'partial' | 'unavailable' | 'error';
  reported: UsageTokens | null;
  estimated: UsageTokens | null;
  /** A snapshot of loaded browser content, never an estimate of repeated request context. */
  loadedContent?: UsageTokens | null;
  requestCount: number | null;
  sessionCount: number | null;
  source: 'local-codex' | 'local-claude' | 'local-antigravity' | 'user-import';
  warningCount: number;
}

export interface UsageTimeRange {
  fromTimestamp: number | null;
  toTimestamp: number;
}

export interface BrowserUsageRecord {
  id: string;
  channel: BrowserUsageChannel;
  sessionId: string;
  timestamp: string;
  inputTokens: number;
  outputTokens: number;
  cachedInputTokens: number;
  confidence: 'reported' | 'estimated';
  provenance: string;
  measurement?: 'request-usage' | 'loaded-content';
  method?: string;
  unit?: 'tokens';
  evidence?: 'local-dom' | 'provider-report' | 'user-report';
}

export interface ClaudeUsageTokens {
  inputTokens: number;
  outputTokens: number;
  cachedInputTokens: number;
  cacheWriteTokens: number;
  totalTokens: number;
}

export interface ClaudeUsageSession {
  sessionId: string;
  model: string;
  lastTimestamp: number;
  requestCount: number;
  totals: ClaudeUsageTokens;
}

export interface ClaudeUsageReport {
  totals: ClaudeUsageTokens;
  requestCount: number;
  sessionCount: number;
  recordsFound?: number;
  sessions: ClaudeUsageSession[];
  filesScanned: number;
  rootsFound: number;
  partial: boolean;
  warningCount: number;
  scannedAt: number;
}
