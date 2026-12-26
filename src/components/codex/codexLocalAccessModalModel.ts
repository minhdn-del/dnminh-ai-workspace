import type { TFunction } from "i18next";
import { type CodexAccount } from "../../types/codex";
import type {
  CodexLocalAccessAccountHealth,
  CodexLocalAccessCollection,
  CodexLocalAccessScope,
  CodexLocalAccessRoutingStrategy,
  CodexLocalAccessState,
  CodexLocalAccessUsageStats,
} from "../../types/codexLocalAccess";
import {
  formatCodexQuotaPoolPercent,
  formatCodexQuotaPoolWindowLabel,
  summarizeCodexQuotaPool,
  type CodexQuotaPoolItem,
} from "../../utils/codexQuotaPool";
import { isBlockingCodexAccountQuotaError } from "../../utils/codexQuotaError";
import { getCodexServiceEndpoint, getCodexServiceSourceId } from "../../utils/chatgptPlanOverview";

/** State-free calculations and display formatting shared by the API service modal. */
export interface AccountPoolHealthSummary {
  total: number;
  available: number;
  abnormal: number;
  cooldown: number;
  missing: number;
  authError: number;
  quotaLimited: number;
}

export interface CustomRoutingDraftRule {
  priority: number;
  weight: number;
  isBackup: boolean;
  isPreferred: boolean;
}

export type AccountUsagePriority = "lowest" | "normal" | "highest";

export interface TestChatMessage {
  id: string;
  role: "user" | "assistant";
  content: string;
  imageDataUrl?: string;
  latencyMs?: number | null;
  failureTitle?: string;
  failureDetail?: string;
}

export function getLocalAccessTestModelIds(
  modelIds: string[],
  collection: Pick<CodexLocalAccessCollection, "imageGenerationMode" | "imageGenerationModel" | "imageGenerationAccountModels"> | null | undefined,
): string[] {
  if (!collection || collection.imageGenerationMode === "disabled") return modelIds;
  return [...new Set([
    ...modelIds,
    collection.imageGenerationModel,
    ...Object.values(collection.imageGenerationAccountModels ?? {}),
  ].filter(Boolean))];
}

export const CUSTOM_ROUTING_PRIORITY_MIN = 0;
export const CUSTOM_ROUTING_PRIORITY_MAX = 100;
export const CUSTOM_ROUTING_WEIGHT_MIN = 1;
export const CUSTOM_ROUTING_WEIGHT_MAX = 100;
const ABNORMAL_ACCOUNT_FAILURE_CATEGORIES = new Set([
  "auth_unavailable",
  "auth_refresh_failed",
  "account_prepare_failed",
]);

export function normalizeAccessScope(value: string): CodexLocalAccessScope {
  return value === "lan" ? "lan" : "localhost";
}

function clampInteger(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return Math.min(max, Math.max(min, Math.round(value)));
}

export function normalizeCustomRoutingPriority(value: number): number {
  return clampInteger(
    value,
    CUSTOM_ROUTING_PRIORITY_MIN,
    CUSTOM_ROUTING_PRIORITY_MAX,
  );
}

export function normalizeCustomRoutingWeight(value: number): number {
  return clampInteger(
    value,
    CUSTOM_ROUTING_WEIGHT_MIN,
    CUSTOM_ROUTING_WEIGHT_MAX,
  );
}

export function resolveAccountUsagePriority(
  rule?: Pick<CustomRoutingDraftRule, "isBackup" | "isPreferred"> | null,
): AccountUsagePriority {
  if (rule?.isPreferred) return "highest";
  if (rule?.isBackup) return "lowest";
  return "normal";
}

export function formatCompactNumber(value: number): string {
  return new Intl.NumberFormat("en", {
    notation: value >= 1000 ? "compact" : "standard",
    maximumFractionDigits: value >= 1000 ? 1 : 0,
  }).format(value || 0);
}

export function formatLatencyMs(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "--";
  if (value >= 1000) return `${(value / 1000).toFixed(2)}s`;
  return `${Math.round(value)}ms`;
}

export function formatUsdCost(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "$0.00";
  if (value < 0.000001) return "<$0.000001";
  if (value < 0.01) return `$${value.toFixed(6)}`;
  if (value < 1) return `$${value.toFixed(4)}`;
  return `$${value.toFixed(2)}`;
}

