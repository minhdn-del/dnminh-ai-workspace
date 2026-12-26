import { uiLocale } from "../../utils/locale";
import { canShowCodexProviderBalance } from "../../utils/codexDeepSeekAccess";
import { ModelProviderUsagePanel } from "../model-provider/ModelProviderUsagePanel";
import { presentNewApiQuota, resolveNewApiQuotaSnapshot } from "../../services/modelProviderUsageService";
import { OpenAIOfficialUsagePanel } from './OpenAIOfficialUsagePanel';
import { currentOpenAIUsageState, isOpenAIOfficialUsageUrl } from '../../utils/openaiOfficialUsage';
import { currentCustomProviderUsageState } from '../../utils/codexCustomProviderUsage';
import { ModalErrorMessage } from "../ModalErrorMessage";
import { ArrowDownWideNarrow, ArrowDown, ArrowUp, CircleAlert, ChevronDown, Copy, Clock, Database, ExternalLink, FileCode, GripVertical, Link2, LayoutGrid, Pencil, Plus, Rows3, Trash2, X, Search, Settings, Activity, RefreshCw, RotateCw, Play } from "lucide-react";
import { MultiSelectFilterDropdown } from "../MultiSelectFilterDropdown";
import { SingleSelectFilterDropdown } from "../SingleSelectFilterDropdown";
import { SingleSelectDropdown } from "../SingleSelectDropdown";
import { AccountTagFilterDropdown } from "../AccountTagFilterDropdown";
import { PaginationControls } from "../PaginationControls";
import { DEEPSEEK_API_PROVIDER_ID, resolveCodexApiProviderPresetId } from "../../utils/codexProviderPresets";
import { resolveCodexModelProviderForApiKey } from "../../utils/codexModelProviderKeyConfig";
import { getCodexSubscriptionPresentation } from "../../types/codex";
import { CodexQuickConfigCard } from "./CodexQuickConfigCard";
import {
  CodexServicePanelModal,
  type CodexServicePanelActionItem,
  type CodexServicePanelMetricItem,
} from "./CodexServicePanelModal";
import type {
  OAuthBindingSortBy,
  useCodexModelProviderManagerController,
} from "./CodexModelProviderManager";

export type CodexModelProviderManagerViewProps = ReturnType<typeof useCodexModelProviderManagerController>;

