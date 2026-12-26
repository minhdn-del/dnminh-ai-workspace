import { uiLocale } from "../utils/locale";
import { resolveCodexAccountReferenceDisplayName } from "../utils/codexAccountDisplayName";
import { useEffect, useState, type ReactNode } from "react";
import { useDurableUiSetting } from "../hooks/useDurableUiSetting";
import { previewDurableUiSetting, readDurableUiSetting } from "../utils/durableUiSettings";
import { CodexOutputSpeed } from "../components/codex/CodexOutputSpeed";
import { aggregateOutputSpeed, formatOutputSpeed } from "../utils/codexOutputSpeed";
import { Check, CircleAlert, Columns3, Route, Search, SlidersHorizontal, X, Zap } from "lucide-react";
import { SingleSelectDropdown } from "../components/SingleSelectDropdown";
import { Button, Card, Select } from "../ui";
import { PaginationControls } from "../components/PaginationControls";
import { CodexRequestProxyLabel } from "../components/codex/CodexRequestProxyLabel";
import { CodexRequestDetailModal } from "../components/codex/CodexRequestDetailModal";
import { authorizationFallbackReasonKey, authorizationFallbackSummaryKey, hasRequestFirstResponse, recordedServiceTierAdaptation, requestAuthorizationRouteKey, requestedServiceTierLabelKey } from "../utils/codexRequestDiagnostics";
import { resolveCodexApiServiceLogModelPair } from "../utils/codexApiServiceLogModel";
import type { CodexLocalAccessUsageEvent } from "../types/codexLocalAccess";
import type { RequestLogKindFilter, RequestLogStatusFilter } from "./CodexApiServicePage";
import type { CodexApiServiceViewProps } from "./CodexApiServiceView";
import "./CodexApiRequestLogs.css";
import "../components/codex/CodexAuthorizationFallback.css";

const INTERNAL_API_KEY_ID = "__cockpit_internal__";

const LOG_COLUMNS_STORAGE_KEY = "codex.apiService.logColumns.v1";
const LOG_COLUMNS = [
  { id: "time", width: 124 },
  { id: "model", width: 140 },
  { id: "account", width: 160 },
  { id: "apiKey", width: 116 },
  { id: "result", width: 84 },
  { id: "input", width: 88 },
  { id: "output", width: 80 },
  { id: "firstResponse", width: 92 },
  { id: "latency", width: 92 },
  { id: "cost", width: 115 },
  { id: "tokens", width: 170 },
  { id: "performance", width: 165 },
  { id: "notes", width: 190 },
  { id: "source", width: 185 },
  { id: "proxy", width: 190 },
  { id: "requestId", width: 155 },
] as const;
type LogColumn = typeof LOG_COLUMNS[number]["id"];
const DEFAULT_LOG_COLUMNS: LogColumn[] = ["time", "model", "account", "apiKey", "result", "input", "output", "firstResponse", "latency"];
const NUMERIC_COLUMNS: LogColumn[] = ["input", "output", "firstResponse", "latency", "cost"];

/** Today's rows need only the clock; older ones keep the date. */
function shortTime(timestamp: number, fallback: (timestamp: number) => string): string {
  const date = new Date(timestamp);
  return date.toDateString() === new Date().toDateString()
    ? date.toLocaleTimeString(uiLocale(), { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false }) : fallback(timestamp);
}

function readLogColumns(raw: string | null): LogColumn[] {
  try {
    const stored: unknown = JSON.parse(raw || "null");
    if (Array.isArray(stored)) {
      const selected = LOG_COLUMNS.filter(({ id }) => stored.includes(id)).map(({ id }) => id);
      return selected.some((id) => id === "model" || id === "result") ? selected : ["model", ...selected];
    }
  } catch {
    // If the preference is damaged or storage is unavailable, show the default columns.
  }
  return DEFAULT_LOG_COLUMNS;
}