export function createTestChatMessage(
  role: TestChatMessage["role"],
  content: string,
  extra: Partial<Omit<TestChatMessage, "id" | "role" | "content">> = {},
): TestChatMessage {
  return {
    id: `${role}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
    role,
    content,
    ...extra,
  };
}

export function formatQuotaPoolLabel(
  baseLabel: string,
  pool: CodexQuotaPoolItem,
  weeklyLabel: string,
): string {
  const quotaText = pool.windows
    .map(
      (window) =>
        `${formatCodexQuotaPoolWindowLabel(window.label, weeklyLabel)} ${formatCodexQuotaPoolPercent(window.percentage)}`,
    )
    .join(" · ");
  return quotaText ? `${baseLabel} · ${quotaText}` : baseLabel;
}

export function summarizeQuotaPoolsByPlan(
  accounts: CodexAccount[],
): Record<string, CodexQuotaPoolItem> {
  return summarizeCodexQuotaPool(accounts).byPlan;
}

export function areSetsEqual(left: Set<string>, right: Set<string>): boolean {
  if (left.size !== right.size) return false;
  for (const value of left) {
    if (!right.has(value)) return false;
  }
  return true;
}

function isAbnormalAccountFailure(
  health?: CodexLocalAccessAccountHealth,
): boolean {
  return Boolean(
    health &&
    ((health.schedulerAvailable === false && !health.cooldowns.length) ||
      (health.consecutiveFailures >= 3 &&
        health.lastFailureCategory &&
        ABNORMAL_ACCOUNT_FAILURE_CATEGORIES.has(health.lastFailureCategory))),
  );
}

export function formatRequestResultDetail(
  t: TFunction,
  usage?: CodexLocalAccessUsageStats | null,
): string {
  return t("codex.localAccess.stats.requestsDetail", {
    success: formatCompactNumber(usage?.successCount ?? 0),
    failed: formatCompactNumber(
      Math.max(
        (usage?.failureCount ?? 0) -
          (usage?.clientCanceledCount ?? 0) -
          (usage?.upstreamResponseFailedCount ?? 0) -
          (usage?.streamIncompleteCount ?? 0),
        0,
      ),
    ),
    canceled: formatCompactNumber(usage?.clientCanceledCount ?? 0),
    upstreamFailed: formatCompactNumber(
      usage?.upstreamResponseFailedCount ?? 0,
    ),
    incomplete: formatCompactNumber(usage?.streamIncompleteCount ?? 0),
    defaultValue:
      "OK {{success}} / Lỗi {{failed}} / Hủy {{canceled}} / Nguồn {{upstreamFailed}} / Chưa xong {{incomplete}}",
  });
}

export function buildLocalAccessSummaryStats(
  t: TFunction,
  selectedTotals: CodexLocalAccessUsageStats | undefined,
  avgLatencyMs: number,
  successRate: number,
) {
  return [
    {
      key: "requests",
      label: t("codex.localAccess.stats.requests", "Yêu cầu"),
      value: formatCompactNumber(selectedTotals?.requestCount ?? 0),
      detail: formatRequestResultDetail(t, selectedTotals),
    },
    {
      key: "tokens",
      label: t("codex.localAccess.stats.tokens", "Token"),
      value: formatCompactNumber(selectedTotals?.totalTokens ?? 0),
      detail: t("codex.localAccess.stats.tokensDetail", {
        input: formatCompactNumber(selectedTotals?.inputTokens ?? 0),
        output: formatCompactNumber(selectedTotals?.outputTokens ?? 0),
        defaultValue: "Đầu vào {{input}} / Đầu ra {{output}}",
      }),
    },
    {
      key: "specialTokens",
      label: t("codex.localAccess.stats.specialTokens", "Bộ đệm / Suy luận"),
      value: formatCompactNumber(
        (selectedTotals?.cachedTokens ?? 0) +
          (selectedTotals?.reasoningTokens ?? 0),
      ),
      detail: t("codex.localAccess.stats.specialTokensDetail", {
        cached: formatCompactNumber(selectedTotals?.cachedTokens ?? 0),
        reasoning: formatCompactNumber(selectedTotals?.reasoningTokens ?? 0),
        defaultValue: "Bộ đệm {{cached}} / Suy luận {{reasoning}}",
      }),
    },
    {
      key: "cost",
      label: t("codex.localAccess.stats.estimatedCost", "Giá trị ước tính"),
      value: formatUsdCost(selectedTotals?.estimatedCostUsd ?? 0),
      detail: t(
        "codex.localAccess.stats.estimatedCostDetail",
        "Cộng dồn từ ảnh chụp giá của từng yêu cầu",
      ),
    },
    {
      key: "latency",
      label: t("codex.localAccess.stats.avgLatency", "Độ trễ TB"),
      value: formatLatencyMs(avgLatencyMs),
      detail: t("codex.localAccess.stats.successRate", {
        rate: successRate,
        defaultValue: "Tỷ lệ thành công {{rate}}%",
      }),
    },
  ];
}

export function summarizeAccountPoolHealth(
  localAccessAccounts: CodexAccount[],
  accountIds: string[],
  state: (Pick<CodexLocalAccessState, "accountHealth" | "accountPoolHealth" | "recoverySuppressedAccountIds">
    & { collection?: Pick<CodexLocalAccessCollection, 'pausedAccountIds' | 'officialAccountSourceIds' | 'officialAccountBindings'> | null;
      serviceMembers?: CodexLocalAccessState['serviceMembers'] }) | null,
): AccountPoolHealthSummary {
  const accountById = new Map(
    localAccessAccounts.map((account) => [account.id, account]),
  );
  const healthById = new Map(
    (state?.accountHealth ?? []).map((health) => [health.accountId, health]),
  );
  const paused = new Set(state?.collection?.pausedAccountIds ?? []);
  // Accounts in the quiet period after a manual restore count neither as failed nor as available,
  // as in the account state dialog.
  const suppressedAccountIds = new Set(
    (state?.recoverySuppressedAccountIds ?? [])
      .map((accountId) => accountId.trim())
      .filter(Boolean),
  );
  const poolUnavailableAccountIds = new Set<string>();
  (state?.accountPoolHealth ?? []).forEach((pool) => {
    // A pool failure without member diagnostics does not establish account health.
    (pool.accountStatuses ?? [])
      .filter((member) => !member.available && member.accountId.trim())
      .forEach((member) => poolUnavailableAccountIds.add(member.accountId.trim()));
  });
  const sourceMembers = new Map<string, string[]>();
  const memberSources = new Map(state?.serviceMembers?.map((member) => [member.accountId, member.sourceAccountId]));
  for (const accountId of new Set(accountIds)) {
    const account = accountById.get(accountId);
    const sourceId = memberSources.get(accountId) ?? state?.collection?.officialAccountSourceIds?.[accountId]
      ?? (account ? getCodexServiceSourceId(account) : accountId);
    const members = sourceMembers.get(sourceId) ?? [];
    members.push(accountId);
    sourceMembers.set(sourceId, members);
  }
  const summary: AccountPoolHealthSummary = {
    total: sourceMembers.size,
    available: 0,
    abnormal: 0,
    cooldown: 0,
    missing: 0,
    authError: 0,
    quotaLimited: 0,
  };

  const memberStatus = (accountId: string) => {
    if (paused.has(accountId)) return 'paused';
    if (suppressedAccountIds.has(accountId)) {
      return 'available';
    }
    const account = accountById.get(accountId);
    const health = healthById.get(accountId);
    if (!account) {
      return 'missing';
    }
    if (health?.cooldowns?.length) {
      return 'cooldown';
    }
    if (!state?.collection?.officialAccountBindings?.[accountId] && isBlockingCodexAccountQuotaError(getCodexServiceEndpoint(account))) {
      return 'quotaLimited';
    }
    if (isAbnormalAccountFailure(health)) {
      return 'authError';
    }
    if (health && !health.available) {
      return 'unavailable';
    }
    if (poolUnavailableAccountIds.has(accountId)) {
      return 'unavailable';
    }
    return 'available';
  };
  for (const memberIds of sourceMembers.values()) {
    const statuses = memberIds.map(memberStatus);
    // Display identity is shared; actual route health is not. A healthy
    // selected transport keeps the original account available.
    if (statuses.includes('available')) summary.available += 1;
    else if (statuses.every((status) => status === 'missing')) {
      summary.missing += 1;
      summary.abnormal += 1;
    } else if (statuses.includes('cooldown')) summary.cooldown += 1;
    else if (statuses.includes('quotaLimited')) summary.quotaLimited += 1;
    else if (statuses.includes('authError')) {
      summary.authError += 1;
      summary.abnormal += 1;
    }
  }

  return summary;
}

export function buildLocalAccessRoutingStrategyOptions(t: TFunction) {
  return [
    {
      value: "auto",
      label: t("codex.localAccess.routingStrategy.auto", "Tự động (khuyến nghị)"),
    },
    {
      value: "quota_high_first",
      label: t(
        "codex.localAccess.routingStrategy.quotaHighFirst",
        "Ưu tiên hạn mức cao",
      ),
    },
    {
      value: "quota_low_first",
      label: t(
        "codex.localAccess.routingStrategy.quotaLowFirst",
        "Ưu tiên hạn mức thấp",
      ),
    },
    {
      value: "plan_high_first",
      label: t(
        "codex.localAccess.routingStrategy.planHighFirst",
        "Ưu tiên gói cao",
      ),
    },
    {
      value: "plan_low_first",
      label: t(
        "codex.localAccess.routingStrategy.planLowFirst",
        "Ưu tiên gói thấp",
      ),
    },
    {
      value: "expiry_soon_first",
      label: t(
        "codex.localAccess.routingStrategy.expirySoonFirst",
        "Sắp hết hạn trước",
      ),
    },
    {
      value: "five_hour_reset_soon_first",
      label: t("codex.localAccess.routingStrategy.fiveHourResetSoonFirst"),
    },
    {
      value: "custom",
      label: t("codex.localAccess.routingStrategy.custom", "Tùy chỉnh"),
    },
  ] satisfies Array<{
    value: CodexLocalAccessRoutingStrategy;
    label: string;
  }>;
}