/** View of CodexModelProviderManager; state and actions come from the controller. */
export function CodexModelProviderManagerView(props: CodexModelProviderManagerViewProps) {
  const {
    formatUsageDetailLabel,
    formatUsageDetailValue,
    formatUsageQuotaValue,
    apiKeyPickerProviderId,
    batchTestCancelling,
    batchTestDeleting,
    batchTestError,
    batchTestFilter,
    batchTestModalOpen,
    batchTestModelCustom,
    batchTestModelId,
    batchTestModelOptions,
    batchTestResultSelectedProviderIds,
    batchTestSearchQuery,
    batchTestSelectedCount,
    batchTestSelectedProviderIds,
    batchTestSession,
    batchTestStep,
    closeBatchTestModal,
    providerLaunchDialog,
    displayInstances,
    deletingProviders,
    deletingProviderIds,
    draggedProviderCustomSortId,
    enablingProviderId,
    error,
    filteredProviderBatchTestRecords,
    filteredProviderIds,
    filteredProviders,
    formatDateTime,
    formatDurationMs,
    formatProviderBatchTestErrorMessage,
    getInstanceName,
    getProviderInstanceId,
    getSelectedProviderApiKey,
    handleBatchDeleteProviders,
    handleDeleteBatchTestResults,
    handleDeleteProvider,
    handleEnableProvider,
    handleOpenUninitializedInstance,
    handleOpenInstanceConfig,
    handleProviderCustomSortDragMove,
    handleProviderCustomSortDragStart,
    handleProviderInstanceChange,
    handleProviderOauthBindingChange,
    handleProviderSortByChange,
    handleStartBatchProviderTest,
    instancePickerProviderId,
    isAllBatchTestProvidersSelected,
    isAllProvidersSelected,
    isCurrentProviderActive,
    isInstanceReady,
    isProviderCustomSortActive,
    loading,
    maskAccountText,
    maskApiKey,
    openingInstanceId,
    moveProviderCustomSortProvider,
    notice,
    openBatchTestModal,
    openCreateModal,
    openEditModal,
    pickerSearchQuery,
    providerBatchTestCounts,
    providerBatchTestFilterOptions,
    providerBatchTestSelectableIds,
    providerBatchTestVisibleProviders,
    providerCustomSortDropTargetId,
    providerCustomSortProviders,
    providerDetailId,
    providerFilterOptions,
    providerNameFilter,
    providerOauthAccounts,
    providerOauthAvailableTags,
    providerOauthEligibleAccounts,
    providerOauthFilteredAccounts,
    providerOauthFilterTypes,
    providerOauthHasExistingBinding,
    providerOauthPagination,
    providerOauthSaving,
    providerOauthError,
    providerOauthSearchQuery,
    providerOauthSelectedAccountId,
    providerOauthSortBy,
    providerOauthSortDirection,
    providerOauthTagFilter,
    providerOauthTarget,
    providerOauthTierCounts,
    providerOauthTierFilterOptions,
    providerReferenceMap,
    providers,
    providerSortBy,
    providerSortDirection,
    providerUsageMap,
    relayBalanceDisabled,
    providerUsageRefreshingAll,
    providerViewMode,
    refreshAllProviderUsage,
    refreshProviderUsage,
    requestBatchTestCancellation,
    resetProviderCustomSortOrder,
    resolveBoundOAuthAccount,
    resolveInstanceById,
    resolvePresentation,
    resolveProviderApiKeyLabel,
    resolveProviderWireApi,
    searchQuery,
    selectedProviderApiKeyMap,
    selectedProviderIds,
    selectedProviderOauthAccount,
    selectFailedBatchTestResults,
    setApiKeyPickerProviderId,
    setBatchTestFilter,
    setBatchTestModelCustom,
    setBatchTestModelId,
    setBatchTestSearchQuery,
    setBatchTestStep,
    setInstancePickerProviderId,
    setNotice,
    setPickerSearchQuery,
    setProviderDetailId,
    setProviderNameFilter,
    setProviderOauthFilterTypes,
    setProviderOauthPickerId,
    setProviderOauthSearchQuery,
    setProviderOauthSelectedAccountId,
    setProviderOauthSortBy,
    setProviderOauthSortDirection,
    setProviderOauthTagFilter,
    setProviderSortDirection,
    setProviderViewMode,
    setSearchQuery,
    setSelectedProviderApiKeyMap,
    setShowProviderCustomSortModal,
    setShowQuickConfigModal,
    showProviderCustomSortModal,
    showQuickConfigModal,
    stopProviderCustomSortDragging,
    t,
    toggleAllVisibleBatchTestProviders,
    toggleAllVisibleBatchTestResults,
    toggleBatchTestProvider,
    toggleBatchTestResultProvider,
    toggleProviderOAuthFilterTypeValue,
    toggleProviderOAuthTagFilterValue,
    toggleProviderSelected,
    toggleSelectAllProviders,
  } = props;
  return (
    <div className="codex-provider-manager-page">
      {notice && (
        <div
          className={`message-bar ${notice.tone === "error" ? "error" : "success"}`}
        >
          {notice.text}
          <button
            onClick={() => setNotice(null)}
            aria-label={t("common.close", "Đóng")}
          >
            <X size={14} />
          </button>
        </div>
      )}

      {showQuickConfigModal && (
        <CodexQuickConfigCard onClose={() => setShowQuickConfigModal(false)} />
      )}

      <div className="toolbar">
        <div className="toolbar-left">
          <div className="search-box">
            <Search className="search-icon" size={16} />
            <input
              type="text"
              placeholder={t("common.search", "Tìm")}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />
          </div>
          <div className="view-switcher">
            <button
              className={`view-btn ${providerViewMode === "compact" ? "active" : ""}`}
              onClick={() => setProviderViewMode("compact")}
              title={t("accounts.view.compact", "Chế độ thu gọn")}
            >
              <Rows3 size={16} />
            </button>
            <button
              className={`view-btn ${providerViewMode === "grid" ? "active" : ""}`}
              onClick={() => setProviderViewMode("grid")}
              title={t("common.shared.view.grid", "Dạng thẻ")}
            >
              <LayoutGrid size={16} />
            </button>
          </div>
          <MultiSelectFilterDropdown
            options={providerFilterOptions}
            selectedValues={providerNameFilter}
            allLabel={t("common.shared.filter.all", {
              count: providers.length,
            })}
            filterLabel={t("common.shared.filterLabel", "Bộ lọc")}
            clearLabel={t("accounts.clearFilter", "Xóa bộ lọc")}
            emptyLabel={t("common.none", "Không có")}
            ariaLabel={t("common.shared.filterLabel", "Bộ lọc")}
            onToggleValue={(value) =>
              setProviderNameFilter((previous) =>
                previous.includes(value)
                  ? previous.filter((item) => item !== value)
                  : [...previous, value],
              )
            }
            onClear={() => setProviderNameFilter([])}
          />
          <SingleSelectFilterDropdown
            value={providerSortBy}
            options={[
              ...(providerSortBy === "test_result"
                ? [{ value: "test_result", label: t("codex.modelProviders.batchTest.resultsTitle") }]
                : []),
              {
                value: "name",
                label: t("common.shared.sort.name"),
              },
              {
                value: "created_at",
                label: t("common.shared.sort.createdAt", "Thời gian tạo"),
              },
              {
                value: "custom",
                label: t("codex.modelProviders.sort.custom", "Thứ tự tùy chỉnh"),
              },
            ]}
            ariaLabel={t("common.shared.sortLabel", "Sắp xếp")}
            icon={<ArrowDownWideNarrow size={14} />}
            onChange={handleProviderSortByChange}
          />
          {!isProviderCustomSortActive && providerSortBy !== "test_result" && (
            <button
              className="sort-direction-btn"
              onClick={() =>
                setProviderSortDirection((previous) =>
                  previous === "asc" ? "desc" : "asc",
                )
              }
              title={t("common.shared.sort.toggleDirection", "Đổi hướng sắp xếp")}
            >
              {providerSortDirection === "desc" ? <ArrowDown size={15} /> : <ArrowUp size={15} />}
            </button>
          )}
        </div>
        <div className="toolbar-right">
          <button
            className="btn btn-secondary icon-only"
            onClick={() => void refreshAllProviderUsage()}
            disabled={
              providerUsageRefreshingAll ||
              providers.every((provider) => !getSelectedProviderApiKey(provider))
            }
            title={t("common.shared.refreshQuota", "Làm mới hạn mức")}
          >
            <RefreshCw
              size={14}
              className={providerUsageRefreshingAll ? "loading-spinner" : undefined}
            />
          </button>
          <button
            className="btn btn-primary icon-only"
            onClick={openCreateModal}
            title={t("codex.modelProviders.add", "Thêm nhà cung cấp")}
          >
            <Plus size={14} />
          </button>
          <button
            className="btn btn-secondary icon-only"
            onClick={() => setShowQuickConfigModal(true)}
            title={t("codex.modelProviders.quickConfig.title", "Cấu hình Codex hiện tại")}
          >
            <Settings size={14} />
          </button>
          {selectedProviderIds.size > 0 && (
            <button
              className="btn btn-danger icon-only"
              onClick={() => void handleBatchDeleteProviders()}
              disabled={deletingProviders}
              title={`${t("common.delete", "Xóa")} (${selectedProviderIds.size})`}
            >
              {deletingProviders ? <RefreshCw size={14} className="loading-spinner" /> : <Trash2 size={14} />}
            </button>
          )}
        </div>
      </div>

      {error && (
        <div className="add-status error">
          <CircleAlert size={16} />
          <span>{error}</span>
        </div>
      )}

      {filteredProviderIds.length > 0 && (
        <div className="codex-overview-selection-bar">
          <div className="codex-overview-selection-left">
            <label className="codex-overview-select-all">
              <input
                type="checkbox"
                checked={isAllProvidersSelected}
                onChange={() => toggleSelectAllProviders(filteredProviderIds)}
              />
              <span>{t("common.selectAll", "Chọn tất cả")}</span>
            </label>
            {selectedProviderIds.size > 0 && (
              <span className="codex-overview-selected-count">
                {t("codex.modelProviders.batchTest.selectedCount", {
                  defaultValue: "Đã chọn {{count}}",
                  count: selectedProviderIds.size,
                })}
              </span>
            )}
          </div>
          <div className="codex-overview-selection-actions">
            <button
              type="button"
              className="btn btn-secondary"
              onClick={() => openBatchTestModal()}
              disabled={filteredProviders.every((provider) => !getSelectedProviderApiKey(provider))}
              title={t(
                "codex.modelProviders.batchTest.entryHint",
                "Kiểm tra hàng loạt năng lực chat thực của nhà cung cấp",
              )}
            >
              <Activity size={14} />
              {t("codex.modelProviders.batchTest.entry", "Kiểm tra tất cả")}
            </button>
          </div>
        </div>
      )}

      {/* Keep the cards during a background refresh, or the list shrinks and the scroll position is lost. */}
      {loading && providers.length === 0 ? (
        <div className="section-desc">{t("common.loading", "Đang tải...")}</div>
      ) : providers.length === 0 ? (
        <div className="empty-state">
          <h3>{t("codex.modelProviders.emptyTitle", "Chưa có nhà cung cấp mô hình")}</h3>
          <p>
            {t(
              "codex.modelProviders.emptyDesc",
              "Bấm \"Thêm nhà cung cấp\" ở góc trên bên phải để bắt đầu.",
            )}
          </p>
        </div>
      ) : filteredProviders.length === 0 ? (
        <div className="empty-state">
          <h3>{t("codex.modelProviders.noMatchingSavedProviders", "Không tìm thấy nhà cung cấp")}</h3>
          <p>{t("common.shared.noMatch.desc", "Thử điều chỉnh tìm kiếm hoặc bộ lọc")}</p>
        </div>
      ) : (
        <div className={`codex-provider-grid ${providerViewMode === "compact" ? "compact" : ""}`}>
          {filteredProviders.map((provider) => {
            const primaryApiKey = getSelectedProviderApiKey(provider);
            const enabling = enablingProviderId === provider.id;
            const usageState = isOpenAIOfficialUsageUrl(provider.baseUrl)
              ? currentOpenAIUsageState(provider, primaryApiKey?.apiKey ?? '', providerUsageMap[provider.id])
              : currentCustomProviderUsageState(provider, providerUsageMap[provider.id]);
            const usageSummary = usageState?.summary;
            const usagePrimaryText = usageSummary
              ? formatUsageQuotaValue(
                  usageSummary,
                  usageSummary.quotaRemaining ??
                    usageSummary.remaining ??
                    usageSummary.balance,
                )
              : "-";
            const usageRequestText =
              usageSummary?.todayRequests != null
                ? String(usageSummary.todayRequests)
                : "-";
            const targetInstanceId = getProviderInstanceId(provider);
            const targetInstance = resolveInstanceById(targetInstanceId);
            const targetInstanceName = getInstanceName(targetInstance);
            const targetInstanceReady = isInstanceReady(targetInstance);
            const active = isCurrentProviderActive(provider, targetInstance);
            const selectedApiKeyLine = primaryApiKey
              ? resolveProviderApiKeyLabel(primaryApiKey, t("codex.addModal.token", "API Key"), "")
              : `${t("codex.addModal.token", "API Key")}: ${t(
                  "common.none",
                  "Không có",
                )}`;
            const oauthBindingLine = `${t(
              "codex.api.oauthBinding.label",
              "Liên kết OAuth",
            )}: ${
              resolveBoundOAuthAccount(provider)?.account_name ||
              resolveBoundOAuthAccount(provider)?.email ||
              resolveBoundOAuthAccount(provider)?.id ||
              t("codex.api.oauthBinding.unbound", "Chưa liên kết")
            }`;
            const providerLine = `${t("codex.api.provider.label", "Nhà cung cấp")}: ${
              provider.name
            }`;
            const apiBaseUrlLine = `${t("codex.api.baseUrl", "Base URL")}: ${
              provider.baseUrl
            }`;
            const showBalance = canShowCodexProviderBalance(relayBalanceDisabled, provider.baseUrl, usageSummary?.mode);
            const usageMode =
              usageSummary?.mode === "new_api" ||
              usageSummary?.mode === "sub2api" ||
              usageSummary?.mode === "deepseek" ||
              usageSummary?.mode === "token_plan"
                ? usageSummary.mode
                : provider.integrationType ?? null;
            const deepSeekDetailValue = (key: string) => {
              const item = usageSummary?.details?.find((detail) => detail.key === key);
              return item ? formatUsageDetailValue(item, usageSummary?.unit) : "-";
            };
            const newApiQuota = presentNewApiQuota(
              usageSummary,
              t("codex.newApi.quota.unlimited", "Không giới hạn"),
              t("dashboard.noData", "Không có dữ liệu"),
            );
            const tokenPlanResetDetail = usageSummary?.details?.find((detail) =>
              ["intervalExpiresAt", "weeklyExpiresAt", "expiresAt"].includes(
                detail.key,
              ),
            );
            const tokenPlanResetText = tokenPlanResetDetail
              ? formatUsageDetailValue(
                  tokenPlanResetDetail,
                  usageSummary?.unit,
                )
              : "-";
            return (
              <div
                className={`codex-account-card codex-provider-card ${active ? "current" : ""}`}
                key={provider.id}
              >
                <div className="card-top">
                  <div className="card-select">
                    <input
                      type="checkbox"
                      checked={selectedProviderIds.has(provider.id)}
                      onChange={() => toggleProviderSelected(provider.id)}
                    />
                  </div>
                  <span className="account-email" title={provider.name}>
                    {provider.name}
                  </span>
                </div>
                <div className="account-sub-line">
                  {provider.apiKeys.length > 0 && primaryApiKey ? (
                    <div className="codex-provider-inline-line codex-provider-api-key-line">
                      <div
                        className="codex-api-key-reveal-line codex-provider-api-key-trigger"
                        title={selectedApiKeyLine}
                      >
                        <span className="codex-login-subline">
                          {selectedApiKeyLine}
                        </span>
                        <button
                          type="button"
                          className="codex-provider-inline-icon-btn"
                          onClick={() => {
                            void navigator.clipboard.writeText(primaryApiKey.apiKey);
                            setNotice({
                              tone: "success",
                              text: t("common.copied"),
                            });
                          }}
                          title={t("common.copy", "Sao chép")}
                        >
                          <Copy size={12} />
                        </button>
                        {provider.apiKeys.length > 1 && (
                          <button
                            type="button"
                            className="codex-provider-inline-dropdown-btn"
                            onClick={() => {
                              setPickerSearchQuery("");
                              setApiKeyPickerProviderId(provider.id);
                            }}
                            title={t("codex.modelProviders.existingApiKeys", "API Key hiện có")}
                          >
                            <ChevronDown size={12} />
                          </button>
                        )}
                      </div>
                    </div>
                  ) : (
                    <span
                      className="codex-login-subline codex-provider-inline-text"
                      title={selectedApiKeyLine}
                    >
                      {selectedApiKeyLine}
                    </span>
                  )}
                </div>
                <div className="account-sub-line codex-provider-inline-line codex-oauth-binding-line">
                  <span
                    className="codex-login-subline codex-provider-inline-text"
                    title={oauthBindingLine}
                  >
                    {oauthBindingLine}
                  </span>
                  <button
                    type="button"
                    className="codex-provider-inline-switch codex-oauth-binding-action"
                    onClick={() => {
                      setPickerSearchQuery("");
                      setProviderOauthPickerId(provider.id);
                    }}
                    title={t("codex.api.oauthBinding.action", "Liên kết OAuth")}
                  >
                    <Link2 size={11} />
                    {resolveBoundOAuthAccount(provider)
                      ? t("common.detail", "Chi tiết")
                      : t("codex.api.oauthBinding.actionShort", "Liên kết")}
                  </button>
                </div>
                <div className="account-sub-line codex-provider-inline-line">
                  <span
                    className="codex-login-subline codex-provider-inline-text"
                    title={providerLine}
                  >
                    {providerLine}
                  </span>
                  <button
                    type="button"
                    className="codex-provider-inline-switch"
                    onClick={() => setProviderDetailId(provider.id)}
                    title={t("codex.quickSwitch.inlineAction", "Chuyển")}
                  >
                    {t("codex.quickSwitch.inlineAction", "Chuyển")}
                  </button>
                </div>
                <div className="account-sub-line">
                  <span className="codex-login-subline" title={apiBaseUrlLine}>
                    {apiBaseUrlLine}
                  </span>
                </div>
                {showBalance && <div className="codex-quota-section">
                  {isOpenAIOfficialUsageUrl(provider.baseUrl) ? (
                    <OpenAIOfficialUsagePanel provider={provider} apiKey={primaryApiKey?.apiKey ?? ""} sourceBinding={usageState?.sourceBinding} onRefresh={() => void refreshProviderUsage(provider, primaryApiKey)} summary={usageSummary} loading={usageState?.loading} error={usageState?.error} t={t} />
                  ) : usageMode === "deepseek" ? (
                    <div className="codex-api-key-usage-panel sub2api">
                      <div className="codex-api-key-usage-grid">
                        <div>
                          <span>{t("codex.modelProviders.usage.fields.totalBalance", "Tổng số dư")}</span>
                          <strong>{usagePrimaryText}</strong>
                        </div>
                        <div>
                          <span>{t("codex.modelProviders.usage.fields.grantedBalance", "Số dư tặng")}</span>
                          <strong>{deepSeekDetailValue("grantedBalance")}</strong>
                        </div>
                        <div>
                          <span>{t("codex.modelProviders.usage.fields.toppedUpBalance", "Số dư nạp")}</span>
                          <strong>{deepSeekDetailValue("toppedUpBalance")}</strong>
                        </div>
                      </div>
                    </div>
                  ) : usageMode === "token_plan" ? (
                    <div className="codex-api-key-usage-panel token-plan">
                      <div className="codex-api-key-usage-grid">
                        <div>
                          <span>
                            {t(
                              "codex.modelProviders.usage.fields.remaining",
                              "Remaining",
                            )}
                          </span>
                          <strong>{usagePrimaryText}</strong>
                        </div>
                        <div>
                          <span>
                            {t(
                              "codex.modelProviders.usage.fields.planName",
                              "Plan",
                            )}
                          </span>
                          <strong>{usageSummary?.planName || "-"}</strong>
                        </div>
                        <div>
                          <span>
                            {t(
                              "codex.modelProviders.usage.fields.expiresAt",
                              "Next Reset",
                            )}
                          </span>
                          <strong>{tokenPlanResetText}</strong>
                        </div>
                      </div>
                    </div>
                  ) : provider.customUsage || usageSummary?.mode === "custom" ? (
                    <ModelProviderUsagePanel
                      summary={usageSummary}
                      loading={usageState?.loading}
                      error={usageState?.error}
                      unavailable={usageState?.unavailable}
                      variant="card"
                    />
                  ) : usageMode === "sub2api" ? (
                    <div className="codex-api-key-usage-panel sub2api">
                      <div className="codex-api-key-usage-grid">
                        <div>
                          <span>{t("codex.modelProviders.usage.accountBalance", "Số dư tài khoản")}</span>
                          <strong>{usagePrimaryText}</strong>
                        </div>
                        <div>
                          <span>{t("codex.modelProviders.usage.fields.todayRequests", "Yêu cầu hôm nay")}</span>
                          <strong>{usageRequestText}</strong>
                        </div>
                        <div>
                          <span>{t("codex.modelProviders.usage.fields.todayTokens", "Token hôm nay")}</span>
                          <strong>
                            {typeof usageSummary?.todayTotalTokens === "number"
                              ? usageSummary.todayTotalTokens.toLocaleString("en-US")
                              : "-"}
                          </strong>
                        </div>
                      </div>
                    </div>
                  ) : usageMode === "new_api" ? (
                    <div className="codex-api-key-usage-panel">
                      <div
                        className="quota-item codex-api-key-quota-item new-api"
                        title={`${t("codex.modelProviders.usage.balance", "Số dư")}: ${newApiQuota.text}`}
                      >
                        <div className="quota-header">
                          <Database size={14} />
                          <span className="quota-label">
                            {t("codex.modelProviders.usage.balance", "Số dư")}
                          </span>
                          <span className="quota-pct high">
                            {newApiQuota.text}
                          </span>
                        </div>
                        {newApiQuota.percent != null && (
                          <div className="quota-bar-track">
                            <div className="quota-bar high" style={{ width: `${newApiQuota.percent}%` }} />
                          </div>
                        )}
                        <span className="quota-reset">
                          {newApiQuota.expiresAt != null && newApiQuota.expiresAt > 0
                            ? `${t("codex.modelProviders.usage.fields.expiresAt", "Hết hạn")} ${new Date(newApiQuota.expiresAt * 1000).toLocaleDateString(uiLocale())}`
                            : t("dashboard.noData", "Không có dữ liệu")}
                        </span>
                      </div>
                    </div>
                  ) : (
                    <div className="codex-api-key-usage-panel empty">
                      {t("codex.modelProviders.usage.noKey", "Chưa có hạn mức để truy vấn")}
                    </div>
                  )}
                </div>}
                <div className="codex-card-bottom">
                  <span className="card-date">
                    {new Date(provider.updatedAt || provider.createdAt).toLocaleString(uiLocale())}
                  </span>
                  <button
                    type="button"
                    className="codex-speed-select codex-provider-instance-select codex-provider-instance-trigger"
                    onClick={() => {
                      setPickerSearchQuery("");
                      setInstancePickerProviderId(provider.id);
                    }}
                    title={targetInstanceName}
                  >
                    <span>{targetInstanceName}</span>
                    <ChevronDown size={12} />
                  </button>
                  <div className="card-footer">
                    <div className="card-actions">
                      <button
                        type="button"
                        className="card-action-btn"
                        onClick={() => void handleOpenInstanceConfig(targetInstanceId)}
                        title={`${t("instances.form.codexQuickConfig.openConfig")} · ${targetInstanceName}`}
                        aria-label={`${t("instances.form.codexQuickConfig.openConfig")} · ${targetInstanceName}`}
                      >
                        <FileCode size={14} />
                      </button>
                      <button
                        className="card-action-btn"
                        onClick={() => setProviderDetailId(provider.id)}
                        title={t("codex.modelProviders.usage.detailTitle", "Bảng dịch vụ")}
                      >
                        <Database size={14} />
                      </button>
                      {showBalance && <button
                        className="card-action-btn"
                        disabled={!primaryApiKey || usageState?.loading}
                        onClick={() =>
                          primaryApiKey &&
                          void refreshProviderUsage(provider, primaryApiKey)
                        }
                        title={t("common.shared.refreshQuota", "Làm mới hạn mức")}
                      >
                        <RefreshCw
                          size={14}
                          className={usageState?.loading ? "loading-spinner" : undefined}
                        />
                      </button>}
                      {!targetInstanceReady && targetInstance ? (
                        <button type="button" className="btn btn-secondary btn-sm"
                          disabled={openingInstanceId !== null}
                          title={t("instances.initGuide.title")}
                          onClick={() => void handleOpenUninitializedInstance(targetInstance)}>
                          {openingInstanceId === targetInstance.id ? <RefreshCw size={14} className="loading-spinner" /> : <Play size={14} />}
                          {t("common.open")}
                        </button>
                      ) : <button
                        className="card-action-btn success"
                        disabled={!primaryApiKey || enabling}
                        title={t("codex.modelProviders.enableAndStart", "Chạy")}
                        onClick={() =>
                          primaryApiKey &&
                          void handleEnableProvider(
                            provider,
                            primaryApiKey,
                            targetInstanceId,
                            targetInstanceName,
                          )
                        }
                      >
                        {enabling ? (
                          <RefreshCw size={14} className="loading-spinner" />
                        ) : (
                          <Play size={14} />
                        )}
                      </button>}
                      <button
                        type="button"
                        className="card-action-btn"
                        disabled={!primaryApiKey}
                        onClick={() => openBatchTestModal(provider)}
                        title={t("codex.localAccess.testAction", "Kiểm tra")}
                      >
                        <Activity size={14} />
                      </button>
                      <button
                        className="card-action-btn"
                        onClick={() => openEditModal(
                          provider, undefined, provider.apiKeys.length > 1 ? primaryApiKey?.id : undefined,
                        )}
                        title={t("instances.actions.edit", "Chỉnh sửa")}
                      >
                        <Pencil size={14} />
                      </button>
                      <button
                        className="card-action-btn"
                        onClick={() => {
                          const targetUrl = provider.website || provider.apiKeyUrl || provider.baseUrl;
                          if (!targetUrl) return;
                          window.open(targetUrl, "_blank", "noopener,noreferrer");
                        }}
                        title={t("codex.modelProviders.website", "Trang web")}
                        disabled={!(provider.website || provider.apiKeyUrl || provider.baseUrl)}
                      >
                        <ExternalLink size={14} />
                      </button>
                      <button
                        className="card-action-btn danger"
                        onClick={() => void handleDeleteProvider(provider)}
                        disabled={deletingProviders}
                        title={t("common.delete", "Xóa")}
                      >
                        {deletingProviderIds.has(provider.id)
                          ? <RefreshCw size={14} className="loading-spinner" />
                          : <Trash2 size={14} />}
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {batchTestModalOpen && (
        <div className="modal-overlay codex-provider-batch-test-overlay">
          <div
            className={`modal codex-wakeup-modal codex-provider-batch-test-modal ${
              batchTestStep === "results" ? "codex-wakeup-results-modal" : ""
            }`}
            onClick={(event) => event.stopPropagation()}
          >
            <div className="modal-header">
              <h2>{t("codex.modelProviders.batchTest.title", "Kiểm tra hàng loạt nhà cung cấp mô hình")}</h2>
              <button
                className="modal-close"
                onClick={closeBatchTestModal}
                aria-label={t("common.close", "Đóng")}
              >
                <X />
              </button>
            </div>
            <div className="modal-body codex-wakeup-modal-body codex-provider-batch-test-body">
              {batchTestError && (
                <div className="add-status error">
                  <CircleAlert size={16} />
                  <span>{batchTestError}</span>
                </div>
              )}

              {batchTestStep === "select" ? (
                <>
                  <div className="codex-provider-batch-test-copy">
                    <strong>
                      {t(
                        "codex.modelProviders.batchTest.selectTitle",
                        "Chọn nhà cung cấp để kiểm tra",
                      )}
                    </strong>
                    <span>
                      {t(
                        "codex.modelProviders.batchTest.selectDesc",
                        "Nhà cung cấp đã chọn được tạm nối vào gateway cục bộ để kiểm thử chat, rồi chuyển lên upstream theo giao thức của từng nhà cung cấp.",
                      )}
                    </span>
                  </div>
                  <div className="form-group codex-provider-batch-test-model">
                    <label>
                      {t(
                        "codex.modelProviders.batchTest.modelLabel",
                        "Mô hình kiểm tra",
                      )}
                    </label>
                    <SingleSelectDropdown
                      value={batchTestModelId}
                      options={batchTestModelOptions}
                      onChange={setBatchTestModelId}
                      ariaLabel={t(
                        "codex.modelProviders.batchTest.modelLabel",
                        "Mô hình kiểm tra",
                      )}
                      placeholder={t(
                        "codex.modelProviders.batchTest.modelAuto",
                        "Tự động (danh mục / phát hiện)",
                      )}
                    />
                    {batchTestModelId === "__custom__" && (
                      <input
                        className="form-input"
                        type="text"
                        value={batchTestModelCustom}
                        onChange={(event) =>
                          setBatchTestModelCustom(event.target.value)
                        }
                        placeholder={t(
                          "codex.modelProviders.batchTest.modelCustomPlaceholder",
                          "ID mô hình, vd. gpt-6.1-sol",
                        )}
                        style={{ marginTop: 8 }}
                      />
                    )}
                    <p className="codex-provider-batch-test-model-hint">
                      {t(
                        "codex.modelProviders.batchTest.modelHint",
                        "Tùy chọn: mô hình chung. Để trống sẽ tự chọn từ danh mục.",
                      )}
                    </p>
                  </div>
                  <div className="search-box codex-provider-batch-test-search">
                    <Search className="search-icon" size={16} />
                    <input
                      type="text"
                      placeholder={t("common.search", "Tìm")}
                      value={batchTestSearchQuery}
                      onChange={(event) => setBatchTestSearchQuery(event.target.value)}
                    />
                  </div>
                  <div className="codex-wakeup-account-selection-bar">
                    <label className="codex-overview-select-all">
                      <input
                        type="checkbox"
                        checked={isAllBatchTestProvidersSelected}
                        onChange={toggleAllVisibleBatchTestProviders}
                        disabled={providerBatchTestSelectableIds.length === 0}
                      />
                      <span>{t("common.selectAll", "Chọn tất cả")}</span>
                    </label>
                    <span className="codex-wakeup-account-selection-summary">
                      {t("codex.modelProviders.batchTest.selectionSummary", {
                        defaultValue: "Đã chọn {{selected}} / có thể kiểm tra {{total}}",
                        selected: batchTestSelectedCount,
                        total: providerBatchTestSelectableIds.length,
                      })}
                    </span>
                  </div>
                  <div className="codex-provider-batch-test-list">
                    {providerBatchTestVisibleProviders.map((provider) => {
                      const apiKey = getSelectedProviderApiKey(provider);
                      const wireApi = resolveProviderWireApi(provider);
                      const selected = batchTestSelectedProviderIds.has(provider.id);
                      const disabled = !apiKey;
                      return (
                        <label
                          key={provider.id}
                          className={`codex-provider-batch-test-row ${
                            selected ? "selected" : ""
                          } ${disabled ? "disabled" : ""}`}
                        >
                          <input
                            type="checkbox"
                            checked={selected}
                            disabled={disabled}
                            onChange={() => toggleBatchTestProvider(provider.id)}
                          />
                          <div className="codex-provider-batch-test-row-copy">
                            <strong>{provider.name}</strong>
                            <span>{provider.baseUrl}</span>
                            <div className="codex-provider-batch-test-row-meta">
                              <span>
                                {apiKey
                                  ? resolveProviderApiKeyLabel(
                                      apiKey,
                                      provider.name,
                                      t("codex.modelProviders.unnamedKey", "Key chưa có tên"),
                                    )
                                  : t(
                                      "codex.modelProviders.batchTest.noApiKey",
                                      "Không có API Key",
                                    )}
                              </span>
                              <span>
                                {wireApi === "anthropic" ? t("codex.modelProviders.wireApi.anthropic") : wireApi === "chat_completions"
                                  ? t(
                                      "codex.modelProviders.batchTest.gatewayProtocol",
                                      "Chat Completions · gateway",
                                    )
                                  : t(
                                      "codex.modelProviders.batchTest.directProtocol",
                                      "Responses · gateway",
                                    )}
                              </span>
                            </div>
                          </div>
                        </label>
                      );
                    })}
                    {providerBatchTestVisibleProviders.length === 0 && (
                      <p className="wakeup-hint">{t("common.none", "Không có")}</p>
                    )}
                  </div>
                </>
              ) : (
                <>
                  {batchTestSession && (
                    <>
                      <section className="codex-wakeup-results-summary-bar">
                        <div className="codex-wakeup-results-summary-copy">
                          <div className="codex-wakeup-results-summary-head">
                            <span className="codex-wakeup-results-kicker">
                              {t("codex.modelProviders.batchTest.kicker", "PROVIDER TEST")}
                            </span>
                            <h3>
                              {t(
                                "codex.modelProviders.batchTest.resultsTitle",
                                "Kết quả kiểm tra chat nhà cung cấp",
                              )}
                            </h3>
                          </div>
                          <div className="codex-wakeup-results-summary-meta">
                            <span>
                              {batchTestSession.cancelled
                                ? t("common.cancelled", "Đã hủy")
                                : batchTestSession.running
                                ? t(
                                    "codex.modelProviders.batchTest.status.running",
                                    "Đang chạy",
                                  )
                                : t(
                                    "codex.modelProviders.batchTest.status.completed",
                                    "Hoàn tất",
                                  )}
                            </span>
                            <span>
                              {t("codex.modelProviders.batchTest.totalCount", {
                                defaultValue: "{{count}} nhà cung cấp",
                                count: batchTestSession.total,
                              })}
                            </span>
                          </div>
                        </div>
                        <div className="codex-wakeup-results-summary-progress">
                          <strong>
                            {batchTestSession.completed}/{batchTestSession.total}
                          </strong>
                          <span>
                            {batchTestSession.cancelled
                              ? t("common.cancelled", "Đã hủy")
                              : batchTestSession.running
                              ? t(
                                  "codex.modelProviders.batchTest.status.running",
                                  "Đang chạy",
                                )
                              : t(
                                  "codex.modelProviders.batchTest.status.completed",
                                  "Hoàn tất",
                                )}
                          </span>
                        </div>
                      </section>

                      <section className="codex-wakeup-results-progress-strip">
                        <div className="codex-wakeup-results-progress-head">
                          <span>
                            {t(
                              "codex.modelProviders.batchTest.progress",
                              "Tiến độ kiểm tra",
                            )}
                          </span>
                          <strong>
                            {batchTestSession.completed}/{batchTestSession.total}
                          </strong>
                        </div>
                        <div className="codex-wakeup-results-progress-track">
                          <div
                            className="codex-wakeup-results-progress-fill"
                            style={{
                              width: `${
                                batchTestSession.total > 0
                                  ? (batchTestSession.completed /
                                      batchTestSession.total) *
                                    100
                                  : 0
                              }%`,
                            }}
                          />
                        </div>
                      </section>

                      <div className="codex-wakeup-results-filter-bar">
                        {providerBatchTestFilterOptions.map((option) => (
                          <button
                            key={option.key}
                            type="button"
                            className={`codex-wakeup-results-filter-chip ${
                              batchTestFilter === option.key ? "active" : ""
                            } tone-${option.tone}`}
                            onClick={() => setBatchTestFilter(option.key)}
                          >
                            <span>{option.label}</span>
                            <strong>{option.count}</strong>
                          </button>
                        ))}
                      </div>

                      <div className="codex-provider-batch-test-result-toolbar">
                        <label className="codex-overview-select-all">
                          <input
                            type="checkbox"
                            checked={
                              filteredProviderBatchTestRecords.length > 0 &&
                              filteredProviderBatchTestRecords.every((record) =>
                                batchTestResultSelectedProviderIds.has(record.providerId),
                              )
                            }
                            onChange={toggleAllVisibleBatchTestResults}
                            disabled={filteredProviderBatchTestRecords.length === 0}
                          />
                          <span>
                            {t("codex.modelProviders.batchTest.selectVisible", "Chọn mục đang hiển thị")}
                          </span>
                        </label>
                        <div className="codex-provider-batch-test-result-actions">
                          <span className="codex-overview-selected-count">
                            {t("codex.modelProviders.batchTest.resultSelectedCount", {
                              defaultValue: "Đã chọn {{count}}",
                              count: batchTestResultSelectedProviderIds.size,
                            })}
                          </span>
                          <button
                            type="button"
                            className="btn btn-secondary"
                            onClick={selectFailedBatchTestResults}
                            disabled={providerBatchTestCounts.error === 0}
                          >
                            {t("codex.modelProviders.batchTest.selectFailed", "Chọn lỗi")}
                          </button>
                          <button
                            type="button"
                            className="btn btn-danger"
                            onClick={() => void handleDeleteBatchTestResults()}
                            disabled={
                              batchTestResultSelectedProviderIds.size === 0 ||
                              batchTestSession.running ||
                              batchTestDeleting || deletingProviders
                            }
                          >
                            {batchTestDeleting ? (
                              <RefreshCw size={14} className="loading-spinner" />
                            ) : (
                              <Trash2 size={14} />
                            )}
                            {t("common.delete", "Xóa")}
                          </button>
                        </div>
                      </div>

                      <div className="codex-wakeup-results-list">
                        {filteredProviderBatchTestRecords.map((record) => {
                          const selected = batchTestResultSelectedProviderIds.has(
                            record.providerId,
                          );
                          const recordMessage =
                            record.status === "pending"
                              ? t(
                                  "codex.modelProviders.batchTest.pendingDesc",
                                  "Đang chờ bắt đầu.",
                                )
                              : record.status === "running"
                                ? t(
                                    "codex.modelProviders.batchTest.runningDesc",
                                    "Đang gửi yêu cầu chat.",
                                  )
                              : record.status === "cancelled"
                                ? t("common.cancelled", "Đã hủy")
                              : record.status === "success"
                                  ? record.reply ||
                                    t(
                                      "codex.modelProviders.batchTest.noReply",
                                      "Upstream không trả về phản hồi đọc được.",
                                    )
                                  : formatProviderBatchTestErrorMessage(
                                      record.error,
                                    );
                          const statusLabel =
                            record.status === "success"
                              ? t(
                                  "codex.modelProviders.batchTest.status.success",
                                  "Thành công",
                                )
                              : record.status === "error"
                                ? t(
                                    "codex.modelProviders.batchTest.status.error",
                                    "Thất bại",
                                  )
                              : record.status === "cancelled"
                                ? t("common.cancelled", "Đã hủy")
                              : record.status === "running"
                                  ? t(
                                      "codex.modelProviders.batchTest.status.running",
                                      "Đang chạy",
                                    )
                                  : t(
                                      "codex.modelProviders.batchTest.status.pending",
                                      "Đang chờ",
                                    );
                          return (
                            <article
                              key={record.providerId}
                              className={`codex-wakeup-execution-row codex-provider-batch-test-result-row is-${record.status}`}
                            >
                              <div className="codex-wakeup-execution-row-head">
                                <div className="codex-provider-batch-test-result-title">
                                  <label className="codex-provider-batch-test-result-check">
                                    <input
                                      type="checkbox"
                                      checked={selected}
                                      onChange={() =>
                                        toggleBatchTestResultProvider(record.providerId)
                                      }
                                      disabled={record.status === "running"}
                                    />
                                  </label>
                                  <div>
                                    <h4 className="codex-wakeup-execution-row-title">
                                      {record.providerName}
                                    </h4>
                                    <span className="codex-wakeup-execution-row-subtitle">
                                      {record.apiKeyName ||
                                        t(
                                          "codex.modelProviders.unnamedKey",
                                          "Key chưa có tên",
                                        )}
                                    </span>
                                  </div>
                                </div>
                                <span className={`codex-wakeup-execution-badge is-${record.status}`}>
                                  {record.status === "running" && (
                                    <RefreshCw size={14} className="loading-spinner" />
                                  )}
                                  {statusLabel}
                                </span>
                              </div>
                              <div className="codex-wakeup-execution-row-prompt">
                                {t("codex.modelProviders.batchTest.protocolSummary", {
                                  defaultValue:
                                    "{{protocol}} · {{mode}} · {{model}}",
                                  protocol:
                                    record.wireApi === "anthropic" ? t("codex.modelProviders.wireApi.anthropic") : record.wireApi === "chat_completions"
                                      ? t(
                                          "codex.modelProviders.wireApi.chatCompletions",
                                          "Chat Completions",
                                        )
                                      : t(
                                          "codex.modelProviders.wireApi.responses",
                                          "Responses gốc",
                                        ),
                                  mode:
                                    record.accessMode === "gateway"
                                      ? t(
                                          "codex.modelProviders.enableMode.gatewayMode",
                                          "Chế độ gateway",
                                        )
                                      : t(
                                          "codex.modelProviders.enableMode.directMode",
                                          "Chế độ trực tiếp",
                                        ),
                                  model:
                                    record.modelId ||
                                    t(
                                      "codex.modelProviders.batchTest.modelUnknown",
                                      "Mô hình đang chờ",
                                    ),
                                })}
                              </div>
                              {record.prompt && (
                                <div className="codex-wakeup-execution-row-prompt">
                                  {t("codex.modelProviders.batchTest.promptLabel", "Lời nhắc")}:{" "}
                                  {record.prompt}
                                </div>
                              )}
                              <p
                                className="codex-wakeup-execution-row-message"
                                title={
                                  record.status === "error" && record.error
                                    ? record.error
                                    : undefined
                                }
                              >
                                {recordMessage}
                              </p>
                              <div className="codex-wakeup-execution-row-meta">
                                <span>{formatDateTime(record.timestamp)}</span>
                                {record.firstTextMs != null && (
                                  <span>{t("codex.modelProviders.batchTest.firstText")} {formatDurationMs(record.firstTextMs)}</span>
                                )}
                                {record.durationMs != null && (
                                  <span>{t("common.codexUsage.totalDuration")} {formatDurationMs(record.durationMs)}</span>
                                )}
                              </div>
                            </article>
                          );
                        })}
                        {filteredProviderBatchTestRecords.length === 0 && (
                          <p className="wakeup-hint">{t("common.none", "Không có")}</p>
                        )}
                      </div>
                    </>
                  )}
                </>
              )}
            </div>
            <div className="modal-footer">
              {batchTestStep === "results" && !batchTestSession?.running && (
                <button
                  type="button"
                  className="btn btn-secondary"
                  onClick={() => setBatchTestStep("select")}
                  disabled={batchTestDeleting}
                >
                  {t("common.back", "Quay lại")}
                </button>
              )}
              <button
                type="button"
                className="btn btn-secondary"
                onClick={closeBatchTestModal}
              >
                {t("common.close", "Đóng")}
              </button>
              {batchTestStep === "results" && batchTestSession?.running && (
                <button
                  type="button"
                  className="btn btn-secondary"
                  onClick={() =>
                    void requestBatchTestCancellation(batchTestSession.runId)
                  }
                  disabled={batchTestCancelling}
                >
                  {batchTestCancelling && (
                    <RefreshCw size={14} className="loading-spinner" />
                  )}
                  {batchTestCancelling
                    ? t("common.cancelling", "Đang hủy...")
                    : t("common.cancel", "Hủy")}
                </button>
              )}
              {batchTestStep === "select" && (
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => void handleStartBatchProviderTest()}
                  disabled={batchTestSelectedCount === 0}
                >
                  <Activity size={14} />
                  {t("codex.modelProviders.batchTest.start", "Bắt đầu kiểm tra")}
                </button>
              )}
            </div>
          </div>
        </div>
      )}

      {showProviderCustomSortModal && (
        <div className="modal-overlay">
          <div
            className="modal codex-custom-sort-modal"
            onClick={(event) => event.stopPropagation()}
          >
            <div className="modal-header">
              <div>
                <h2>
                  {t(
                    "codex.modelProviders.sort.customModalTitle",
                    "Sắp xếp nhà cung cấp tùy chỉnh",
                  )}
                </h2>
                <p className="codex-custom-sort-modal-desc">
                  {t(
                    "codex.modelProviders.sort.customModalDesc",
                    "Kéo nhà cung cấp hoặc dùng nút lên/xuống để chỉnh thứ tự hiển thị.",
                  )}
                </p>
              </div>
              <button
                className="modal-close"
                onClick={() => setShowProviderCustomSortModal(false)}
                aria-label={t("common.close", "Đóng")}
              >
                <X />
              </button>
            </div>
            <div className="modal-body">
              <div
                className={`codex-custom-sort-list ${
                  draggedProviderCustomSortId ? "is-sorting" : ""
                }`}
                onMouseUp={stopProviderCustomSortDragging}
                onMouseLeave={stopProviderCustomSortDragging}
              >
                {providerCustomSortProviders.map((provider, index) => {
                  const wireApi = resolveProviderWireApi(provider);
                  const rowClass = [
                    "codex-custom-sort-row",
                    draggedProviderCustomSortId === provider.id
                      ? "is-dragging"
                      : "",
                    draggedProviderCustomSortId &&
                    draggedProviderCustomSortId !== provider.id
                      ? "is-drop-candidate"
                      : "",
                    draggedProviderCustomSortId &&
                    draggedProviderCustomSortId !== provider.id &&
                    providerCustomSortDropTargetId === provider.id
                      ? "is-drop-target"
                      : "",
                  ]
                    .join(" ")
                    .trim();

                  return (
                    <div
                      key={provider.id}
                      className={rowClass}
                      onMouseEnter={() =>
                        handleProviderCustomSortDragMove(provider.id)
                      }
                    >
                      <div className="codex-custom-sort-row-main">
                        <button
                          type="button"
                          className="codex-custom-sort-drag-handle"
                          onMouseDown={(event) =>
                            handleProviderCustomSortDragStart(
                              event,
                              provider.id,
                            )
                          }
                          title={t(
                            "codex.modelProviders.sort.customDragHandle",
                            "Kéo để sắp xếp",
                          )}
                          aria-label={t(
                            "codex.modelProviders.sort.customDragHandle",
                            "Kéo để sắp xếp",
                          )}
                        >
                          <GripVertical size={16} />
                        </button>
                        <span className="codex-custom-sort-index">
                          {index + 1}
                        </span>
                        <div className="codex-custom-sort-account">
                          <div className="codex-custom-sort-account-title">
                            <span title={provider.name}>{provider.name}</span>
                            <span className="mini-tag">
                              {wireApi === "anthropic" ? t("codex.modelProviders.wireApi.anthropic") : wireApi === "chat_completions"
                                ? t(
                                    "codex.modelProviders.batchTest.gatewayProtocol",
                                    "Chat Completions · gateway",
                                  )
                                : t(
                                    "codex.modelProviders.batchTest.directProtocol",
                                    "Responses · gateway",
                                  )}
                            </span>
                          </div>
                          <div className="codex-custom-sort-quota-line codex-custom-sort-provider-meta">
                            <span title={provider.baseUrl}>
                              {provider.baseUrl}
                            </span>
                            <span>
                              {t("codex.modelProviders.apiKeysCount", {
                                defaultValue: "{{count}} API Key",
                                count: provider.apiKeys.length,
                              })}
                            </span>
                            <span>
                              {t("codex.modelProviders.referencesCount", {
                                defaultValue: "{{count}} tài khoản đã liên kết",
                                count: providerReferenceMap.get(provider.id) ?? 0,
                              })}
                            </span>
                          </div>
                        </div>
                      </div>
                      <div className="codex-custom-sort-row-actions">
                        <button
                          type="button"
                          className="folder-icon-btn"
                          onClick={() =>
                            moveProviderCustomSortProvider(provider.id, "up")
                          }
                          disabled={index === 0}
                          title={t(
                            "codex.modelProviders.sort.customMoveUp",
                            "Chuyển lên",
                          )}
                          aria-label={t(
                            "codex.modelProviders.sort.customMoveUp",
                            "Chuyển lên",
                          )}
                        >
                          <ArrowUp size={14} />
                        </button>
                        <button
                          type="button"
                          className="folder-icon-btn"
                          onClick={() =>
                            moveProviderCustomSortProvider(provider.id, "down")
                          }
                          disabled={
                            index === providerCustomSortProviders.length - 1
                          }
                          title={t(
                            "codex.modelProviders.sort.customMoveDown",
                            "Chuyển xuống",
                          )}
                          aria-label={t(
                            "codex.modelProviders.sort.customMoveDown",
                            "Chuyển xuống",
                          )}
                        >
                          <ArrowDown size={14} />
                        </button>
                      </div>
                    </div>
                  );
                })}
                {providerCustomSortProviders.length === 0 && (
                  <p className="wakeup-hint">{t("common.none", "Không có")}</p>
                )}
              </div>
            </div>
            <div className="modal-footer">
              <button
                className="btn btn-secondary"
                onClick={resetProviderCustomSortOrder}
              >
                <RotateCw size={14} />
                {t(
                  "codex.modelProviders.sort.customReset",
                  "Đặt lại thứ tự",
                )}
              </button>
              <button
                className="btn btn-primary"
                onClick={() => setShowProviderCustomSortModal(false)}
              >
                {t("common.confirm", "Xác nhận")}
              </button>
            </div>
          </div>
        </div>
      )}



      {apiKeyPickerProviderId && (() => {
        const provider = providers.find((item) => item.id === apiKeyPickerProviderId);
        if (!provider) return null;
        const unnamedKeyLabel = t(
          "codex.modelProviders.unnamedKey",
          "Key chưa có tên",
        );
        const filteredApiKeys = provider.apiKeys.filter((item) =>
          resolveProviderApiKeyLabel(item, provider.name, unnamedKeyLabel)
            .toLowerCase()
            .includes(pickerSearchQuery.trim().toLowerCase()),
        );
        return (
          <div className="modal-overlay">
            <div
              className="modal codex-provider-picker-modal"
              onClick={(event) => event.stopPropagation()}
            >
              <div className="modal-header">
                <h2>{t("codex.modelProviders.existingApiKeys", "API Key hiện có")}</h2>
                <button
                  className="modal-close"
                  onClick={() => setApiKeyPickerProviderId(null)}
                  aria-label={t("common.close", "Đóng")}
                >
                  <X />
                </button>
              </div>
              <div className="modal-body codex-provider-picker-body">
                <div className="search-box codex-provider-picker-search">
                  <Search className="search-icon" size={16} />
                  <input
                    type="text"
                    placeholder={t("common.search", "Tìm")}
                    value={pickerSearchQuery}
                    onChange={(event) => setPickerSearchQuery(event.target.value)}
                  />
                </div>
                <div className="codex-provider-picker-list">
                  {filteredApiKeys.map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      className={`codex-provider-picker-item ${selectedProviderApiKeyMap[provider.id] === item.id || (!selectedProviderApiKeyMap[provider.id] && provider.apiKeys[0]?.id === item.id) ? "active" : ""}`}
                      onClick={() => {
                        setSelectedProviderApiKeyMap((previous) => ({
                          ...previous,
                          [provider.id]: item.id,
                        }));
                        setApiKeyPickerProviderId(null);
                      }}
                    >
                      <span>{resolveProviderApiKeyLabel(item, provider.name, unnamedKeyLabel)}</span>
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </div>
        );
      })()}

      {instancePickerProviderId && (() => {
        const provider = providers.find((item) => item.id === instancePickerProviderId);
        if (!provider) return null;
        const filteredInstances = displayInstances.filter((instance) =>
          getInstanceName(instance)
            .toLowerCase()
            .includes(pickerSearchQuery.trim().toLowerCase()),
        );
        return (
          <div className="modal-overlay">
            <div
              className="modal codex-provider-picker-modal"
              onClick={(event) => event.stopPropagation()}
            >
              <div className="modal-header">
                <h2>{t("codex.modelProviders.instance.shortLabel", "Phiên")}</h2>
                <button
                  className="modal-close"
                  onClick={() => setInstancePickerProviderId(null)}
                  aria-label={t("common.close", "Đóng")}
                >
                  <X />
                </button>
              </div>
              <div className="modal-body codex-provider-picker-body">
                <div className="search-box codex-provider-picker-search">
                  <Search className="search-icon" size={16} />
                  <input
                    type="text"
                    placeholder={t("common.search", "Tìm")}
                    value={pickerSearchQuery}
                    onChange={(event) => setPickerSearchQuery(event.target.value)}
                  />
                </div>
                <div className="codex-provider-picker-list">
                  {filteredInstances.map((instance) => (
                    <button
                      key={instance.id}
                      type="button"
                      className={`codex-provider-picker-item ${getProviderInstanceId(provider) === instance.id ? "active" : ""}`}
                      onClick={() => {
                        void handleProviderInstanceChange(provider, instance.id);
                        setInstancePickerProviderId(null);
                      }}
                    >
                      <span>
                        {getInstanceName(instance)}
                        {instance.running
                          ? ` · ${t("codex.modelProviders.instance.running", "Đang chạy")}`
                          : ""}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </div>
        );
      })()}

      {providerOauthTarget && (
        <div
          className="modal-overlay"
        >
          <div
            className="modal-content codex-add-modal codex-oauth-binding-modal"
            onClick={(event) => event.stopPropagation()}
          >
            <div className="modal-header">
              <h2>{t("codex.api.oauthBinding.title", "Liên kết tài khoản OAuth")}</h2>
              <button
                className="modal-close"
                onClick={() => !providerOauthSaving && setProviderOauthPickerId(null)}
                aria-label={t("common.close", "Đóng")}
                disabled={providerOauthSaving}
              >
                <X />
              </button>
            </div>
            <div className="modal-body">
              <ModalErrorMessage message={providerOauthError} />
              <div className="add-section">
                <div className="codex-oauth-binding-context">
                  <p className="section-desc codex-oauth-binding-desc">
                    {t(
                      "codex.modelProviders.oauthBinding.desc",
                      "Tùy chọn. Có thể liên kết bất kỳ tài khoản OAuth nào có refresh_token. Nếu không liên kết, nhà cung cấp tiếp tục dùng luồng API Key gốc.",
                    )}
                  </p>
                  <div className="section-desc codex-oauth-binding-current-target">
                    {t("codex.modelProviders.oauthBinding.currentProvider", {
                      defaultValue: "Nhà cung cấp: {{name}}",
                      name: providerOauthTarget.name,
                    })}
                  </div>
                </div>
                <div className="codex-oauth-binding-picker">
                  <div className="codex-oauth-binding-picker-header">
                    <label>
                      {t("codex.api.oauthBinding.selectLabel", "Chọn tài khoản OAuth")}
                    </label>
                  </div>
                  {providerOauthAccounts.length === 0 ? (
                    <div className="add-status error">
                      <CircleAlert size={16} />
                      <span>
                        {t(
                          "codex.api.oauthBinding.empty",
                          "Chưa có tài khoản OAuth. Hãy thêm tài khoản ủy quyền OAuth trước.",
                        )}
                      </span>
                    </div>
                  ) : providerOauthEligibleAccounts.length === 0 ? (
                    <div className="add-status error">
                      <CircleAlert size={16} />
                      <span>
                        {t(
                          "codex.api.oauthBinding.emptyEligible",
                          "Không có tài khoản OAuth có refresh_token. Hãy ủy quyền OAuth lại hoặc thêm tài khoản OAuth đủ điều kiện.",
                        )}
                      </span>
                    </div>
                  ) : (
                    <>
                      <div className="codex-oauth-binding-toolbar">
                        <div className="search-box codex-oauth-binding-search">
                          <Search size={16} className="search-icon" />
                          <input
                            type="text"
                            placeholder={t("common.shared.search", "Tìm kiếm tài khoản...")}
                            value={providerOauthSearchQuery}
                            onChange={(event) =>
                              setProviderOauthSearchQuery(event.target.value)
                            }
                            disabled={providerOauthSaving}
                          />
                        </div>
                        <MultiSelectFilterDropdown
                          options={providerOauthTierFilterOptions}
                          selectedValues={providerOauthFilterTypes}
                          allLabel={t("common.shared.filter.all", {
                            count: providerOauthTierCounts.all,
                          })}
                          filterLabel={t("common.shared.filterLabel", "Bộ lọc")}
                          clearLabel={t("accounts.clearFilter", "Xóa bộ lọc")}
                          emptyLabel={t("common.none", "Không có")}
                          ariaLabel={t("common.shared.filterLabel", "Bộ lọc")}
                          onToggleValue={toggleProviderOAuthFilterTypeValue}
                          onClear={() => setProviderOauthFilterTypes([])}
                        />
                        <AccountTagFilterDropdown
                          availableTags={providerOauthAvailableTags}
                          selectedTags={providerOauthTagFilter}
                          onToggleTag={toggleProviderOAuthTagFilterValue}
                          onClear={() => setProviderOauthTagFilter([])}
                        />
                        <SingleSelectFilterDropdown
                          value={providerOauthSortBy}
                          options={[
                            {
                              value: "last_used",
                              label: t("accounts.columns.lastUsed", "Sử dụng lần cuối"),
                            },
                            {
                              value: "created_at",
                              label: t("common.shared.sort.createdAt", "Thời gian tạo"),
                            },
                            {
                              value: "account",
                              label: t("common.shared.columns.account", "Tài khoản"),
                            },
                            {
                              value: "plan",
                              label: t("accounts.sort.plan", "Theo gói"),
                            },
                          ]}
                          ariaLabel={t("common.shared.sortLabel", "Sắp xếp")}
                          icon={<ArrowDownWideNarrow size={14} />}
                          disabled={providerOauthSaving}
                          onChange={(value) =>
                            setProviderOauthSortBy(value as OAuthBindingSortBy)
                          }
                        />
                        <button
                          type="button"
                          className="sort-direction-btn"
                          onClick={() =>
                            setProviderOauthSortDirection((prev) =>
                              prev === "desc" ? "asc" : "desc",
                            )
                          }
                          disabled={providerOauthSaving}
                          title={
                            providerOauthSortDirection === "desc"
                              ? t(
                                  "common.shared.sort.descTooltip",
                                  "Giảm dần (nhấn để chuyển Tăng dần)",
                                )
                              : t(
                                  "common.shared.sort.ascTooltip",
                                  "Tăng dần (nhấn để chuyển Giảm dần)",
                                )
                          }
                          aria-label={t(
                            "common.shared.sort.toggleDirection",
                            "Đổi hướng sắp xếp",
                          )}
                        >
                          {providerOauthSortDirection === "desc" ? (
                            <ArrowDown size={15} />
                          ) : (
                            <ArrowUp size={15} />
                          )}
                        </button>
                      </div>
                      {providerOauthFilteredAccounts.length === 0 ? (
                        <div className="group-account-empty">
                          <span>
                            {t("common.shared.noMatch.title", "Không có tài khoản phù hợp")}
                          </span>
                        </div>
                      ) : (
                        <div className="codex-oauth-binding-list">
                          {providerOauthPagination.pageItems.map((account) => {
                            const presentation = resolvePresentation(account);
                            const subscriptionInfo =
                              getCodexSubscriptionPresentation(
                                account.subscription_active_until,
                                t,
                              );
                            const selected =
                              providerOauthSelectedAccountId === account.id;
                            const emailText = maskAccountText(
                              account.email ||
                                account.account_name ||
                                presentation.displayName ||
                                account.id,
                            );
                            return (
                              <label
                                key={account.id}
                                className={`codex-oauth-binding-row ${selected ? "is-selected" : ""}`}
                                aria-label={emailText}
                                aria-disabled={providerOauthSaving}
                                onClick={(event) => {
                                  if (providerOauthSaving) {
                                    event.preventDefault();
                                    return;
                                  }
                                  setProviderOauthSelectedAccountId(account.id);
                                }}
                              >
                                <input
                                  type="radio"
                                  name="codex-provider-oauth-binding-account"
                                  checked={selected}
                                  onChange={() =>
                                    setProviderOauthSelectedAccountId(account.id)
                                  }
                                  disabled={providerOauthSaving}
                                />
                                <div className="codex-oauth-binding-row-main">
                                  <span
                                    className="codex-oauth-binding-row-name"
                                    title={emailText}
                                  >
                                    {emailText}
                                  </span>
                                  <span
                                    className={`tier-badge codex-oauth-binding-row-plan ${presentation.planClass || "unknown"}`}
                                    title={presentation.planLabel}
                                  >
                                    {presentation.planLabel}
                                  </span>
                                  <span
                                    className={`codex-oauth-binding-row-term ${subscriptionInfo.tone}`}
                                    title={subscriptionInfo.titleText}
                                  >
                                    <Clock size={12} />
                                    <span>
                                      {t("codex.subscription.label", "Hết hạn gói")}
                                    </span>
                                    <strong>{subscriptionInfo.valueText}</strong>
                                    <span>{subscriptionInfo.detailText}</span>
                                  </span>
                                </div>
                              </label>
                            );
                          })}
                        </div>
                      )}
                      <PaginationControls
                        totalItems={providerOauthPagination.totalItems}
                        currentPage={providerOauthPagination.currentPage}
                        totalPages={providerOauthPagination.totalPages}
                        pageSize={providerOauthPagination.pageSize}
                        pageSizeOptions={providerOauthPagination.pageSizeOptions}
                        rangeStart={providerOauthPagination.rangeStart}
                        rangeEnd={providerOauthPagination.rangeEnd}
                        canGoPrevious={providerOauthPagination.canGoPrevious}
                        canGoNext={providerOauthPagination.canGoNext}
                        onPageSizeChange={providerOauthPagination.setPageSize}
                        onPreviousPage={providerOauthPagination.goToPreviousPage}
                        onNextPage={providerOauthPagination.goToNextPage}
                      />
                    </>
                  )}
                </div>
                <div className="api-key-edit-actions">
                  {providerOauthHasExistingBinding && (
                    <button
                      className="btn btn-secondary codex-oauth-binding-clear"
                      onClick={() =>
                        void handleProviderOauthBindingChange(
                          providerOauthTarget,
                          null,
                        )
                      }
                      disabled={providerOauthSaving}
                    >
                      {t("codex.api.oauthBinding.clearAction", "Bỏ liên kết")}
                    </button>
                  )}
                  <button
                    className="btn btn-secondary"
                    onClick={() => setProviderOauthPickerId(null)}
                    disabled={providerOauthSaving}
                  >
                    {t("common.cancel", "Hủy")}
                  </button>
                  <button
                    className="btn btn-primary"
                    onClick={() =>
                      selectedProviderOauthAccount &&
                      void handleProviderOauthBindingChange(
                        providerOauthTarget,
                        selectedProviderOauthAccount.id,
                      )
                    }
                    disabled={
                      providerOauthSaving ||
                      !selectedProviderOauthAccount ||
                      providerOauthEligibleAccounts.length === 0
                    }
                  >
                    {providerOauthSaving
                      ? t("common.saving", "Đang lưu...")
                      : t("common.save", "Lưu")}
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      )}

      {providerDetailId && (() => {
        const storedProvider = providers.find((item) => item.id === providerDetailId);
        const provider = storedProvider ? resolveCodexModelProviderForApiKey(storedProvider, getSelectedProviderApiKey(storedProvider)?.apiKey) : null;
        if (!provider) return null;
        const primaryApiKey = getSelectedProviderApiKey(provider);
        const usageState = isOpenAIOfficialUsageUrl(provider.baseUrl)
          ? currentOpenAIUsageState(provider, primaryApiKey?.apiKey ?? '', providerUsageMap[provider.id])
          : currentCustomProviderUsageState(provider, providerUsageMap[provider.id]);
        const showBalance = canShowCodexProviderBalance(relayBalanceDisabled, provider.baseUrl, usageState?.summary?.mode);
        const usageSummary = showBalance ? usageState?.summary : undefined;
        const resolvedWireApi = resolveProviderWireApi(provider);
        const usageMode =
          usageSummary?.mode === "openai_official" ||
          usageSummary?.mode === "new_api" ||
          usageSummary?.mode === "sub2api" ||
          usageSummary?.mode === "deepseek" ||
          usageSummary?.mode === "token_plan"
            ? usageSummary.mode
            : showBalance ? provider.integrationType ?? null : null;
        const coreDetailKeys =
          usageMode === "new_api"
            ? new Set(["mode", "totalGranted", "totalAvailable", "expiresAt"])
            : usageMode === "sub2api"
              ? new Set(["mode", "remaining", "todayRequests", "todayTokens"])
            : usageMode === "deepseek"
                ? new Set([
                    "isAvailable",
                    "currency",
                    "totalBalance",
                    "grantedBalance",
                    "toppedUpBalance",
                  ])
                : usageMode === "token_plan"
                  ? new Set(["mode"])
                : new Set<string>();
        const detailMetrics: CodexServicePanelMetricItem[] = [
          {
            key: "wireApi",
            label: t("codex.modelProviders.fields.wireApi", "Giao thức"),
            value:
              resolvedWireApi === "anthropic"
                ? t("codex.modelProviders.wireApi.anthropic")
                : resolvedWireApi === "chat_completions"
                ? t(
                    "codex.modelProviders.wireApi.chatCompletions",
                    "Giao thức Chat Completions",
                  )
                : t(
                    "codex.modelProviders.wireApi.responses",
                    "Responses gốc",
                  ),
            rawKey: "wireApi",
          },
          {
            key: "supportsWebsockets",
            label: t(
              "codex.modelProviders.fields.supportsWebsockets",
              "Truyền tải WebSocket",
            ),
            value:
              resolvedWireApi === "responses" && provider.supportsWebsockets
                ? t("codex.modelProviders.websockets.enabled", "Đã bật")
                : t("codex.modelProviders.websockets.disabled", "Đã tắt"),
            rawKey: "supportsWebsockets",
          },
          {
            key: "oauthBinding",
            label: t("codex.api.oauthBinding.label", "Liên kết OAuth"),
            value:
              resolveBoundOAuthAccount(provider)?.account_name ||
              resolveBoundOAuthAccount(provider)?.email ||
              resolveBoundOAuthAccount(provider)?.id ||
              t("codex.api.oauthBinding.unbound", "Chưa liên kết"),
            rawKey: "boundOauthAccountId",
          },
          ...(resolveCodexApiProviderPresetId(provider.baseUrl) ===
          DEEPSEEK_API_PROVIDER_ID
            ? [
                {
                  key: "enableMode",
                  label: t("codex.modelProviders.enableMode.label", "Chế độ kết nối"),
                  value: t(
                    "codex.deepSeek.start.chooseAtStart",
                    "Khi khởi động",
                  ),
                  rawKey: "enableMode",
                },
              ]
            : resolvedWireApi === "chat_completions" || resolvedWireApi === "anthropic"
              ? [
                  {
                    key: "enableMode",
                    label: t("codex.modelProviders.enableMode.label", "Chế độ kết nối"),
                    value: t(
                      "codex.modelProviders.enableMode.gatewayMode",
                      "Chế độ gateway",
                    ),
                    rawKey: "enableMode",
                  },
                ]
              : [
                  {
                    key: "enableMode",
                    label: t("codex.modelProviders.enableMode.label", "Chế độ kết nối"),
                    value: t(
                      "codex.modelProviders.enableMode.directMode",
                      "Chế độ trực tiếp",
                    ),
                    rawKey: "enableMode",
                  },
                ]),
          {
            key: "vision",
            label: t("codex.modelProviders.vision.allModels", "Ảnh"),
            value: provider.supportsVision
              ? t("common.yes", "Có")
              : t("common.no", "Không"),
            rawKey: "supportsVision",
          },
          {
            key: "modelCatalog",
            label: t("codex.modelProviders.modelCatalog", "Mô hình"),
            value:
              (provider.modelCatalog?.length ?? 0) > 0
                ? (provider.modelCatalog ?? []).join(", ")
                : t("codex.modelProviders.modelCatalogEmpty", "Chưa có danh mục mô hình"),
            rawKey: "modelCatalog",
          },
          ...((usageSummary?.details ?? [])
            .filter((item) => !coreDetailKeys.has(item.key))
            .map((item) => ({
              key: item.key,
              label: formatUsageDetailLabel(item.key, item.label),
              value: formatUsageDetailValue(item, usageSummary?.unit),
              rawKey: item.key,
            })) as CodexServicePanelMetricItem[]),
        ];

        const newApiQuota = resolveNewApiQuotaSnapshot(usageSummary);
        const coreMetrics: CodexServicePanelMetricItem[] =
          usageMode === "deepseek"
            ? [
                "isAvailable",
                "currency",
                "totalBalance",
                "grantedBalance",
                "toppedUpBalance",
              ].map((key) => {
                const item = usageSummary?.details?.find((detail) => detail.key === key);
                return {
                  key,
                  label: formatUsageDetailLabel(key, key),
                  value: item ? formatUsageDetailValue(item, usageSummary?.unit) : "-",
                };
              })
            : usageMode === "new_api"
            ? [
                {
                  key: "totalGranted",
                  label: t("codex.modelProviders.usage.fields.totalGranted", "Đã cấp"),
                  value: formatUsageDetailValue(
                    {
                      key: "totalGranted",
                      value: String(newApiQuota.granted ?? "-"),
                    },
                    usageSummary?.unit,
                  ),
                },
                {
                  key: "totalAvailable",
                  label: t("codex.modelProviders.usage.fields.totalAvailable", "Khả dụng"),
                  value: formatUsageDetailValue(
                    {
                      key: "totalAvailable",
                      value: String(newApiQuota.available ?? "-"),
                    },
                    usageSummary?.unit,
                  ),
                },
                {
                  key: "expiresAt",
                  label: t("codex.modelProviders.usage.fields.expiresAt", "Hết hạn"),
                  value: formatUsageDetailValue(
                    {
                      key: "expiresAt",
                      value: String(newApiQuota.expiresAt ?? "-"),
                    },
                    usageSummary?.unit,
                  ),
                },
              ]
            : usageMode === "sub2api"
              ? [
                  {
                    key: "accountBalance",
                    label: t("codex.modelProviders.usage.accountBalance", "Số dư tài khoản"),
                    value: formatUsageQuotaValue(
                      usageSummary,
                      usageSummary?.remaining ??
                        usageSummary?.balance ??
                        usageSummary?.quotaRemaining,
                    ),
                  },
                  {
                    key: "todayRequests",
                    label: t("codex.modelProviders.usage.fields.todayRequests", "Yêu cầu hôm nay"),
                    value: usageSummary?.todayRequests == null ? "—" : String(usageSummary.todayRequests),
                  },
                  {
                    key: "todayTokens",
                    label: t("codex.modelProviders.usage.fields.todayTokens", "Token hôm nay"),
                    value: usageSummary?.todayTotalTokens == null ? "—" : usageSummary.todayTotalTokens.toLocaleString("en-US"),
                  },
                ]
              : [];

        const actions: CodexServicePanelActionItem[] = [
          ...(showBalance ? [{
            key: "refresh",
            label: t("common.shared.refreshQuota", "Làm mới hạn mức"),
            variant: "secondary" as const,
            icon: (
              <RefreshCw
                size={14}
                className={usageState?.loading ? "loading-spinner" : ""}
              />
            ),
            disabled: !primaryApiKey || usageState?.loading,
            onClick: () => {
              if (primaryApiKey) {
                void refreshProviderUsage(provider, primaryApiKey);
              }
            },
          }] : []),
          {
            key: "edit",
            label: t("instances.actions.edit", "Chỉnh sửa"),
            variant: "secondary",
            icon: <Pencil size={14} />,
            onClick: () => {
              setProviderDetailId(null);
              openEditModal(provider);
            },
          },
          {
            key: "oauth",
            label: t("codex.api.oauthBinding.action", "Liên kết OAuth"),
            variant: "secondary",
            icon: <Link2 size={14} />,
            onClick: () => {
              setProviderDetailId(null);
              setProviderOauthPickerId(provider.id);
            },
          },
        ];

        if (provider.website || provider.apiKeyUrl || provider.baseUrl) {
          actions.push({
            key: "website",
            label: t("codex.modelProviders.website", "Trang web"),
            variant: "secondary",
            icon: <ExternalLink size={14} />,
            onClick: () => {
              const targetUrl = provider.website || provider.apiKeyUrl || provider.baseUrl;
              if (!targetUrl) return;
              window.open(targetUrl, "_blank", "noopener,noreferrer");
            },
          });
        }

        return (
          <CodexServicePanelModal
            open={true}
            title={t("codex.modelProviders.usage.detailTitle", "Bảng dịch vụ")}
            subtitle={provider.name}
            baseUrl={provider.baseUrl}
            apiKeyDisplay={primaryApiKey ? maskApiKey(primaryApiKey.apiKey) : "-"}
            rawApiKey={primaryApiKey?.apiKey}
            connectionExtra={isOpenAIOfficialUsageUrl(provider.baseUrl)
              ? <OpenAIOfficialUsagePanel provider={provider} apiKey={primaryApiKey?.apiKey ?? ""} sourceBinding={usageState?.sourceBinding} onRefresh={() => void refreshProviderUsage(provider, primaryApiKey)} summary={usageSummary} loading={usageState?.loading} error={usageState?.error} detailed t={t} />
              : showBalance && (provider.customUsage || usageSummary?.mode === "custom"
                ? <ModelProviderUsagePanel
                    summary={usageSummary}
                    loading={usageState?.loading}
                    error={usageState?.error}
                    unavailable={usageState?.unavailable}
                    variant="table"
                  />
                : <>
                    {usageState?.loading && <p className="codex-daily-usage-note" role="status">{t("common.loading")}</p>}
                    {usageState?.error && <p className="codex-daily-usage-note" role="status">{t("common.shared.quota.queryFailed")}</p>}
                  </>)}
            coreMetrics={coreMetrics}
            detailMetrics={detailMetrics}
            actions={actions}
            onClose={() => setProviderDetailId(null)}
            emptyDetailText={t("codex.modelProviders.usage.noStats", "Chưa có thống kê")}
          />
        );
      })()}
      {providerLaunchDialog}
    </div>
  );
}