type Props = Pick<CodexApiServiceViewProps,
  "accountDisplayNames" |
  "openTimeoutSettings" |
  "cleanRequestLogErrorDetail" |
  "clearRequestLogFilters" |
  "codexInstances" |
  "formatCompactNumber" |
  "formatDateTime" |
  "formatLatencyMs" |
  "formatUsdCost" |
  "hasRequestLogFilters" |
  "maskAccountText" |
  "normalizeRequestLogPageSize" |
  "REQUEST_LOG_PAGE_SIZE_OPTIONS" |
  "requestKindLabel" |
  "requestLogAccountScope" |
  "requestLogHighTokensOnly" |
  "requestLogTokenThreshold" |
  "requestLogAccountQuery" |
  "requestLogApiKeyQuery" |
  "requestLogCurrentPage" |
  "requestLogError" |
  "requestLogErrorQuery" |
  "requestLogEvents" |
  "requestLogInstanceOptions" |
  "requestLogInstanceQuery" |
  "requestLogSourceKind" |
  "requestLogPeerIp" |
  "requestLogKindFilter" |
  "requestLogKindOptions" |
  "requestLogLoaded" |
  "requestLogLoading" |
  "requestLogModelQuery" |
  "requestLogSessionQuery" |
  "requestLogPageSize" |
  "requestLogRangeEnd" |
  "requestLogRangeStart" |
  "requestLogStatusFilter" |
  "requestLogStatusOptions" |
  "requestLogTotal" |
  "requestLogTotalPages" |
  "resolveClientInstanceLabel" |
  "setRequestLogAccountQuery" |
  "setRequestLogAccountScope" |
  "setRequestLogHighTokensOnly" |
  "setRequestLogTokenThreshold" |
  "setRequestLogApiKeyQuery" |
  "setRequestLogErrorQuery" |
  "setRequestLogInstanceQuery" |
  "setRequestLogSourceKind" |
  "setRequestLogPeerIp" |
  "setRequestLogKindFilter" |
  "setRequestLogModelQuery" |
  "setRequestLogSessionQuery" |
  "setRequestLogPage" |
  "setRequestLogPageSize" |
  "setRequestLogStatusFilter" |
  "t" |
  "truncateRequestLogErrorDetail"
>;

