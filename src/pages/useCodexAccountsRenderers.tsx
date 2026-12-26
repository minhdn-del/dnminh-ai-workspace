import { uiLocale } from "../utils/locale";
import { CodexChatGptProfileAction } from '../components/codex/CodexChatGptProfileAction';
import { CodexDeviceRestrictionBadge } from "../components/codex/CodexDeviceRestrictions";
import { formatModelProviderUsageInteger, formatModelProviderUsageTokenCount, resolveNewApiQuotaSnapshot } from "../services/modelProviderUsageService";
import { ModelProviderUsagePanel } from "../components/model-provider/ModelProviderUsagePanel";
import { codexDailyUsageMetrics } from "../components/codex/CodexDailyUsagePanel";
import { isCodexOfficialApiAccount } from "../types/codex";
import { OpenAIOfficialUsagePanel } from '../components/codex/OpenAIOfficialUsagePanel';
import { CodexRemoteServiceDetails } from '../components/codex/CodexRemoteServiceDetails';
import { currentOpenAIUsageState, isOpenAIOfficialUsageAccount, resolveAccountUsageBaseUrl } from '../utils/openaiOfficialUsage';
import { useEffect, useMemo, useRef, useState, type ReactElement } from "react";
import { useCodexCardReorder } from "../hooks/useCodexCardReorder";
import { mergeCodexCardOrder } from "../utils/codexCardOrder";
import { writeCodexCustomSortActive, writeCodexCustomSortOrder } from "../utils/codexAccountOverview";
import { RefreshCw, Upload, Trash2, X, Power, Database, Copy, Check, Play, RotateCw, CircleAlert, Info, Calendar, Tag, Eye, EyeOff, FileText, ExternalLink, Pencil, FolderPlus, ChevronRight, Wrench, Terminal, Link2, Waypoints } from "lucide-react";
import { AccountLastUsed } from '../components/AccountLastUsed';
import { isCodexApiKeyAccount, isCodexAgentIdentityAccount, isCodexChatCompletionsApiKeyAccount } from "../types/codex";
import { isVerboseCodexQuotaErrorMessage, summarizeCodexQuotaErrorMessage } from "../utils/codexQuotaError";
import { getCodexAccountRefreshFeedback, type CodexAccountRefreshMessage } from "../utils/codexQuotaRefreshFeedback";
import { CodexQuotaMiniRows } from "../components/codex/CodexQuotaMiniRows";
import { CodexAccountProxyButton } from "../components/codex/CodexAccountProxyButton";
import { CodexAccountOfficialBadge } from "../components/codex/CodexOfficialBadge";
import { CodexServiceEmptyMembers } from "../components/codex/CodexServiceEmptyMembers";
import { chatGptPlanSourceMemberIds } from "../utils/chatgptPlanOverview";
import { apiServiceProxyAccount } from "../services/codexProxyTargetService";
import { CodexSpeedControl } from "../components/codex/CodexSpeedControl";
import { CodexAccountProxyCard } from "../components/codex/CodexAccountProxyCard";
import { canUseCodexAccountProxy } from "../utils/codexAccountProxy";
import { CodexTeamQuotaHistory } from "../components/codex/CodexTeamQuotaHistory";
import { isCodexAccountReauthRequired, isCodexApiUsableReauthNotice, isCodexRefreshTokenNoticeOnly, isCodexRefreshTokenReusedAccount, isCodexServerRevokedReauth } from "../utils/codexSwitchAuthFailure";
import { CODEX_LAUNCH_PREVIEW_API_SERVICE_CARD_KEY } from "../utils/codexLaunchPreviewInstancePreference";
 import { isDeepSeekAccount, isMoonshotBalanceUrl, shouldShowCodexApiKeyUsagePanel } from "../utils/codexDeepSeekAccess";
import { SingleSelectDropdown } from "../components/SingleSelectDropdown";
import { CODEX_API_SERVICE_BIND_ID } from "../types/instance";
import { formatCodexQuotaPoolPlanLabel, formatCodexQuotaPoolPercent, formatCodexQuotaPoolWindowLabel } from "../utils/codexQuotaPool";
import { CODEX_LOCAL_ACCESS_STATUS_KEYS, resolveCodexLocalAccessRuntimeStatus } from "../utils/codexLocalAccessStatus";
import { CODEX_LOCAL_ACCESS_FALLBACK_API_KEY_MASK, getCodexAccountNoteTitle, hasCodexAccountNoteDetails, isPendingOAuthCodexAccount, resolveApiKeyUsageMode } from "./codexAccountsControllerModel";
import type { useCodexAccountsBaseController } from "./useCodexAccountsBaseController";
import type { useCodexAccountsOAuthController } from "./useCodexAccountsOAuthController";
import type { useCodexAccountsAccessController } from "./useCodexAccountsAccessController";
import type { useCodexAccountsLocalAccessController } from "./useCodexAccountsLocalAccessController";
import type { useCodexAccountsOverviewController } from "./useCodexAccountsOverviewController";

