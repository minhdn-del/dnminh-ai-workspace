import { quotaUsedText } from "../utils/locale";
import { CodexRemoteServicePanel } from '../components/codex/CodexRemoteServicePanel';
import { isOpenAIOfficialUsageAccount } from "../utils/openaiOfficialUsage";
import { OpenAIOfficialUsagePanel } from "../components/codex/OpenAIOfficialUsagePanel";
import type { ReactElement } from "react";
import type { TFunction } from "i18next";
import { Database } from "lucide-react";
import { isCodexChatCompletionsApiKeyAccount, type CodexAccount } from "../types/codex";
import { getClaudeQuotaClass } from "../types/claude";
import { isCodexApiKeyUsageQueryEligible, isDeepSeekAccount } from "../utils/codexDeepSeekAccess";
import { ModelProviderUsagePanel } from "../components/model-provider/ModelProviderUsagePanel";
import { CodexQuotaMiniRows } from "../components/codex/CodexQuotaMiniRows";
import {
  resolveApiKeyUsageMode,
} from "./codexAccountsControllerModel";
import {
  formatModelProviderUsageInteger,
  formatModelProviderUsageTokenCount,
  presentNewApiQuota,
  resolveNewApiQuotaSnapshot,
} from "../services/modelProviderUsageService";
import type {
  CodexModelProvider,
  CodexModelProviderUsageSummary,
} from "../services/codexModelProviderService";
import type { CodexApiKeyUsageState } from "../services/codexApiKeyUsageRefreshService";

/** Input of the quota panel for API key and provider accounts. */
export interface CodexApiKeyUsagePanelOptions {
  account: CodexAccount;
  provider: CodexModelProvider | null;
  variant?: "card" | "table";
  usageState: CodexApiKeyUsageState | undefined;
  onRefresh?: () => void;
  t: TFunction;
  formatApiKeyUsagePercent: (summary?: CodexModelProviderUsageSummary) => number | null;
  formatApiKeyUsageMoney: (value?: number | null, unit?: string | null) => string;
  formatApiKeyUsageQuotaValue: (
    summary: CodexModelProviderUsageSummary | undefined,
    value?: number | null,
  ) => string;
  formatApiKeyUsageDetailLabel: (key: string, fallback: string) => string;
  formatApiKeyUsageDetailValue: (
    item: { key: string; value: string },
    unit?: string | null,
  ) => string;
  formatApiKeyUsageDetailByKey: (
    summary: CodexModelProviderUsageSummary | undefined,
    key: string,
  ) => string;
  findApiKeyUsageDetail: (
    summary: CodexModelProviderUsageSummary | undefined,
    key: string,
  ) => { key: string; label: string; value: string } | undefined;
}


