import { uiLocale } from './locale';
import type { TFunction } from 'i18next';
import { isCodexApiKeyAccount, isCodexChatgptPlanAccount, type CodexAccount } from '../types/codex';
import { resolveCodexAccountDisplayName } from './codexAccountDisplayName';

export interface CodexProviderPoolQuota {
  id: string;
  name: string;
  baseUrl?: string;
  mode?: string;
  remaining: number | null;
  total: number | null;
  unit: string | null;
  unlimited: boolean;
  status: 'ready' | 'stale' | 'failed' | 'unavailable';
  observedAt: number | null;
}

type CodexProviderQuotaDisplay = Pick<CodexProviderPoolQuota, 'remaining' | 'total' | 'unit' | 'unlimited' | 'status'>;

const quotaNumberFormat = { format: (value: number) => value.toLocaleString(uiLocale(), { maximumFractionDigits: 6 }) };

export function formatCodexProviderQuota(row: CodexProviderQuotaDisplay, t: TFunction): string {
  if (row.status === 'failed') return t('common.shared.quota.queryFailed');
  if (row.status === 'stale') return t('codex.apiService.providerQuotaStale');
  if (row.status === 'unavailable') return t('common.shared.quota.noData');
  if (row.remaining == null) return t('codex.newApi.quota.unlimited');

  const suffix = row.unit === '%' ? '%' : row.unit ? ` ${row.unit}` : '';
  const remaining = quotaNumberFormat.format(row.remaining) + suffix;
  const amount = row.total != null && !row.unlimited
    ? `${remaining} / ${quotaNumberFormat.format(row.total) + suffix}`
    : remaining;
  return row.unit ? amount : `${amount} · ${t('codex.apiService.providerQuotaUnitUnknown')}`;
}

function record(value: unknown): Record<string, unknown> | undefined {
  return value != null && typeof value === 'object' && !Array.isArray(value)
    ? value as Record<string, unknown>
    : undefined;
}

function finiteNumber(value: unknown): number | null {
  if (typeof value !== 'number' && (typeof value !== 'string' || !value.trim())) return null;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : null;
}

function text(value: unknown): string | null {
  return typeof value === 'string' && value.trim() ? value.trim() : null;
}

function readProviderQuota(account: CodexAccount) {
  const raw = record(account.quota?.raw_data);
  const summary = record(raw?.provider_usage);
  if (summary) {
    const quotaRemaining = finiteNumber(summary.quotaRemaining);
    return {
      remaining: quotaRemaining ?? finiteNumber(summary.balance) ?? finiteNumber(summary.remaining),
      total: quotaRemaining === null ? null : finiteNumber(summary.quotaLimit),
      unit: text(summary.unit),
      unlimited: summary.quotaUnlimited === true,
      mode: text(summary.mode) ?? undefined,
      invalid: summary.isValid === false || raw?.provider_usage_query_failed === true,
    };
  }

  return { remaining: null, total: null, unit: null, unlimited: false, mode: undefined, invalid: raw?.provider_usage_query_failed === true };
}

export function summarizeCodexProviderPoolQuotas(
  accounts: readonly CodexAccount[],
  now: number,
): CodexProviderPoolQuota[] {
  return accounts
    .filter((account) => isCodexApiKeyAccount(account) && !isCodexChatgptPlanAccount(account))
    .map((account) => {
      const { invalid, ...quota } = readProviderQuota(account);
      const timestamp = account.usage_updated_at;
      const observedAt = typeof timestamp === 'number' && Number.isFinite(timestamp) && timestamp > 0 ? timestamp : null;
      const hasValue = quota.remaining != null || quota.unlimited;
      const status = account.quota_error || invalid ? 'failed'
        : !hasValue ? 'unavailable'
        : observedAt === null || observedAt > now || now - observedAt > 900 ? 'stale'
        : 'ready';
      return {
        ...quota,
        id: account.id,
        name: account.api_provider_name?.trim() || resolveCodexAccountDisplayName(account),
        baseUrl: account.api_base_url ?? undefined,
        status,
        observedAt,
      };
    });
}