export function useCodexAccountsRenderers(context: Pick<ReturnType<typeof useCodexAccountsBaseController> & ReturnType<typeof useCodexAccountsOAuthController> & ReturnType<typeof useCodexAccountsAccessController> & ReturnType<typeof useCodexAccountsLocalAccessController> & ReturnType<typeof useCodexAccountsOverviewController>,
  | "accountIdLabel"
  | "accounts"
  | "activeGroupId"
  | "activeTab"
  | "addingLocalAccessAccountId"
  | "apiKeyUsageDetailAccount"
  | "apiKeyUsageMap"
  | "applyWindowStatsToQuotaItems"
  | "batchImportOpen"
  | "boundLocalAccessOAuthAccount"
  | "canDirectlyAddLocalAccessAccount"
  | "canRefreshApiKeyUsage"
  | "clearInlineRename"
  | "cliLaunchingAccountId"
  | "closeExternalImportProgressModal"
  | "codexGroups"
  | "compareAccountsBySort"
  | "editingApiKeyNameId"
  | "editingApiKeyNameValue"
  | "externalImportProgress"
  | "filteredAccounts"
  | "findApiKeyUsageDetail"
  | "formatApiKeyUsageDetailByKey"
  | "formatApiKeyUsageDetailLabel"
  | "formatApiKeyUsageDetailValue"
  | "formatApiKeyUsageMoney"
  | "formatApiKeyUsageQuotaValue"
  | "formatDate"
  | "getCodexSwitchOrLaunchBlockedReason"
  | "groupByTag"
  | "handleAccountNameDoubleClick"
  | "handleAddLocalAccessAccount"
  | "handleCopyLocalAccessValue"
  | "handleDelete"
  | "handleEnterGroup"
  | "handleExportByIds"
  | "handleHideLocalAccessEntry"
  | "openLocalAccessPortRecovery"
  | "handleLaunchCodexCli"
  | "handleLaunchLocalAccessCli"
  | "handleLocalAccessAddressKindChange"
  | "handleQuickRefreshLocalAccessQuota"
  | "handleQuickToggleLocalAccessEnabled"
  | "handleRefreshGroup"
  | "handleRefreshSubscriptionInfo"
  | "handleRemoveLocalAccessAccount"
  | "handleRemoveSingleFromGroup"
  | "handleSubmitInlineRename"
  | "handleSwitch"
  | "handleToggleOverviewAccount"
  | "hideRelayQuota"
  | "importApiServiceGuideCount"
  | "inlineRenameDiscardRef"
  | "localAccessAccountIdSet"
  | "localAccessAccountPoolHealthHasIssue"
  | "localAccessAccountPoolHealthSummary"
  | "localAccessAddressOptions"
  | "localAccessBusy"
  | "localAccessCollection"
  | "localAccessCopiedField"
  | "localAccessDetailsExpanded"
  | "localAccessEntryVisible"
  | "instanceGatewaySummary"
  | "instanceGatewaysLoading"
  | "localAccessKeyVisible"
  | "localAccessLaunchCurrent"
  | "localAccessPortKilling"
  | "localAccessQuotaHiddenCount"
  | "localAccessQuotaPoolLabels"
  | "localAccessQuotaPreviewItems"
  | "localAccessRefreshing"
  | "localAccessScopeLabel"
  | "localAccessStarting"
  | "localAccessState"
  | "maskAccountText"
  | "openAccountNoteModal"
  | "openApiKeyCredentialsModal"
  | "openCodexAddModal"
  | "openCodexApiServicePage"
  | "openLocalAccessMemberPicker"
  | "openLocalAccessOAuthBindingModal"
  | "openLocalAccessPanel"
  | "openInstanceGateways"
  | "openQuickSwitchProviderModal"
  | "openQuotaErrorDetail"
  | "openTagModal"
  | "planOverview"
  | "overviewCurrentAccountId"
  | "overviewAccounts"
  | "overviewLayoutMode"
  | "paginatedAccounts"
  | "refreshApiKeyUsage"
  | "refreshApiKeyUsageByAccountId"
  | "refreshing"
  | "refreshingAll"
  | "refreshingGroupId"
  | "refreshingSubscriptionAccountId"
  | "removingGroupAccountIds"
  | "renderAccountNoteButton"
  | "renderAddLocalAccessAccountButton"
  | "renderApiKeyRevealLine"
  | "renderApiKeyUsagePanel"
  | "renderOAuthBindingLine"
  | "renderQuotaErrorInline"
  | "renderResetCreditControls"
  | "requestDeleteGroup"
  | "resolveAccountMeta"
  | "resolveApiKeyDisplayText"
  | "resolveApiProviderDisplayName"
  | "resolveGroupAccounts"
  | "resolveLocalAccessBaseUrl"
  | "resolvePresentation"
  | "resolveQuotaErrorMeta"
  | "resolveSingleExportBaseName"
  | "resolveSubscriptionPresentation"
  | "resolveUsageProviderForApiKeyAccount"
  | "resolveVisibleQuotaItems"
  | "savingApiKeyNameId"
  | "selected"
  | "selectedLocalAccessAddressKind"
  | "setActiveTab"
  | "setApiKeyUsageDetailAccountId"
  | "customSortOrder"
  | "setCustomSortOrder"
  | "setEditingApiKeyNameValue"
  | "setExternalImportSyncError"
  | "setGroupQuickAddGroupId"
   | "setImportApiServiceGuideCount"
   | "restoreLaunchPreviewInstanceId"
   | "setLocalAccessDetailsExpanded"
  | "setLocalAccessKeyVisible"
  | "setLocalAccessLaunchPreviewOpen"
  | "setMessage"
  | "setShowCodexGroupModal"
  | "setShowLocalAccessHealthModal"
  | "setShowLocalAccessQuotaStatsModal"
  | "setSortBy"
  | "shouldOfferReauthorizeAction"
  | "store"
  | "switching"
  | "t"
  | "toggleAccountApiKeyVisible"
  | "visibleApiKeyAccountIds"
>) {
  const {
    findApiKeyUsageDetail,
    formatApiKeyUsageDetailByKey,
    formatApiKeyUsageDetailLabel,
    formatApiKeyUsageDetailValue,
    formatApiKeyUsageMoney,
    formatApiKeyUsageQuotaValue,
    accountIdLabel,
    accounts,
    activeTab,
    addingLocalAccessAccountId,
    apiKeyUsageDetailAccount,
    apiKeyUsageMap,
    applyWindowStatsToQuotaItems,
    batchImportOpen,
    boundLocalAccessOAuthAccount,
    canDirectlyAddLocalAccessAccount,
    canRefreshApiKeyUsage,
    clearInlineRename,
    cliLaunchingAccountId,
    closeExternalImportProgressModal,
    compareAccountsBySort,
    editingApiKeyNameId,
    editingApiKeyNameValue,
    externalImportProgress,
    filteredAccounts,
    formatDate,
    getCodexSwitchOrLaunchBlockedReason,
    handleAccountNameDoubleClick,
    handleAddLocalAccessAccount,
    handleCopyLocalAccessValue,
    handleDelete,
    handleExportByIds,
    handleHideLocalAccessEntry,
    openLocalAccessPortRecovery,
    handleLaunchCodexCli,
    handleLaunchLocalAccessCli,
    handleLocalAccessAddressKindChange,
    handleQuickRefreshLocalAccessQuota,
    handleQuickToggleLocalAccessEnabled,
    handleRefreshSubscriptionInfo,
    handleRemoveLocalAccessAccount,
    handleSubmitInlineRename,
    handleSwitch,
    handleToggleOverviewAccount,
    hideRelayQuota,
    importApiServiceGuideCount,
    inlineRenameDiscardRef,
    localAccessAccountIdSet,
    localAccessAccountPoolHealthHasIssue,
    localAccessAccountPoolHealthSummary,
    localAccessAddressOptions,
    localAccessBusy,
    localAccessCollection,
    localAccessCopiedField,
    localAccessDetailsExpanded,
    localAccessEntryVisible,
    instanceGatewaySummary,
    instanceGatewaysLoading,
    localAccessKeyVisible,
    localAccessLaunchCurrent,
    localAccessPortKilling,
    localAccessQuotaHiddenCount,
    localAccessQuotaPoolLabels,
    localAccessQuotaPreviewItems,
    localAccessRefreshing,
    localAccessScopeLabel,
    localAccessStarting,
    localAccessState,
    maskAccountText,
    openAccountNoteModal,
    openApiKeyCredentialsModal,
    openCodexAddModal,
    openCodexApiServicePage,
    openLocalAccessMemberPicker,
    openLocalAccessOAuthBindingModal,
    openLocalAccessPanel,
    openInstanceGateways,
    openQuickSwitchProviderModal,
    openQuotaErrorDetail,
    openTagModal,
    planOverview,
    overviewAccounts,
    overviewCurrentAccountId,
    overviewLayoutMode,
    paginatedAccounts,
    refreshApiKeyUsage,
    refreshApiKeyUsageByAccountId,
    refreshing,
    refreshingSubscriptionAccountId,
    renderAccountNoteButton,
    renderAddLocalAccessAccountButton,
    renderApiKeyRevealLine,
    renderApiKeyUsagePanel,
    renderOAuthBindingLine,
    renderQuotaErrorInline,
    renderResetCreditControls,
    resolveAccountMeta,
    resolveApiKeyDisplayText,
    resolveApiProviderDisplayName,
    resolveLocalAccessBaseUrl,
    resolvePresentation,
    resolveQuotaErrorMeta,
    resolveSingleExportBaseName,
    resolveSubscriptionPresentation,
    resolveUsageProviderForApiKeyAccount,
    resolveVisibleQuotaItems,
    savingApiKeyNameId,
    selected,
    selectedLocalAccessAddressKind,
    setActiveTab,
    setApiKeyUsageDetailAccountId,
    customSortOrder,
    setCustomSortOrder,
    setEditingApiKeyNameValue,
    setExternalImportSyncError,
    setImportApiServiceGuideCount,
    restoreLaunchPreviewInstanceId,
    setLocalAccessDetailsExpanded,
    setLocalAccessKeyVisible,
    setLocalAccessLaunchPreviewOpen,
    setMessage,
    setShowLocalAccessHealthModal,
    setShowLocalAccessQuotaStatsModal,
    setSortBy,
    shouldOfferReauthorizeAction,
    switching,
    t,
    toggleAccountApiKeyVisible,
    visibleApiKeyAccountIds,
  } = context;
  const [accountRefreshStates, setAccountRefreshStates] = useState(
    () => new Map<string, "pending" | CodexAccountRefreshMessage>(),
  );
  const accountRefreshInFlight = useRef(new Set<string>());
  const accountRefreshTimers = useRef(new Map<string, number>());
  useEffect(() => {
    const timers = accountRefreshTimers.current;
    const inFlight = accountRefreshInFlight.current;
    return () => {
      for (const timer of timers.values()) window.clearTimeout(timer);
      timers.clear();
      inFlight.clear();
    };
  }, []);

  const handleOverviewAccountRefresh = async (
    account: (typeof accounts)[number],
    provider: Parameters<typeof refreshApiKeyUsage>[1],
  ) => {
    const accountId = account.id;
    if (accountRefreshInFlight.current.has(accountId)) return;
    accountRefreshInFlight.current.add(accountId);
    const timers = accountRefreshTimers.current;
    const timer = timers.get(accountId);
    if (timer !== undefined) window.clearTimeout(timer);
    timers.delete(accountId);
    setAccountRefreshStates((previous) => new Map(previous).set(accountId, "pending"));
    const message = await getCodexAccountRefreshFeedback(async () => {
      if (canRefreshApiKeyUsage(account, provider)) return refreshApiKeyUsage(account, provider);
      await context.store.refreshQuota(accountId);
      return { ok: true };
    }, t);
    if (!accountRefreshInFlight.current.delete(accountId)) return;
    setAccountRefreshStates((previous) => {
      const next = new Map(previous);
      if (message) next.set(accountId, message);
      else next.delete(accountId);
      return next;
    });
    if (message?.tone === "success") {
      timers.set(accountId, window.setTimeout(() => {
        timers.delete(accountId);
        setAccountRefreshStates((previous) => {
          if (previous.get(accountId) !== message) return previous;
          const next = new Map(previous);
          next.delete(accountId);
          return next;
        });
      }, 5000));
    }
  };

  const renderAccountRefreshFeedback = (accountId: string) => {
    const message = accountRefreshStates.get(accountId);
    return (
      <div className="codex-account-refresh-status" role="status">
        {message && message !== "pending" && (
          <span className={`codex-account-refresh-feedback ${message.tone}`}>
            {message.tone === "success" ? <Check size={12} aria-hidden /> : <CircleAlert size={12} aria-hidden />}
            <span className="codex-account-refresh-feedback-text" title={message.text}>{message.text}</span>
          </span>
        )}
      </div>
    );
  };

  const isQuotaRefreshPending = (
    account: (typeof accounts)[number],
    provider: Parameters<typeof refreshApiKeyUsage>[1],
  ) =>
    accountRefreshStates.get(account.id) === "pending" ||
    (canRefreshApiKeyUsage(account, provider)
      ? apiKeyUsageMap[account.id]?.loading === true
      : refreshing === account.id);

  const orderedCardIds = useMemo(
    () => [...overviewAccounts].sort(compareAccountsBySort).map((account) => account.id),
    [overviewAccounts, compareAccountsBySort],
  );
  const { cardProps } = useCodexCardReorder({
    orderedIds: orderedCardIds,
    enabled: activeTab === "overview" && overviewLayoutMode === "grid",
    viewKey: JSON.stringify([
      context.activeGroupId, context.groupByTag,
      filteredAccounts.map((account) => account.id),
      paginatedAccounts.map((account) => [account.id, account.tags]),
    ]),
    onReorder: (ids) => {
      const next = mergeCodexCardOrder(customSortOrder, ids);
      setCustomSortOrder(next);
      writeCodexCustomSortOrder(next);
      setSortBy("custom");
      writeCodexCustomSortActive(true);
    },
  });
  const renderCompactRows = (
      items: typeof filteredAccounts,
      groupKey?: string,
    ) =>
      items.map((account) => {
        const presentation = resolvePresentation(account);
        const isCurrent = overviewCurrentAccountId === account.id;
        const isSelected = selected.has(account.id);
        const isApiKeyAccount = isCodexApiKeyAccount(account);
        const serverRevokedReauth = isCodexServerRevokedReauth(account);
        const refreshTokenReusedState = isCodexRefreshTokenReusedAccount(account);
        const reauthNoticeOnly =
          !serverRevokedReauth &&
          !refreshTokenReusedState &&
          isCodexApiUsableReauthNotice(account);
        const isAgentIdentityAccount = isCodexAgentIdentityAccount(account);
        const switchOrLaunchBlockedReason =
          getCodexSwitchOrLaunchBlockedReason(account);
        const isChatCompletionsApiKey =
          isCodexChatCompletionsApiKeyAccount(account);
        const compactOfficialQuotaItems = applyWindowStatsToQuotaItems(
          account,
          presentation.quotaItems,
        ).filter((item) => item.key === "primary" || item.key === "secondary");
        const subscriptionInfo = resolveSubscriptionPresentation(account);
        const showCompactExpiry =
          !isApiKeyAccount && !isAgentIdentityAccount;
        const showSubscriptionRefreshAction =
          !isApiKeyAccount &&
          !isAgentIdentityAccount &&
          subscriptionInfo.bucket !== "access_token_only";
        const isSubscriptionRefreshPending =
          refreshingSubscriptionAccountId === account.id ||
          accountRefreshStates.get(account.id) === "pending" ||
          refreshing === account.id;
        return (
          <div
            key={groupKey ? `${groupKey}-${account.id}` : account.id}
            className={`codex-compact-row ${isCurrent ? "current" : ""} ${isSelected ? "selected" : ""}`}
          >
            <div className="codex-compact-header">
              <div className="codex-compact-select">
                <input
                  type="checkbox"
                  checked={isSelected}
                  onChange={() => handleToggleOverviewAccount(account.id)}
                />
              </div>
              <span
                className="codex-compact-email"
                title={maskAccountText(presentation.displayName)}
              >
                {maskAccountText(presentation.displayName)}
              </span>
              {!isApiKeyAccount &&
                !refreshTokenReusedState &&
                (account.requires_reauth || serverRevokedReauth) && (
                <span
                  className={`codex-status-pill ${reauthNoticeOnly ? "quota-refresh" : "quota-error"} codex-client-auth-status-pill`}
                  title={account.reauth_reason || t("codex.authError.badge", "Lỗi ủy quyền")}
                >
                  <CircleAlert size={11} />
                  {t("codex.authError.badge", "Lỗi ủy quyền")}
                </span>
              )}
              <CodexDeviceRestrictionBadge accountId={account.id} />
            </div>
            <CodexAccountOfficialBadge account={account} grants={planOverview.accounts} memberIds={localAccessAccountIdSet} />
            <AccountLastUsed accountId={account.id} lastSwitchedAt={account.last_switched_at} createdAt={account.created_at} formatDate={formatDate} />
            <div className="codex-compact-quotas">
              {isApiKeyAccount ? (
                (!hideRelayQuota || apiKeyUsageMap[account.id]?.summary?.cockpit || shouldShowCodexApiKeyUsagePanel(account, hideRelayQuota)) &&
                (isOpenAIOfficialUsageAccount(account) || isMoonshotBalanceUrl(account.api_base_url)
                  ? renderApiKeyUsagePanel(account, resolveUsageProviderForApiKeyAccount(account), 'table')
                  : codexDailyUsageMetrics(apiKeyUsageMap[account.id]?.summary, t).map(item => (
                  <span key={`${account.id}-${item.key}`} className="codex-compact-quota" title={`${item.label} ${item.value}`}>
                    <span className="codex-compact-dot" /><span>{item.label}</span>
                    <span className="codex-compact-quota-value high">{item.value}</span>
                  </span>
                )))
              ) : !isChatCompletionsApiKey && (
                <>{account.plan_type !== 'self_serve_business_usage_based' && <CodexQuotaMiniRows items={compactOfficialQuotaItems} t={t} />}<CodexTeamQuotaHistory account={account} /></>
              )}
              {showCompactExpiry && (
                <span className="codex-compact-expiry-wrap">
                  <span
                    className={`codex-compact-expiry ${subscriptionInfo.tone}`}
                    title={subscriptionInfo.titleText}
                  >
                    {subscriptionInfo.valueText}
                  </span>
                  {showSubscriptionRefreshAction && (
                    <button
                      type="button"
                      className="codex-subscription-refresh-btn"
                      onClick={() =>
                        void handleRefreshSubscriptionInfo(account.id)
                      }
                      disabled={isSubscriptionRefreshPending}
                      title={t("common.refresh", "Làm mới")}
                      aria-label={t("common.refresh", "Làm mới")}
                    >
                      {t("common.refresh", "Làm mới")}
                    </button>
                  )}
                </span>
              )}
            </div>
            <div className="codex-compact-actions">
              {renderResetCreditControls(account)}
              <CodexSpeedControl scope="account" account={account} compact disabled={!!switching}
                onError={(text) => setMessage(text ? { text, tone: "error" } : null)} />
              {renderAddLocalAccessAccountButton(
                account,
                "codex-compact-api-service-btn",
                13,
              )}
              {isCodexAccountReauthRequired(account) && (
                <button
                  type="button"
                  className="codex-compact-note-btn codex-compact-reauthorize-btn"
                  onClick={() => openCodexAddModal("tempLogin", account)}
                  title={t("common.reauthorize", "Ủy quyền lại")}
                  aria-label={t("common.reauthorize", "Ủy quyền lại")}
                >
                  <RefreshCw size={13} />
                </button>
              )}
              {!isApiKeyAccount && (
                <button
                  className={`codex-compact-note-btn ${hasCodexAccountNoteDetails(account) ? "has-note" : ""}`}
                  onClick={() => openAccountNoteModal(account)}
                  title={
                    getCodexAccountNoteTitle(account, "") ||
                    t("codex.accountNote.emptyTitle", "Thêm ghi chú tài khoản")
                  }
                  aria-label={t("codex.accountNote.title", "Ghi chú tài khoản")}
                >
                  <FileText size={13} />
                </button>
              )}
              <button
                className={`codex-compact-switch-btn ${!isCurrent ? "success" : ""}`}
                onClick={() => handleSwitch(account.id)}
                disabled={!!switching || Boolean(switchOrLaunchBlockedReason)}
                title={switchOrLaunchBlockedReason || t("codex.switch", "Chuyển")}
              >
                {switching === account.id ? (
                  <RefreshCw size={14} className="loading-spinner" />
                ) : (
                  <Play size={14} />
                )}
              </button>
            </div>
          </div>
        );
      });
  
    const renderGridCards = (items: typeof filteredAccounts, groupKey?: string) =>
      items.map((account) => {
        const presentation = resolvePresentation(account);
        const meta = resolveAccountMeta(account);
        const isCurrent = overviewCurrentAccountId === account.id;
        const isApiKeyAccount = isCodexApiKeyAccount(account);
        const isCockpitAccount = isApiKeyAccount && Boolean(apiKeyUsageMap[account.id]?.summary?.cockpit);
        const cardSkin = isCockpitAccount ? "codex-card-skin-cockpit" : "";
        const serverRevokedReauth = isCodexServerRevokedReauth(account);
        const refreshTokenReusedState = isCodexRefreshTokenReusedAccount(account);
        const switchOrLaunchBlockedReason =
          getCodexSwitchOrLaunchBlockedReason(account);
        const isPendingOAuthAccount = isPendingOAuthCodexAccount(account);
        const isEditingApiKeyName =
          isApiKeyAccount && editingApiKeyNameId === account.id;
        const isSavingApiKeyName = savingApiKeyNameId === account.id;
        const planClass = presentation.planClass || "unknown";
        const isSelected = selected.has(account.id);
        const quotaItems = applyWindowStatsToQuotaItems(
          account,
          resolveVisibleQuotaItems(presentation, isApiKeyAccount),
        );
        const reauthErrorMeta = resolveQuotaErrorMeta(
          !refreshTokenReusedState && account.requires_reauth && account.reauth_reason
            ? {
                message: account.reauth_reason,
                timestamp: account.token_updated_at || account.last_used,
              }
            : undefined,
        );
        const quotaErrorMeta = resolveQuotaErrorMeta(
          refreshTokenReusedState ? undefined : account.quota_error,
        );
        const accountIssueMeta = reauthErrorMeta.rawMessage
          ? reauthErrorMeta
          : quotaErrorMeta;
        const hasQuotaError = Boolean(accountIssueMeta.rawMessage);
        const isRefreshTokenNotice = isCodexRefreshTokenNoticeOnly(account);
        const isClientReauthNotice =
          !serverRevokedReauth &&
          !refreshTokenReusedState &&
          isCodexApiUsableReauthNotice(account);
        const isQuotaRefreshNotice =
          isClientReauthNotice ||
          (!reauthErrorMeta.rawMessage &&
            quotaErrorMeta.isRefreshRequestFailure &&
            !quotaErrorMeta.statusCode &&
            !quotaErrorMeta.errorCode);
        const accountIssueDisplayText = isRefreshTokenNotice
          ? t(
              "codex.quotaError.authRefreshDeferred",
              "refresh_token đã mất hiệu lực. access_token hiện tại vẫn dùng được cho dịch vụ API nhưng không thể chuyển ứng dụng chính thức. Hãy cấp quyền lại trước khi chuyển.",
            )
          : accountIssueMeta.displayText;
        const accountIssueBadge = isRefreshTokenNotice
          ? t("codex.authError.badge", "Lỗi ủy quyền")
          : isQuotaRefreshNotice
            ? t("codex.quotaError.refreshFailedBadge", "Làm mới thất bại")
            : reauthErrorMeta.rawMessage
              ? t("codex.authError.badge", "Lỗi ủy quyền")
              : accountIssueMeta.statusCode ||
                t("codex.quotaError.badge", "Lỗi quota");
        const showReauthorizeAction =
          !isApiKeyAccount &&
          !isRefreshTokenNotice &&
          (isPendingOAuthAccount ||
            isCodexAccountReauthRequired(account) ||
            (hasQuotaError && shouldOfferReauthorizeAction(accountIssueMeta)));
        const accountIdText =
          meta.chatgptAccountId &&
          meta.chatgptAccountId !== t("common.none", "Không có")
            ? meta.chatgptAccountId
            : meta.userId;
        const signInLine = `${meta.signedInWithText} | ${accountIdLabel}: ${accountIdText}`;
        const apiProviderName = resolveApiProviderDisplayName(account);
        const apiProviderLine = `${t("codex.api.provider.label", "Nhà cung cấp")}: ${apiProviderName}`;
        const apiBaseUrlText = resolveAccountUsageBaseUrl(account) || "-";
        const apiBaseUrlLine = `${t("codex.api.baseUrl", "Base URL")}: ${apiBaseUrlText}`;
        const apiKeyUsageProvider = resolveUsageProviderForApiKeyAccount(account);
        const apiKeyUsageMode = resolveApiKeyUsageMode(
          apiKeyUsageMap[account.id]?.summary,
        );
        const showApiKeyUsagePanel = isCockpitAccount || (isApiKeyAccount && !hideRelayQuota) || shouldShowCodexApiKeyUsagePanel(
          account,
          hideRelayQuota,
        );
        const isSub2ApiUsageAccount =
          showApiKeyUsagePanel &&
          (apiKeyUsageMode === "sub2api" ||
            apiKeyUsageProvider?.integrationType === "sub2api");
        const isTokenPlanUsageAccount =
          showApiKeyUsagePanel && apiKeyUsageMode === "token_plan";
        const isQuotaAwareApiKeyAccount =
          showApiKeyUsagePanel &&
          (apiKeyUsageMode !== null ||
            isDeepSeekAccount(account) ||
            apiKeyUsageProvider?.integrationType === "new_api" ||
            apiKeyUsageProvider?.integrationType === "sub2api");
        const shouldRenderQuotaSection =
          showApiKeyUsagePanel ||
          !isApiKeyAccount;
        const officialApi = isCodexOfficialApiAccount(account);
        const displayPlanClass = isCockpitAccount ? "codex-cockpit" : officialApi ? planClass : isQuotaAwareApiKeyAccount
          ? "new-api-exclusive"
          : planClass;
        const displayPlanLabel = isCockpitAccount ? "Cockpit" : presentation.planLabel;
        const accountTags = (account.tags || [])
          .map((tag) => tag.trim())
          .filter(Boolean);
        // Show up to 8 tags to use the width of the card (#962)
        const visibleTags = accountTags.slice(0, 8);
        const moreTagCount = Math.max(0, accountTags.length - visibleTags.length);
        const isInLocalAccess = chatGptPlanSourceMemberIds(account.id, planOverview.accounts, localAccessAccountIdSet, accounts).length > 0;
        const canAddToLocalAccess = canDirectlyAddLocalAccessAccount(account);
        const subscriptionInfo = resolveSubscriptionPresentation(account);
        const isSubscriptionInfoMissing = subscriptionInfo.bucket === "missing";
        const isAccessTokenOnlySubscription =
          subscriptionInfo.bucket === "access_token_only";
        const showSubscriptionRefreshAction =
          !isApiKeyAccount &&
          !isPendingOAuthAccount &&
          subscriptionInfo.bucket !== "access_token_only";
        const isSubscriptionRefreshPending =
          refreshingSubscriptionAccountId === account.id ||
          accountRefreshStates.get(account.id) === "pending" ||
          refreshing === account.id;
        const quotaRefreshPending = isQuotaRefreshPending(account, apiKeyUsageProvider);
        const resetCreditControls = renderResetCreditControls(account);
        return (
          <div
            key={groupKey ? `${groupKey}-${account.id}` : account.id}
            className={`codex-account-card ${isCurrent ? "current" : ""} ${isSelected ? "selected" : ""} ${isPendingOAuthAccount ? "pending-auth" : ""} ${isQuotaAwareApiKeyAccount ? "api-key-usage-account" : ""} ${cardSkin}`}
            {...cardProps(account.id, items.map((item) => item.id))}
          >
            <div className="card-top">
              <div className="card-select">
                <input
                  type="checkbox"
                  checked={isSelected}
                  onChange={() => handleToggleOverviewAccount(account.id)}
                />
              </div>
              {isEditingApiKeyName ? (
                <input
                  className="account-email inline-name-editor"
                  value={editingApiKeyNameValue}
                  onChange={(event) =>
                    setEditingApiKeyNameValue(event.target.value)
                  }
                  onBlur={() => void handleSubmitInlineRename(account)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") {
                      event.preventDefault();
                      void handleSubmitInlineRename(account);
                    } else if (event.key === "Escape") {
                      event.preventDefault();
                      inlineRenameDiscardRef.current = true;
                      clearInlineRename();
                    }
                  }}
                  disabled={isSavingApiKeyName}
                  autoFocus
                />
              ) : (
                <span
                  className={`account-email ${isApiKeyAccount ? "editable" : ""}`}
                  title={maskAccountText(presentation.displayName)}
                  onDoubleClick={() => handleAccountNameDoubleClick(account)}
                >
                  {maskAccountText(presentation.displayName)}
                </span>
              )}
              {isCurrent && (
                <span className="current-tag">{t("codex.current", "Hiện tại")}</span>
              )}
              <CodexDeviceRestrictionBadge accountId={account.id} />
              {hasQuotaError && (
                <span
                  className={`codex-status-pill ${isQuotaRefreshNotice ? "quota-refresh" : "quota-error"}`}
                  title={accountIssueDisplayText}
                >
                  {isQuotaRefreshNotice ? (
                    <Info size={12} />
                  ) : (
                    <CircleAlert size={12} />
                  )}
                  {accountIssueBadge}
                </span>
              )}
              <span className={`tier-badge ${displayPlanClass}`}
                title={officialApi ? t("codex.officialApi.hint") : undefined}>
                {displayPlanLabel}
              </span>
            </div>
            {(meta.accountContextText ||
              isInLocalAccess ||
              canAddToLocalAccess ||
              (!isApiKeyAccount && hasCodexAccountNoteDetails(account)) ||
              resetCreditControls || canUseCodexAccountProxy(account) || isApiKeyAccount) && (
              <div className="account-sub-line">
                {meta.accountContextText && (
                  <span
                    className="codex-login-subline"
                    title={meta.accountContextText}
                  >
                    {t("codex.workspaceName", "Không gian: {{name}}", { name: meta.accountContextText })}
                  </span>
                )}
                {isInLocalAccess && (
                  <button
                    type="button"
                    className="group-account-badge codex-local-access-inline-remove"
                    onClick={(event) => {
                      event.stopPropagation();
                      void handleRemoveLocalAccessAccount(account.id);
                    }}
                    disabled={addingLocalAccessAccountId !== null}
                    title={t("codex.localAccess.removeAction", "Xóa khỏi API")}
                    aria-label={t(
                      "codex.localAccess.removeAction",
                      "Xóa khỏi API",
                    )}
                  >
                    {addingLocalAccessAccountId === account.id ? (
                      <RefreshCw size={11} className="loading-spinner" />
                    ) : (
                      <Link2 size={11} />
                    )}
                    {t("codex.localAccess.removeAction", "Xóa khỏi API")}
                    <CodexAccountOfficialBadge account={account} grants={planOverview.accounts} memberIds={localAccessAccountIdSet} />
                  </button>
                )}
                {!isInLocalAccess && canAddToLocalAccess && (
                  <button
                    type="button"
                    className="group-account-badge codex-local-access-inline-add"
                    onClick={() => void handleAddLocalAccessAccount(account.id)}
                    disabled={addingLocalAccessAccountId !== null}
                    title={t("codex.localAccess.entryAction", "Thêm vào dịch vụ API")}
                  >
                    <Link2 size={11} />
                    {t("codex.localAccess.entryAction", "Thêm vào dịch vụ API")}
                    <CodexAccountOfficialBadge account={account} grants={planOverview.accounts} memberIds={localAccessAccountIdSet} />
                  </button>
                )}
                {!isApiKeyAccount && renderAccountNoteButton(account)}
                {resetCreditControls}
                <CodexAccountProxyButton account={account} />
              </div>
            )}
            <CodexAccountProxyCard account={account} placement="summary" />
            {renderResetCreditControls(account, 'expiry')}
            {!isApiKeyAccount && (
              <div className="account-sub-line">
                <span className="codex-login-subline" title={signInLine}>
                  {meta.signedInWithText} | {accountIdLabel}:{" "}
                  {maskAccountText(accountIdText)}
                </span>
              </div>
            )}
            {isApiKeyAccount && (
              <>
                <div className="account-sub-line">
                  {renderApiKeyRevealLine(account)}
                </div>
                {renderOAuthBindingLine(account)}
                <div className="account-sub-line codex-provider-inline-line">
                  <span
                    className="codex-login-subline codex-provider-inline-text"
                    title={apiProviderLine}
                  >
                    {apiProviderLine}
                  </span>
                  <button
                      type="button"
                      className="codex-provider-inline-switch"
                      onClick={() => openQuickSwitchProviderModal(account)}
                      title={t("codex.quickSwitch.action", "Chuyển nhanh nhà cung cấp")}
                    >
                      {t("codex.quickSwitch.inlineAction", "Chuyển")}
                    </button>
                </div>
                <div className="account-sub-line codex-provider-inline-line">
                  <span
                    className="codex-login-subline codex-provider-inline-text"
                    title={apiBaseUrlLine}
                  >
                    {apiBaseUrlLine}
                  </span>
                  {(isCockpitAccount || isSub2ApiUsageAccount || isTokenPlanUsageAccount || isOpenAIOfficialUsageAccount(account)) && (
                    <button
                      type="button"
                      className="codex-provider-inline-switch"
                      onClick={() => setApiKeyUsageDetailAccountId(account.id)}
                      title={t(
                        "codex.modelProviders.usage.detailTitle",
                        "Bảng dịch vụ",
                      )}
                    >
                      {t("common.detail", "Chi tiết")}
                    </button>
                  )}
                </div>
              </>
            )}
            {accountTags.length > 0 && (
              <div className="card-tags">
                {visibleTags.map((tag, idx) => (
                  <span key={`${account.id}-${tag}-${idx}`} className="tag-pill">
                    {tag}
                  </span>
                ))}
                {moreTagCount > 0 && (
                  <span className="tag-pill more">+{moreTagCount}</span>
                )}
              </div>
            )}
            {shouldRenderQuotaSection && (
              <div className="codex-quota-section">
                {showApiKeyUsagePanel ? (
                  renderApiKeyUsagePanel(account, apiKeyUsageProvider)
                ) : (
                  <>
                    {!isPendingOAuthAccount &&
                      hasQuotaError &&
                      renderQuotaErrorInline({
                        accountName: presentation.displayName,
                        displayText: accountIssueDisplayText,
                        rawMessage: accountIssueMeta.rawMessage,
                        isVerbose: accountIssueMeta.isVerbose,
                        detailSummary: isRefreshTokenNotice
                          ? accountIssueDisplayText
                          : undefined,
                        detailReauthorizeAccountId:
                          isRefreshTokenNotice || showReauthorizeAction
                            ? account.id
                            : undefined,
                        isRefreshNotice: isQuotaRefreshNotice,
                        showReauthorize: showReauthorizeAction,
                        onReauthorize: () =>
                          openCodexAddModal("tempLogin", account),
                      })}
                    {account.plan_type !== 'self_serve_business_usage_based' && <CodexQuotaMiniRows items={quotaItems} t={t} />}
                    <CodexTeamQuotaHistory account={account} />
                    {quotaItems.length === 0 && (
                      <div className="quota-empty">
                        {t("common.shared.quota.noData", "Không có dữ liệu hạn mức")}
                      </div>
                    )}
                    {isPendingOAuthAccount && (
                      <div className="codex-card-action-inline">
                        <button
                          className="btn btn-sm btn-outline"
                          onClick={() => openCodexAddModal("oauth", account)}
                          title={t("common.shared.addModal.oauth", "Ủy quyền OAuth")}
                        >
                          {t("common.shared.addModal.oauth", "Ủy quyền OAuth")}
                        </button>
                      </div>
                    )}
                  </>
                )}
              </div>
            )}
            {!isApiKeyAccount && (
              <div
                className={`codex-subscription-footer ${subscriptionInfo.tone}`}
                title={subscriptionInfo.titleText}
              >
                <div className="codex-subscription-footer-main">
                  <Calendar size={14} />
                  {isSubscriptionInfoMissing || isAccessTokenOnlySubscription ? (
                    <strong>{subscriptionInfo.valueText}</strong>
                  ) : (
                    <>
                      <span>{t("codex.subscription.label", "Hết hạn gói")}</span>
                      <strong>{subscriptionInfo.valueText}</strong>
                    </>
                  )}
                </div>
                {(subscriptionInfo.timestampMs != null ||
                  showSubscriptionRefreshAction) && (
                  <div className="codex-subscription-footer-side">
                    {subscriptionInfo.timestampMs != null && (
                      <span className="codex-subscription-footer-date">
                        {subscriptionInfo.detailText}
                      </span>
                    )}
                    {showSubscriptionRefreshAction && (
                      <button
                        type="button"
                        className="codex-subscription-refresh-btn"
                        onClick={() =>
                          void handleRefreshSubscriptionInfo(account.id)
                        }
                        disabled={isSubscriptionRefreshPending}
                        title={t("common.refresh", "Làm mới")}
                        aria-label={t("common.refresh", "Làm mới")}
                      >
                        {t("common.refresh", "Làm mới")}
                      </button>
                    )}
                  </div>
                )}
              </div>
            )}
            <div className="codex-card-bottom">
              <CodexAccountProxyCard account={account} placement="detailed" />
              <AccountLastUsed accountId={account.id} lastSwitchedAt={account.last_switched_at} createdAt={account.created_at} formatDate={formatDate} />
              <CodexSpeedControl scope="account" account={account} disabled={!!switching}
                onError={(text) => setMessage(text ? { text, tone: "error" } : null)} />
              {renderAccountRefreshFeedback(account.id)}
              <div className="card-footer">
                <div className="card-actions">
                  {!isApiKeyAccount && !isPendingOAuthAccount && account.email && (
                    <CodexChatGptProfileAction key={account.id} accountId={account.id} email={account.email} className="card-action-btn" />
                  )}
                  <button
                    className="card-action-btn"
                    onClick={() => void handleLaunchCodexCli(account)}
                    disabled={
                      cliLaunchingAccountId === account.id ||
                      Boolean(switchOrLaunchBlockedReason)
                    }
                    title={
                      switchOrLaunchBlockedReason ||
                      t("common.cliQuickLaunch", "Mở CLI")
                    }
                  >
                    {cliLaunchingAccountId === account.id ? (
                      <RefreshCw size={14} className="loading-spinner" />
                    ) : (
                      <Terminal size={14} />
                    )}
                  </button>
                  <button
                    className="card-action-btn"
                    onClick={() => openTagModal(account.id)}
                    title={t("accounts.editTags", "Chỉnh sửa thẻ")}
                  >
                    <Tag size={14} />
                  </button>
                  {!isApiKeyAccount && (
                    <button
                      className={`card-action-btn ${hasCodexAccountNoteDetails(account) ? "active" : ""}`}
                      onClick={() => openAccountNoteModal(account)}
                      title={
                        getCodexAccountNoteTitle(account, "") ||
                        t("codex.accountNote.emptyTitle", "Thêm ghi chú tài khoản")
                      }
                      aria-label={t("codex.accountNote.title", "Ghi chú tài khoản")}
                    >
                      <FileText size={14} />
                    </button>
                  )}
                  {isApiKeyAccount && (
                    <button
                      className="card-action-btn"
                      onClick={() => openApiKeyCredentialsModal(account)}
                      title={t("instances.actions.edit", "Chỉnh sửa")}
                    >
                      <Pencil size={14} />
                    </button>
                  )}
                  <button
                    className={`card-action-btn ${!isCurrent ? "success" : ""}`}
                    onClick={() => handleSwitch(account.id)}
                    disabled={!!switching || Boolean(switchOrLaunchBlockedReason)}
                    title={
                      switchOrLaunchBlockedReason || t("codex.switch", "Chuyển")
                    }
                  >
                    {switching === account.id ? (
                      <RefreshCw size={14} className="loading-spinner" />
                    ) : (
                      <Play size={14} />
                    )}
                  </button>
                  {!isPendingOAuthAccount &&
                    (!isApiKeyAccount ||
                      canRefreshApiKeyUsage(account, apiKeyUsageProvider)) && (
                      <button
                        className="card-action-btn"
                        onClick={() => void handleOverviewAccountRefresh(account, apiKeyUsageProvider)}
                        disabled={quotaRefreshPending}
                        title={t("common.shared.refreshQuota", "Làm mới hạn mức")}
                      >
                        <RotateCw
                          size={14}
                          className={quotaRefreshPending ? "loading-spinner" : ""}
                        />
                      </button>
                    )}
                  <button
                    className="card-action-btn export-btn"
                    onClick={() =>
                      handleExportByIds(
                        [account.id],
                        resolveSingleExportBaseName(account),
                      )
                    }
                    title={t("common.shared.export.title", "Xuất")}
                  >
                    <Upload size={14} />
                  </button>
                  <button
                    className="card-action-btn danger"
                    onClick={() => handleDelete(account.id)}
                    title={t("common.recycleBin.move")}
                  >
                    <Trash2 size={14} />
                  </button>
                </div>
              </div>
            </div>
          </div>
        );
      });
  
    const renderLocalAccessInlineCard = () => {
      if (!localAccessEntryVisible) {
        return null;
      }
  
      const isGridLocalAccessCard = overviewLayoutMode === "grid";
      const showLocalAccessDetails = isGridLocalAccessCard
        ? true
        : localAccessDetailsExpanded;
      const baseUrl = resolveLocalAccessBaseUrl();
      const apiKeyDisplay = !localAccessCollection
        ? CODEX_LOCAL_ACCESS_FALLBACK_API_KEY_MASK
        : localAccessKeyVisible
          ? localAccessCollection.apiKey
          : `${localAccessCollection.apiKey.slice(0, 10)}••••••••••••`;
      const localAccessOAuthBindingLabel = t(
        "codex.api.oauthBinding.label",
        "Liên kết OAuth",
      );
      const localAccessOAuthBindingValue = boundLocalAccessOAuthAccount
        ? maskAccountText(
            boundLocalAccessOAuthAccount.account_name ||
              boundLocalAccessOAuthAccount.email ||
              boundLocalAccessOAuthAccount.id,
          )
        : t("codex.api.oauthBinding.unbound", "Chưa liên kết");
      const localAccessOAuthBindingLine = `${localAccessOAuthBindingLabel}: ${localAccessOAuthBindingValue}`;
      const localAccessBoundOAuthNeedsReauth = Boolean(
        boundLocalAccessOAuthAccount?.requires_reauth,
      );
      const localAccessBoundOAuthIssueText =
        boundLocalAccessOAuthAccount?.reauth_reason?.trim() ||
        t(
          "codex.switchAuth.reauthorizeDescription",
          "Không thể làm mới thông tin đăng nhập và access_token không còn dùng được cho dịch vụ API. Hãy ủy quyền lại tài khoản để tiếp tục.",
        );
      const quotaReserveStatus = localAccessState?.quotaReserveStatus ?? null;
      const quotaReserveWarningLine =
        quotaReserveStatus?.warning &&
        quotaReserveStatus.effectiveWindow &&
        quotaReserveStatus.effectiveRemainingPercent != null &&
        quotaReserveStatus.effectiveReservePercent != null
          ? `${
              quotaReserveStatus.effectiveWindow === "weekly"
                ? t(
                    "codex.localAccess.oauthBinding.quotaReserveWeeklyLabel",
                    "Giữ lại theo tuần",
                  )
                : t(
                    "codex.localAccess.oauthBinding.quotaReserveHourlyLabel",
                    "Giữ lại 5 giờ",
                  )
            }: ${Number(quotaReserveStatus.effectiveRemainingPercent.toFixed(2))}% / ${quotaReserveStatus.effectiveReservePercent}%`
          : null;
      const quotaRuntimeLine = quotaReserveStatus ? [
        (localAccessCollection?.gatewayMode ?? "native") === "native"
          ? t("codex.localAccess.oauthBinding.quotaInFlight", { count: quotaReserveStatus.inFlight ?? 0 }) : null,
        quotaReserveStatus.strict
          ? `${t("codex.localAccess.oauthBinding.safetyMargin")} ${quotaReserveStatus.safetyMarginPercent} ${t("codex.localAccess.oauthBinding.safetyMarginUnit")}` : null,
        quotaReserveStatus.awaitingConfirmation
          ? t("codex.localAccess.oauthBinding.quotaWaiting")
          : !quotaReserveStatus.snapshotFresh
            ? t("codex.localAccess.oauthBinding.quotaStale")
            : quotaReserveStatus.blocked ? t("codex.localAccess.oauthBinding.quotaProtected") : null,
        quotaReserveStatus.snapshotUpdatedAt
          ? t("codex.localAccess.oauthBinding.quotaUpdated", { time: new Date(quotaReserveStatus.snapshotUpdatedAt * 1000).toLocaleTimeString(uiLocale()) }) : null,
      ].filter(Boolean).join(" · ") : null;
      const localAccessStatusTone = resolveCodexLocalAccessRuntimeStatus(
        localAccessCollection,
        localAccessState,
      );
      const localAccessStatusText = t(CODEX_LOCAL_ACCESS_STATUS_KEYS[localAccessStatusTone]);
      const isLocalAccessCurrent = localAccessLaunchCurrent;
      const localAccessMemberCountLabel = t("codex.localAccess.accountCount", {
        count: localAccessState?.memberCount ?? 0,
        defaultValue: "{{count}} tài khoản",
      });
      return (
        <div
          key="codex-local-access-card"
          className={`codex-account-card folder-inline-card codex-local-access-card codex-local-access-card--${overviewLayoutMode} ${
            isLocalAccessCurrent ? "current" : ""
          } ${showLocalAccessDetails ? "is-expanded" : "is-collapsed"}`}
        >
          <div className="folder-inline-header codex-local-access-header">
            {isGridLocalAccessCard ? (
              <>
                <div className="folder-inline-info">
                  <div className="codex-local-access-title-row">
                    <span className="codex-local-access-current-mode">
                      {t("codex.localAccess.title", "Dịch vụ API")}
                    </span>
                  </div>
                </div>
              </>
            ) : (
              <div
                className="codex-local-access-summary-trigger"
                role="button"
                tabIndex={0}
                onClick={() =>
                  setLocalAccessDetailsExpanded((current) => !current)
                }
                onKeyDown={(event) => {
                  if (event.key !== "Enter" && event.key !== " ") return;
                  event.preventDefault();
                  setLocalAccessDetailsExpanded((current) => !current);
                }}
                title={
                  showLocalAccessDetails
                    ? t("codex.localAccess.collapseDetails", "Thu gọn")
                    : t("codex.localAccess.expandDetails", "Mở chi tiết")
                }
              >
                <div className="folder-inline-info">
                  <div className="codex-local-access-title-row">
                    <span className="codex-local-access-current-mode">
                      {t("codex.localAccess.title", "Dịch vụ API")}
                    </span>
                    <span className="codex-local-access-summary-text">
                      {localAccessMemberCountLabel}
                    </span>
                  </div>
                </div>
              </div>
            )}
            <div className="codex-local-access-header-actions">
              <button
                type="button"
                className={`codex-local-access-instance-gateways${
                  instanceGatewaySummary.issues > 0 ? " has-issue" : ""
                }${instanceGatewaySummary.total === 0 ? " is-empty" : ""}`}
                onClick={openInstanceGateways}
                title={t("codex.instanceGateways.title", "Cổng instance")}
                aria-label={t("codex.instanceGateways.title", "Cổng instance")}
              >
                {instanceGatewaysLoading ? (
                  <RefreshCw size={12} className="loading-spinner" />
                ) : (
                  <Waypoints size={13} />
                )}
                <span>
                  {instanceGatewaySummary.total > 0
                    ? t("codex.instanceGateways.entryCount", {
                        count: instanceGatewaySummary.total,
                        defaultValue: "Cổng instance {{count}}",
                      })
                    : t("codex.instanceGateways.entry", "Cổng instance")}
                </span>
                {instanceGatewaySummary.issues > 0 && (
                  <span className="codex-local-access-instance-gateways-issue">
                    {t("codex.instanceGateways.issueCount", {
                      count: instanceGatewaySummary.issues,
                      defaultValue: "{{count}} bất thường",
                    })}
                  </span>
                )}
              </button>
              {isLocalAccessCurrent && (
                <span className="current-tag">{t("codex.current", "Hiện tại")}</span>
              )}
              <span
                className={`codex-local-access-status ${localAccessStatusTone}`}
              >
                {localAccessStatusText}
              </span>
              {!isGridLocalAccessCard && (
                <button
                  type="button"
                  className="folder-icon-btn codex-local-access-toggle-btn"
                  onClick={() =>
                    setLocalAccessDetailsExpanded((current) => !current)
                  }
                  title={
                    showLocalAccessDetails
                      ? t("codex.localAccess.collapseDetails", "Thu gọn")
                      : t("codex.localAccess.expandDetails", "Mở chi tiết")
                  }
                  aria-label={
                    showLocalAccessDetails
                      ? t("codex.localAccess.collapseDetails", "Thu gọn")
                      : t("codex.localAccess.expandDetails", "Mở chi tiết")
                  }
                >
                  <ChevronRight
                    size={16}
                    className={`codex-local-access-toggle-icon ${
                      showLocalAccessDetails ? "is-open" : ""
                    }`}
                  />
                </button>
              )}
              <button
                type="button"
                className="folder-icon-btn codex-local-access-close-btn"
                onClick={() => void handleHideLocalAccessEntry()}
                title={t(
                  "codex.localAccess.hideEntryAction",
                  "Ẩn mục Dịch vụ API",
                )}
                aria-label={t(
                  "codex.localAccess.hideEntryAction",
                  "Ẩn mục Dịch vụ API",
                )}
              >
                <X size={14} />
              </button>
            </div>
          </div>
          <div className="account-sub-line"><CodexAccountProxyButton account={apiServiceProxyAccount(t("codex.localAccess.title"))} /></div>
          <CodexAccountProxyCard account={apiServiceProxyAccount(t("codex.localAccess.title"))} placement="summary" />
          <CodexAccountProxyCard account={apiServiceProxyAccount(t("codex.localAccess.title"))} placement="detailed" />
          {showLocalAccessDetails && (
            <>
              <div className="codex-local-access-meta">
                <div className="codex-local-access-row">
                  <div className="codex-local-access-label codex-local-access-address-select">
                    <SingleSelectDropdown
                      value={selectedLocalAccessAddressKind}
                      options={localAccessAddressOptions}
                      onChange={handleLocalAccessAddressKindChange}
                      menuClassName="codex-local-access-address-menu"
                      menuWidth={92}
                      menuMaxHeight={120}
                      disabled={localAccessAddressOptions.length < 2}
                      ariaLabel={t("codex.localAccess.addressKind", "Loại địa chỉ")}
                    />
                  </div>
                  <code className="codex-local-access-code" title={baseUrl}>
                    {baseUrl || "-"}
                  </code>
                  <div className="codex-local-access-row-actions">
                    <button
                      type="button"
                      className="folder-icon-btn"
                      onClick={() =>
                        void handleCopyLocalAccessValue("baseUrl", baseUrl)
                      }
                      title={t("common.copy", "Sao chép")}
                      disabled={!baseUrl}
                    >
                      {localAccessCopiedField === "baseUrl" ? (
                        <Check size={14} />
                      ) : (
                        <Copy size={14} />
                      )}
                    </button>
                  </div>
                </div>
                <div className="codex-local-access-row">
                  <span className="codex-local-access-label">
                    {t("codex.localAccess.apiKey", "Khóa")}
                  </span>
                  <code
                    className="codex-local-access-code"
                    title={localAccessKeyVisible ? localAccessCollection?.apiKey : undefined}
                  >
                    {apiKeyDisplay}
                  </code>
                  <div className="codex-local-access-row-actions">
                    <button
                      type="button"
                      className="folder-icon-btn"
                      onClick={() =>
                        setLocalAccessKeyVisible((current) => !current)
                      }
                      title={
                        localAccessKeyVisible
                          ? t("codex.localAccess.hideKey", "Ẩn khóa")
                          : t("codex.localAccess.showKey", "Hiện khóa")
                      }
                      disabled={!localAccessCollection}
                    >
                      {localAccessKeyVisible ? (
                        <EyeOff size={14} />
                      ) : (
                        <Eye size={14} />
                      )}
                    </button>
                    <button
                      type="button"
                      className="folder-icon-btn"
                      onClick={() =>
                        void handleCopyLocalAccessValue(
                          "apiKey",
                          localAccessCollection?.apiKey || "",
                        )
                      }
                      title={t("common.copy", "Sao chép")}
                      disabled={!localAccessCollection}
                    >
                      {localAccessCopiedField === "apiKey" ? (
                        <Check size={14} />
                      ) : (
                        <Copy size={14} />
                      )}
                    </button>
                  </div>
                </div>
                <div className="account-sub-line codex-provider-inline-line codex-oauth-binding-line codex-local-access-oauth-line">
                  <span
                    className="codex-login-subline codex-provider-inline-text"
                    title={localAccessOAuthBindingLine}
                  >
                    {localAccessOAuthBindingLine}
                  </span>
                  {localAccessBoundOAuthNeedsReauth && (
                    <span
                      className="codex-status-pill quota-error"
                      title={localAccessBoundOAuthIssueText}
                    >
                      <CircleAlert size={12} />
                      {t("codex.authError.badge", "Lỗi ủy quyền")}
                    </span>
                  )}
                  {localAccessBoundOAuthNeedsReauth &&
                    boundLocalAccessOAuthAccount && (
                      <button
                        type="button"
                        className="codex-provider-inline-switch codex-oauth-binding-action"
                        onClick={() =>
                          openCodexAddModal(
                            "oauth",
                            boundLocalAccessOAuthAccount,
                          )
                        }
                        title={t("common.reauthorize", "Ủy quyền lại")}
                        disabled={localAccessBusy}
                      >
                        <RefreshCw size={11} />
                        {t("common.reauthorize", "Ủy quyền lại")}
                      </button>
                    )}
                  <button
                    type="button"
                    className="codex-provider-inline-switch codex-oauth-binding-action"
                    onClick={() => openLocalAccessOAuthBindingModal()}
                    title={t("codex.api.oauthBinding.action", "Liên kết OAuth")}
                    disabled={localAccessBusy}
                  >
                    <Link2 size={11} />
                    {t("codex.api.oauthBinding.actionShort", "Liên kết")}
                  </button>
                </div>
                {quotaRuntimeLine && <div className="codex-local-access-quota-runtime">{quotaRuntimeLine}</div>}
                {quotaReserveWarningLine && (
                  <div
                    className={`codex-local-access-quota-reserve-warning ${
                      quotaReserveStatus?.blocked ? "is-blocked" : "is-near"
                    }`}
                    title={t(
                      "codex.localAccess.oauthBinding.quotaReserveDesc",
                      "Dịch vụ API chỉ dùng tài khoản OAuth này khi hạn mức còn lại của 5 giờ và tuần đều cao hơn mức giữ lại.",
                    )}
                  >
                    <CircleAlert size={13} />
                    <span>{quotaReserveWarningLine}</span>
                  </div>
                )}
              </div>
  
              {localAccessQuotaPreviewItems.length > 0 && (
                <div
                  className="codex-local-access-pool-row"
                  aria-label={localAccessQuotaPoolLabels.title}
                >
                  {localAccessQuotaPreviewItems.map((item) => (
                    <div key={item.key} className="codex-local-access-pool-pill">
                      <strong>
                        {formatCodexQuotaPoolPlanLabel(item, t('chatgptPlan.officialFlow.badge'), { pending: t('chatgptPlan.officialFlow.bindingChecking'), invalid: t('chatgptPlan.officialFlow.bindingInvalid') })} ({item.count})
                      </strong>
                      {item.windows.map((window) => (
                        <span key={window.key}>
                          {formatCodexQuotaPoolWindowLabel(
                            window.label,
                            localAccessQuotaPoolLabels.weekly,
                          )}{" "}
                          {formatCodexQuotaPoolPercent(window.percentage)}
                        </span>
                      ))}
                    </div>
                  ))}
                  {localAccessQuotaHiddenCount > 0 && (
                    <button
                      type="button"
                      className="codex-local-access-pool-more"
                      onClick={() => setShowLocalAccessQuotaStatsModal(true)}
                      title={t(
                        "codex.localAccess.quotaPool.viewFull",
                        "Xem thống kê đầy đủ",
                      )}
                      aria-label={t(
                        "codex.localAccess.quotaPool.viewFull",
                        "Xem thống kê đầy đủ",
                      )}
                    >
                      +{localAccessQuotaHiddenCount}
                    </button>
                  )}
                </div>
              )}
  
              {localAccessCollection && localAccessAccountPoolHealthSummary.total === 0 && (
                <CodexServiceEmptyMembers onManage={openLocalAccessMemberPicker} disabled={localAccessBusy} />
              )}
              {localAccessAccountPoolHealthSummary.total > 0 && (
                <button
                  type="button"
                  className={`codex-local-access-health-summary${
                    localAccessAccountPoolHealthHasIssue ? " has-issue" : ""
                  }`}
                  title={t("codex.localAccess.accountPoolHealth.detail", {
                    available: localAccessAccountPoolHealthSummary.available,
                    total: localAccessAccountPoolHealthSummary.total,
                    abnormal: localAccessAccountPoolHealthSummary.abnormal,
                    cooldown: localAccessAccountPoolHealthSummary.cooldown,
                    missing: localAccessAccountPoolHealthSummary.missing,
                    authError: localAccessAccountPoolHealthSummary.authError,
                    quotaLimited:
                      localAccessAccountPoolHealthSummary.quotaLimited,
                    defaultValue:
                      "OK {{available}}/{{total}}, lỗi {{abnormal}}, chờ {{cooldown}}, thiếu {{missing}}, auth {{authError}}, hạn mức {{quotaLimited}}",
                  })}
                  onClick={() => setShowLocalAccessHealthModal(true)}
                  aria-label={t(
                    "codex.localAccess.accountPoolHealth.openDetails",
                    "Xem lỗi tài khoản",
                  )}
                >
                  <span className="codex-local-access-health-summary-title">
                    {t("codex.localAccess.accountPoolHealth.title", "Trạng thái tài khoản")}
                  </span>
                  <span className="codex-local-access-health-summary-value">
                    {localAccessAccountPoolHealthSummary.available ===
                    localAccessAccountPoolHealthSummary.total &&
                    localAccessAccountPoolHealthSummary.abnormal === 0 &&
                    localAccessAccountPoolHealthSummary.cooldown === 0
                      ? t("codex.localAccess.accountPoolHealth.allAvailable", {
                          count: localAccessAccountPoolHealthSummary.total,
                          defaultValue: "Tất cả OK {{count}}",
                        })
                      : t("codex.localAccess.accountPoolHealth.availableRatio", {
                          available:
                            localAccessAccountPoolHealthSummary.available,
                          total: localAccessAccountPoolHealthSummary.total,
                          defaultValue: "Tốt {{available}}/{{total}}",
                        })}
                  </span>
                  {(localAccessAccountPoolHealthSummary.abnormal > 0 ||
                    localAccessAccountPoolHealthSummary.cooldown > 0) && (
                    <span className="codex-local-access-health-summary-value">
                      {t("codex.localAccess.accountPoolHealth.issueSummary", {
                        abnormal: localAccessAccountPoolHealthSummary.abnormal,
                        cooldown: localAccessAccountPoolHealthSummary.cooldown,
                        defaultValue: "Lỗi {{abnormal}} · Chờ {{cooldown}}",
                      })}
                    </span>
                  )}
                  {Boolean(localAccessCollection?.pausedAccountIds?.length) && (
                    <span className="codex-local-access-health-summary-value">
                      {t('codex.localAccess.accountPoolHealth.paused')} {new Set(
                        localAccessCollection?.pausedAccountIds?.map((id) =>
                          localAccessState?.serviceMembers?.find((member) => member.accountId === id)?.sourceAccountId
                            ?? localAccessCollection.officialAccountSourceIds?.[id] ?? id),
                      ).size}
                    </span>
                  )}
                </button>
              )}
  
              {localAccessState?.lastError && (
                <div className="quota-error-inline">
                  <CircleAlert size={14} />
                  <span
                    className="quota-error-inline-text"
                    title={summarizeCodexQuotaErrorMessage(
                      localAccessState.lastError,
                    )}
                  >
                    {summarizeCodexQuotaErrorMessage(localAccessState.lastError)}
                  </span>
                  {isVerboseCodexQuotaErrorMessage(
                    localAccessState.lastError,
                  ) && (
                    <button
                      type="button"
                      className="btn btn-sm btn-outline quota-error-action"
                      onClick={() =>
                        openQuotaErrorDetail(
                          t("codex.localAccess.title", "Dịch vụ API"),
                          localAccessState.lastError ?? "",
                        )
                      }
                      title={t("codex.quotaError.viewDetails", "Chi tiết")}
                    >
                      {t("codex.quotaError.viewDetails", "Chi tiết")}
                    </button>
                  )}
                  <button
                    type="button"
                    className="folder-icon-btn codex-local-access-error-action"
                    onClick={openLocalAccessPortRecovery}
                    title={t("codex.localAccess.portRecoveryTitle")}
                    aria-label={t("codex.localAccess.portRecoveryTitle")}
                    disabled={localAccessBusy || !localAccessCollection}
                  >
                    {localAccessPortKilling ? (
                      <RefreshCw size={14} className="loading-spinner" />
                    ) : (
                      <Wrench size={14} />
                    )}
                  </button>
                </div>
              )}
  
              <div className="codex-card-bottom codex-local-access-card-bottom">
                <span className="card-date">
                  {t("codex.localAccess.footerHint", {
                    scope: localAccessScopeLabel,
                    defaultValue: "Phạm vi truy cập: {{scope}}",
                  })}
                </span>
                <CodexSpeedControl scope="api" disabled={localAccessBusy || localAccessStarting}
                  onError={(text) => setMessage(text ? { text, tone: "error" } : null)} />
                <div
                  className={`card-footer codex-local-access-footer ${
                    importApiServiceGuideCount !== null &&
                    !batchImportOpen &&
                    !externalImportProgress.visible
                      ? "has-import-guide"
                      : ""
                  }`}
                >
                  <div className="card-actions">
                    <button
                      className="card-action-btn"
                      onClick={openLocalAccessMemberPicker}
                      title={t("common.shared.addAccount", "Thêm tài khoản")}
                      disabled={localAccessBusy}
                    >
                      <FolderPlus size={14} />
                    </button>
                    <button
                      className="card-action-btn"
                      onClick={() => void handleLaunchLocalAccessCli()}
                      title={t("common.cliQuickLaunch", "Mở CLI")}
                      disabled={
                        localAccessBusy ||
                        !localAccessCollection ||
                        cliLaunchingAccountId === CODEX_API_SERVICE_BIND_ID
                      }
                    >
                      {cliLaunchingAccountId === CODEX_API_SERVICE_BIND_ID ? (
                        <RefreshCw size={14} className="loading-spinner" />
                      ) : (
                        <Terminal size={14} />
                      )}
                    </button>
                    <button
                      className="card-action-btn"
                      onClick={openLocalAccessPanel}
                      title={t("codex.localAccess.dashboardAction", "Bảng dịch vụ")}
                      disabled={localAccessBusy}
                    >
                      <Database size={14} />
                    </button>
                    <button
                      className="card-action-btn"
                      onClick={openCodexApiServicePage}
                      title={t("codex.apiService.openPage", "Mở dịch vụ API")}
                      disabled={localAccessBusy}
                    >
                      <ExternalLink size={14} />
                    </button>
                    <button
                      className="card-action-btn"
                      onClick={() => void handleQuickRefreshLocalAccessQuota()}
                      title={t("common.shared.refreshQuota", "Làm mới hạn mức")}
                      disabled={localAccessBusy || !localAccessCollection}
                    >
                      <RotateCw
                        size={14}
                        className={localAccessRefreshing ? "loading-spinner" : ""}
                      />
                    </button>
                    <div className="codex-import-api-service-guide-anchor">
                      {importApiServiceGuideCount !== null &&
                        !batchImportOpen &&
                        !externalImportProgress.visible && (
                          <div
                            className="codex-local-access-gateway-guide codex-import-api-service-anchor-guide"
                            role="dialog"
                            aria-label={t(
                              "codex.importApiService.guideTitle",
                              "Đã thêm tài khoản vào dịch vụ API",
                            )}
                            onClick={(event) => event.stopPropagation()}
                          >
                            <button
                              type="button"
                              className="codex-local-access-gateway-guide-close"
                              onClick={() => setImportApiServiceGuideCount(null)}
                              aria-label={t("common.close", "Đóng")}
                            >
                              <X size={12} />
                            </button>
                            <div className="codex-local-access-gateway-guide-title">
                              {t(
                                "codex.importApiService.guideTitle",
                                "Đã thêm tài khoản vào dịch vụ API",
                              )}
                            </div>
                            <p>
                              {t(
                                "codex.importApiService.guideDescription",
                                "Đã thêm {{count}} tài khoản vào dịch vụ API. Chọn “Khởi động dịch vụ API” để chuyển đổi và sử dụng.",
                              ).replace(
                                "{{count}}",
                                String(importApiServiceGuideCount),
                              )}
                            </p>
                            <button
                              type="button"
                              className="codex-local-access-gateway-guide-action"
                              onClick={() => setImportApiServiceGuideCount(null)}
                            >
                              {t("codex.importApiService.later", "Để sau")}
                            </button>
                          </div>
                        )}
                      <button
                        className="card-action-btn success"
                        onClick={() => {
                          setImportApiServiceGuideCount(null);
                          restoreLaunchPreviewInstanceId(
                            CODEX_LAUNCH_PREVIEW_API_SERVICE_CARD_KEY,
                          );
                          setLocalAccessLaunchPreviewOpen(true);
                        }}
                        title={t(
                          "codex.localAccess.activateAction",
                          "Khởi động dịch vụ API",
                        )}
                        disabled={localAccessBusy || !localAccessCollection}
                      >
                        {localAccessStarting ? (
                          <RefreshCw size={14} className="loading-spinner" />
                        ) : (
                          <Play size={14} />
                        )}
                      </button>
                    </div>
                    <button
                      className={`card-action-btn ${localAccessCollection?.enabled ? "" : "success"}`}
                      onClick={() => void handleQuickToggleLocalAccessEnabled()}
                      title={
                        localAccessCollection?.enabled
                          ? t("codex.localAccess.disableService", "Tắt dịch vụ")
                          : t("codex.localAccess.enableService", "Bật dịch vụ")
                      }
                      disabled={localAccessBusy || !localAccessCollection}
                    >
                      <Power size={14} />
                    </button>
                  </div>
                </div>
              </div>
            </>
          )}
        </div>
      );
    };
  
    const renderInlineFolderCards = () => {
      const cards: ReactElement[] = [];
      const localAccessCard = renderLocalAccessInlineCard();
      if (localAccessCard) {
        cards.push(localAccessCard);
      }
      return cards.length > 0 ? cards : null;
    };
  
    const renderTableRows = (items: typeof filteredAccounts, groupKey?: string) =>
      items.map((account) => {
        const presentation = resolvePresentation(account);
        const meta = resolveAccountMeta(account);
        const isCurrent = overviewCurrentAccountId === account.id;
        const isApiKeyAccount = isCodexApiKeyAccount(account);
        const isCockpitAccount = isApiKeyAccount && Boolean(apiKeyUsageMap[account.id]?.summary?.cockpit);
        const serverRevokedReauth = isCodexServerRevokedReauth(account);
        const refreshTokenReusedState = isCodexRefreshTokenReusedAccount(account);
        const switchOrLaunchBlockedReason =
          getCodexSwitchOrLaunchBlockedReason(account);
        const isPendingOAuthAccount = isPendingOAuthCodexAccount(account);
        const isChatCompletionsApiKey =
          isCodexChatCompletionsApiKeyAccount(account);
        const isEditingApiKeyName =
          isApiKeyAccount && editingApiKeyNameId === account.id;
        const isSavingApiKeyName = savingApiKeyNameId === account.id;
        const planClass = presentation.planClass || "unknown";
        const quotaItems = applyWindowStatsToQuotaItems(
          account,
          resolveVisibleQuotaItems(presentation, isApiKeyAccount),
        );
        const reauthErrorMeta = resolveQuotaErrorMeta(
          !refreshTokenReusedState && account.requires_reauth && account.reauth_reason
            ? {
                message: account.reauth_reason,
                timestamp: account.token_updated_at || account.last_used,
              }
            : undefined,
        );
        const quotaErrorMeta = resolveQuotaErrorMeta(
          refreshTokenReusedState ? undefined : account.quota_error,
        );
        const accountIssueMeta = reauthErrorMeta.rawMessage
          ? reauthErrorMeta
          : quotaErrorMeta;
        const hasQuotaError = Boolean(accountIssueMeta.rawMessage);
        const isRefreshTokenNotice = isCodexRefreshTokenNoticeOnly(account);
        const isClientReauthNotice =
          !serverRevokedReauth &&
          !refreshTokenReusedState &&
          isCodexApiUsableReauthNotice(account);
        const isQuotaRefreshNotice =
          isClientReauthNotice ||
          (!reauthErrorMeta.rawMessage &&
            quotaErrorMeta.isRefreshRequestFailure &&
            !quotaErrorMeta.statusCode &&
            !quotaErrorMeta.errorCode);
        const accountIssueDisplayText = isRefreshTokenNotice
          ? t(
              "codex.quotaError.authRefreshDeferred",
              "refresh_token đã mất hiệu lực. access_token hiện tại vẫn dùng được cho dịch vụ API nhưng không thể chuyển ứng dụng chính thức. Hãy cấp quyền lại trước khi chuyển.",
            )
          : accountIssueMeta.displayText;
        const accountIssueBadge = isRefreshTokenNotice
          ? t("codex.authError.badge", "Lỗi ủy quyền")
          : isQuotaRefreshNotice
            ? t("codex.quotaError.refreshFailedBadge", "Làm mới thất bại")
            : reauthErrorMeta.rawMessage
              ? t("codex.authError.badge", "Lỗi ủy quyền")
              : accountIssueMeta.statusCode ||
                t("codex.quotaError.badge", "Lỗi quota");
        const showReauthorizeAction =
          !isApiKeyAccount &&
          !isRefreshTokenNotice &&
          (isPendingOAuthAccount ||
            isCodexAccountReauthRequired(account) ||
            (hasQuotaError && shouldOfferReauthorizeAction(accountIssueMeta)));
        const accountIdText =
          meta.chatgptAccountId &&
          meta.chatgptAccountId !== t("common.none", "Không có")
            ? meta.chatgptAccountId
            : meta.userId;
        const signInLine = `${meta.signedInWithText} | ${accountIdLabel}: ${accountIdText}`;
        const apiProviderName = resolveApiProviderDisplayName(account);
        const apiProviderLine = `${t("codex.api.provider.label", "Nhà cung cấp")}: ${apiProviderName}`;
        const apiBaseUrlText = resolveAccountUsageBaseUrl(account) || "-";
        const apiBaseUrlLine = `${t("codex.api.baseUrl", "Base URL")}: ${apiBaseUrlText}`;
        const apiKeyUsageProvider = resolveUsageProviderForApiKeyAccount(account);
        const apiKeyUsageMode = resolveApiKeyUsageMode(
          apiKeyUsageMap[account.id]?.summary,
        );
        const showApiKeyUsagePanel = isCockpitAccount || (isApiKeyAccount && !hideRelayQuota) || shouldShowCodexApiKeyUsagePanel(
          account,
          hideRelayQuota,
        );
        const isSub2ApiUsageAccount =
          showApiKeyUsagePanel &&
          (apiKeyUsageMode === "sub2api" ||
            apiKeyUsageProvider?.integrationType === "sub2api");
        const isTokenPlanUsageAccount =
          showApiKeyUsagePanel && apiKeyUsageMode === "token_plan";
        const isQuotaAwareApiKeyAccount =
          showApiKeyUsagePanel &&
          (apiKeyUsageMode !== null ||
            isDeepSeekAccount(account) ||
            apiKeyUsageProvider?.integrationType === "new_api" ||
            apiKeyUsageProvider?.integrationType === "sub2api");
        const officialApi = isCodexOfficialApiAccount(account);
        const displayPlanClass = isCockpitAccount ? "codex-cockpit" : officialApi ? planClass : isQuotaAwareApiKeyAccount
          ? "new-api-exclusive"
          : planClass;
        const displayPlanLabel = isCockpitAccount ? "Cockpit" : presentation.planLabel;
        const isInLocalAccess = chatGptPlanSourceMemberIds(account.id, planOverview.accounts, localAccessAccountIdSet, accounts).length > 0;
        const subscriptionInfo = resolveSubscriptionPresentation(account);
        const showSubscriptionRefreshAction =
          !isApiKeyAccount &&
          !isPendingOAuthAccount &&
          subscriptionInfo.bucket !== "access_token_only";
        const isSubscriptionRefreshPending =
          refreshingSubscriptionAccountId === account.id ||
          accountRefreshStates.get(account.id) === "pending" ||
          refreshing === account.id;
        const quotaRefreshPending = isQuotaRefreshPending(account, apiKeyUsageProvider);
        const resetCreditControls = renderResetCreditControls(account);
        return (
          <tr
            key={groupKey ? `${groupKey}-${account.id}` : account.id}
            className={`${isCurrent ? "current" : ""} ${isPendingOAuthAccount ? "pending-auth" : ""} ${isQuotaAwareApiKeyAccount ? "api-key-usage-account" : ""}`}
          >
            <td>
              <input
                type="checkbox"
                checked={selected.has(account.id)}
                onChange={() => handleToggleOverviewAccount(account.id)}
              />
            </td>
            <td>
              <div className="account-cell">
                <div className="account-main-line">
                  {isEditingApiKeyName ? (
                    <input
                      className="account-email-text inline-name-editor"
                      value={editingApiKeyNameValue}
                      onChange={(event) =>
                        setEditingApiKeyNameValue(event.target.value)
                      }
                      onBlur={() => void handleSubmitInlineRename(account)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") {
                          event.preventDefault();
                          void handleSubmitInlineRename(account);
                        } else if (event.key === "Escape") {
                          event.preventDefault();
                          inlineRenameDiscardRef.current = true;
                          clearInlineRename();
                        }
                      }}
                      disabled={isSavingApiKeyName}
                      autoFocus
                    />
                  ) : (
                    <span
                      className={`account-email-text ${isApiKeyAccount ? "editable" : ""}`}
                      title={maskAccountText(presentation.displayName)}
                      onDoubleClick={() => handleAccountNameDoubleClick(account)}
                    >
                      {maskAccountText(presentation.displayName)}
                    </span>
                  )}
                  {isCurrent && (
                    <span className="mini-tag current">
                      {t("codex.current", "Hiện tại")}
                    </span>
                  )}
                </div>
                {renderAccountRefreshFeedback(account.id)}
                {(meta.accountContextText ||
                  isInLocalAccess ||
                  (!isApiKeyAccount && hasCodexAccountNoteDetails(account)) ||
                  resetCreditControls || canUseCodexAccountProxy(account) || isApiKeyAccount) && (
                  <div className="account-sub-line codex-account-meta-inline">
                    {meta.accountContextText && (
                      <span
                        className="codex-login-subline"
                        title={meta.accountContextText}
                      >
                        {t("codex.workspaceName", "Không gian: {{name}}", { name: meta.accountContextText })}
                      </span>
                    )}
                    {isInLocalAccess && (
                      <button
                        type="button"
                        className="group-account-badge codex-local-access-inline-remove"
                        onClick={(event) => {
                          event.stopPropagation();
                          void handleRemoveLocalAccessAccount(account.id);
                        }}
                        disabled={addingLocalAccessAccountId !== null}
                        title={t(
                          "codex.localAccess.removeAction",
                          "Xóa khỏi API",
                        )}
                        aria-label={t(
                          "codex.localAccess.removeAction",
                          "Xóa khỏi API",
                        )}
                      >
                        {addingLocalAccessAccountId === account.id ? (
                          <RefreshCw size={11} className="loading-spinner" />
                        ) : (
                          <Link2 size={11} />
                        )}
                        {t("codex.localAccess.removeAction", "Xóa khỏi API")}
                    <CodexAccountOfficialBadge account={account} grants={planOverview.accounts} memberIds={localAccessAccountIdSet} />
                      </button>
                    )}
                    {!isInLocalAccess && <CodexAccountOfficialBadge account={account} grants={planOverview.accounts} memberIds={localAccessAccountIdSet} />}
                    {!isApiKeyAccount && renderAccountNoteButton(account)}
                    {resetCreditControls}
                    <CodexAccountProxyButton account={account} />
                    <CodexSpeedControl scope="account" account={account} compact disabled={!!switching}
                      onError={(text) => setMessage(text ? { text, tone: "error" } : null)} />
                  </div>
                )}
                {renderResetCreditControls(account, 'expiry')}
                {!isApiKeyAccount && (
                  <div className="account-sub-line codex-account-meta-inline">
                    <span className="codex-login-subline" title={signInLine}>
                      {meta.signedInWithText} | {accountIdLabel}:{" "}
                      {maskAccountText(accountIdText)}
                    </span>
                  </div>
                )}
                {isApiKeyAccount && (
                  <>
                    <div className="account-sub-line codex-account-meta-inline">
                      {renderApiKeyRevealLine(account)}
                    </div>
                    {renderOAuthBindingLine(account)}
                    <div className="account-sub-line codex-account-meta-inline codex-provider-inline-line">
                      <span
                        className="codex-login-subline codex-provider-inline-text"
                        title={apiProviderLine}
                      >
                        {apiProviderLine}
                      </span>
                      <button
                          type="button"
                          className="codex-provider-inline-switch"
                          onClick={() => openQuickSwitchProviderModal(account)}
                          title={t("codex.quickSwitch.action", "Chuyển nhanh nhà cung cấp")}
                        >
                          {t("codex.quickSwitch.inlineAction", "Chuyển")}
                        </button>
                    </div>
                    <div className="account-sub-line codex-account-meta-inline codex-provider-inline-line">
                      <span
                        className="codex-login-subline codex-provider-inline-text"
                        title={apiBaseUrlLine}
                      >
                        {apiBaseUrlLine}
                      </span>
                      {(isCockpitAccount || isSub2ApiUsageAccount || isTokenPlanUsageAccount || isOpenAIOfficialUsageAccount(account)) && (
                        <button
                          type="button"
                          className="codex-provider-inline-switch"
                          onClick={() =>
                            setApiKeyUsageDetailAccountId(account.id)
                          }
                          title={t(
                            "codex.modelProviders.usage.detailTitle",
                            "Bảng dịch vụ",
                          )}
                        >
                          {t("common.detail", "Chi tiết")}
                        </button>
                      )}
                    </div>
                  </>
                )}
                {hasQuotaError && (
                  <div className="account-sub-line">
                    <span
                      className={`codex-status-pill ${isQuotaRefreshNotice ? "quota-refresh" : "quota-error"}`}
                      title={accountIssueDisplayText}
                    >
                      {isQuotaRefreshNotice ? (
                        <Info size={12} />
                      ) : (
                        <CircleAlert size={12} />
                      )}
                      {accountIssueBadge}
                    </span>
                  </div>
                )}
              </div>
            </td>
            <td>
              <span className={`tier-badge ${displayPlanClass}`}
                title={officialApi ? t("codex.officialApi.hint") : undefined}>
                {displayPlanLabel}
              </span>
            </td>
            <td>
              {isApiKeyAccount ? (
                <span className="codex-subscription-table-empty">-</span>
              ) : (
                <div
                  className="codex-subscription-table-cell"
                  title={subscriptionInfo.titleText}
                >
                  <div className="codex-subscription-table-head">
                    <span
                      className={`codex-subscription-badge ${subscriptionInfo.tone}`}
                    >
                      {subscriptionInfo.valueText}
                    </span>
                    {showSubscriptionRefreshAction && (
                      <button
                        type="button"
                        className="codex-subscription-refresh-btn"
                        onClick={() =>
                          void handleRefreshSubscriptionInfo(account.id)
                        }
                        disabled={isSubscriptionRefreshPending}
                        title={t("common.refresh", "Làm mới")}
                        aria-label={t("common.refresh", "Làm mới")}
                      >
                        {t("common.refresh", "Làm mới")}
                      </button>
                    )}
                  </div>
                  {subscriptionInfo.timestampMs != null && (
                    <span className="codex-subscription-date">
                      {subscriptionInfo.detailText}
                    </span>
                  )}
                </div>
              )}
            </td>
            <td>
              {showApiKeyUsagePanel ? (
                renderApiKeyUsagePanel(account, apiKeyUsageProvider, "table")
              ) : isChatCompletionsApiKey || (isApiKeyAccount && hideRelayQuota) ? (
                <span className="codex-subscription-table-empty">-</span>
              ) : (
                <>
                  <div className="quota-grid">
                    {account.plan_type !== 'self_serve_business_usage_based' && <CodexQuotaMiniRows items={quotaItems} t={t} />}
                    <CodexTeamQuotaHistory account={account} />
                    {quotaItems.length === 0 && (
                      <span style={{ color: "var(--text-muted)", fontSize: 13 }}>
                        {t("common.shared.quota.noData", "Không có dữ liệu hạn mức")}
                      </span>
                    )}
                  </div>
                  {!isPendingOAuthAccount &&
                    hasQuotaError &&
                    renderQuotaErrorInline({
                      accountName: presentation.displayName,
                      displayText: accountIssueDisplayText,
                      rawMessage: accountIssueMeta.rawMessage,
                      isVerbose: accountIssueMeta.isVerbose,
                      detailSummary: isRefreshTokenNotice
                        ? accountIssueDisplayText
                        : undefined,
                      detailReauthorizeAccountId:
                        isRefreshTokenNotice || showReauthorizeAction
                          ? account.id
                          : undefined,
                      isRefreshNotice: isQuotaRefreshNotice,
                      showReauthorize: showReauthorizeAction,
                      onReauthorize: () =>
                        openCodexAddModal("tempLogin", account),
                      table: true,
                    })}
                  {isPendingOAuthAccount && (
                    <div className="quota-error-inline table quota-refresh-notice">
                      <Info size={12} />
                      <span>
                        {t("common.shared.quota.noData", "Không có dữ liệu hạn mức")}
                      </span>
                      <button
                        className="btn btn-sm btn-outline"
                        onClick={() => openCodexAddModal("oauth", account)}
                        title={t("common.shared.addModal.oauth", "Ủy quyền OAuth")}
                      >
                        {t("common.shared.addModal.oauth", "Ủy quyền OAuth")}
                      </button>
                    </div>
                  )}
                </>
              )}
            </td>
            <td className="sticky-action-cell table-action-cell">
              <div className="action-buttons">
                {!isApiKeyAccount && !isPendingOAuthAccount && account.email && (
                  <CodexChatGptProfileAction key={account.id} accountId={account.id} email={account.email} className="action-btn" />
                )}
                <button
                  className="action-btn"
                  onClick={() => void handleLaunchCodexCli(account)}
                  disabled={
                    cliLaunchingAccountId === account.id ||
                    Boolean(switchOrLaunchBlockedReason)
                  }
                  title={
                    switchOrLaunchBlockedReason ||
                    t("common.cliQuickLaunch", "Mở CLI")
                  }
                >
                  {cliLaunchingAccountId === account.id ? (
                    <RefreshCw size={14} className="loading-spinner" />
                  ) : (
                    <Terminal size={14} />
                  )}
                </button>
                {renderAddLocalAccessAccountButton(account, "action-btn")}
                <button
                  className="action-btn"
                  onClick={() => openTagModal(account.id)}
                  title={t("accounts.editTags", "Chỉnh sửa thẻ")}
                >
                  <Tag size={14} />
                </button>
                {!isApiKeyAccount && (
                  <button
                    className={`action-btn ${hasCodexAccountNoteDetails(account) ? "active" : ""}`}
                    onClick={() => openAccountNoteModal(account)}
                    title={
                      getCodexAccountNoteTitle(account, "") ||
                      t("codex.accountNote.emptyTitle", "Thêm ghi chú tài khoản")
                    }
                    aria-label={t("codex.accountNote.title", "Ghi chú tài khoản")}
                  >
                    <FileText size={14} />
                  </button>
                )}
                {isApiKeyAccount && (
                  <button
                    className="action-btn"
                    onClick={() => openApiKeyCredentialsModal(account)}
                    title={t("instances.actions.edit", "Chỉnh sửa")}
                  >
                    <Pencil size={14} />
                  </button>
                )}
                <button
                  className={`action-btn ${!isCurrent ? "success" : ""}`}
                  onClick={() => handleSwitch(account.id)}
                  disabled={!!switching || Boolean(switchOrLaunchBlockedReason)}
                  title={switchOrLaunchBlockedReason || t("codex.switch", "Chuyển")}
                >
                  {switching === account.id ? (
                    <RefreshCw size={14} className="loading-spinner" />
                  ) : (
                    <Play size={14} />
                  )}
                </button>
                {!isPendingOAuthAccount &&
                  (!isApiKeyAccount ||
                    canRefreshApiKeyUsage(account, apiKeyUsageProvider)) && (
                    <button
                      className="action-btn"
                      onClick={() => void handleOverviewAccountRefresh(account, apiKeyUsageProvider)}
                      disabled={quotaRefreshPending}
                      title={t("common.shared.refreshQuota", "Làm mới hạn mức")}
                    >
                      <RotateCw
                        size={14}
                        className={quotaRefreshPending ? "loading-spinner" : ""}
                      />
                    </button>
                  )}
                <button
                  className="action-btn"
                  onClick={() =>
                    handleExportByIds(
                      [account.id],
                      resolveSingleExportBaseName(account),
                    )
                  }
                  title={t("common.shared.export.title", "Xuất")}
                >
                  <Upload size={14} />
                </button>
                <button
                  className="action-btn danger"
                  onClick={() => handleDelete(account.id)}
                  title={t("common.recycleBin.move")}
                >
                  <Trash2 size={14} />
                </button>
              </div>
            </td>
          </tr>
        );
      });
  
    const renderGroupTableRows = () => null;
  
    const inlineFolderCards = renderInlineFolderCards();
    const hasGroupEntryCards = Boolean(
      inlineFolderCards && inlineFolderCards.length > 0,
    );
    const showOverviewSelectionBar = paginatedAccounts.length > 0;
    const externalImportRunning = [
      "receiving",
      "fetching",
      "parsing",
      "importing",
      "refreshing",
    ].includes(externalImportProgress.status);
    const externalImportStepIndex = (() => {
      switch (externalImportProgress.status) {
        case "receiving":
          return 0;
        case "fetching":
          return 1;
        case "parsing":
          return 2;
        case "importing":
          return 3;
        case "refreshing":
          return 4;
        case "success":
        case "partial":
        case "error":
          return 5;
        default:
          return -1;
      }
    })();
    const externalImportSteps = [
      t("common.shared.externalImport.stepReceive", "Nhận yêu cầu"),
      t("common.shared.externalImport.stepFetch", "Lấy gói"),
      t("common.shared.externalImport.stepParse", "Phân tích nội dung"),
      t("common.shared.externalImport.stepImport", "Nhập tài khoản"),
      t("common.shared.externalImport.stepRefresh", "Làm mới danh sách"),
    ];
    const externalImportPercent = Math.max(
      0,
      Math.min(100, Math.round(externalImportProgress.progress)),
    );
    const handleCopyExternalImportErrors = async () => {
      const content = externalImportProgress.failures
        .map((item) => `${item.index}. ${item.label}: ${item.error}`)
        .join("\n");
      if (!content) return;
      await navigator.clipboard.writeText(content).catch(() => {});
      setMessage({
        text: t("common.shared.externalImport.copied", "Đã sao chép"),
        tone: "success",
      });
    };
    const handleViewExternalImportAccounts = () => {
      setActiveTab("overview");
      closeExternalImportProgressModal();
    };

    useEffect(() => {
      if (externalImportRunning) {
        setExternalImportSyncError(null);
      }
    }, [externalImportRunning]);

    useEffect(() => {
      if (importApiServiceGuideCount === null) return;
      setActiveTab("overview");
      setLocalAccessDetailsExpanded(true);
    }, [importApiServiceGuideCount]);

    const renderApiKeyUsageDetailModal = () => {
      const account = apiKeyUsageDetailAccount;
      if (!account || (hideRelayQuota && !apiKeyUsageMap[account.id]?.summary?.cockpit
        && !shouldShowCodexApiKeyUsagePanel(account, true))) return null;
      const provider = resolveUsageProviderForApiKeyAccount(account);
      const state = isOpenAIOfficialUsageAccount(account, provider?.baseUrl)
        ? currentOpenAIUsageState(provider, account.openai_api_key ?? '', apiKeyUsageMap[account.id]) : apiKeyUsageMap[account.id];
      const summary = state?.summary;
      const usageMode =
        resolveApiKeyUsageMode(summary) ??
        (isOpenAIOfficialUsageAccount(account, provider?.baseUrl) ? "openai_official" : provider?.integrationType === "sub2api" ? "sub2api" : null);
      if (!usageMode) return null;
      const coreDetailKeys =
        usageMode === "new_api"
          ? new Set(["mode", "totalGranted", "totalAvailable", "expiresAt"])
          : usageMode === "sub2api"
            ? new Set(["mode", "remaining", "todayRequests", "todayTokens"])
            : usageMode === "deepseek"
              ? new Set([
                  "mode",
                  "totalBalance",
                  "grantedBalance",
                  "toppedUpBalance",
                ])
              : usageMode === "token_plan"
                ? new Set(["mode", "remaining", "planName", "expiresAt"])
                : new Set<string>();
      const details = (summary?.details ?? []).filter(
        (item) => !coreDetailKeys.has(item.key),
      );
      const visible = visibleApiKeyAccountIds.has(account.id);
      const apiKeyDisplay = resolveApiKeyDisplayText(account, visible);
      const baseUrl =
        resolveAccountUsageBaseUrl(account, provider?.baseUrl) || "-";
      const newApiQuota = resolveNewApiQuotaSnapshot(summary);
      const summaryDetails =
        usageMode === "new_api"
          ? [
              {
                key: "totalGranted",
                label: t(
                  "codex.modelProviders.usage.fields.totalGranted",
                  "Đã cấp",
                ),
                value: formatApiKeyUsageMoney(newApiQuota.granted, summary?.unit),
              },
              {
                key: "totalAvailable",
                label: t(
                  "codex.modelProviders.usage.fields.totalAvailable",
                  "Khả dụng",
                ),
                value: formatApiKeyUsageMoney(
                  newApiQuota.available,
                  summary?.unit,
                ),
              },
              {
                key: "expiresAt",
                label: t(
                  "codex.modelProviders.usage.fields.expiresAt",
                  "Hết hạn",
                ),
                value:
                  newApiQuota.expiresAt != null
                    ? formatApiKeyUsageDetailValue({
                        key: "expiresAt",
                        value: String(newApiQuota.expiresAt),
                      })
                    : "-",
              },
            ]
          : usageMode === "token_plan"
            ? [
                {
                  key: "remaining",
                  label: t(
                    "codex.modelProviders.usage.fields.remaining",
                    "Remaining",
                  ),
                  value: formatApiKeyUsageQuotaValue(
                    summary,
                    summary?.quotaRemaining ?? summary?.remaining,
                  ),
                },
                {
                  key: "planName",
                  label: t("codex.modelProviders.usage.fields.planName", "Plan"),
                  value: summary?.planName || "-",
                },
                {
                  key: "expiresAt",
                  label: t(
                    "codex.modelProviders.usage.fields.expiresAt",
                    "Next Reset",
                  ),
                  value: formatApiKeyUsageDetailByKey(
                    summary,
                    findApiKeyUsageDetail(summary, "intervalExpiresAt")
                      ? "intervalExpiresAt"
                      : findApiKeyUsageDetail(summary, "weeklyExpiresAt")
                        ? "weeklyExpiresAt"
                        : "expiresAt",
                  ),
                },
              ]
            : usageMode === "sub2api"
              ? [
                  {
                    key: "accountBalance",
                    label: t(
                      "codex.modelProviders.usage.accountBalance",
                      "Số dư tài khoản",
                    ),
                    value: formatApiKeyUsageQuotaValue(
                      summary,
                      summary?.remaining ??
                        summary?.balance ??
                        summary?.quotaRemaining,
                    ),
                  },
                  {
                    key: "todayRequests",
                    label: t(
                      "codex.modelProviders.usage.fields.todayRequests",
                      "Yêu cầu hôm nay",
                    ),
                    value: summary?.todayRequests != null
                      ? formatModelProviderUsageInteger(summary.todayRequests)
                      : "—",
                  },
                  {
                    key: "todayTokens",
                    label: t(
                      "codex.modelProviders.usage.fields.todayTokens",
                      "Token hôm nay",
                    ),
                    value: summary?.todayTotalTokens != null
                      ? formatModelProviderUsageTokenCount(summary.todayTotalTokens)
                      : "—",
                  },
                ]
              : usageMode === "deepseek"
                ? [
                    {
                      key: "totalBalance",
                      label: t(
                        "codex.modelProviders.usage.fields.totalBalance",
                        "Tổng số dư",
                      ),
                      value: formatApiKeyUsageMoney(
                        summary?.balance,
                        summary?.unit,
                      ),
                    },
                    {
                      key: "grantedBalance",
                      label: t(
                        "codex.modelProviders.usage.fields.grantedBalance",
                        "Số dư tặng",
                      ),
                      value: formatApiKeyUsageDetailByKey(
                        summary,
                        "grantedBalance",
                      ),
                    },
                    {
                      key: "toppedUpBalance",
                      label: t(
                        "codex.modelProviders.usage.fields.toppedUpBalance",
                        "Số dư nạp",
                      ),
                      value: formatApiKeyUsageDetailByKey(
                        summary,
                        "toppedUpBalance",
                      ),
                    },
                  ]
                : [];
      const summaryGridClassName =
        usageMode === "sub2api" ||
        usageMode === "new_api" ||
        usageMode === "token_plan"
          ? "cockpit-api-summary-grid compact"
          : "cockpit-api-summary-grid";
  
      return (
        <div className="modal-overlay">
          <div
            className={summary?.cockpit ? "modal-content codex-remote-key-modal" : "modal-content cockpit-api-panel-modal codex-api-key-usage-detail-modal"}
            onClick={(event) => event.stopPropagation()}
          >
            <div className="modal-header cockpit-api-panel-header">
              <div>
                <h2>{t("codex.modelProviders.usage.detailTitle", "Bảng dịch vụ")}</h2>
                <span className="cockpit-api-panel-subtitle">
                  {maskAccountText(resolvePresentation(account).displayName)}
                  {provider && !summary?.cockpit ? ` · ${provider.name}` : ""}
                </span>
              </div>
              <button
                className="modal-close"
                onClick={() => setApiKeyUsageDetailAccountId(null)}
                aria-label={t("common.close", "Đóng")}
              >
                <X />
              </button>
            </div>
            <div className={`cockpit-api-panel-body${summary?.cockpit ? " modal-body" : ""}`}>
              <section className="cockpit-api-connection-card">
                <div className="cockpit-api-connection-row">
                  <span>{t("codex.localAccess.baseUrl", "Địa chỉ")}</span>
                  <code title={baseUrl}>{baseUrl}</code>
                  <button
                    type="button"
                    className="folder-icon-btn cockpit-api-icon-btn"
                    onClick={() =>
                      void navigator.clipboard.writeText(baseUrl).catch(() => {})
                    }
                    title={t("common.copy", "Sao chép")}
                  >
                    <Copy size={14} />
                  </button>
                </div>
                <div className="cockpit-api-connection-row">
                  <span>{t("codex.localAccess.apiKey", "Khóa")}</span>
                  <code title={visible ? account.openai_api_key || "" : ""}>
                    {apiKeyDisplay}
                  </code>
                  <div className="cockpit-api-connection-actions">
                    <button
                      type="button"
                      className="folder-icon-btn cockpit-api-icon-btn"
                      onClick={() => toggleAccountApiKeyVisible(account.id)}
                      title={
                        visible
                          ? t("codex.localAccess.hideKey", "Ẩn khóa")
                          : t("codex.localAccess.showKey", "Hiện khóa")
                      }
                    >
                      {visible ? <EyeOff size={14} /> : <Eye size={14} />}
                    </button>
                    <button
                      type="button"
                      className="folder-icon-btn cockpit-api-icon-btn"
                      onClick={() =>
                        void navigator.clipboard
                          .writeText(account.openai_api_key || "")
                          .catch(() => {})
                      }
                      title={t("common.copy", "Sao chép")}
                      disabled={!account.openai_api_key}
                    >
                      <Copy size={14} />
                    </button>
                  </div>
                </div>
              </section>
              {summary?.cockpit ? (
                <CodexRemoteServiceDetails key={account.id} state={state!} baseUrl={baseUrl} apiKey={account.openai_api_key || ""} t={t} />
              ) : usageMode === "openai_official" ? (
                <OpenAIOfficialUsagePanel provider={provider} apiKey={account.openai_api_key ?? ""} sourceBinding={state?.sourceBinding} onRefresh={() => void refreshApiKeyUsageByAccountId(account.id)} summary={summary} loading={state?.loading} error={state?.error} detailed t={t} />
              ) : <>
                {usageMode === "custom" && <ModelProviderUsagePanel summary={summary} variant="table" />}
                {state?.loading && <p className="codex-daily-usage-note" role="status">{t("common.loading")}</p>}
                {state?.error && <p className="codex-daily-usage-note" role="status">{t("common.shared.quota.queryFailed")}</p>}
              <section className={summaryGridClassName}>
                {summaryDetails.map((item) => (
                  <div
                    className="cockpit-api-stat-card cockpit-api-stat-card-center"
                    key={item.key}
                  >
                    <span className="cockpit-api-card-label">{item.label}</span>
                    <strong>{item.value}</strong>
                  </div>
                ))}
              </section>
              <section className="cockpit-api-panel-section">
                <div className="cockpit-api-section-head">
                  <strong>
                    {t("codex.modelProviders.usage.rawFields", "Dữ liệu dịch vụ")}
                  </strong>
                </div>
                <div className="cockpit-api-usage-card-grid">
                  {details.length > 0 ? (
                    details.map((item) => (
                      <div className="cockpit-api-usage-card" key={item.key}>
                        <span className="cockpit-api-card-label">
                          {formatApiKeyUsageDetailLabel(item.key, item.label)}
                        </span>
                        <strong>
                          {formatApiKeyUsageDetailValue(item, summary?.unit)}
                        </strong>
                        <small>{item.key}</small>
                      </div>
                    ))
                  ) : (
                    <div className="cockpit-api-empty-row">
                      {t("codex.modelProviders.usage.noStats", "Chưa có thống kê")}
                    </div>
                  )}
                </div>
              </section>
              </>}
            </div>
            <div className="modal-footer cockpit-api-panel-footer">
              <button
                className="btn btn-secondary"
                onClick={() => void refreshApiKeyUsageByAccountId(account.id)}
                disabled={state?.loading}
              >
                <RotateCw
                  size={14}
                  className={state?.loading ? "loading-spinner" : ""}
                />
                {t("common.shared.refreshQuota", "Làm mới hạn mức")}
              </button>
              <button
                className="btn btn-secondary"
                onClick={() => openApiKeyCredentialsModal(account)}
              >
                <Pencil size={14} />
                {t("instances.actions.edit", "Chỉnh sửa")}
              </button>
              <button
                className="btn btn-primary"
                onClick={() => void handleLaunchCodexCli(account)}
                disabled={cliLaunchingAccountId === account.id}
              >
                {cliLaunchingAccountId === account.id ? (
                  <RefreshCw size={14} className="loading-spinner" />
                ) : (
                  <Terminal size={14} />
                )}
                {t("common.cliQuickLaunch", "Mở CLI")}
              </button>
            </div>
          </div>
        </div>
      );
    };
  return {
    externalImportPercent,
    externalImportRunning,
    externalImportStepIndex,
    externalImportSteps,
    handleCopyExternalImportErrors,
    handleViewExternalImportAccounts,
    hasGroupEntryCards,
    inlineFolderCards,
    renderApiKeyUsageDetailModal,
    renderCompactRows,
    renderGridCards,
    renderGroupTableRows,
    renderTableRows,
    showOverviewSelectionBar,
  };
}