/** Renders the quota panel, or nothing for other accounts. */
export function renderCodexApiKeyUsagePanel({
  account,
  provider,
  variant = "card",
  usageState,
  onRefresh,
  t,
  formatApiKeyUsagePercent,
  formatApiKeyUsageMoney,
  formatApiKeyUsageQuotaValue,
  formatApiKeyUsageDetailLabel,
  formatApiKeyUsageDetailValue,
  formatApiKeyUsageDetailByKey,
  findApiKeyUsageDetail,
}: CodexApiKeyUsagePanelOptions): ReactElement {
  if (usageState?.summary?.cockpit) return <CodexRemoteServicePanel state={usageState} variant={variant} t={t} />;
  if (isOpenAIOfficialUsageAccount(account, provider?.baseUrl)) {
    return <OpenAIOfficialUsagePanel provider={provider} apiKey={account.openai_api_key ?? ""} sourceBinding={usageState?.sourceBinding} onRefresh={onRefresh} summary={usageState?.summary} loading={usageState?.loading} error={usageState?.error} variant={variant} t={t} />;
  }
  if (
    isCodexChatCompletionsApiKeyAccount(account) &&
    !isCodexApiKeyUsageQueryEligible(account, provider?.customUsage ? "custom" : provider?.integrationType, usageState?.summary)
  ) {
    return <></>;
  }
  const summary = usageState?.summary;
  const loading = usageState?.loading === true;
  const apiKey = (account.openai_api_key || "").trim();
  const baseUrl =
    provider?.baseUrl.trim() || (account.api_base_url || "").trim();
  const canRefresh = Boolean(apiKey && baseUrl);
  const usageMode = resolveApiKeyUsageMode(summary);
  if (usageMode === "custom") {
    return <ModelProviderUsagePanel summary={summary} variant={variant} />;
  }
  const isDeepSeekUsage =
    isDeepSeekAccount(account) || usageMode === "deepseek";
  const isNewApiUsage = usageMode === "new_api";
  const isSub2ApiUsage = usageMode === "sub2api";
  const isTokenPlanUsage = usageMode === "token_plan";
  const isPercent = summary?.unit?.trim() === "%";
  const planRemaining = summary?.quotaRemaining ?? summary?.remaining;
  const usedPercent = formatApiKeyUsagePercent(summary);
  const newApiQuota = resolveNewApiQuotaSnapshot(summary);
  if (isDeepSeekUsage) {
    return (
      <div className={`codex-api-key-usage-panel ${variant} sub2api`}>
        <div className="codex-api-key-usage-grid">
          <div>
            <span>
              {t(
                "codex.modelProviders.usage.fields.totalBalance",
                "Tổng số dư",
              )}
            </span>
            <strong>
              {formatApiKeyUsageMoney(summary?.balance, summary?.unit)}
            </strong>
          </div>
          <div>
            <span>
              {t(
                "codex.modelProviders.usage.fields.grantedBalance",
                "Số dư tặng",
              )}
            </span>
            <strong>
              {formatApiKeyUsageDetailByKey(summary, "grantedBalance")}
            </strong>
          </div>
          <div>
            <span>
              {t(
                "codex.modelProviders.usage.fields.toppedUpBalance",
                "Số dư nạp",
              )}
            </span>
            <strong>
              {formatApiKeyUsageDetailByKey(summary, "toppedUpBalance")}
            </strong>
          </div>
        </div>
        {!summary && usageState?.error ? (
          <div className="codex-api-key-usage-empty">
            {t("common.shared.quota.queryFailed", "Truy vấn hạn mức thất bại")}
          </div>
        ) : null}
      </div>
    );
  }
  if (variant === "card" && summary && isNewApiUsage) {
    const quota = presentNewApiQuota(
      summary,
      t("codex.newApi.quota.unlimited", "Không giới hạn"),
      t("dashboard.noData", "Không có dữ liệu"),
    );
    const expiresText =
      quota.expiresAt != null
        ? formatApiKeyUsageDetailValue({
            key: "expiresAt",
            value: String(quota.expiresAt),
          })
        : "-";
    return (
      <div
        className="quota-item codex-api-key-quota-item new-api"
        title={`${t("codex.modelProviders.usage.balance", "Số dư")}: ${quota.text}`}
      >
        <div className="quota-header">
          <Database size={14} />
          <span className="quota-label">
            {t("codex.modelProviders.usage.balance", "Số dư")}
          </span>
          <span className="quota-pct high">{quota.text}</span>
        </div>
        {quota.percent != null && (
          <div className="quota-bar-track">
            <div className="quota-bar high" style={{ width: `${quota.percent}%` }} />
          </div>
        )}
        {expiresText !== "-" && (
          <span className="quota-reset">
            {t("codex.modelProviders.usage.fields.expiresAt", "Hết hạn")}:{" "}
            {expiresText}
          </span>
        )}
      </div>
    );
  }
  if (variant === "card" && summary && isTokenPlanUsage) {
    const windows = summary.quotaUnlimited ? [] : [
      { key: "interval", label: t("codex.localAccess.quotaPool.hourlyShort") },
      { key: "weekly", label: t("codex.localAccess.quotaPool.weeklyShort") },
      { key: "monthly", label: t("codex.localAccess.statsRange.monthly") },
    ].flatMap(({ key, label }) => {
      const value = findApiKeyUsageDetail(summary, `${key}RemainingPercent`)?.value.trim();
      const remaining = value ? Number(value) : NaN;
      if (!Number.isFinite(remaining)) return [];
      const percentage = Math.max(0, Math.min(100, Math.round(remaining)));
      const reset = findApiKeyUsageDetail(summary, `${key}ExpiresAt`);
      const resetText = reset ? formatApiKeyUsageDetailValue(reset, summary.unit) : undefined;
      return [{
        key,
        label,
        percentage,
        quotaClass: getClaudeQuotaClass(100 - percentage),
        valueText: quotaUsedText(percentage),
        resetText: resetText !== "-" ? resetText : undefined,
      }];
    });
    if (windows.length > 1) {
      return (
        <div className="codex-api-key-quota-item token-plan" title={summary.planName ?? undefined}>
          <CodexQuotaMiniRows items={windows} t={t} />
        </div>
      );
    }
    const remainingQuota = summary.quotaRemaining ?? summary.remaining;
    const quotaLimit = summary.quotaLimit;
    let remainingPercent: number | null = null;
    if (!summary.quotaUnlimited && remainingQuota != null && Number.isFinite(remainingQuota)) {
      const percent = isPercent
        ? remainingQuota
        : quotaLimit != null && Number.isFinite(quotaLimit) && quotaLimit > 0
          ? (remainingQuota / quotaLimit) * 100
          : null;
      if (percent != null) {
        remainingPercent = Math.max(0, Math.min(100, Math.round(percent)));
      }
    }
    const quotaBarClass = remainingPercent == null ? "" : getClaudeQuotaClass(100 - remainingPercent);
    // A percentage is a quota and says what is used. An amount of money or tokens says what is left.
    const usedText = isPercent && remainingPercent != null ? quotaUsedText(remainingPercent) : null;
    const quotaText = usedText ?? formatApiKeyUsageQuotaValue(summary, remainingQuota);
    const resetDetail =
      findApiKeyUsageDetail(summary, "intervalExpiresAt") ??
      findApiKeyUsageDetail(summary, "weeklyExpiresAt") ??
      findApiKeyUsageDetail(summary, "expiresAt");
    // Coding plans such as Zhipu have a 5-hour and a weekly window. The main figure is the 5-hour one;
    // the weekly one stands next to it so nobody thinks there is no weekly limit.
    const weeklyRemainingDetail = findApiKeyUsageDetail(summary, "weeklyRemainingPercent");
    const weeklyRemaining = Number.parseFloat(weeklyRemainingDetail?.value ?? "");
    return (
      <div
        className="quota-item codex-api-key-quota-item token-plan"
        title={usedText ?? `${t(
          "codex.modelProviders.usage.fields.remaining",
          "Remaining",
        )}: ${quotaText}`}
      >
        <div className="quota-header">
          <Database size={14} />
          <span className="quota-label">
            {t("codex.modelProviders.usage.fields.planName", "Token Plan")}
          </span>
          <span className={`quota-pct ${quotaBarClass}`}>
            {quotaText}
            {Number.isFinite(weeklyRemaining) && (
              <span>
                {" · "}
                {t("codex.modelProviders.usage.fields.weeklyShort", "Weekly")}{" "}
                {quotaUsedText(weeklyRemaining)}
              </span>
            )}
          </span>
        </div>
        {remainingPercent != null && (
          <div className="quota-bar-track">
            <div
              className={`quota-bar ${quotaBarClass}`}
              style={{ width: `${100 - remainingPercent}%` }}
            />
          </div>
        )}
        {(summary.planName || resetDetail) && (
          <span className="quota-reset">
            {summary.planName || "Token Plan"}
            {resetDetail
              ? ` · ${formatApiKeyUsageDetailValue(resetDetail, summary.unit)}`
              : ""}
          </span>
        )}
      </div>
    );
  }
  if (variant === "card" && summary && isSub2ApiUsage) {
    return (
      <div className="codex-api-key-usage-panel sub2api">
        <div className="codex-api-key-usage-grid">
          <div>
            <span>
              {t("codex.modelProviders.usage.accountBalance", "Số dư tài khoản")}
            </span>
            <strong>
              {formatApiKeyUsageQuotaValue(
                summary,
                summary.remaining ??
                  summary.balance ??
                  summary.quotaRemaining,
              )}
            </strong>
          </div>
          <div>
            <span>
              {t(
                "codex.modelProviders.usage.fields.todayRequests",
                "Yêu cầu hôm nay",
              )}
            </span>
            <strong>
              {formatModelProviderUsageInteger(summary.todayRequests ?? 0)}
            </strong>
          </div>
          <div>
            <span>
              {t(
                "codex.modelProviders.usage.fields.todayTokens",
                "Token hôm nay",
              )}
            </span>
            <strong>
              {formatModelProviderUsageTokenCount(summary.todayTotalTokens ?? 0)}
            </strong>
          </div>
        </div>
      </div>
    );
  }
  if (summary && !usageMode) {
    return <></>;
  }
  return (
    <div
      className={`codex-api-key-usage-panel ${variant} ${summary ? "" : "empty"}`}
    >
      {summary ? (
        <>
          <div className="codex-api-key-usage-grid">
            {isDeepSeekUsage ? (
              <>
                {[
                  ["totalBalance", "Tổng số dư"],
                  ["grantedBalance", "Số dư tặng"],
                  ["toppedUpBalance", "Số dư nạp"],
                ].map(([key, fallback]) => (
                  <div key={key}>
                    <span>
                      {formatApiKeyUsageDetailLabel(key, fallback)}
                    </span>
                    <strong>
                      {formatApiKeyUsageDetailByKey(summary, key)}
                    </strong>
                  </div>
                ))}
              </>
            ) : isNewApiUsage ? (
              <>
                <div>
                  <span>
                    {t(
                      "codex.modelProviders.usage.fields.totalGranted",
                      "Đã cấp",
                    )}
                  </span>
                  <strong>
                    {formatApiKeyUsageMoney(newApiQuota.granted, summary.unit)}
                  </strong>
                </div>
                <div>
                  <span>
                    {t(
                      "codex.modelProviders.usage.fields.totalAvailable",
                      "Khả dụng",
                    )}
                  </span>
                  <strong>
                    {formatApiKeyUsageMoney(newApiQuota.available, summary.unit)}
                  </strong>
                </div>
                <div>
                  <span>
                    {t(
                      "codex.modelProviders.usage.fields.expiresAt",
                      "Hết hạn",
                    )}
                  </span>
                  <strong>
                    {formatApiKeyUsageDetailByKey(summary, "expiresAt")}
                  </strong>
                </div>
              </>
            ) : isTokenPlanUsage ? (
              <>
                <div>
                  <span>
                    {isPercent
                      ? t("codex.modelProviders.usage.fields.planUsage", "Quota")
                      : t("codex.modelProviders.usage.fields.remaining", "Remaining")}
                  </span>
                  <strong>
                    {isPercent && !summary.quotaUnlimited && planRemaining != null
                      ? quotaUsedText(planRemaining)
                      : formatApiKeyUsageQuotaValue(summary, planRemaining)}
                  </strong>
                </div>
                <div>
                  <span>
                    {t(
                      "codex.modelProviders.usage.fields.planName",
                      "Plan",
                    )}
                  </span>
                  <strong>{summary.planName || "-"}</strong>
                </div>
                <div>
                  <span>
                    {t(
                      "codex.modelProviders.usage.fields.expiresAt",
                      "Next Reset",
                    )}
                  </span>
                  <strong>
                    {formatApiKeyUsageDetailByKey(
                      summary,
                      findApiKeyUsageDetail(summary, "intervalExpiresAt")
                        ? "intervalExpiresAt"
                        : findApiKeyUsageDetail(summary, "weeklyExpiresAt")
                          ? "weeklyExpiresAt"
                          : "expiresAt",
                    )}
                  </strong>
                </div>
              </>
            ) : isSub2ApiUsage ? (
              <>
                <div>
                  <span>
                    {t(
                      "codex.modelProviders.usage.accountBalance",
                      "Số dư tài khoản",
                    )}
                  </span>
                  <strong>
                    {formatApiKeyUsageQuotaValue(
                      summary,
                      summary.remaining ??
                        summary.balance ??
                        summary.quotaRemaining,
                    )}
                  </strong>
                </div>
                <div>
                  <span>
                    {t(
                      "codex.modelProviders.usage.fields.todayRequests",
                      "Yêu cầu hôm nay",
                    )}
                  </span>
                  <strong>
                    {formatModelProviderUsageInteger(summary.todayRequests ?? 0)}
                  </strong>
                </div>
                <div>
                  <span>
                    {t(
                      "codex.modelProviders.usage.fields.todayTokens",
                      "Token hôm nay",
                    )}
                  </span>
                  <strong>
                    {formatModelProviderUsageTokenCount(
                      summary.todayTotalTokens ?? 0,
                    )}
                  </strong>
                </div>
              </>
            ) : null}
          </div>
          {isNewApiUsage ? (
            <div className="codex-api-key-usage-progress">
              <div className="cockpit-api-progress-track">
                <div
                  className="cockpit-api-progress-bar"
                  style={{ width: `${usedPercent}%` }}
                />
              </div>
              <span>{usedPercent}%</span>
            </div>
          ) : null}
        </>
      ) : (
        <div className="codex-api-key-usage-empty">
          {loading
            ? t("codex.modelProviders.usage.loading", "Đang truy vấn hạn mức...")
            : usageState?.error
              ? t("common.shared.quota.queryFailed", "Truy vấn hạn mức thất bại")
              : canRefresh && !usageState?.unavailable
                ? t("codex.modelProviders.usage.pending", "Đang chờ truy vấn hạn mức")
                : t("codex.modelProviders.usage.noKey", "Chưa có hạn mức để truy vấn")}
        </div>
      )}
    </div>
  );
}