export function CodexApiRequestLogs(props: Props) {
  const {
    accountDisplayNames,
    cleanRequestLogErrorDetail,
    clearRequestLogFilters,
    codexInstances,
    formatCompactNumber,
    formatDateTime,
    formatLatencyMs,
    formatUsdCost,
    hasRequestLogFilters,
    maskAccountText,
    normalizeRequestLogPageSize,
    REQUEST_LOG_PAGE_SIZE_OPTIONS,
    requestKindLabel,
    requestLogAccountScope,
    requestLogHighTokensOnly,
    requestLogTokenThreshold,
    requestLogAccountQuery,
    requestLogApiKeyQuery,
    requestLogCurrentPage,
    requestLogError,
    requestLogErrorQuery,
    requestLogEvents,
    requestLogInstanceOptions,
    requestLogInstanceQuery,
    requestLogSourceKind,
    requestLogPeerIp,
    requestLogKindFilter,
    requestLogKindOptions,
    requestLogLoaded,
    requestLogLoading,
    requestLogModelQuery,
    requestLogSessionQuery,
    requestLogPageSize,
    requestLogRangeEnd,
    requestLogRangeStart,
    requestLogStatusFilter,
    requestLogStatusOptions,
    requestLogTotal,
    requestLogTotalPages,
    resolveClientInstanceLabel,
    setRequestLogAccountQuery,
    setRequestLogAccountScope,
    setRequestLogHighTokensOnly,
    setRequestLogTokenThreshold,
    setRequestLogApiKeyQuery,
    setRequestLogErrorQuery,
    setRequestLogInstanceQuery,
    setRequestLogSourceKind,
    setRequestLogPeerIp,
    setRequestLogKindFilter,
    setRequestLogModelQuery,
    setRequestLogSessionQuery,
    setRequestLogPage,
    setRequestLogPageSize,
    setRequestLogStatusFilter,
    t,
    truncateRequestLogErrorDetail
  } = props;
  const sourceLabels = {
    all: t("codex.apiService.logs.allSources"),
    local: t("codex.apiService.logs.sourceLocal"),
    lan: t("codex.apiService.logs.sourceLan"),
    remote: t("codex.apiService.logs.sourceRemote"),
    unknown: t("common.unknown"),
  };
  const [selectedRequest, setSelectedRequest] = useState<CodexLocalAccessUsageEvent | null>(null);
  const visibleColumns = readLogColumns(useDurableUiSetting(LOG_COLUMNS_STORAGE_KEY));
  const [columnSettingsOpen, setColumnSettingsOpen] = useState(false);
  const [tokenThresholdText, setTokenThresholdText] = useState(() => String(requestLogTokenThreshold));
  useEffect(() => setTokenThresholdText(String(requestLogTokenThreshold)), [requestLogTokenThreshold]);
  const typedThreshold = /^\d+$/.test(tokenThresholdText) ? Number(tokenThresholdText) : 0;
  const validThreshold = Number.isSafeInteger(typedThreshold) && typedThreshold > 0;
  const thresholdHint = t("codex.apiService.logs.highTokenHint", { threshold: formatCompactNumber(requestLogTokenThreshold) });
  const activeAdvancedFilterCount = [
    (requestLogSessionQuery ?? "").trim(),
    (requestLogApiKeyQuery ?? "").trim(),
    requestLogInstanceQuery && requestLogInstanceQuery !== "all" ? requestLogInstanceQuery : "",
    requestLogSourceKind && requestLogSourceKind !== "all" ? requestLogSourceKind : "",
    (requestLogPeerIp ?? "").trim(),
    (requestLogErrorQuery ?? "").trim(),
  ].filter(Boolean).length;
  const [advancedFiltersOpen, setAdvancedFiltersOpen] = useState(
    () => activeAdvancedFilterCount > 0,
  );
  useEffect(() => {
    if (activeAdvancedFilterCount > 0) {
      setAdvancedFiltersOpen(true);
    }
  }, [activeAdvancedFilterCount]);
  const columnVisible = (column: LogColumn) => visibleColumns.includes(column);
  const columnRequired = (column: LogColumn) => (column === "model" || column === "result") &&
    columnVisible(column) && !columnVisible(column === "model" ? "result" : "model");
  const activeColumns = LOG_COLUMNS.filter(({ id }) => columnVisible(id));
  const toggleColumn = (column: LogColumn) => {
    const current = readLogColumns(readDurableUiSetting(LOG_COLUMNS_STORAGE_KEY));
    if ((column === "model" || column === "result") && current.includes(column) &&
        !current.includes(column === "model" ? "result" : "model")) return;
    const next = LOG_COLUMNS.filter(({ id }) => id === column ? !current.includes(id) : current.includes(id)).map(({ id }) => id);
    previewDurableUiSetting(LOG_COLUMNS_STORAGE_KEY, JSON.stringify(next));
  };
  const seconds = (milliseconds: number) => t("codex.apiService.logs.seconds", {
    value: (milliseconds / 1000).toLocaleString(uiLocale(), { maximumFractionDigits: milliseconds < 10_000 ? 1 : 0 }) });
  const pageSpeed = aggregateOutputSpeed(requestLogEvents);
  const pageSpeedValue = formatOutputSpeed(pageSpeed.tokensPerSecond);
  const initialLoading = requestLogLoading && !requestLogLoaded;
  return (
              <>
                <div className="api-tools">
                  <span className="api-find"><Search size={16} aria-hidden="true" />
                    <input className="l-input" value={requestLogModelQuery} onChange={(event) => setRequestLogModelQuery(event.target.value)}
                      placeholder={t("codex.apiService.logs.modelPlaceholder")} aria-label={t("codex.apiService.logs.modelPlaceholder")} /></span>
                  <Select label={t("codex.apiService.logs.statusFilter")} value={requestLogStatusFilter} options={requestLogStatusOptions}
                    onValueChange={(value) => setRequestLogStatusFilter(value as RequestLogStatusFilter)} />
                  <Select label={t("codex.apiService.logs.kindFilter")} value={requestLogKindFilter} options={requestLogKindOptions}
                    onValueChange={(value) => setRequestLogKindFilter(value as RequestLogKindFilter)} />
                  <Button variant={advancedFiltersOpen ? "soft" : "quiet"} aria-expanded={advancedFiltersOpen} onClick={() => setAdvancedFiltersOpen((open) => !open)}>
                    <SlidersHorizontal size={16} aria-hidden="true" />{t("codex.apiService.logs.moreFilters")}
                    {activeAdvancedFilterCount > 0 && <span className="codex-request-log-filter-badge">{activeAdvancedFilterCount}</span>}
                  </Button>
                  {hasRequestLogFilters && <Button variant="quiet" onClick={clearRequestLogFilters}>{t("codex.apiService.logs.clearFilters")}</Button>}
                  {requestLogAccountScope && (
                    <Button title={t("codex.apiService.logs.clearFilters")} onClick={() => setRequestLogAccountScope(null)}>
                      {maskAccountText(requestLogAccountScope.name)} <X size={14} aria-hidden="true" />
                    </Button>
                  )}
                  <span className="tku-gap" />
                  <div
                    className="codex-request-log-column-picker"
                    onBlur={(event) => {
                      if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setColumnSettingsOpen(false);
                    }}
                    onKeyDown={(event) => {
                      if (event.key === "Escape") {
                        setColumnSettingsOpen(false);
                        event.currentTarget.querySelector<HTMLButtonElement>("button")?.focus();
                      }
                    }}
                  >
                    <Button variant="quiet" aria-expanded={columnSettingsOpen} aria-haspopup="true" onClick={() => setColumnSettingsOpen((open) => !open)}>
                      <Columns3 size={16} aria-hidden="true" />{t("codex.apiService.logs.columnSettings")}
                    </Button>
                    {columnSettingsOpen && <div className="codex-request-log-column-options" role="group" aria-label={t("codex.apiService.logs.columnSettings")}>
                      {LOG_COLUMNS.map(({ id }) => <button
                        type="button"
                        key={id}
                        className="codex-request-log-column-option"
                        aria-pressed={columnVisible(id)}
                        disabled={columnRequired(id)}
                        onClick={() => toggleColumn(id)}
                      >
                        <span className={`codex-request-log-column-check ${columnVisible(id) ? "checked" : ""}`} aria-hidden="true">{columnVisible(id) && <Check size={12} />}</span>
                        {t(`codex.apiService.logs.columns.${id}`)}
                      </button>)}
                    </div>}
                  </div>
                </div>
                {advancedFiltersOpen && (
                  <Card padded>
                    <div className="codex-api-service-log-filters">
                      <label>
                        <span>{t("codex.apiService.logs.accountFilter")}</span>
                        <input
                          value={requestLogAccountQuery}
                          onChange={(event) => setRequestLogAccountQuery(event.target.value)}
                          placeholder={t("codex.apiService.logs.accountPlaceholder")}
                        />
                      </label>
                      <label>
                        <span>{t("codex.apiService.logs.sessionFilter")}</span>
                        <input
                          value={requestLogSessionQuery}
                          onChange={(event) => setRequestLogSessionQuery(event.target.value)}
                          placeholder={t("codex.apiService.logs.sessionPlaceholder")}
                        />
                      </label>
                      <label>
                        <span>
                          {t("codex.apiService.logs.apiKeyFilter", "API Key")}
                        </span>
                        <input
                          value={requestLogApiKeyQuery}
                          onChange={(event) =>
                            setRequestLogApiKeyQuery(event.target.value)
                          }
                          placeholder={t(
                            "codex.apiService.logs.apiKeyPlaceholder",
                            "Name or ID",
                          )}
                        />
                      </label>
                      <label>
                        <span>
                          {t("codex.apiService.logs.instanceFilter", "Instance")}
                        </span>
                        <SingleSelectDropdown
                          value={requestLogInstanceQuery}
                          options={requestLogInstanceOptions}
                          onChange={setRequestLogInstanceQuery}
                          ariaLabel={t(
                            "codex.apiService.logs.instanceFilter",
                            "Instance",
                          )}
                          placeholder={t(
                            "codex.apiService.logs.allInstances",
                            "All Instances",
                          )}
                        />
                      </label>
                      <label>
                        <span>{t("codex.apiService.logs.connectionSource")}</span>
                        <SingleSelectDropdown
                          value={requestLogSourceKind}
                          options={Object.entries(sourceLabels).map(([value, label]) => ({ value, label }))}
                          onChange={setRequestLogSourceKind}
                          ariaLabel={t("codex.apiService.logs.connectionSource")}
                        />
                      </label>
                      <label>
                        <span>{t("codex.apiService.logs.peerIp")}</span>
                        <input
                          value={requestLogPeerIp}
                          onChange={(event) => setRequestLogPeerIp(event.target.value)}
                          spellCheck={false}
                          placeholder="192.168.1.10"
                        />
                      </label>
                      <label>
                        <span>
                          {t("codex.apiService.logs.errorFilter", "Error")}
                        </span>
                        <input
                          value={requestLogErrorQuery}
                          onChange={(event) =>
                            setRequestLogErrorQuery(event.target.value)
                          }
                          placeholder={t(
                            "codex.apiService.logs.errorPlaceholder",
                            "Error category",
                          )}
                        />
                      </label>
                      <form className="codex-request-log-threshold" onSubmit={(event) => {
                        event.preventDefault();
                        if (validThreshold) setRequestLogTokenThreshold(typedThreshold);
                      }}>
                        <label>
                          <span>{t("codex.apiService.logs.tokenThreshold")}</span>
                          <input inputMode="numeric" value={tokenThresholdText}
                            aria-invalid={!validThreshold}
                            onChange={(event) => setTokenThresholdText(event.target.value)} />
                        </label>
                        <button type="submit" className="btn btn-secondary btn-sm"
                          disabled={!validThreshold || typedThreshold === requestLogTokenThreshold}>
                          {t("common.confirm")}
                        </button>
                      </form>
                    </div>
                    <Button variant={requestLogHighTokensOnly ? "soft" : "quiet"} title={thresholdHint} aria-pressed={requestLogHighTokensOnly}
                      onClick={() => setRequestLogHighTokensOnly(!requestLogHighTokensOnly)}>
                      <Zap size={16} aria-hidden="true" />{t("codex.apiService.logs.highTokenRequests")}
                    </Button>
                  </Card>
                )}
                <Card title={t("codex.apiService.logs.listTitle")} subtitle={requestLogEvents.length > 0 && pageSpeedValue != null
                  ? <span title={t("common.outputSpeed.pageHint")}>{t("codex.apiService.logs.listSpeed", { value: pageSpeedValue })}</span> : t("codex.apiService.logs.listHint")}>
                <div className="codex-api-service-log-list">
                  {requestLogError && (
                    <div className="codex-api-service-message error">
                      <CircleAlert size={15} />
                      <span>{requestLogError}</span>
                    </div>
                  )}
                  {initialLoading && requestLogEvents.length === 0 && (
                    <div className="codex-api-service-empty">
                      {t("codex.apiService.logs.loading", "Đang tải nhật ký")}
                    </div>
                  )}
                  {requestLogEvents.length > 0 && <div className="codex-request-log-scroll" tabIndex={0} role="region" aria-label={t("codex.localAccess.requestLogTitle")} aria-busy={requestLogLoading}>
                    <table className="codex-request-log-table" style={{ minWidth: activeColumns.reduce((width, column) => width + column.width, 0) }}>
                      <colgroup>
                        {activeColumns.map(({ id, width }) => <col key={id} style={{ width }} />)}
                      </colgroup>
                      <thead><tr>
                        {activeColumns.map(({ id }) => <th key={id} scope="col" title={t(`codex.apiService.logs.columns.${id}`)} className={NUMERIC_COLUMNS.includes(id) ? "numeric" : undefined}>{t(`codex.apiService.logs.columns.${id}`)}</th>)}
                      </tr></thead>
                      <tbody>{requestLogEvents.map((event, index) => {
                        const fullErrorDetail = cleanRequestLogErrorDetail(event.errorMessage);
                        const fallbackSummaryKey = authorizationFallbackSummaryKey(event.authorizationFallback);
                        const fallbackAccount = event.authorizationFallback ? maskAccountText(resolveCodexAccountReferenceDisplayName(event.authorizationFallback.fromAccountId, null, accountDisplayNames, t("common.apiKeyAccount"))) : "";
                        const errorDetail = truncateRequestLogErrorDetail(fullErrorDetail);
                        const accountDisplayName = resolveCodexAccountReferenceDisplayName(event.accountId, event.email, accountDisplayNames, t("common.apiKeyAccount")) || "—";
                        const maskedAccount = maskAccountText(accountDisplayName);
                        const adaptation = recordedServiceTierAdaptation(event.serviceTierAdaptation);
                        const originalTier = adaptation?.requestedTier ?? event.requestedServiceTier?.trim() ?? "";
                        const originalTierKey = requestedServiceTierLabelKey(originalTier);
                        const requestedTier = (adaptation?.sentTier ?? originalTier).toLowerCase();
                        const speed = ["priority", "fast"].includes(requestedTier) ? "fast"
                          : requestedTier === "ultrafast" ? "ultrafast"
                          : ["standard", "default"].includes(requestedTier) ? "standard" : null;
                        // Show the upstream model even if it equals the requested one; never guess it for old records.
                        const { requestedModel, upstreamModel } = resolveCodexApiServiceLogModelPair(event);
                        const apiKeyLabel = event.apiKeyId === INTERNAL_API_KEY_ID
                          ? t("codex.localAccess.internalSchedulerLabel", "Internal scheduler")
                          : event.apiKeyLabel || event.apiKeyId || "—";
                        const connectionLabel = event.connectionSource
                          ? `${sourceLabels[event.connectionSource.kind]} · ${event.connectionSource.peerIp}`
                          : sourceLabels.unknown;
                        const instanceLabel = resolveClientInstanceLabel(event.clientInstanceId, codexInstances, t);
                        const openable = (id: LogColumn, content: ReactNode) => event.requestId && id === activeColumns[0].id
                          ? <button type="button" className="codex-request-log-open" title={t("codex.requestDiagnostics.details")}>{content}</button> : content;
                        return <tr key={`${event.timestamp}-${event.requestId || event.apiKeyId}-${index}`}
                          className={event.requestId ? "is-clickable" : undefined} onClick={event.requestId ? () => setSelectedRequest(event) : undefined}>
                          {columnVisible("time") && <td>{openable("time", <span className="codex-request-log-time">{shortTime(event.timestamp, formatDateTime)}</span>)}</td>}
                          {columnVisible("model") && <td>{openable("model", <strong className="codex-request-log-truncate" title={requestedModel}>{requestedModel}</strong>)}</td>}
                          {columnVisible("account") && <td><span className="codex-request-log-truncate" title={maskedAccount}>{maskedAccount}</span></td>}
                          {columnVisible("apiKey") && <td><span className="codex-request-log-truncate" title={apiKeyLabel}>{apiKeyLabel}</span></td>}
                          {columnVisible("result") && <td>{openable("result", <span className={event.success ? undefined : "codex-request-log-error"} title={fullErrorDetail || event.errorCategory || undefined}>{t(event.success ? "codex.apiService.logs.done" : "codex.apiService.logs.failed")}</span>)}</td>}
                          {columnVisible("input") && <td className="numeric">{event.inputTokens.toLocaleString(uiLocale())}</td>}
                          {columnVisible("output") && <td className="numeric">{event.outputTokens.toLocaleString(uiLocale())}</td>}
                          {columnVisible("firstResponse") && <td className="numeric" title={t("codex.requestDiagnostics.firstResponseHint")}>{hasRequestFirstResponse(event.firstResponseMs) ? seconds(event.firstResponseMs) : "–"}</td>}
                          {columnVisible("latency") && <td className="numeric">{event.latencyMs > 0 ? seconds(event.latencyMs) : "–"}</td>}
                          {columnVisible("cost") && <td className="numeric">{formatUsdCost(event.estimatedCostUsd)}</td>}
                          {columnVisible("tokens") && <td><div className="codex-request-log-token-grid">
                            {([["tokenInput", event.inputTokens], ["tokenOutput", event.outputTokens], ["tokenCache", event.cachedTokens], ["tokenTotal", event.totalTokens]] as const).map(([key, count]) => <span key={key} className={key === "tokenTotal" ? "codex-request-log-token-total" : undefined}>
                              <span className="codex-request-log-label" title={t(`codex.apiService.logs.${key}`)}>{t(`codex.apiService.logs.${key}`)}</span><span className="codex-request-log-token-value" title={String(count)}>{formatCompactNumber(count)}</span>
                            </span>)}
                            {event.inputTextCharacters != null && (
                              <span title={t("codex.apiService.logs.inputTextCharactersHint")}>
                                <span className="codex-request-log-label">{t("codex.apiService.logs.inputTextCharacters")}</span>
                                <span className="codex-request-log-token-value">{event.inputTextCharacters.toLocaleString(uiLocale())}</span>
                              </span>
                            )}
                            {event.totalTokens >= requestLogTokenThreshold && (
                              <span className="codex-request-log-high-token" title={thresholdHint}>
                                <Zap size={12} aria-hidden="true" />
                                {t("codex.apiService.logs.highTokenBadge")}
                              </span>
                            )}
                          </div></td>}
                          {columnVisible("performance") && <td><div className="codex-request-log-stack codex-request-log-performance">
                            <span title={t("codex.requestDiagnostics.firstResponseHint")}><span className="codex-request-log-label" title={t("codex.requestDiagnostics.firstResponse")}>{t("codex.requestDiagnostics.firstResponse")}</span><span>{hasRequestFirstResponse(event.firstResponseMs) ? formatLatencyMs(event.firstResponseMs) : "—"}</span></span>
                            <span><span className="codex-request-log-label" title={t("codex.requestDiagnostics.totalLatency")}>{t("codex.requestDiagnostics.totalLatency")}</span><span>{formatLatencyMs(event.latencyMs)}</span></span>
                            <span><span className="codex-request-log-label" title={t("common.outputSpeed.label")}>{t("common.outputSpeed.label")}</span><CodexOutputSpeed event={event} t={t} hideLabel /></span>
                          </div></td>}
                          {columnVisible("notes") && <td><div className="codex-request-log-stack">
                            {upstreamModel && <span className="codex-request-log-truncate codex-request-log-upstream" title={`${t("codex.apiService.logs.upstreamModel", "Mô hình gửi đi")}: ${upstreamModel}`}>↳ {upstreamModel}</span>}
                            <div className="codex-request-log-tags">
                                <span className="codex-api-service-pill muted">{requestKindLabel(event.requestKind, t)}</span>
                                {event.reasoningEffort && <span className="codex-api-service-pill muted" title={t("codex.apiService.logs.reasoningEffort", "Cường độ suy luận")}>{event.reasoningEffort}</span>}
                                {adaptation?.reason === 'official_default_only' ? <span className="codex-request-log-speed standard adjusted" title={t("codex.apiService.logs.officialDefaultSpeed")}>
                                  {t("codex.apiService.logs.speedAdjusted", { tier: originalTierKey ? t(originalTierKey) : originalTier })}
                                </span> : speed && <span className={`codex-request-log-speed ${speed}`} title={t(adaptation ? "codex.apiService.logs.sentTier" : "codex.apiService.logs.requestedTier", { tier: t(`codex.speed.${speed}`) })}>
                                  {speed !== "standard" && <Zap size={12} aria-hidden="true" />}
                                  {t(`codex.speed.${speed}`)}
                                </span>}
                              </div>
                            {fallbackSummaryKey && <span className="codex-api-service-pill muted codex-request-log-fallback" title={`${fallbackAccount} · ${t(authorizationFallbackReasonKey(event.authorizationFallback!.reason))}`}><Route size={12} aria-hidden="true" />{t(fallbackSummaryKey)}</span>}
                            {event.httpStatus ? <span>{t("codex.apiService.logs.httpStatus", { status: event.httpStatus, defaultValue: "HTTP {{status}}" })}</span> : null}
                            {(event.errorCategory || errorDetail) && <span className="codex-request-log-truncate codex-request-log-error" title={fullErrorDetail || event.errorCategory}>{event.errorCategory || errorDetail}</span>}
                          </div></td>}
                          {columnVisible("source") && <td><div className="codex-request-log-stack">
                            <span className="codex-request-log-truncate" title={connectionLabel}><span className="codex-request-log-label">{t("codex.apiService.logs.connectionSource")}</span> {connectionLabel}</span>
                            <span className="codex-request-log-truncate" title={`${t("codex.apiService.logs.apiKeyFilter", "API Key")}: ${apiKeyLabel}`}><span className="codex-request-log-label">{t("codex.apiService.logs.apiKeyFilter", "API Key")}</span> {apiKeyLabel}</span>
                            <span className="codex-request-log-truncate" title={event.clientInstanceId ? `${instanceLabel} (${event.clientInstanceId})` : instanceLabel}><span className="codex-request-log-label">{t("codex.apiService.logs.instanceFilter", "Instance")}</span> {instanceLabel}</span>
                            <span className="codex-request-log-truncate" title={t(requestAuthorizationRouteKey(event.accountId, event.authorizationRoute))}><span className="codex-request-log-label">{t("codex.requestDiagnostics.authorizationRoute")}</span> {t(requestAuthorizationRouteKey(event.accountId, event.authorizationRoute))}</span>
                          </div></td>}
                          {columnVisible("proxy") && <td><CodexRequestProxyLabel route={event.proxyRoute} t={t} /></td>}
                          {columnVisible("requestId") && <td><span className="codex-request-log-truncate codex-request-log-id" title={event.requestId}>{event.requestId || "—"}</span></td>}
                        </tr>;
                      })}</tbody>
                    </table>
                  </div>}
                  {!initialLoading &&
                    !requestLogError &&
                    requestLogEvents.length === 0 && (
                      <div className="codex-api-service-empty">
                        {t("codex.localAccess.requestLogEmpty", "Chưa có nhật ký yêu cầu")}
                      </div>
                    )}
                </div>
                <PaginationControls
                  totalItems={requestLogTotal}
                  currentPage={requestLogCurrentPage}
                  totalPages={requestLogTotalPages}
                  pageSize={requestLogPageSize}
                  pageSizeOptions={REQUEST_LOG_PAGE_SIZE_OPTIONS}
                  rangeStart={requestLogRangeStart}
                  rangeEnd={requestLogRangeEnd}
                  canGoPrevious={requestLogCurrentPage > 1}
                  canGoNext={requestLogCurrentPage < requestLogTotalPages}
                  onPageSizeChange={(pageSize) => {
                    setRequestLogPageSize(
                      normalizeRequestLogPageSize(pageSize),
                    );
                    setRequestLogPage(1);
                  }}
                  onPreviousPage={() =>
                    setRequestLogPage((page) => Math.max(1, page - 1))
                  }
                  onNextPage={() =>
                    setRequestLogPage((page) =>
                      Math.min(requestLogTotalPages, page + 1),
                    )
                  }
                />
                </Card>
                {selectedRequest && <CodexRequestDetailModal onOpenTimeoutSettings={(field) => { setSelectedRequest(null); props.openTimeoutSettings(field); }} accountDisplayNames={accountDisplayNames} event={selectedRequest} maskAccountText={maskAccountText} onClose={() => setSelectedRequest(null)} />}
              </>
  );
}
