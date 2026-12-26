import { useCallback } from "react";
import type { TFunction } from "i18next";
import {
} from "./codexAccountsControllerModel";
import {
  formatModelProviderUsageInteger,
  formatModelProviderUsageTokenCount,
  formatModelProviderUsageMoney,
  resolveNewApiQuotaSnapshot,
} from "../services/modelProviderUsageService";
import type { CodexModelProviderUsageSummary } from "../services/codexModelProviderService";

/**
 * API Key / 模型供应商额度的展示格式化。
 * 从 useCodexAccountsAccessController 拆出，保持原有行为与调用签名不变。
 */
export function useCodexApiKeyUsageFormatting(
  t: TFunction,
  formatDate: (timestamp: number) => string,
) {
  const formatApiKeyUsageMoney = useCallback(
    (value?: number | null, unit?: string | null): string =>
      formatModelProviderUsageMoney(value ?? undefined, unit ?? undefined),
    [],
  );

  const formatApiKeyUsageQuotaValue = useCallback(
    (
      summary: CodexModelProviderUsageSummary | undefined,
      value?: number | null,
    ): string => {
      if (summary?.quotaUnlimited === true) {
        return t("codex.modelProviders.usage.unlimitedQuota", "Không giới hạn");
      }
      return formatApiKeyUsageMoney(value, summary?.unit);
    },
    [formatApiKeyUsageMoney, t],
  );

  const formatApiKeyUsagePercent = useCallback(
    (summary?: CodexModelProviderUsageSummary): number | null => {
      if (summary?.mode === "new_api") {
        const { granted, available } = resolveNewApiQuotaSnapshot(summary);
        if (granted != null && available != null && granted > 0) {
          return Math.max(
            0,
            Math.min(100, Math.round(((granted - available) / granted) * 100)),
          );
        }
        return null;
      }
      const used = summary?.quotaUsed ?? summary?.totalCost;
      const limit = summary?.quotaLimit;
      if (
        typeof used !== "number" ||
        typeof limit !== "number" ||
        !Number.isFinite(used) ||
        !Number.isFinite(limit) ||
        limit <= 0
      ) {
        return 0;
      }
      return Math.max(0, Math.min(100, Math.round((used / limit) * 100)));
    },
    [],
  );

  const formatApiKeyUsageDetailLabel = useCallback(
    (key: string, fallback: string): string => {
      const labels: Record<string, string> = {
        modelName: t("common.codexUsage.model"),
        intervalRemaining: t("codex.modelProviders.usage.fields.intervalRemaining"),
        intervalLimit: t("codex.modelProviders.usage.fields.intervalLimit"),
        intervalRemainingPercent: t("codex.modelProviders.usage.fields.intervalRemainingPercent"),
        intervalExpiresAt: t("codex.modelProviders.usage.fields.intervalExpiresAt"),
        weeklyRemaining: t("codex.modelProviders.usage.fields.weeklyRemaining"),
        weeklyLimit: t("codex.modelProviders.usage.fields.weeklyLimit"),
        weeklyRemainingPercent: t("codex.modelProviders.usage.fields.weeklyRemainingPercent"),
        weeklyExpiresAt: t("codex.modelProviders.usage.fields.weeklyExpiresAt"),
        dailyLimit: t("common.apiBudget.dailyLimit"),
        dailyRemaining: `${t("common.apiBudget.daily")} · ${t("codex.modelProviders.usage.fields.remaining")}`,
        dailyExpiresAt: `${t("common.apiBudget.daily")} · ${t("common.apiBudget.resetsAt")}`,
        monthlyRemainingPercent: `${t("common.apiBudget.monthly")} · ${t("codex.modelProviders.usage.fields.remaining")} (%)`,
        monthlyExpiresAt: `${t("common.apiBudget.monthly")} · ${t("common.apiBudget.resetsAt")}`,
        status: t("codex.modelProviders.usage.fields.status", "Trạng thái"),
        planName: t("codex.modelProviders.usage.fields.planName", "Gói"),
        remaining: t("codex.modelProviders.usage.fields.remaining", "Còn lại"),
        balance: t("codex.modelProviders.usage.fields.balance", "Số dư"),
        quotaUnlimited: t(
          "codex.modelProviders.usage.fields.quotaUnlimited",
          "Không giới hạn",
        ),
        todayRequests: t(
          "codex.modelProviders.usage.fields.todayRequests",
          "Yêu cầu hôm nay",
        ),
        todayTokens: t(
          "codex.modelProviders.usage.fields.todayTokens",
          "Token hôm nay",
        ),
        todayCost: t("codex.modelProviders.usage.fields.todayCost", "Chi phí hôm nay"),
        totalRequests: t(
          "codex.modelProviders.usage.fields.totalRequests",
          "Tổng yêu cầu",
        ),
        totalTokens: t(
          "codex.modelProviders.usage.fields.totalTokens",
          "Tổng Token",
        ),
        totalCost: t("codex.modelProviders.usage.fields.totalCost", "Tổng chi phí"),
        hardLimitUsd: t(
          "codex.modelProviders.usage.fields.hardLimitUsd",
          "Giới hạn cứng",
        ),
        softLimitUsd: t(
          "codex.modelProviders.usage.fields.softLimitUsd",
          "Giới hạn mềm",
        ),
        systemHardLimitUsd: t(
          "codex.modelProviders.usage.fields.systemHardLimitUsd",
          "Giới hạn hệ thống",
        ),
        accessUntil: t(
          "codex.modelProviders.usage.fields.accessUntil",
          "Truy cập đến",
        ),
        expiresAt: t("codex.modelProviders.usage.fields.expiresAt", "Hết hạn"),
        totalGranted: t(
          "codex.modelProviders.usage.fields.totalGranted",
          "Đã cấp",
        ),
        totalAvailable: t(
          "codex.modelProviders.usage.fields.totalAvailable",
          "Khả dụng",
        ),
        modelLimitsEnabled: t(
          "codex.modelProviders.usage.fields.modelLimitsEnabled",
          "Giới hạn mô hình",
        ),
        totalUsage: t(
          "codex.modelProviders.usage.fields.totalUsage",
          "Tổng sử dụng",
        ),
        isAvailable: t("codex.modelProviders.usage.fields.isAvailable"),
        currency: t("codex.modelProviders.usage.fields.currency"),
        totalBalance: t(
          "codex.modelProviders.usage.fields.totalBalance",
          "Tổng số dư",
        ),
        grantedBalance: t(
          "codex.modelProviders.usage.fields.grantedBalance",
          "Số dư tặng",
        ),
        toppedUpBalance: t(
          "codex.modelProviders.usage.fields.toppedUpBalance",
          "Số dư nạp",
        ),
      };
      return labels[key] ?? fallback;
    },
    [t],
  );

  const formatApiKeyUsageDetailValue = useCallback(
    (item: { key: string; value: string }, unit?: string | null): string => {
      const raw = item.value.trim();
      const numeric = Number(raw);
      if (
        Number.isFinite(numeric) &&
        (item.key.includes("Tokens") ||
          item.key === "todayTokens" ||
          item.key === "totalTokens")
      ) {
        return formatModelProviderUsageTokenCount(numeric);
      }
      if (Number.isFinite(numeric) && item.key === "accessUntil") {
        return numeric > 0 ? formatDate(numeric * 1000) : "-";
      }
      if (Number.isFinite(numeric) && item.key === "expiresAt") {
        return numeric > 0 ? formatDate(numeric * 1000) : "-";
      }
      if (
        Number.isFinite(numeric) &&
        ["intervalExpiresAt", "dailyExpiresAt", "weeklyExpiresAt", "monthlyExpiresAt"].includes(item.key)
      ) {
        return numeric > 0 ? formatDate(numeric * 1000) : "-";
      }
      if (
        item.key === "quotaUnlimited" ||
        item.key === "modelLimitsEnabled" ||
        item.key === "isAvailable"
      ) {
        if (raw === "true")
          return t("codex.modelProviders.usage.booleanTrue", "Có");
        if (raw === "false")
          return t("codex.modelProviders.usage.booleanFalse", "Không");
      }
      if (
        Number.isFinite(numeric) &&
        [
          "remaining",
          "balance",
          "todayCost",
          "totalCost",
          "hardLimitUsd",
          "softLimitUsd",
          "systemHardLimitUsd",
          "totalBalance",
          "grantedBalance",
          "toppedUpBalance",
        ].includes(item.key)
      ) {
        return formatApiKeyUsageMoney(numeric, unit);
      }
      if (
        Number.isFinite(numeric) &&
        ["totalGranted", "totalAvailable"].includes(item.key)
      ) {
        return formatModelProviderUsageInteger(numeric);
      }
      if (Number.isFinite(numeric) && item.key === "totalUsage") {
        return formatApiKeyUsageMoney(numeric / 100, unit);
      }
      if (
        Number.isFinite(numeric) &&
        (item.key.includes("Requests") ||
          item.key === "todayRequests" ||
          item.key === "totalRequests")
      ) {
        return formatModelProviderUsageInteger(numeric);
      }
      return raw || "-";
    },
    [formatApiKeyUsageMoney, t],
  );

  const findApiKeyUsageDetail = useCallback(
    (summary: CodexModelProviderUsageSummary | undefined, key: string) =>
      summary?.details?.find((item) => item.key === key),
    [],
  );

  const formatApiKeyUsageDetailByKey = useCallback(
    (
      summary: CodexModelProviderUsageSummary | undefined,
      key: string,
    ): string => {
      const detail = findApiKeyUsageDetail(summary, key);
      if (!detail) return "-";
      return formatApiKeyUsageDetailValue(detail, summary?.unit);
    },
    [findApiKeyUsageDetail, formatApiKeyUsageDetailValue],
  );

  return {
    findApiKeyUsageDetail,
    formatApiKeyUsageDetailByKey,
    formatApiKeyUsageDetailLabel,
    formatApiKeyUsageDetailValue,
    formatApiKeyUsageMoney,
    formatApiKeyUsagePercent,
    formatApiKeyUsageQuotaValue,
  };
}
