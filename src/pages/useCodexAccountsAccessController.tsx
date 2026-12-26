import { resolveOpenAIUsageConfig, resolveAccountUsageBaseUrl, isOpenAIOfficialUsageAccount } from '../utils/openaiOfficialUsage';
import { prepareCodexServiceJoins } from "../utils/codexServiceJoin";
import { scrollElementIntoView } from "../utils/reducedMotion";
import { chatGptPlanErrorKey, listChatGptPlanAccounts } from "../services/chatgptPlanService";
import { canChooseCodexServiceAuthorization } from "../utils/codexAccountServiceNavigation";
import { resolveCodexAccountDisplayName } from "../utils/codexAccountDisplayName";
import { isCodexRemoteGateway } from '../utils/codexRemotePresentation';
import { listenSafely as listen } from "../utils/tauriEventListener";
import { useState, useEffect, useMemo, useCallback, useRef, type ReactElement } from "react";
import { RefreshCw, CircleAlert, Eye, EyeOff, Link2 } from "lucide-react";
import * as codexService from "../services/codexService";
import { readCodexAccountForEditing, useCodexAccountStore } from "../stores/useCodexAccountStore";
import { useAccountFormLoad } from "../hooks/useAccountFormLoad";
import * as codexInstanceService from "../services/codexInstanceService";
import * as codexLocalAccessService from "../services/codexLocalAccessService";
import { presentWindowsOperationError } from "../utils/windowsOperationDialog";
import { isCodexApiKeyAccount, isCodexAgentIdentityAccount, isCodexWebSessionAccount } from "../types/codex";
import { isCodexOAuthBindingEligibleAccount, resolveImportedCodexAccountIdsForLocalAccess } from "../utils/codexLocalAccessAccounts";
import { buildCodexLocalImportInstanceOptions, type CodexLocalImportInstanceOption } from "../utils/codexLocalImportInstances";
import { buildCodexAccountPresentation } from "../presentation/platformAccountPresentation";
import { recoverCodexBatchImportStartFromPreview } from "../utils/codexBatchImportQueue";
import { CodexSwitchAccountError } from "../utils/codexSwitchAuthFailure";
import { requestCodexOpenAddAccount } from "../utils/codexAddAccountRequest";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
 import {
   DEFAULT_CODEX_INSTANCE_ID,
   type CodexLaunchPreviewLaunchOptions,
 } from "../components/codex/CodexLaunchPreviewModal";
import { isCodexLaunchCancelled } from '../utils/codexLaunchCancellation';
import { reusableCodexDesktopInstance } from '../utils/codexRunningInstance';
import {
  CODEX_LAUNCH_PREVIEW_API_SERVICE_CARD_KEY,
  persistCodexLaunchPreviewLastInstanceId,
  readCodexLaunchPreviewLastInstanceId,
} from "../utils/codexLaunchPreviewInstancePreference";
 import { canShowCodexProviderBalance, isApiKeyFunUsageAccount, isDeepSeekAccount, isMoonshotBalanceUrl, isCodexApiKeyUsageQueryEligible, resolveCodexProviderBindAccountId } from "../utils/codexDeepSeekAccess";
import { contextWindowDraftsFromRecord, parseContextWindowDrafts } from "../utils/codexModelContextWindows";
import type { CodexAccount } from "../types/codex";
import type { CodexAccountRefreshOutcome } from "../utils/codexQuotaRefreshFeedback";
import { CODEX_API_SERVICE_BIND_ID, type InstanceProfile } from "../types/instance";
import { findCodexWebSessionImports, splitCodexImportPayloads } from "../utils/codexJsonImportProgress";
import { emitAccountsChanged } from "../utils/accountSyncEvents";
import { resolveCodexProviderCapabilityProfile } from "../utils/codexProviderGateway";
import { resolveCodexModelProviderAccountName } from "../utils/codexModelProviderAccountName";
import { CODEX_API_PROVIDER_CUSTOM_ID, findCodexApiProviderPresetById, resolveCodexApiProviderPresetId, resolveOllamaLocalPlaceholderKey } from "../utils/codexProviderPresets";
import { OPENAI_USAGE_CONFIG_CHANGED_EVENT, findCodexModelProviderById, findCodexModelProviderByBaseUrl, queryCodexModelProviderUsage, saveCodexModelProviderDetectedIntegrationType, type CodexModelProvider, mergeCodexModelProviderApiKeysFromAccounts, upsertCodexModelProviderFromCredential } from "../services/codexModelProviderService";
import { customProviderUsageBinding, customProviderUsageForRequest } from "../utils/codexCustomProviderUsage";
import { resolveCodexModelProviderForApiKey } from "../utils/codexModelProviderKeyConfig";
import { buildCodexModelProviderAccountSnapshot, mergeCodexModelProviderCredentialInput } from "../utils/codexModelProviderAccountSync";
import { CODEX_API_KEY_USAGE_REFRESHED_EVENT, readCodexApiKeyUsageCache, writeCodexApiKeyUsageCache, type CodexApiKeyUsageState } from "../services/codexApiKeyUsageRefreshService";
import { isModelProviderUsageUnavailableError, isRelayBalanceDisabledError, listModelProviderModels } from "../services/modelProviderUsageService";
import { prefetchCodexLaunchModels } from "../services/codexLaunchModelDiscovery";
import md5 from "blueimp-md5";
import { CODEX_BATCH_IMPORT_SESSION_STORAGE_KEY, DEFAULT_CODEX_API_BASE_URL, inferCodexAccountProviderMode, isSameHttpBaseUrl, joinFilePath, maskCodexApiKey, normalizePathForCompare, OPENAI_OFFICIAL_PRESET_ID, parseApiModelCatalogText, parseOAuthQuotaReservePercent, persistLastCodexCliWorkingDir, readLastCodexCliWorkingDir, sanitizeCodexCliInstanceName, type CodexCliInstanceDraft, type CodexCliLaunchModalState, type OAuthBindingQuotaReserveFieldErrors } from "./codexAccountsControllerModel";
import { useCodexApiKeyUsageFormatting } from "./codexApiKeyUsageFormatting";
import { renderCodexApiKeyUsagePanel } from "./codexApiKeyUsagePanel";
import type { CodexAccountsAccessControllerContext } from "./codexAccountsAccessControllerContract";
import { DEFAULT_OAUTH_HOURLY_QUOTA_RESERVE_PERCENT, DEFAULT_OAUTH_WEEKLY_QUOTA_RESERVE_PERCENT, resolveOAuthBindingQuotaReserve } from "./codexAccountsControllerModel";
import { useCodexAccountSync } from "../hooks/useCodexAccountSync";

export function useCodexAccountsAccessController(context: CodexAccountsAccessControllerContext) {
  const accountsLoaded = useCodexAccountStore((state) => state.accountsLoaded);
  const {
    accounts,
    apiBaseUrlInput,
    apiKeyInput,
    apiKeyUsageInFlightRef,
    apiKeyUsageMap,
    apiModelCatalogDraft,
    apiModelContextWindowsInput,
    apiProviderPresetId,
    apiSyncModelCatalogToCodex,
    assignCodexAccountsToTargetGroup,
    batchImportBusy,
    batchImportCheckQuota,
    batchImportFilePaths,
    batchImportPreview,
    batchImportResult,
    batchImportSelectableIdSet,
    batchImportSelectedIds,
    batchImportSessionId,
    batchImportSessionIdRef,
    batchImportTagsInput,
    batchImportTargetGroupId,
    batchImportUnlistenersRef,
    boundLocalAccessOAuthAccount,
    buildApiProviderPayload,
    cleanupBatchImportListeners,
    cliLaunchingAccountId,
    cliLaunchModal,
    closeAddModal,
    codexAccountsRef,
    codexAddTargetGroupId,
    codexCliInstanceDefaultsRef,
    codexInstanceStore,
    deepSeekUsageRetryIdsRef,
    editingApiKeyNameId,
    editingApiKeyNameValue,
    ensureLocalAccessEntryVisible,
    fetchAccounts,
    fetchCurrentAccount,
    formatDate,
    hideRelayQuota,
    inlineRenameDiscardRef,
    localAccessCollection,
    managedProviderId,
    managedProviders,
    maskAccountText,
    newManagedProviderNameInput,
    oauthAccounts,
    oauthBindingAccount,
    oauthBindingAutoSwitch,
    oauthBindingHourlyReserveDraft,
    oauthBindingHourlyReserveInputRef,
    oauthBindingQuotaReserve,
    oauthBindingSaving,
    oauthBindingTargetKind,
    oauthBindingWeeklyReserveDraft,
    oauthBindingWeeklyReserveInputRef,
    openCodexAddModal,
    page,
    quickSwitchAccount,
    quickSwitchSubmitting,
    reloadManagedProviders,
    reloadCodexGroups,
    resetBatchImportState,
    resolveManagedProviderIdForAccount,
    resolveValidCodexGroupId,
    selectedManagedProvider,
    selectedManagedProviderApiKey,
    selectedOAuthBindingAccount,
    selectedQuickSwitchApiKey,
    selectedQuickSwitchProvider,
    selectedTerminal,
    setApiBaseUrlInput,
    setApiKeyInput,
    setApiKeyInputVisible,
    setApiKeyUsageMap,
    setApiModelCatalogError,
    setApiModelCatalogFetching,
    setApiModelCatalogInput,
    setApiModelContextWindowsInput,
    setApiProviderPresetId,
    setApiSyncModelCatalogToCodex,
    setBatchImportBusy,
    setBatchImportCheckQuota,
    setBatchImportError,
    setBatchImportFilePaths,
    setBatchImportFilter,
    setBatchImportMinimumQuota,
    setBatchImportOpen,
    setBatchImportPreview,
    setBatchImportProgress,
    setBatchImportResult,
    setBatchImportSelectedIds,
    setBatchImportSessionId,
    setBatchImportTargetGroupId,
    setCliLaunchingAccountId,
    setCliLaunchModal,
    setEditingApiKeyCredentialsId,
    setEditingApiKeyNameId,
    setEditingApiKeyNameValue,
    setImportApiServiceGuideCount,
    setImporting,
    setLocalAccessLaunchCurrent,
    setLocalAccessSaving,
    setLocalAccessState,
    setManagedProviderApiKeyId,
    setManagedProviderId,
    setMessage,
    setReauthRetryOAuthBinding,
    setNewManagedProviderNameInput,
    setOauthBindingAccountId,
    setOauthBindingAutoSwitch,
    setOauthBindingError,
    setOauthBindingHourlyReserveDraft,
    setOauthBindingQuotaReserve,
    setOauthBindingQuotaReserveEditorOpen,
    setOauthBindingQuotaReserveFieldErrors,
    setOauthBindingSaving,
    setOauthBindingSelectedAccountId,
    setOauthBindingTargetKind,
    setOauthBindingWeeklyReserveDraft,
    setPendingWebSessionImport,
    setQuickSwitchAccountId,
    setQuickSwitchApiKeyId,
    setQuickSwitchError,
    setQuickSwitchProviderId,
    setQuickSwitchSubmitting,
    setSavingApiKeyNameId,
    setSwitching,
    setTokenImportProgress,
    setVisibleApiKeyAccountIds,
    showAddModal,
    store,
    switchAccount,
    syncImportedAccountsToApiService,
    syncImportedToApiService,
    t,
    tokenInput,
    updateAccountInstanceAccess,
    updateAccountName,
    updateApiKeyBoundOAuthAccount,
    updateApiKeyCredentials,
    validateApiKeyCredentialInputs,
    visibleApiKeyAccountIds,
  } = context;

  useEffect(() => {
    const clearCancelledSwitchingState = (event: Event) => {
      const detail = (
        event as CustomEvent<{
          type?: string;
          accountId?: string;
          cancelled?: boolean;
        }>
      ).detail;
      if (
        !detail ||
        (detail.type !== "cancelled" && detail.cancelled !== true) ||
        !detail.accountId
      ) {
        return;
      }
      // The backend still finishes at its next safe point, but once the user cancelled, the card must stop spinning.
      // Clear only this account so other actions are not affected.
      setSwitching((currentAccountId) =>
        currentAccountId === detail.accountId ? null : currentAccountId,
      );
    };

    window.addEventListener(
      "codex-switch-progress",
      clearCancelledSwitchingState,
    );
    return () => {
      window.removeEventListener(
        "codex-switch-progress",
        clearCancelledSwitchingState,
      );
    };
  }, [setSwitching]);

  const resolveBoundOAuthAccount = useCallback(
      (account: CodexAccount) => {
        const boundId = (account.bound_oauth_account_id || "").trim();
        if (!boundId) return null;
        return oauthAccounts.find((item) => item.id === boundId) ?? null;
      },
      [oauthAccounts],
    );

    const resetOAuthBindingModal = useCallback(() => {
      setOauthBindingTargetKind(null);
      setOauthBindingAccountId(null);
      setOauthBindingSelectedAccountId("");
      setOauthBindingAutoSwitch(false);
      setOauthBindingQuotaReserve(null);
      setOauthBindingQuotaReserveEditorOpen(false);
      setOauthBindingHourlyReserveDraft("");
      setOauthBindingWeeklyReserveDraft("");
      setOauthBindingQuotaReserveFieldErrors({});
      setOauthBindingError(null);
    }, [setOauthBindingError]);

    const closeOAuthBindingModal = useCallback(() => {
      if (oauthBindingSaving) return;
      resetOAuthBindingModal();
    }, [oauthBindingSaving, resetOAuthBindingModal]);

    const openOAuthBindingModal = useCallback(
      (account: CodexAccount, options?: { autoSwitch?: boolean }) => {
        if (!isCodexApiKeyAccount(account)) return;
        const boundAccount = resolveBoundOAuthAccount(account);
        setOauthBindingTargetKind("api_key_account");
        setOauthBindingAccountId(account.id);
        setOauthBindingSelectedAccountId(
          boundAccount && isCodexOAuthBindingEligibleAccount(boundAccount)
            ? boundAccount.id
            : "",
        );
        setOauthBindingAutoSwitch(options?.autoSwitch ?? false);
        setOauthBindingQuotaReserve(null);
        setOauthBindingQuotaReserveEditorOpen(false);
        setOauthBindingHourlyReserveDraft("");
        setOauthBindingWeeklyReserveDraft("");
        setOauthBindingQuotaReserveFieldErrors({});
        setOauthBindingError(null);
      },
      [resolveBoundOAuthAccount, setOauthBindingError],
    );

    const openLocalAccessOAuthBindingModal = useCallback(
      (options?: { autoSwitch?: boolean }) => {
        const quotaReserve = resolveOAuthBindingQuotaReserve(localAccessCollection);
        setOauthBindingTargetKind("local_access");
        setOauthBindingAccountId(null);
        setOauthBindingSelectedAccountId(
          boundLocalAccessOAuthAccount &&
            isCodexOAuthBindingEligibleAccount(boundLocalAccessOAuthAccount)
            ? boundLocalAccessOAuthAccount.id
            : "",
        );
        setOauthBindingAutoSwitch(options?.autoSwitch ?? false);
        setOauthBindingQuotaReserve(quotaReserve);
        setOauthBindingQuotaReserveEditorOpen(false);
        setOauthBindingHourlyReserveDraft("");
        setOauthBindingWeeklyReserveDraft("");
        setOauthBindingQuotaReserveFieldErrors({});
        setOauthBindingError(null);
      },
      [
        boundLocalAccessOAuthAccount,
        localAccessCollection?.boundOauthAccountId,
        localAccessCollection?.boundOauthQuotaReserve,
        setOauthBindingError,
      ],
    );

    const openOAuthBindingQuotaReserveEditor = useCallback(() => {
      setOauthBindingHourlyReserveDraft(
        oauthBindingQuotaReserve
          ? String(oauthBindingQuotaReserve.hourlyPercent)
          : String(DEFAULT_OAUTH_HOURLY_QUOTA_RESERVE_PERCENT),
      );
      setOauthBindingWeeklyReserveDraft(
        oauthBindingQuotaReserve
          ? String(oauthBindingQuotaReserve.weeklyPercent)
          : String(DEFAULT_OAUTH_WEEKLY_QUOTA_RESERVE_PERCENT),
      );
      setOauthBindingQuotaReserveFieldErrors({});
      setOauthBindingQuotaReserveEditorOpen(true);
      window.requestAnimationFrame(() => {
        oauthBindingHourlyReserveInputRef.current?.focus();
      });
    }, [oauthBindingQuotaReserve]);

    const closeOAuthBindingQuotaReserveEditor = useCallback(() => {
      setOauthBindingQuotaReserveEditorOpen(false);
      setOauthBindingQuotaReserveFieldErrors({});
    }, []);

    const handleOAuthBindingQuotaReserveToggle = useCallback(
      (checked: boolean) => {
        setOauthBindingError(null);
        if (!checked) {
          setOauthBindingQuotaReserve(null);
          setOauthBindingQuotaReserveEditorOpen(false);
          setOauthBindingQuotaReserveFieldErrors({});
          return;
        }
        openOAuthBindingQuotaReserveEditor();
      },
      [openOAuthBindingQuotaReserveEditor, setOauthBindingError],
    );

    const validateOAuthBindingQuotaReserveField = useCallback(
      (field: keyof OAuthBindingQuotaReserveFieldErrors, rawValue: string) => {
        const valid = parseOAuthQuotaReservePercent(rawValue) !== null;
        setOauthBindingQuotaReserveFieldErrors((prev) => ({
          ...prev,
          [field]: valid
            ? undefined
            : t(
                "codex.localAccess.oauthBinding.quotaReserveInvalid",
                "Nhập số nguyên từ 1 đến 100.",
              ),
        }));
      },
      [t],
    );

    const confirmOAuthBindingQuotaReserveEditor = useCallback((protection?: { safetyMarginPercent: number }) => {
      const hourlyPercent = parseOAuthQuotaReservePercent(
        oauthBindingHourlyReserveDraft,
      );
      const weeklyPercent = parseOAuthQuotaReservePercent(
        oauthBindingWeeklyReserveDraft,
      );
      const invalidMessage = t(
        "codex.localAccess.oauthBinding.quotaReserveInvalid",
        "Nhập số nguyên từ 1 đến 100.",
      );
      const fieldErrors: OAuthBindingQuotaReserveFieldErrors = {};
      if (hourlyPercent === null) {
        fieldErrors.hourlyPercent = invalidMessage;
      }
      if (weeklyPercent === null) {
        fieldErrors.weeklyPercent = invalidMessage;
      }
      if (hourlyPercent === null || weeklyPercent === null) {
        setOauthBindingQuotaReserveFieldErrors(fieldErrors);
        window.requestAnimationFrame(() => {
          const target = fieldErrors.hourlyPercent
            ? oauthBindingHourlyReserveInputRef.current
            : oauthBindingWeeklyReserveInputRef.current;
          scrollElementIntoView(target, { block: "center" });
          target?.focus();
        });
        return;
      }
      setOauthBindingQuotaReserve({ hourlyPercent, weeklyPercent, ...protection, strict: true });
      setOauthBindingQuotaReserveEditorOpen(false);
      setOauthBindingQuotaReserveFieldErrors({});
    }, [oauthBindingHourlyReserveDraft, oauthBindingWeeklyReserveDraft, t]);

    const formatCodexAuthFailureMessage = useCallback(
      (rawError: unknown) => {
        const raw = String(rawError)
          .replace(/^Error:\s*/, "")
          .trim();
        const lower = raw.toLowerCase();
        if (raw === "CODEX_STALE_ACCOUNT") {
          return t(
            "codex.authError.staleAccount",
            "Tài khoản này không còn trong kho tài khoản cục bộ. Danh sách tài khoản đã được làm mới. Hãy nhập lại hoặc đăng nhập lại tài khoản Codex này.",
          );
        }
        if (
          lower.includes("unsupported_country_region_territory") ||
          raw.includes("Vùng mạng hiện tại không làm mới được đăng nhập Codex")
        ) {
          return t(
            "codex.authError.unsupportedCountryRegion",
            "Khu vực mạng hiện tại không hỗ trợ làm mới ủy quyền Codex. Dịch vụ ủy quyền OpenAI đã từ chối lối ra mạng này. Hãy chuyển sang khu vực được hỗ trợ rồi thử lại.",
          );
        }
        if (
          lower.includes("refresh_token_expired") ||
          raw.includes("Đăng nhập Codex đã hết hạn")
        ) {
          return t(
            "codex.authError.refreshTokenExpired",
            "Ủy quyền đăng nhập Codex đã hết hạn và không thể tự động làm mới. Hãy đăng nhập lại tài khoản Codex.",
          );
        }
        if (
          lower.includes("refresh_token_invalidated") ||
          lower.includes("token_invalidated") ||
          raw.includes("Đăng nhập Codex đã bị máy chủ thu hồi")
        ) {
          return t(
            "codex.authError.refreshTokenInvalidated",
            "Ủy quyền đăng nhập Codex đã bị dịch vụ thu hồi và không thể tự động làm mới. Hãy đăng nhập lại tài khoản Codex.",
          );
        }
        if (
          lower.includes("invalid_grant") ||
          lower.includes("invalid refresh token") ||
          raw.includes("thiếu refresh_token")
        ) {
          return t(
            "codex.authError.invalidGrant",
            "Ủy quyền đăng nhập Codex không hợp lệ và không thể tự động làm mới. Hãy đăng nhập lại tài khoản Codex.",
          );
        }
        return raw;
      },
      [t],
    );

    const executeCodexAccountSwitch = useCallback(
      async (
        accountId: string,
        options?: {
          showSuccessMessage?: boolean;
          launchAfterSwitch?: boolean;
        },
      ) => {
        const flowStartedAt = performance.now();
        console.info("[Codex Switch][UI] button loading started", {
          accountId,
        });
        const showSuccessMessage = options?.showSuccessMessage ?? true;
        setMessage(null);
        setSwitching(accountId);
        try {
          const account = await switchAccount(accountId, {
            launchAfterSwitch: options?.launchAfterSwitch,
          });
          setLocalAccessLaunchCurrent(false);
          if (showSuccessMessage) {
            setMessage({
              text: t("codex.switched", {
                email: maskAccountText(resolveCodexAccountDisplayName(account, t("common.apiKeyAccount"))),
              }),
            });
          }
          return account;
        } finally {
          setSwitching(null);
          console.info("[Codex Switch][UI] button loading finished", {
            accountId,
            elapsedMs: Math.round(performance.now() - flowStartedAt),
          });
        }
      },
      [maskAccountText, setMessage, switchAccount, t],
    );

    const getCodexSwitchOrLaunchBlockedReason = useCallback(
      (account?: CodexAccount | null): string | null => {
        if (isCodexAgentIdentityAccount(account)) {
          return t(
            "codex.agentIdentityRegistration.apiOnlyActionError",
            "Tài khoản Agent Identity chỉ khả dụng qua Dịch vụ API và không thể chuyển sang hoặc khởi chạy trực tiếp.",
          );
        }
        if (isCodexWebSessionAccount(account)) {
          return t(
            "codex.webSessionImport.actionBlocked",
            "Web Session chỉ xem hạn mức.",
          );
        }
        return null;
      },
      [t],
    );

    const [launchPreviewAccount, setLaunchPreviewAccount] =
      useState<CodexAccount | null>(null);
    const [launchPreviewInstanceId, setLaunchPreviewInstanceId] = useState(
      DEFAULT_CODEX_INSTANCE_ID,
    );
    const [localAccessLaunchPreviewOpen, setLocalAccessLaunchPreviewOpen] =
      useState(false);
    const [launchPreviewCliIntent, setLaunchPreviewCliIntent] = useState(false);
    const [pendingCliLaunchTarget, setPendingCliLaunchTarget] = useState<{
      accountId: string;
      accountLabel: string;
      bindAccountId: string;
    } | null>(null);
    /** Instances to choose from when importing the local account; null means the dialog is closed. */
    const [localImportInstances, setLocalImportInstances] = useState<
      CodexLocalImportInstanceOption[] | null
    >(null);
    const [localImportBusy, setLocalImportBusy] = useState(false);
    const [localImportError, setLocalImportError] = useState<string | null>(
      null,
    );
    // Close the instance picker together with the add dialog (Esc or success), so it is not left over next time.
    useEffect(() => {
      if (showAddModal || !localImportInstances) return;
      setLocalImportInstances(null);
      setLocalImportError(null);
    }, [showAddModal, localImportInstances]);
    const activeLaunchPreviewAccount = useMemo(() => {
      if (!launchPreviewAccount) return null;
      return (
        accounts.find((account) => account.id === launchPreviewAccount.id) ??
        launchPreviewAccount
      );
    }, [accounts, launchPreviewAccount]);

    const launchPreviewInstanceOptions = useMemo(() => {
      const values = codexInstanceStore.instances
        .map((instance) => ({
          value: instance.id,
          label: instance.isDefault
            ? t("instances.defaultName", "Phiên bản mặc định")
            : instance.name || instance.id,
          isDefault: Boolean(instance.isDefault),
        }))
        .sort((left, right) => {
          if (left.isDefault !== right.isDefault) {
            return left.isDefault ? -1 : 1;
          }
          return left.label.localeCompare(right.label);
        })
        .map(({ value, label }) => ({ value, label }));
      if (!values.some((item) => item.value === DEFAULT_CODEX_INSTANCE_ID)) {
        values.unshift({
          value: DEFAULT_CODEX_INSTANCE_ID,
          label: t("instances.defaultName", "Phiên bản mặc định"),
        });
      }
      return values;
    }, [codexInstanceStore.instances, t]);

    const launchPreviewInstanceLabel = useMemo(
      () =>
        launchPreviewInstanceOptions.find(
          (item) => item.value === launchPreviewInstanceId,
        )?.label || t("instances.defaultName", "Phiên bản mặc định"),
     [launchPreviewInstanceId, launchPreviewInstanceOptions, t],
   );

   useEffect(() => {
     if (!launchPreviewAccount && !localAccessLaunchPreviewOpen) return;
     void codexInstanceStore.refreshInstances();
   }, [
     codexInstanceStore.refreshInstances,
     launchPreviewAccount,
     localAccessLaunchPreviewOpen,
   ]);

    const availableLaunchPreviewInstanceIds = useMemo(
      () => launchPreviewInstanceOptions.map((item) => item.value),
      [launchPreviewInstanceOptions],
    );

    const launchPreviewCardKey = launchPreviewAccount?.id
      ?? (localAccessLaunchPreviewOpen ? CODEX_LAUNCH_PREVIEW_API_SERVICE_CARD_KEY : "");

    const restoreLaunchPreviewInstanceId = useCallback(
      (cardKey: string) => {
        setLaunchPreviewInstanceId(
          readCodexLaunchPreviewLastInstanceId(
            cardKey,
            availableLaunchPreviewInstanceIds,
            DEFAULT_CODEX_INSTANCE_ID,
          ),
        );
      },
      [availableLaunchPreviewInstanceIds],
    );

    const handleLaunchPreviewInstanceChange = useCallback(
      (instanceId: string, cardKey = launchPreviewCardKey) => {
        setLaunchPreviewInstanceId(instanceId);
        if (cardKey) {
          persistCodexLaunchPreviewLastInstanceId(cardKey, instanceId);
        }
      },
      [launchPreviewCardKey],
    );

   useEffect(() => {
     if (!launchPreviewAccount && !localAccessLaunchPreviewOpen) return;
      if (!launchPreviewCardKey) return;
      const nextInstanceId = readCodexLaunchPreviewLastInstanceId(
        launchPreviewCardKey,
        availableLaunchPreviewInstanceIds,
        DEFAULT_CODEX_INSTANCE_ID,
      );
      setLaunchPreviewInstanceId((current) =>
        current === nextInstanceId ? current : nextInstanceId,
      );
    }, [
      availableLaunchPreviewInstanceIds,
      launchPreviewAccount,
      launchPreviewCardKey,
      localAccessLaunchPreviewOpen,
    ]);

    useEffect(() => {
      if (!launchPreviewAccount && launchPreviewCliIntent) {
        setLaunchPreviewCliIntent(false);
      }
    }, [launchPreviewAccount, launchPreviewCliIntent]);

    const handleSwitch = async (accountId: string) => {
      const account = codexAccountsRef.current.find(
        (item) => item.id === accountId,
      );
      const blockedReason = getCodexSwitchOrLaunchBlockedReason(account);
      if (blockedReason) {
        setMessage({
          text: blockedReason,
          tone: "error",
        });
        return;
      }
      if (isCodexWebSessionAccount(account)) {
        setMessage({
          text: t(
            "codex.webSessionImport.actionBlocked",
            "Web Session chỉ xem hạn mức.",
          ),
          tone: "error",
        });
       return;
     }
      if (account) {
        restoreLaunchPreviewInstanceId(account.id);
      } else {
        setLaunchPreviewInstanceId(DEFAULT_CODEX_INSTANCE_ID);
      }
      setLaunchPreviewCliIntent(false);
      setLaunchPreviewAccount(account ?? null);
    };

    const handleExecuteLaunchPreview = useCallback(
      async (
        launchAfterSwitch: boolean,
        launchOptions?: CodexLaunchPreviewLaunchOptions,
      ): Promise<boolean | { projectStateDeferred: true }> => {
       const account = activeLaunchPreviewAccount;
       if (!account) return false;
        persistCodexLaunchPreviewLastInstanceId(account.id, launchPreviewInstanceId);
        if (launchAfterSwitch && launchOptions?.reuseRunningInstance !== false && !launchPreviewCliIntent && !isCodexApiKeyAccount(account)) {
          const liveInstances = await codexInstanceService.listInstancesForLaunchConfirmation();
          const reusable = reusableCodexDesktopInstance(
            liveInstances, launchPreviewInstanceId, resolveCodexProviderBindAccountId(account), account.app_speed ?? "standard",
          );
          if (reusable) {
            try {
              await codexInstanceService.openInstanceWindow(reusable.id, account.id);
              setLaunchPreviewAccount(null);
              setMessage({ tone: "success", text: t("codex.switchSafety.openedExistingInstance", {
                instance: reusable.isDefault ? t("instances.defaultName") : reusable.name,
              }) });
              return true;
            } catch (error) {
              // A profile may have been changed outside this app. If its
              // native credential snapshot disagrees, use the guarded switch.
              if (String(error).replace(/^Error:\s*/, "") !== "CODEX_SWITCH_BINDING_FAILED") {
                console.warn("[Codex Focus] Could not focus the existing runtime", error);
                throw new Error(t("codex.switchSafety.focusFailed"));
              }
            }
          }
        }
        let launchAccount = account;
        if (isCodexApiKeyAccount(account) && launchOptions?.providerAccessMode) {
          launchAccount = await updateAccountInstanceAccess(
            account.id,
            launchOptions.providerAccessMode,
            null,
            launchOptions.imageGenerationAccountIds,
            launchOptions.imageGenerationAccountModels,
          );
        }
        if (launchPreviewCliIntent) {
          const presentation = buildCodexAccountPresentation(launchAccount, t);
          setPendingCliLaunchTarget({
            accountId: launchAccount.id,
            accountLabel:
              presentation.displayName || launchAccount.email || launchAccount.id,
            bindAccountId: resolveCodexProviderBindAccountId(launchAccount),
          });
          setLaunchPreviewCliIntent(false);
          setLaunchPreviewAccount(null);
          return true;
        }
        if (launchPreviewInstanceId !== DEFAULT_CODEX_INSTANCE_ID) {
          const bindAccountId = resolveCodexProviderBindAccountId(launchAccount);
          if (!launchAfterSwitch) {
            const deferred = await codexInstanceService.switchInstanceAccount(
              launchPreviewInstanceId, bindAccountId, launchAccount.app_speed ?? "standard",
            );
            await codexInstanceStore.fetchInstances();
            if (deferred) return { projectStateDeferred: true };
            setLaunchPreviewAccount(null);
            return true;
          }
          // Close the preview before the launch: it may take a long time, and a dialog left open
          // would make its buttons look frozen.
          setLaunchPreviewAccount(null);
          const updated = await codexInstanceStore.updateInstance({
            instanceId: launchPreviewInstanceId,
            bindAccountId,
            appSpeed: launchAccount.app_speed ?? "standard",
            deferBindAccountApplication: true,
          });
          if (updated.launchMode === "cli") {
            await codexInstanceService.startInstance(updated.id, {
              expectedSwitchBinding: bindAccountId,
            });
            await codexInstanceStore.fetchInstances();
          } else {
            await codexInstanceStore.startInstance(launchPreviewInstanceId);
          }
          return true;
        }
        setLaunchPreviewAccount(null);
        try {
          await executeCodexAccountSwitch(account.id, { launchAfterSwitch });
        } catch (error) {
          if (error instanceof CodexSwitchAccountError && error.authFailure) {
            return true;
          }
          const retrySwitch = async () => {
            try {
              await executeCodexAccountSwitch(account.id, { launchAfterSwitch });
            } catch (retryError) {
              if (
                retryError instanceof CodexSwitchAccountError &&
                retryError.authFailure
              ) {
                return;
              }
              throw retryError;
            }
          };
          if (
            presentWindowsOperationError({
              error,
              operation: "unknown",
              summary: t("codex.switch", "Chuyển"),
              retry: retrySwitch,
              manualContinue: retrySwitch,
            })
          ) {
            return true;
          }
          // The progress dialog shows the step, the reason and a retry button,
          // so do not repeat the error on the page behind it.
        }
        return true;
      },
      [
        launchPreviewCliIntent,
        codexInstanceStore,
        executeCodexAccountSwitch,
        activeLaunchPreviewAccount,
        launchPreviewInstanceId,
        launchPreviewInstanceLabel,
        setMessage,
        t,
        updateAccountInstanceAccess,
      ],
    );

    const handleSubmitOAuthBinding = useCallback(async () => {
      if (oauthBindingTargetKind === "api_key_account" && !oauthBindingAccount) {
        return;
      }
      if (!oauthBindingTargetKind) return;
      setOauthBindingError(null);
      setOauthBindingQuotaReserveFieldErrors({});
      if (!selectedOAuthBindingAccount) {
        setOauthBindingError(
          t("codex.api.oauthBinding.validationRequired", "Vui lòng chọn tài khoản OAuth"),
        );
        return;
      }
      if (isCodexAgentIdentityAccount(selectedOAuthBindingAccount)) {
        setOauthBindingError(
          t(
            "codex.agentIdentityRegistration.oauthBindingUnsupported",
            "Tài khoản Agent Identity chỉ dành cho Dịch vụ API và không thể dùng làm tài khoản liên kết OAuth.",
          ),
        );
        return;
      }
      if (isCodexWebSessionAccount(selectedOAuthBindingAccount)) {
        setOauthBindingError(
          t(
            "codex.webSessionImport.oauthBindingUnsupported",
            "Web Session không dùng OAuth.",
          ),
        );
        return;
      }
      if (!isCodexOAuthBindingEligibleAccount(selectedOAuthBindingAccount)) {
        setOauthBindingError(
          t(
            "codex.api.oauthBinding.validationSubscriptionRequired",
            "Chỉ có thể liên kết tài khoản OAuth có refresh_token",
          ),
        );
        return;
      }

      const quotaReserve =
        oauthBindingTargetKind === "local_access"
          ? oauthBindingQuotaReserve
          : null;

      setOauthBindingSaving(true);
      try {
        if (oauthBindingTargetKind === "local_access") {
          const nextState =
            await codexLocalAccessService.updateCodexLocalAccessBoundOAuthAccount(
              selectedOAuthBindingAccount.id,
              quotaReserve,
            );
          setLocalAccessState(nextState);
        } else if (oauthBindingAccount) {
          await updateApiKeyBoundOAuthAccount(
            oauthBindingAccount.id,
            selectedOAuthBindingAccount.id,
          );
        }
        setMessage({
          text: t("codex.api.oauthBinding.saveSuccess", "Đã cập nhật liên kết OAuth"),
        });
        const shouldSwitch =
          oauthBindingTargetKind === "api_key_account" && oauthBindingAutoSwitch;
        const accountId = oauthBindingAccount?.id ?? "";
        resetOAuthBindingModal();
        if (shouldSwitch) {
          await executeCodexAccountSwitch(accountId);
        }
      } catch (err) {
        setOauthBindingError(
          t("codex.api.oauthBinding.saveFailed", {
            defaultValue: "Liên kết OAuth thất bại: {{error}}",
            error: String(err).replace(/^Error:\s*/, ""),
          }),
        );
      } finally {
        setOauthBindingSaving(false);
      }
    }, [
      executeCodexAccountSwitch,
      oauthBindingAccount,
      oauthBindingAutoSwitch,
      oauthBindingQuotaReserve,
      oauthBindingTargetKind,
      selectedOAuthBindingAccount,
      setMessage,
      setOauthBindingError,
      t,
      updateApiKeyBoundOAuthAccount,
      resetOAuthBindingModal,
    ]);

    const handleClearOAuthBinding = useCallback(async () => {
      if (!oauthBindingTargetKind) return;
      if (oauthBindingTargetKind === "api_key_account" && !oauthBindingAccount) {
        return;
      }

      setOauthBindingSaving(true);
      setOauthBindingError(null);
      try {
        if (oauthBindingTargetKind === "local_access") {
          const nextState =
            await codexLocalAccessService.updateCodexLocalAccessBoundOAuthAccount(
              null,
            );
          setLocalAccessState(nextState);
        } else if (oauthBindingAccount) {
          await updateApiKeyBoundOAuthAccount(oauthBindingAccount.id, null);
        }
        setMessage({
          text: t("codex.api.oauthBinding.clearSuccess", "Đã bỏ liên kết OAuth."),
        });
        resetOAuthBindingModal();
      } catch (err) {
        setOauthBindingError(
          t("codex.api.oauthBinding.clearFailed", {
            defaultValue: "Không thể bỏ liên kết OAuth: {{error}}",
            error: String(err).replace(/^Error:\s*/, ""),
          }),
        );
      } finally {
        setOauthBindingSaving(false);
      }
    }, [
      oauthBindingAccount,
      oauthBindingTargetKind,
      resetOAuthBindingModal,
      setMessage,
      setOauthBindingError,
      t,
      updateApiKeyBoundOAuthAccount,
    ]);

    const handleReauthorizeOAuthBinding = useCallback(() => {
      const targetAccountId = selectedOAuthBindingAccount?.id?.trim();
      if (!targetAccountId) return;
      const retryOAuthBinding = oauthBindingTargetKind
        ? {
            targetKind: oauthBindingTargetKind,
            targetAccountId: oauthBindingAccount?.id?.trim() || undefined,
            quotaReserve:
              oauthBindingTargetKind === "local_access"
                ? oauthBindingQuotaReserve
                : null,
          }
        : undefined;
      setReauthRetryOAuthBinding(retryOAuthBinding ?? null);
      resetOAuthBindingModal();
      requestCodexOpenAddAccount({
        tab: "oauth",
        targetAccountId,
        retryOAuthBinding,
      });
    }, [
      oauthBindingAccount,
      oauthBindingQuotaReserve,
      oauthBindingTargetKind,
      resetOAuthBindingModal,
      selectedOAuthBindingAccount,
      setReauthRetryOAuthBinding,
    ]);

    const findCachedCodexCliInstance = (
      bindAccountId: string,
      workingDir: string,
    ): InstanceProfile | null => {
      const normalizedWorkingDir = normalizePathForCompare(workingDir);
      return (
        codexInstanceStore.instances.find(
          (instance) =>
            !instance.isDefault &&
            (instance.launchMode ?? "app") === "cli" &&
            instance.bindAccountId === bindAccountId &&
            normalizePathForCompare(instance.workingDir) === normalizedWorkingDir,
        ) ?? null
      );
    };

    const buildCodexCliInstanceDraft = async (
      modal: CodexCliLaunchModalState,
      workingDir: string,
    ): Promise<{
      instanceId: string | null;
      draft: CodexCliInstanceDraft;
    }> => {
      const normalizedWorkingDir = normalizePathForCompare(workingDir);
      const bindAccountId =
        modal.target === "apiService"
          ? CODEX_API_SERVICE_BIND_ID
          : modal.bindAccountId || modal.accountId;
      const cached = findCachedCodexCliInstance(
        bindAccountId,
        normalizedWorkingDir,
      );
      if (cached) {
        return {
          instanceId: cached.id,
          draft: {
            name: cached.name,
            userDataDir: cached.userDataDir,
            workingDir:
              normalizePathForCompare(cached.workingDir) || normalizedWorkingDir,
            extraArgs: cached.extraArgs || "",
            bindAccountId,
          },
        };
      }

      let defaults = codexCliInstanceDefaultsRef.current;
      if (!defaults) {
        defaults = await codexInstanceService.getInstanceDefaults();
        codexCliInstanceDefaultsRef.current = defaults;
      }
      const instanceHash = md5(
        `${bindAccountId}|${normalizedWorkingDir}`,
      ).substring(0, 12);
      const instanceName = sanitizeCodexCliInstanceName(
        `${modal.accountLabel} CLI ${instanceHash.substring(0, 6)}`,
      );
      const directoryName =
        modal.target === "apiService"
          ? `cli-api-service-${instanceHash}`
          : `cli-${instanceHash}`;
      return {
        instanceId: null,
        draft: {
          name: instanceName,
          userDataDir: joinFilePath(defaults.rootDir, directoryName),
          workingDir: normalizedWorkingDir,
          extraArgs: "",
          bindAccountId,
        },
      };
    };

    const resolveCodexCliInstance = async (
      draft: CodexCliInstanceDraft,
    ): Promise<InstanceProfile> => {
      const cached = findCachedCodexCliInstance(
        draft.bindAccountId,
        draft.workingDir,
      );
      if (cached) return cached;

      const instances = await codexInstanceService.listInstances();
      const normalizedWorkingDir = normalizePathForCompare(draft.workingDir);
      const existing = instances.find(
        (instance) =>
          !instance.isDefault &&
          (instance.launchMode ?? "app") === "cli" &&
          instance.bindAccountId === draft.bindAccountId &&
          normalizePathForCompare(instance.workingDir) === normalizedWorkingDir,
      );
      if (existing) return existing;

      return await codexInstanceService.createInstance({
        name: draft.name,
        userDataDir: draft.userDataDir,
        workingDir: draft.workingDir,
        extraArgs: draft.extraArgs,
        bindAccountId: draft.bindAccountId,
        launchMode: "cli",
        copySourceInstanceId: "__default__",
        initMode: "cliConfig",
      });
    };

    const prepareCodexCliLaunch = async (
      modal: CodexCliLaunchModalState,
      workingDirOverride?: string,
    ): Promise<CodexCliLaunchModalState | null> => {
      const workingDir = (workingDirOverride ?? modal.workingDir).trim();
      if (!workingDir) {
        setCliLaunchModal((prev) =>
          prev
            ? {
                ...prev,
                workingDirError: t(
                  "instances.form.pathRequired",
                  "Vui lòng chọn thư mục phiên bản",
                ),
                executeError: null,
              }
            : prev,
        );
        return null;
      }

      setCliLaunchingAccountId(modal.accountId);
      setCliLaunchModal((prev) =>
        prev
          ? {
              ...prev,
              workingDir,
              workingDirError: null,
              preparing: true,
              copied: false,
              executeMessage: null,
              executeError: null,
            }
          : prev,
      );
      try {
        if (
          modal.target === "account" &&
          !accounts.some((item) => item.id === modal.accountId)
        ) {
          throw new Error(t("instances.quota.accountMissing", "Không tìm thấy tài khoản"));
        }
        const { instanceId, draft } = await buildCodexCliInstanceDraft(
          modal,
          workingDir,
        );
        const launchInfo =
          await codexInstanceService.previewCodexInstanceLaunchCommand({
            userDataDir: draft.userDataDir,
            workingDir: draft.workingDir,
            extraArgs: draft.extraArgs,
            terminal: selectedTerminal,
          });
        persistLastCodexCliWorkingDir(workingDir);
        const next: CodexCliLaunchModalState = {
          ...modal,
          instanceId,
          instanceDraft: draft,
          instanceName: draft.name,
          workingDir,
          workingDirError: null,
          launchCommand: launchInfo.launchCommand,
          terminalCommand: launchInfo.terminalCommand,
          runtimePrepared: false,
          preparing: false,
          copied: false,
          executing: false,
          executeMessage: null,
          executeError: null,
        };
        setCliLaunchModal((prev) =>
          prev && prev.accountId === modal.accountId ? next : prev,
        );
        return next;
      } catch (error) {
        setCliLaunchModal((prev) =>
          prev && prev.accountId === modal.accountId
            ? {
                ...prev,
                preparing: false,
                executing: false,
                executeMessage: null,
                executeError: isCodexLaunchCancelled(error) ? null : String(error).replace(/^Error:\s*/, ""),
              }
            : prev,
        );
        return null;
      } finally {
        setCliLaunchingAccountId(null);
      }
    };

    const openCodexCliLaunchModal = (
      target: "account" | "apiService",
      accountId: string,
      accountLabel: string,
      bindAccountId?: string,
    ) => {
      if (cliLaunchModal || cliLaunchingAccountId) return;
      setMessage(null);
      const modal: CodexCliLaunchModalState = {
        target,
        accountId,
        bindAccountId: bindAccountId || accountId,
        accountLabel,
        instanceId: null,
        instanceDraft: null,
        instanceName: t("common.loading", "Đang tải..."),
        workingDir: readLastCodexCliWorkingDir(),
        workingDirError: null,
        launchCommand: "",
        terminalCommand: "",
        runtimePrepared: false,
        preparing: false,
        copied: false,
        executing: false,
        executeMessage: null,
        executeError: null,
      };
      setCliLaunchModal(modal);
      if (modal.workingDir) {
        void prepareCodexCliLaunch(modal);
      }
    };

    // The preview goes on to the CLI launch; its dialog is defined further below, so a state connects them.
    useEffect(() => {
      if (!pendingCliLaunchTarget) return;
      const target = pendingCliLaunchTarget;
      setPendingCliLaunchTarget(null);
      openCodexCliLaunchModal(
        "account",
        target.accountId,
        target.accountLabel,
        target.bindAccountId,
      );
    }, [pendingCliLaunchTarget, openCodexCliLaunchModal]);

    const handleLaunchCodexCli = async (
      account: CodexAccount,
      launchOptions?: CodexLaunchPreviewLaunchOptions,
    ) => {
      const blockedReason = getCodexSwitchOrLaunchBlockedReason(account);
      if (blockedReason) {
        if (launchOptions) throw new Error(blockedReason);
        setMessage({
          text: blockedReason,
          tone: "error",
        });
        return;
      }
      if (isCodexWebSessionAccount(account)) {
        setMessage({
          text: t(
            "codex.webSessionImport.actionBlocked",
            "Web Session chỉ xem hạn mức.",
          ),
          tone: "error",
        });
       return;
     }
      if (launchOptions) {
        const launchAccount = isCodexApiKeyAccount(account) && launchOptions.providerAccessMode
          ? await updateAccountInstanceAccess(
              account.id,
              launchOptions.providerAccessMode,
              null,
              launchOptions.imageGenerationAccountIds,
              launchOptions.imageGenerationAccountModels,
            )
          : account;
        const presentation = buildCodexAccountPresentation(launchAccount, t);
        setLaunchPreviewCliIntent(false);
        openCodexCliLaunchModal(
          "account",
          launchAccount.id,
          presentation.displayName || launchAccount.email || launchAccount.id,
          resolveCodexProviderBindAccountId(launchAccount),
        );
        return;
      }
     // The account list opens the launch preview first; from the preview the confirmed settings go straight to the CLI dialog.
      restoreLaunchPreviewInstanceId(account.id);
      setLaunchPreviewCliIntent(true);
      setLaunchPreviewAccount(account);
    };

    const handleLaunchLocalAccessCli = (launchOptions?: CodexLaunchPreviewLaunchOptions) => {
      if (cliLaunchModal || cliLaunchingAccountId) return;
      if (!localAccessCollection) {
        if (launchOptions) throw new Error(t("codex.localAccess.testUnavailable", "URL dịch vụ API hiện tại không khả dụng"));
        setMessage({
          text: t("codex.localAccess.testUnavailable", "URL dịch vụ API hiện tại không khả dụng"),
          tone: "error",
        });
        return;
      }
      openCodexCliLaunchModal(
        "apiService",
        CODEX_API_SERVICE_BIND_ID,
        t("codex.localAccess.title", "Dịch vụ API"),
      );
    };

    const updateCodexCliWorkingDir = (workingDir: string) => {
      setCliLaunchModal((prev) =>
        prev
          ? {
              ...prev,
              workingDir,
              workingDirError: null,
              instanceId: null,
              instanceDraft: null,
              instanceName: t("common.loading", "Đang tải..."),
              launchCommand: "",
              terminalCommand: "",
              runtimePrepared: false,
              copied: false,
              executeMessage: null,
              executeError: null,
            }
          : prev,
      );
    };

    const handleChooseCodexCliWorkingDir = async () => {
      if (!cliLaunchModal || cliLaunchModal.preparing || cliLaunchModal.executing)
        return;
      const selected = await openFileDialog({
        directory: true,
        multiple: false,
        title: t("codex.cli.selectWorkingDir"),
      });
      if (!selected || typeof selected !== "string") return;
      const next = { ...cliLaunchModal, workingDir: selected };
      updateCodexCliWorkingDir(selected);
      await prepareCodexCliLaunch(next, selected);
    };

    const handleCopyCodexCliCommand = async (customCommand?: string) => {
      if (!cliLaunchModal || cliLaunchModal.preparing) return;
      const prepared = cliLaunchModal.terminalCommand
        ? cliLaunchModal
        : await prepareCodexCliLaunch(cliLaunchModal);
      if (!prepared) return;
      const runtime = prepared.runtimePrepared
        ? prepared
        : await prepareCodexCliRuntime(prepared);
      if (!runtime) return;
      try {
        const command = customCommand?.trim() && runtime.instanceId
          ? (await codexInstanceService.getCodexInstanceLaunchCommand(
              runtime.instanceId, selectedTerminal, customCommand,
            )).launchCommand
          : runtime.launchCommand || runtime.terminalCommand;
        await navigator.clipboard.writeText(command);
        setCliLaunchModal((prev) =>
          prev ? { ...prev, copied: true, executeError: null } : prev,
        );
        window.setTimeout(() => {
          setCliLaunchModal((prev) => (prev ? { ...prev, copied: false } : prev));
        }, 1200);
      } catch {
        setCliLaunchModal((prev) =>
          prev
            ? {
                ...prev,
                executeError: t(
                  "common.shared.export.copyFailed",
                  "Sao chép thất bại, vui lòng sao chép thủ công",
                ),
              }
            : prev,
        );
      }
    };

    async function prepareCodexCliRuntime(
      modal: CodexCliLaunchModalState,
    ): Promise<CodexCliLaunchModalState | null> {
      if (modal.runtimePrepared) return modal;
      setCliLaunchingAccountId(modal.accountId);
      setCliLaunchModal((prev) =>
        prev
          ? {
              ...prev,
              preparing: true,
              copied: false,
              executeMessage: null,
              executeError: null,
            }
          : prev,
      );
      try {
        if (
          modal.target === "account" &&
          !accounts.some((item) => item.id === modal.accountId)
        ) {
          throw new Error(t("instances.quota.accountMissing", "Không tìm thấy tài khoản"));
        }
        const draft =
          modal.instanceDraft ??
          (await buildCodexCliInstanceDraft(modal, modal.workingDir)).draft;
        let instanceId = modal.instanceId;
        if (!instanceId) {
          const instance = await resolveCodexCliInstance(draft);
          instanceId = instance.id;
        }
        const started = await codexInstanceService.startInstance(instanceId);
        const launchInfo =
          await codexInstanceService.getCodexInstanceLaunchCommand(
            started.id,
            selectedTerminal,
          );
        const next: CodexCliLaunchModalState = {
          ...modal,
          instanceId: started.id,
          instanceDraft: {
            name: started.name,
            userDataDir: started.userDataDir,
            workingDir:
              normalizePathForCompare(started.workingDir) || draft.workingDir,
            extraArgs: started.extraArgs || "",
            bindAccountId: started.bindAccountId || draft.bindAccountId,
          },
          instanceName: started.name,
          launchCommand: launchInfo.launchCommand,
          terminalCommand: launchInfo.terminalCommand,
          runtimePrepared: true,
          preparing: false,
          copied: false,
          executing: false,
          executeMessage: null,
          executeError: null,
        };
        setCliLaunchModal((prev) =>
          prev && prev.accountId === modal.accountId ? next : prev,
        );
        return next;
      } catch (error) {
        setCliLaunchModal((prev) =>
          prev && prev.accountId === modal.accountId
            ? {
                ...prev,
                preparing: false,
                executing: false,
                executeMessage: null,
                executeError: isCodexLaunchCancelled(error) ? null : String(error).replace(/^Error:\s*/, ""),
              }
            : prev,
        );
        return null;
      } finally {
        setCliLaunchingAccountId(null);
      }
    }

    const handleExecuteCodexCli = async (customCommand?: string) => {
      if (!cliLaunchModal || cliLaunchModal.preparing || cliLaunchModal.executing)
        return;
      const prepared = cliLaunchModal.terminalCommand
        ? cliLaunchModal
        : await prepareCodexCliLaunch(cliLaunchModal);
      if (!prepared) return;
      const runtime = prepared.runtimePrepared
        ? prepared
        : await prepareCodexCliRuntime(prepared);
      if (!runtime?.instanceId) return;
      setCliLaunchingAccountId(runtime.accountId);
      setCliLaunchModal((prev) =>
        prev
          ? {
              ...prev,
              executing: true,
              executeMessage: null,
              executeError: null,
            }
          : prev,
      );
      try {
        const result =
          await codexInstanceService.executeCodexInstanceLaunchCommand(
            runtime.instanceId,
            selectedTerminal,
            customCommand,
          );
        await codexInstanceStore.refreshInstances();
        setCliLaunchModal((prev) =>
          prev
            ? {
                ...prev,
                executing: false,
                executeMessage:
                  result || t("codex.cli.launchSuccess"),
              }
            : prev,
        );
      } catch (error) {
        setCliLaunchModal((prev) =>
          prev
            ? {
                ...prev,
                executing: false,
                executeError: isCodexLaunchCancelled(error) ? null : String(error).replace(/^Error:\s*/, ""),
              }
            : prev,
        );
      } finally {
        setCliLaunchingAccountId(null);
      }
    };

    useEffect(() => {
      const draft = cliLaunchModal?.instanceDraft;
      if (!draft || cliLaunchModal.preparing || cliLaunchModal.executing) return;
      let disposed = false;
      void codexInstanceService
        .previewCodexInstanceLaunchCommand({
          userDataDir: draft.userDataDir,
          workingDir: draft.workingDir,
          extraArgs: draft.extraArgs,
          terminal: selectedTerminal,
          launchCommand: cliLaunchModal.runtimePrepared
            ? cliLaunchModal.launchCommand
            : null,
        })
        .then((launchInfo) => {
          if (disposed) return;
          setCliLaunchModal((prev) =>
            prev && prev.instanceDraft?.userDataDir === draft.userDataDir
              ? {
                  ...prev,
                  launchCommand: launchInfo.launchCommand,
                  terminalCommand: launchInfo.terminalCommand,
                  copied: false,
                  executeMessage: null,
                  executeError: null,
                }
              : prev,
          );
        })
        .catch((error) => {
          if (disposed) return;
          setCliLaunchModal((prev) =>
            prev && prev.instanceDraft?.userDataDir === draft.userDataDir
              ? {
                  ...prev,
                  executeError: isCodexLaunchCancelled(error) ? null : String(error).replace(/^Error:\s*/, ""),
                }
              : prev,
          );
        });
      return () => {
        disposed = true;
      };
    }, [selectedTerminal]);

    /** Reads the local account of an instance and puts it into the current group. */
    const importCodexLocalAccount = async (
      instanceId: string | null,
    ): Promise<{ account: CodexAccount; apiServiceError: string | null }> => {
      const account = await codexService.importCodexFromLocal(instanceId);
      await fetchAccounts();
      await new Promise((resolve) => setTimeout(resolve, 180));
      await fetchAccounts();
      await assignCodexAccountsToTargetGroup([account]);
      await mergeCodexModelProviderApiKeysFromAccounts([account], { explicitImport: true });
      await emitAccountsChanged({
        platformId: "codex",
        reason: "import",
      });
      try {
        await syncImportedAccountsToApiService([account.id]);
      } catch (error) {
        return {
          account,
          apiServiceError: String(error).replace(/^Error:\s*/, ""),
        };
      }
      return { account, apiServiceError: null };
    };

    const reportCodexLocalImportSuccess = (account: CodexAccount) => {
      page.setAddStatus("success");
      page.setAddMessage(
        t("codex.import.successMsg", "Nhập thành công: {{email}}").replace(
          "{{email}}",
          maskAccountText(resolveCodexAccountDisplayName(account, t("common.apiKeyAccount"))),
        ),
      );
      setTimeout(() => {
        closeAddModal();
      }, 1200);
    };

    /** Reads the local account of an instance; the result is shown in the add dialog. */
    const importCodexLocalAccountDirectly = async (
      instanceId: string | null,
    ) => {
      page.setAddStatus("loading");
      page.setAddMessage(t("codex.import.importing", "Đang nhập tài khoản cục bộ..."));
      try {
        const { account, apiServiceError } =
          await importCodexLocalAccount(instanceId);
        if (apiServiceError) {
          page.setAddStatus("error");
          page.setAddMessage(
            t(
              "codex.importApiService.syncFailed",
              "Tài khoản đã được nhập nhưng không thể thêm vào dịch vụ API: {{error}}",
            ).replace("{{error}}", apiServiceError),
          );
          return;
        }
        reportCodexLocalImportSuccess(account);
      } catch (e) {
        page.setAddStatus("error");
        page.setAddMessage(
          t("common.shared.import.failedMsg", "Nhập thất bại: {{error}}").replace(
            "{{error}}",
            String(e).replace(/^Error:\s*/, ""),
          ),
        );
      }
    };

    /**
     * Imports the local account: at once with a single instance, otherwise after choosing one.
     *
     * The official client keeps its credentials per `CODEX_HOME`, so each instance has its own.
     */
    const handleImportFromLocal = async () => {
      page.setAddStatus("loading");
      page.setAddMessage(t("codex.import.importing", "Đang nhập tài khoản cục bộ..."));
      const instances = await codexInstanceStore.refreshInstances();
      const options = buildCodexLocalImportInstanceOptions(instances);
      if (options.length > 1) {
        // Several instances: the picker shows the state, so the add dialog does not stay at "importing".
        page.setAddStatus("idle");
        page.setAddMessage("");
        setLocalImportError(null);
        setLocalImportInstances(options);
        return;
      }
      await importCodexLocalAccountDirectly(options[0]?.id ?? null);
    };

    /** Reads the local account of the instance chosen in the picker. */
    const handleSelectLocalImportInstance = async (instanceId: string) => {
      setLocalImportBusy(true);
      setLocalImportError(null);
      try {
        const { account, apiServiceError } =
          await importCodexLocalAccount(instanceId);
        if (apiServiceError) {
          setLocalImportError(
            t(
              "codex.importApiService.syncFailed",
              "Tài khoản đã được nhập nhưng không thể thêm vào dịch vụ API: {{error}}",
            ).replace("{{error}}", apiServiceError),
          );
          return;
        }
        setLocalImportInstances(null);
        reportCodexLocalImportSuccess(account);
      } catch (e) {
        setLocalImportError(
          t("common.shared.import.failedMsg", "Nhập thất bại: {{error}}").replace(
            "{{error}}",
            String(e).replace(/^Error:\s*/, ""),
          ),
        );
      } finally {
        setLocalImportBusy(false);
      }
    };

    const handleCloseLocalImportInstancePicker = () => {
      setLocalImportInstances(null);
      setLocalImportError(null);
    };

    const startBatchImportFromPaths = async (
      paths: string[],
      checkQuota: boolean,
    ) => {
      cleanupBatchImportListeners();
      setBatchImportOpen(true);
      setBatchImportSessionId(null);
      setBatchImportProgress(null);
      setBatchImportPreview(null);
      setBatchImportSelectedIds([]);
      setBatchImportFilter("all");
      setBatchImportMinimumQuota(0);
      setBatchImportResult(null);
      setBatchImportError(null);
      setBatchImportFilePaths(paths);
      setBatchImportCheckQuota(checkQuota);
      setBatchImportBusy(true);
      batchImportSessionIdRef.current = "__pending__";

      try {
        const progressUnlisten =
          await listen<codexService.CodexBatchImportProgress>(
            "codex:batch-import-progress",
            (event) => {
              if (event.payload.sessionId !== batchImportSessionIdRef.current) {
                return;
              }
              setBatchImportProgress(event.payload);
              setBatchImportCheckQuota(event.payload.checkQuota);
            },
          );
        const completedUnlisten =
          await listen<codexService.CodexBatchImportPreview>(
            "codex:batch-import-completed",
            (event) => {
              if (event.payload.sessionId !== batchImportSessionIdRef.current) {
                return;
              }
              setBatchImportPreview(event.payload);
              setBatchImportCheckQuota(event.payload.checkQuota);
              setBatchImportProgress((current) =>
                current
                  ? {
                      ...current,
                      phase: event.payload.status,
                      checkQuota: event.payload.checkQuota,
                      current: event.payload.items.length,
                      total: event.payload.total,
                    }
                  : current,
              );
              setBatchImportSelectedIds((prev) => {
                const next = new Set(prev);
                for (const item of event.payload.items) {
                  if (
                    item.defaultSelected &&
                    item.selectable &&
                    (item.status === "ready" || item.status === "existing")
                  ) {
                    next.add(item.itemId);
                  }
                }
                return Array.from(next);
              });
              setBatchImportBusy(false);
            },
          );
        const previewUnlisten =
          await listen<codexService.CodexBatchImportPreview>(
            "codex:batch-import-preview",
            (event) => {
              if (event.payload.sessionId !== batchImportSessionIdRef.current) {
                return;
              }
              setBatchImportPreview(event.payload);
              setBatchImportCheckQuota(event.payload.checkQuota);
              setBatchImportSelectedIds((prev) => {
                const next = new Set(prev);
                for (const item of event.payload.items) {
                  if (
                    item.defaultSelected &&
                    item.selectable &&
                    (item.status === "ready" || item.status === "existing")
                  ) {
                    next.add(item.itemId);
                  }
                }
                return Array.from(next);
              });
            },
          );
        batchImportUnlistenersRef.current = [
          progressUnlisten,
          previewUnlisten,
          completedUnlisten,
        ];

        const started = await codexService.startCodexBatchImportFromFiles(
          paths,
          checkQuota,
        );
        batchImportSessionIdRef.current = started.sessionId;
        setBatchImportSessionId(started.sessionId);
        try {
          localStorage.setItem(
            CODEX_BATCH_IMPORT_SESSION_STORAGE_KEY,
            started.sessionId,
          );
        } catch {
          // ignore storage failures
        }
        // The backend starts scanning before this invoke resolves. A fast scan can
        // therefore emit its terminal event while the listener still filters on
        // __pending__. Re-read the now-addressable session to recover that event.
        try {
          const recoveredPreview = await codexService.getCodexBatchImportPreview(
            started.sessionId,
          );
          const recovery = recoverCodexBatchImportStartFromPreview(
            batchImportSessionIdRef.current,
            started.sessionId,
            recoveredPreview,
            batchImportSelectedIds,
          );
          if (recovery) {
            setBatchImportPreview(recovery.preview);
            setBatchImportCheckQuota(recovery.preview.checkQuota);
            setBatchImportSelectedIds(recovery.selectedIds);
            setBatchImportBusy(false);
          }
        } catch {
          // If this read fails, only later listener events follow their normal path;
          // it cannot recover terminal or error events that were already missed.
        }
      } catch (e) {
        cleanupBatchImportListeners();
        batchImportSessionIdRef.current = null;
        setBatchImportBusy(false);
        setBatchImportError(String(e).replace(/^Error:\s*/, ""));
      }
    };

    const handleImportFromFiles = async () => {
      try {
        const selected = await openFileDialog({
          multiple: true,
          filters: [{ name: "JSON", extensions: ["json"] }],
        });
        if (!selected || (Array.isArray(selected) && selected.length === 0)) {
          return;
        }
        const paths = Array.isArray(selected) ? selected : [selected];
        setBatchImportTargetGroupId(
          resolveValidCodexGroupId(codexAddTargetGroupId),
        );
        closeAddModal();
        // As in 1.3.0: the bulk import opens without checks; a check before the import is optional.
        await startBatchImportFromPaths(paths, false);
      } catch (e) {
        setBatchImportBusy(false);
        setBatchImportError(String(e).replace(/^Error:\s*/, ""));
      }
    };

    const handleBatchImportCheckQuotaChange = async (checkQuota: boolean) => {
      if (
        batchImportBusy ||
        batchImportResult ||
        checkQuota === batchImportCheckQuota
      ) {
        return;
      }
      setBatchImportCheckQuota(checkQuota);
      if (batchImportFilePaths.length === 0) {
        return;
      }
      // Parse again after the check option changed, so no old results stay.
      await startBatchImportFromPaths(batchImportFilePaths, checkQuota);
    };

    const handleCancelBatchImport = async () => {
      if (!batchImportSessionId) {
        return;
      }
      if (batchImportBusy) {
        try {
          await codexService.cancelCodexBatchImport(batchImportSessionId);
          setBatchImportProgress((current) =>
            current ? { ...current, phase: "cancelling" } : current,
          );
        } catch (e) {
          setBatchImportError(String(e).replace(/^Error:\s*/, ""));
        }
      }
    };

    const handleCloseBatchImport = async () => {
      if (batchImportResult) {
        resetBatchImportState();
        return;
      }
      // Minimize the dialog while scanning or parsing and go on in the background.
      if (batchImportBusy) {
        setBatchImportOpen(false);
        return;
      }
      // Nothing to choose: drop the task so its bar does not stay.
      const selectableCount = (batchImportPreview?.items ?? []).filter(
        (item) => item.selectable && item.status !== "invalid",
      ).length;
      if (!batchImportPreview || selectableCount === 0) {
        resetBatchImportState();
        return;
      }
      setBatchImportOpen(false);
    };

    const handleDismissBatchImportTask = () => {
      // Running: cancel, then clean up; idle or failed: drop it, so the bar can be closed (#1445)
      if (batchImportBusy && batchImportSessionId) {
        void (async () => {
          try {
            await codexService.cancelCodexBatchImport(batchImportSessionId);
          } catch {
            // ignore cancel failures and still clear UI
          }
          resetBatchImportState();
        })();
        return;
      }
      resetBatchImportState();
    };

    const toggleBatchImportItem = (itemId: string) => {
      if (!batchImportSelectableIdSet.has(itemId)) return;
      setBatchImportSelectedIds((prev) =>
        prev.includes(itemId)
          ? prev.filter((id) => id !== itemId)
          : [...prev, itemId],
      );
    };

    const selectAllBatchImportAccounts = () => {
      setBatchImportFilter("all");
      setBatchImportSelectedIds([...batchImportSelectableIdSet]);
    };

    const selectReadyBatchImportAccounts = () => {
      const items = batchImportPreview?.items ?? [];
      const ids = items
        .filter(
          (item) =>
            batchImportSelectableIdSet.has(item.itemId) &&
            (item.status === "ready" || item.status === "existing"),
        )
        .map((item) => item.itemId);
      setBatchImportFilter("ready");
      setBatchImportSelectedIds(ids);
    };

    const clearBatchImportSelection = () => {
      setBatchImportFilter("all");
      setBatchImportSelectedIds([]);
    };

    const handleConfirmBatchImport = async (
      options: { addToApiService?: boolean } = {},
    ) => {
      const selectedSelectableIds = batchImportSelectedIds.filter((id) =>
        batchImportSelectableIdSet.has(id),
      );
      if (!batchImportSessionId || selectedSelectableIds.length === 0) {
        setBatchImportError(
          t("codex.batchImport.noSelection", "Hãy chọn tài khoản trước"),
        );
        return;
      }
      setBatchImportBusy(true);
      setBatchImportError(null);
      setBatchImportProgress({
        sessionId: batchImportSessionId,
        phase: "importing",
        checkQuota: batchImportCheckQuota,
        current: 0,
        total: selectedSelectableIds.length,
        success: 0,
        failed: 0,
        quotaFailed: 0,
        existing: 0,
        currentLabel: null,
      });
      try {
        const result = await codexService.confirmCodexBatchImport(
          batchImportSessionId,
          selectedSelectableIds,
        );
        setBatchImportResult(result);
        let apiServiceError: string | null = null;
        await fetchAccounts();
        await assignCodexAccountsToTargetGroup(
          result.imported,
          batchImportTargetGroupId,
        );
        // If the file has groups, Rust saves new ones, so refresh the group cache (#2213).
        await reloadCodexGroups();
        // Optional bulk tags for this import batch (#1166)
        const batchTags = Array.from(
          new Set(
            batchImportTagsInput
              .split(/[,\s]+/)
              .map((tag) => tag.trim().toLowerCase())
              .filter(Boolean),
          ),
        ).slice(0, 10);
        if (batchTags.length > 0 && result.imported.length > 0) {
          await Promise.allSettled(
            result.imported.map(async (account) => {
              const existing = (account.tags || [])
                .map((tag) => tag.trim().toLowerCase())
                .filter(Boolean);
              const merged = Array.from(new Set([...existing, ...batchTags]));
              await store.updateAccountTags(account.id, merged);
            }),
          );
          await fetchAccounts();
        }
        if (result.imported.length > 0) {
          await mergeCodexModelProviderApiKeysFromAccounts(result.imported, { explicitImport: true });
          await emitAccountsChanged({
            platformId: "codex",
            reason: "import",
          });
        }

        if (options.addToApiService) {
          setLocalAccessSaving(true);
          try {
            const grants = result.imported.some(canChooseCodexServiceAuthorization) ? await listChatGptPlanAccounts() : [];
            const prepared = await prepareCodexServiceJoins(result.imported, grants, localAccessCollection?.accountIds ?? [], setLocalAccessState);
            if (prepared.resumedIds.length) { await ensureLocalAccessEntryVisible(); setImportApiServiceGuideCount(prepared.resumedIds.length); }
            if (prepared.localIds.length > 0) {
              const appended = await codexLocalAccessService.appendCodexLocalAccessAccounts(prepared.localIds);
              setLocalAccessState(appended.state);
              if (appended.syncedAccountIds.length > 0) {
                await ensureLocalAccessEntryVisible();
                setImportApiServiceGuideCount(appended.syncedAccountIds.length);
              }
            }
            window.dispatchEvent(new Event("codex-local-access-state-updated"));
            if (prepared.failures.length) throw new Error(prepared.failures.map(({ accountId, error }) => {
              const account = result.imported.find((candidate) => candidate.id === accountId);
              const label = maskAccountText(account ? resolveCodexAccountDisplayName(account, t("common.apiKeyAccount")) : accountId);
              const raw = String(error).replace(/^Error:\s*/, "");
              return `${label}: ${raw.startsWith("CHATGPT_PLAN_") ? t(chatGptPlanErrorKey(error)) : raw}`;
            }).join("\n"));
          } catch (apiError) {
            apiServiceError = t("codex.batchImport.addToApiServiceFailed",
              "Đã nhập nhưng việc thêm vào dịch vụ API không thành công: {{error}}")
              .replace("{{error}}", String(apiError).replace(/^Error:\s*/, ""));
          } finally { setLocalAccessSaving(false); }
        } else if (result.imported.length > 0) {
          try {
            await syncImportedAccountsToApiService(
              result.imported.map((account) => account.id),
            );
          } catch (error) {
            apiServiceError = t(
              "codex.importApiService.syncFailed",
              "Tài khoản đã được nhập nhưng không thể thêm vào dịch vụ API: {{error}}",
            ).replace("{{error}}", String(error).replace(/^Error:\s*/, ""));
          }
        }

        if (apiServiceError) {
          setBatchImportError(apiServiceError);
        }
        cleanupBatchImportListeners();
        try {
          localStorage.removeItem(CODEX_BATCH_IMPORT_SESSION_STORAGE_KEY);
        } catch {
          // ignore storage failures
        }
      } catch (e) {
        setBatchImportError(String(e).replace(/^Error:\s*/, ""));
      } finally {
        setBatchImportBusy(false);
      }
    };

    const handleResumeBatchImport = async () => {
      if (!batchImportSessionId || batchImportBusy) return;
      setBatchImportBusy(true);
      setBatchImportError(null);
      setBatchImportResult(null);
      try {
        await codexService.resumeCodexBatchImport(batchImportSessionId);
        setBatchImportProgress((current) =>
          current ? { ...current, phase: "scanning" } : current,
        );
        setBatchImportPreview((current) =>
          current ? { ...current, status: "scanning" } : current,
        );
      } catch (e) {
        setBatchImportBusy(false);
        setBatchImportError(String(e).replace(/^Error:\s*/, ""));
      }
    };

    const handleSelectApiProviderPreset = useCallback(
      (providerId: string) => {
        setApiProviderPresetId(providerId);
        setManagedProviderId("");
        setManagedProviderApiKeyId("");
        setApiModelCatalogError(null);
        if (selectedManagedProviderApiKey) {
          setApiKeyInput("");
        }
        if (providerId === CODEX_API_PROVIDER_CUSTOM_ID) {
          setApiBaseUrlInput("");
          setNewManagedProviderNameInput("");
          setApiModelCatalogInput("");
          setApiModelContextWindowsInput({});
          return;
        }
        const preset = findCodexApiProviderPresetById(providerId);
        if (!preset || preset.baseUrls.length === 0) return;
        setApiBaseUrlInput(preset.baseUrls[0]);
        setNewManagedProviderNameInput("");
        setApiModelCatalogInput((preset.modelCatalog ?? []).join("\n"));
        setApiModelContextWindowsInput({});
        if (providerId === OPENAI_OFFICIAL_PRESET_ID) {
          setApiSyncModelCatalogToCodex(false);
        }
      },
      [selectedManagedProviderApiKey],
    );

    const handleSelectManagedProvider = useCallback(
      (providerId: string) => {
        setApiProviderPresetId(CODEX_API_PROVIDER_CUSTOM_ID);
        setManagedProviderId(providerId);
        const provider = managedProviders.find((item) => item.id === providerId);
        if (!provider) return;
        setApiBaseUrlInput(provider.baseUrl);
        const effective = resolveCodexModelProviderForApiKey(provider, provider.apiKeys[0]?.apiKey);
        setApiModelCatalogInput((effective.modelCatalog ?? []).join("\n"));
        setApiModelContextWindowsInput(
          contextWindowDraftsFromRecord(
            effective.modelContextWindows,
            effective.modelCatalog ?? [],
          ),
        );
        setApiModelCatalogError(null);
        const firstKey = provider.apiKeys[0];
        if (firstKey) {
          setManagedProviderApiKeyId(firstKey.id);
          setApiKeyInput(firstKey.apiKey);
          setApiKeyInputVisible(false);
        } else {
          setManagedProviderApiKeyId("");
        }
        setNewManagedProviderNameInput(provider.name);
      },
      [managedProviders],
    );

    const handleSelectManagedProviderApiKey = useCallback(
      (apiKeyId: string) => {
        setManagedProviderApiKeyId(apiKeyId);
        if (!apiKeyId.trim()) {
          // Manual entry: clear prefilled secret so user can paste a new key.
          setApiKeyInput("");
          setApiKeyInputVisible(true);
          if (selectedManagedProvider) {
            setApiModelCatalogInput((selectedManagedProvider.modelCatalog ?? []).join("\n"));
            setApiModelContextWindowsInput(contextWindowDraftsFromRecord(selectedManagedProvider.modelContextWindows, selectedManagedProvider.modelCatalog ?? []));
          }
          return;
        }
        const key = selectedManagedProvider?.apiKeys.find(
          (item) => item.id === apiKeyId,
        );
        if (key) {
          const effective = resolveCodexModelProviderForApiKey(selectedManagedProvider!, key.apiKey);
          setApiModelCatalogInput((effective.modelCatalog ?? []).join("\n"));
          setApiModelContextWindowsInput(contextWindowDraftsFromRecord(effective.modelContextWindows, effective.modelCatalog ?? []));
          setApiKeyInput(key.apiKey);
          setApiKeyInputVisible(false);
        }
      },
      [selectedManagedProvider],
    );

    const handleApiKeyInputChange = useCallback(
      (value: string) => {
        setApiKeyInput(value);
        setApiModelCatalogError(null);
        if (
          selectedManagedProviderApiKey &&
          value.trim() !== selectedManagedProviderApiKey.apiKey.trim()
        ) {
          setManagedProviderApiKeyId("");
          const effective = selectedManagedProvider ? resolveCodexModelProviderForApiKey(selectedManagedProvider, value) : null;
          setApiModelCatalogInput((effective?.modelCatalog ?? []).join("\n"));
          setApiModelContextWindowsInput(contextWindowDraftsFromRecord(effective?.modelContextWindows, effective?.modelCatalog ?? []));
        }
      },
      [selectedManagedProvider, selectedManagedProviderApiKey],
    );

    const handleApiBaseUrlInputChange = useCallback(
      (value: string) => {
        setApiBaseUrlInput(value);
        setApiModelCatalogError(null);
        if (
          selectedManagedProvider &&
          !isSameHttpBaseUrl(selectedManagedProvider.baseUrl, value)
        ) {
          setManagedProviderId("");
          setManagedProviderApiKeyId("");
        }
      },
      [selectedManagedProvider],
    );

    const effectiveApiKeyInput = apiKeyInput.trim() || resolveOllamaLocalPlaceholderKey(apiBaseUrlInput);
    const apiModelFetchWireApi = resolveCodexProviderCapabilityProfile({
      presetId: apiProviderPresetId,
      baseUrl: apiBaseUrlInput,
      wireApi: selectedManagedProvider?.wireApi,
    }).wireApi;
    const apiModelFetchAuthScheme = selectedManagedProvider?.authScheme ?? "x-api-key";
    const apiModelFetchKey = JSON.stringify([apiBaseUrlInput.trim(), effectiveApiKeyInput, apiModelFetchWireApi, apiModelFetchAuthScheme]);
    const modelFetchState = useRef({ add: 0, edit: 0, addKey: "", editKey: "" });
    modelFetchState.current.addKey = apiModelFetchKey;
    useEffect(() => { setApiModelCatalogFetching(false); }, [apiModelFetchKey]);

    const handleFetchApiModelCatalog = useCallback(async () => {
      const apiKey = effectiveApiKeyInput;
      const baseUrl = apiBaseUrlInput.trim() || DEFAULT_CODEX_API_BASE_URL;
      if (!apiKey || !baseUrl) {
        setApiModelCatalogError(
          t(
            "codex.api.modelCatalog.fetchCredentialsRequired",
            "Hãy nhập API Key và Base URL trước.",
          ),
        );
        return;
      }
      setApiModelCatalogFetching(true);
      setApiModelCatalogError(null);
      const requestId = ++modelFetchState.current.add;
      const requestKey = apiModelFetchKey;
      const isCurrent = () => modelFetchState.current.add === requestId && modelFetchState.current.addKey === requestKey;
      try {
        const result = await listModelProviderModels({ baseUrl, apiKey, wireApi: apiModelFetchWireApi, authScheme: apiModelFetchAuthScheme });
        if (!isCurrent()) return;
        const models = parseApiModelCatalogText(
          result.models.map((model) => model.id).join("\n"),
        );
        if (models.length === 0) {
          setApiModelCatalogError(
            t(
              "codex.api.modelCatalog.fetchEmpty",
              "Nhà cung cấp không trả về mô hình nào. Danh sách hiện tại được giữ nguyên.",
            ),
          );
          return;
        }
        setApiModelCatalogInput(models.join("\n"));
      } catch (error) {
        if (!isCurrent()) return;
        setApiModelCatalogError(
          t("codex.api.modelCatalog.fetchFailed", {
            defaultValue: "Không thể lấy mô hình từ nhà cung cấp: {{error}}",
            error: String(error).replace(/^Error:\s*/, ""),
          }),
        );
      } finally {
        if (isCurrent()) setApiModelCatalogFetching(false);
      }
    }, [apiBaseUrlInput, effectiveApiKeyInput, apiModelFetchKey, apiModelFetchWireApi, apiModelFetchAuthScheme, t]);

    const closeQuickSwitchModal = useCallback(() => {
      if (quickSwitchSubmitting) return;
      setQuickSwitchAccountId(null);
      setQuickSwitchProviderId("");
      setQuickSwitchApiKeyId("");
      setQuickSwitchError(null);
    }, [quickSwitchSubmitting]);

    const openQuickSwitchProviderModal = useCallback(
      (account: CodexAccount) => {
        if (!isCodexApiKeyAccount(account)) return;
        const baseUrl = (account.api_base_url || "").trim();
        const apiKey = (account.openai_api_key || "").trim();
        const matchedProvider =
          findCodexModelProviderById(managedProviders, account.api_provider_id) ??
          findCodexModelProviderByBaseUrl(managedProviders, baseUrl);
        const fallbackProvider = matchedProvider ?? managedProviders[0] ?? null;
        const matchedApiKey = matchedProvider?.apiKeys.find(
          (item) => item.apiKey.trim() === apiKey,
        );
        const fallbackApiKey =
          matchedApiKey ?? fallbackProvider?.apiKeys[0] ?? null;

        setQuickSwitchAccountId(account.id);
        setQuickSwitchProviderId(fallbackProvider?.id ?? "");
        setQuickSwitchApiKeyId(fallbackApiKey?.id ?? "");
        setQuickSwitchError(null);
      },
      [managedProviders],
    );

    const handleSelectQuickSwitchProvider = useCallback(
      (providerId: string) => {
        setQuickSwitchProviderId(providerId);
        const provider = managedProviders.find((item) => item.id === providerId);
        setQuickSwitchApiKeyId(provider?.apiKeys[0]?.id ?? "");
        setQuickSwitchError(null);
      },
      [managedProviders],
    );

    const handleSelectQuickSwitchApiKey = useCallback((apiKeyId: string) => {
      setQuickSwitchApiKeyId(apiKeyId);
      setQuickSwitchError(null);
    }, []);

    const handleSubmitQuickSwitch = useCallback(async () => {
      if (!quickSwitchAccount) return;
      if (!selectedQuickSwitchProvider) {
        setQuickSwitchError(
          t("codex.quickSwitch.validation.providerRequired", "Vui lòng chọn nhà cung cấp."),
        );
        return;
      }
      if (!selectedQuickSwitchApiKey) {
        setQuickSwitchError(
          t("codex.quickSwitch.validation.apiKeyRequired", "Vui lòng chọn API Key."),
        );
        return;
      }

      setQuickSwitchSubmitting(true);
      setQuickSwitchError(null);
      try {
        const effective = resolveCodexModelProviderForApiKey(selectedQuickSwitchProvider, selectedQuickSwitchApiKey.apiKey);
        await updateApiKeyCredentials(
          quickSwitchAccount.id,
          selectedQuickSwitchApiKey.apiKey,
          selectedQuickSwitchProvider.baseUrl,
          "custom",
          selectedQuickSwitchProvider.id,
          selectedQuickSwitchProvider.name,
          effective.modelCatalog,
          effective.supportsVision,
          Object.fromEntries(
            Object.entries(
              effective.modelCapabilities ?? {},
            ).map(([model, capability]) => [
              model,
              capability.supportsVision === true,
            ]),
          ),
          effective.visionRoutingModel,
          selectedQuickSwitchProvider.wireApi ?? undefined,
          selectedQuickSwitchProvider.supportsWebsockets,
          quickSwitchAccount.api_sync_model_catalog_to_codex === true,
          resolveCodexModelProviderAccountName(
            selectedQuickSwitchProvider.name,
            selectedQuickSwitchApiKey.name,
          ),
          effective.modelContextWindows,
          effective.authScheme ?? "x-api-key",
        );
        setMessage({
          text: t("codex.quickSwitch.success", {
            defaultValue: "Đã chuyển sang nhà cung cấp: {{provider}}",
            provider: selectedQuickSwitchProvider.name,
          }),
        });
        setApiKeyUsageMap((previous) => {
          const next = { ...previous };
          delete next[quickSwitchAccount.id];
          return next;
        });
        setQuickSwitchAccountId(null);
        setQuickSwitchProviderId("");
        setQuickSwitchApiKeyId("");
        setQuickSwitchError(null);
      } catch (err) {
        setQuickSwitchError(
          t("codex.quickSwitch.failed", {
            defaultValue: "Không thể chuyển nhà cung cấp: {{error}}",
            error: String(err).replace(/^Error:\s*/, ""),
          }),
        );
      } finally {
        setQuickSwitchSubmitting(false);
      }
    }, [
      quickSwitchAccount,
      selectedQuickSwitchApiKey,
      selectedQuickSwitchProvider,
      setMessage,
      t,
      updateApiKeyCredentials,
    ]);

    const handleOpenProviderLink = useCallback(async (url: string) => {
      try {
        await openUrl(url);
      } catch {
        await navigator.clipboard.writeText(url).catch(() => {});
      }
    }, []);

    const handleApiKeyLogin = async (usageApiKey?: string) => {
      const validation = validateApiKeyCredentialInputs(
        effectiveApiKeyInput,
        apiBaseUrlInput,
      );
      if (!validation.ok) {
        page.setAddStatus("error");
        page.setAddMessage(validation.message);
        return;
      }
      if (apiSyncModelCatalogToCodex && apiModelCatalogDraft.length === 0) {
        setApiModelCatalogError(
          t(
            "codex.api.modelCatalog.syncRequiresModels",
            "Hãy lấy hoặc nhập ít nhất một mô hình trước khi đồng bộ với Codex.",
          ),
        );
        return;
      }
      const parsedWindows = parseContextWindowDrafts(
        apiModelContextWindowsInput,
        apiModelCatalogDraft,
      );
      if (!parsedWindows.ok) {
        setApiModelCatalogError(
          t(
            "codex.experimentalModelCatalog.models.validation.contextWindow",
            "Cửa sổ ngữ cảnh phải là số nguyên lớn hơn 0.",
          ),
        );
        return;
      }
      setApiModelCatalogError(null);
      const existingApiKeyAccount = accounts.find(
        (account) =>
          isCodexApiKeyAccount(account) &&
          account.openai_api_key?.trim() === validation.apiKey,
      );
      const providerPayload = {
        ...buildApiProviderPayload(
          apiBaseUrlInput,
          apiProviderPresetId,
          managedProviderId,
          newManagedProviderNameInput,
          selectedManagedProviderApiKey?.name,
          validation.apiKey,
        ),
        apiModelCatalog: apiModelCatalogDraft,
        apiModelContextWindows: parsedWindows.windows,
      };

      page.setAddStatus("loading");
      page.setAddMessage(t("common.shared.token.importing", "Đang nhập..."));
      try {
        let finalProviderPayload = providerPayload;
        if (
          validation.apiBaseUrl || providerPayload.apiProviderMode === "openai_builtin"
        ) {
          try {
            const savedProvider = await upsertCodexModelProviderFromCredential(mergeCodexModelProviderCredentialInput(
              selectedManagedProvider && isSameHttpBaseUrl(selectedManagedProvider.baseUrl, validation.apiBaseUrl || DEFAULT_CODEX_API_BASE_URL) ? selectedManagedProvider : null, {
              providerId: providerPayload.apiProviderId ?? null,
              previousProviderId: resolveManagedProviderIdForAccount(
                existingApiKeyAccount,
              ),
              providerName: providerPayload.apiProviderName ?? null,
              apiBaseUrl: validation.apiBaseUrl || DEFAULT_CODEX_API_BASE_URL,
              apiKey: validation.apiKey,
              usageApiKey: usageApiKey?.trim() || undefined,
              apiKeyName: providerPayload.accountName,
              modelCatalog: providerPayload.apiModelCatalog,
              modelContextWindows: providerPayload.apiModelContextWindows,
              wireApi: providerPayload.apiWireApi,
              supportsWebsockets: providerPayload.apiSupportsWebsockets,
            }));
            finalProviderPayload = {
              ...providerPayload,
              ...buildCodexModelProviderAccountSnapshot(savedProvider, selectedManagedProviderApiKey?.name, validation.apiKey),
              accountName: providerPayload.accountName || savedProvider.name,
            };
            // The account-list background refresh detects usage integration after persistence.
            await reloadManagedProviders();
          } catch (providerErr) {
            console.warn(
              "[CodexModelProviders] Không ghi được nhà cung cấp trước khi thêm tài khoản",
              providerErr,
            );
            throw providerErr;
          }
        }
        const account = await codexService.addCodexAccountWithApiKey(
          validation.apiKey,
          validation.apiBaseUrl,
          finalProviderPayload.apiProviderMode,
          finalProviderPayload.apiProviderId,
          finalProviderPayload.apiProviderName,
          finalProviderPayload.apiModelCatalog,
          finalProviderPayload.apiSupportsVision,
          finalProviderPayload.apiModelVisionSupport,
          finalProviderPayload.apiVisionRoutingModel,
          finalProviderPayload.accountName,
          finalProviderPayload.apiWireApi,
          finalProviderPayload.apiSupportsWebsockets,
          apiSyncModelCatalogToCodex,
          parsedWindows.windows,
          selectedManagedProvider?.authScheme,
        );
        prefetchCodexLaunchModels(account);
        await fetchAccounts();
        await fetchCurrentAccount();
        await assignCodexAccountsToTargetGroup([account]);
        await emitAccountsChanged({
          platformId: "codex",
          reason: "import",
        });
        try {
          await syncImportedAccountsToApiService([account.id]);
        } catch (error) {
          page.setAddStatus("error");
          page.setAddMessage(
            t(
              "codex.importApiService.syncFailed",
              "Tài khoản đã được nhập nhưng không thể thêm vào dịch vụ API: {{error}}",
            ).replace("{{error}}", String(error).replace(/^Error:\s*/, "")),
          );
          return;
        }
        page.setAddStatus("success");
        page.setAddMessage(
          `${t("codex.import.successMsg", "Nhập thành công: {{email}}").replace(
            "{{email}}",
            maskAccountText(resolveCodexAccountDisplayName(account, t("common.apiKeyAccount"))),
          )}${
            Object.keys(parsedWindows.windows).length > 0 ||
            apiSyncModelCatalogToCodex
              ? ` ${t("codex.api.modelCatalog.launchHint", "Khởi chạy Codex từ Workspace bằng tài khoản này để áp dụng các thiết lập mô hình đã lưu.")}`
              : ""
          }`,
        );
        setApiKeyInput("");
        setApiBaseUrlInput("");
        setApiProviderPresetId(CODEX_API_PROVIDER_CUSTOM_ID);
        setManagedProviderId("");
        setManagedProviderApiKeyId("");
        setNewManagedProviderNameInput("");
        setTimeout(() => {
          closeAddModal();
        }, 1200);
      } catch (e) {
        page.setAddStatus("error");
        page.setAddMessage(
          t("common.shared.token.importFailedMsg", "Nhập thất bại: {{error}}").replace(
            "{{error}}",
            String(e).replace(/^Error:\s*/, ""),
          ),
        );
      }
    };

    const performTokenImport = async (rawContent: string) => {
      const trimmed = rawContent.trim();
      if (!trimmed) {
        page.setAddStatus("error");
        page.setAddMessage(
          t("common.shared.token.empty", "Vui lòng nhập Token hoặc JSON"),
        );
        return;
      }
      const payloads = splitCodexImportPayloads(trimmed);
      if (payloads.length === 0) {
        page.setAddStatus("error");
        page.setAddMessage(
          t("common.shared.token.empty", "Vui lòng nhập Token hoặc JSON"),
        );
        return;
      }

      setImporting(true);
      setTokenImportProgress({ current: 0, total: payloads.length });
      page.setAddStatus("loading");
      try {
        const imported: CodexAccount[] = [];
        const failures: string[] = [];
        for (let index = 0; index < payloads.length; index += 1) {
          const current = index + 1;
          setTokenImportProgress({ current, total: payloads.length });
          page.setAddMessage(
            t("common.shared.externalImport.statusImporting", {
              current,
              total: payloads.length,
              defaultValue: "Đang nhập tài khoản {{current}} / {{total}}",
            }),
          );
          try {
            imported.push(
              ...(await codexService.importCodexFromJson(payloads[index])),
            );
          } catch (error) {
            failures.push(
              `${current}: ${String(error).replace(/^Error:\s*/, "")}`,
            );
          }
        }
        if (imported.length === 0) {
          throw new Error(failures.join("; ") || "Không đọc được nội dung nhập");
        }
        await fetchAccounts();
        await assignCodexAccountsToTargetGroup(imported);
        await mergeCodexModelProviderApiKeysFromAccounts(imported, { explicitImport: true });
        if (imported.length > 0) {
          await emitAccountsChanged({
            platformId: "codex",
            reason: "import",
          });
        }
        try {
          const accountIdsToSync = resolveImportedCodexAccountIdsForLocalAccess(
            imported,
            syncImportedToApiService,
            false,
          );
          const syncResult = await syncImportedAccountsToApiService(
            accountIdsToSync,
            false,
          );
          if (failures.length > 0) {
            page.setAddStatus("error");
            page.setAddMessage(
              t("codex.token.importPartial", {
                success: imported.length,
                failed: failures.length,
                errors: failures.slice(0, 3).join("; "),
                defaultValue:
                  "Đã nhập xong. Thành công: {{success}}, thất bại: {{failed}}. {{errors}}",
              }),
            );
            return;
          }
          page.setAddStatus("success");
          page.setAddMessage(
            t(
              "common.shared.token.importSuccessMsg",
              "Đã nhập {{count}} tài khoản",
            ).replace("{{count}}", String(imported.length)),
          );
          if (syncResult && syncResult.syncedAccountIds.length > 0) {
            closeAddModal();
          } else {
            setTimeout(() => {
              closeAddModal();
            }, 1200);
          }
        } catch (error) {
          page.setAddStatus("error");
          page.setAddMessage(
            t(
              "codex.importApiService.syncFailed",
              "Tài khoản đã được nhập nhưng không thể thêm vào dịch vụ API: {{error}}",
            ).replace("{{error}}", String(error).replace(/^Error:\s*/, "")),
          );
        }
      } catch (e) {
        page.setAddStatus("error");
        page.setAddMessage(
          t("common.shared.token.importFailedMsg", "Nhập thất bại: {{error}}").replace(
            "{{error}}",
            String(e).replace(/^Error:\s*/, ""),
          ),
        );
      } finally {
        setImporting(false);
        setTokenImportProgress(null);
      }
    };

    const handleTokenImport = async () => {
      const trimmed = tokenInput.trim();
      if (!trimmed) {
        page.setAddStatus("error");
        page.setAddMessage(
          t("common.shared.token.empty", "Vui lòng nhập Token hoặc JSON"),
        );
        return;
      }
      const webSessions = findCodexWebSessionImports(trimmed);
      if (webSessions.length > 0) {
        page.setAddStatus("idle");
        page.setAddMessage("");
        setPendingWebSessionImport({
          content: trimmed,
          accountLabels: webSessions.map((item) => item.label),
        });
        return;
      }
      await performTokenImport(trimmed);
    };

    const clearInlineRename = useCallback(() => {
      setEditingApiKeyNameId(null);
      setEditingApiKeyNameValue("");
    }, []);

    const handleAccountNameDoubleClick = useCallback((account: CodexAccount) => {
      if (!isCodexApiKeyAccount(account)) return;
      inlineRenameDiscardRef.current = false;
      setEditingApiKeyNameId(account.id);
      setEditingApiKeyNameValue(
        resolveCodexAccountDisplayName(account, t("common.apiKeyAccount")),
      );
    }, [t]);

    const handleSubmitInlineRename = useCallback(
      async (account: CodexAccount) => {
        if (inlineRenameDiscardRef.current) {
          inlineRenameDiscardRef.current = false;
          return;
        }
        if (!isCodexApiKeyAccount(account)) return;
        if (editingApiKeyNameId !== account.id) return;

        const nextName = editingApiKeyNameValue.trim();
        const currentName = (account.account_name || "").trim();
        const fallbackName = resolveCodexAccountDisplayName(account, t("common.apiKeyAccount"));
        const unchanged =
          nextName === currentName || nextName === fallbackName;
        if (unchanged) {
          clearInlineRename();
          return;
        }

        setSavingApiKeyNameId(account.id);
        try {
          await updateAccountName(account.id, nextName);
          setMessage({ text: t("codex.apiKey.renameSuccess", "Đã đổi tên") });
        } catch (e) {
          setMessage({
            text: `${t("codex.apiKey.renameFailed", "Đổi tên thất bại")}: ${String(e)}`,
            tone: "error",
          });
        } finally {
          setSavingApiKeyNameId(null);
          clearInlineRename();
        }
      },
      [
        clearInlineRename,
        editingApiKeyNameId,
        editingApiKeyNameValue,
        setMessage,
        t,
        updateAccountName,
      ],
    );

    const toggleAccountApiKeyVisible = useCallback((accountId: string) => {
      setVisibleApiKeyAccountIds((prev) => {
        const next = new Set(prev);
        if (next.has(accountId)) {
          next.delete(accountId);
        } else {
          next.add(accountId);
        }
        return next;
      });
    }, []);

    const resolveApiKeyDisplayText = useCallback(
      (account: CodexAccount, visible: boolean) => {
        const apiKey = (account.openai_api_key || "").trim();
        if (!apiKey) return t("common.none", "Không có");
        return visible ? apiKey : maskCodexApiKey(apiKey);
      },
      [t],
    );

    const renderApiKeyRevealLine = useCallback(
      (account: CodexAccount): ReactElement => {
        const visible = visibleApiKeyAccountIds.has(account.id);
        const label = t("codex.addModal.token", "API Key");
        const value = resolveApiKeyDisplayText(account, visible);
        const line = `${label}: ${value}`;
        const actionLabel = visible
          ? t("codex.api.hideApiKey", "Ẩn API Key")
          : t("codex.api.showApiKey", "Hiện API Key");
        return (
          <button
            type="button"
            className="codex-api-key-reveal-line"
            onClick={() => toggleAccountApiKeyVisible(account.id)}
            title={
              visible
                ? line
                : t("codex.api.apiKeyHiddenHint", "API Key đã bị ẩn. Nhấp để hiển thị.")
            }
            aria-label={actionLabel}
          >
            <span className="codex-login-subline">{line}</span>
            {visible ? <EyeOff size={12} /> : <Eye size={12} />}
          </button>
        );
      },
      [
        resolveApiKeyDisplayText,
        t,
        toggleAccountApiKeyVisible,
        visibleApiKeyAccountIds,
      ],
    );

    const renderOAuthBindingLine = useCallback(
      (account: CodexAccount): ReactElement => {
        const boundAccount = resolveBoundOAuthAccount(account);
        const label = t("codex.api.oauthBinding.label", "Liên kết OAuth");
        const value = boundAccount
          ? maskAccountText(
              boundAccount.account_name || boundAccount.email || boundAccount.id,
            )
          : t("codex.api.oauthBinding.unbound", "Chưa liên kết");
        const line = `${label}: ${value}`;
        const boundOAuthNeedsReauth = Boolean(boundAccount?.requires_reauth);
        const boundOAuthIssueText =
          boundAccount?.reauth_reason?.trim() ||
          t(
            "codex.switchAuth.reauthorizeDescription",
            "Không thể làm mới thông tin đăng nhập và access_token không còn dùng được cho dịch vụ API. Hãy ủy quyền lại tài khoản để tiếp tục.",
          );
        return (
          <div className="account-sub-line codex-provider-inline-line codex-oauth-binding-line">
            <span
              className="codex-login-subline codex-provider-inline-text"
              title={line}
            >
              {line}
            </span>
            {boundOAuthNeedsReauth && (
              <span
                className="codex-status-pill quota-error"
                title={boundOAuthIssueText}
              >
                <CircleAlert size={12} />
                {t("codex.authError.badge", "Lỗi ủy quyền")}
              </span>
            )}
            {boundOAuthNeedsReauth && boundAccount && (
              <button
                type="button"
                className="codex-provider-inline-switch codex-oauth-binding-action"
                onClick={() => openCodexAddModal("oauth", boundAccount)}
                title={t("common.reauthorize", "Ủy quyền lại")}
              >
                <RefreshCw size={11} />
                {t("common.reauthorize", "Ủy quyền lại")}
              </button>
            )}
            <button
              type="button"
              className="codex-provider-inline-switch codex-oauth-binding-action"
              onClick={() => openOAuthBindingModal(account)}
              title={t("codex.api.oauthBinding.action", "Liên kết OAuth")}
            >
              <Link2 size={11} />
              {t("codex.api.oauthBinding.actionShort", "Liên kết")}
            </button>
          </div>
        );
      },
      [
        maskAccountText,
        openCodexAddModal,
        openOAuthBindingModal,
        resolveBoundOAuthAccount,
        t,
      ],
    );

    const resolveApiProviderDisplayName = useCallback(
      (account: CodexAccount): string => {
        if (isCodexRemoteGateway(account, apiKeyUsageMap[account.id]?.summary)) {
          return t('common.apiBudget.gatewayName');
        }
        const providerMode = inferCodexAccountProviderMode(account);
        if (providerMode === "openai_builtin") {
          const fallback = findCodexApiProviderPresetById(
            OPENAI_OFFICIAL_PRESET_ID,
          );
          return fallback
            ? t(`codex.api.providers.${fallback.id}.name`, fallback.name)
            : t("common.none", "Không có");
        }
        if (account.api_provider_name?.trim()) {
          return account.api_provider_name.trim();
        }
        const baseUrl = (account.api_base_url || "").trim();
        const matchedProvider = findCodexModelProviderByBaseUrl(
          managedProviders,
          baseUrl,
        );
        if (matchedProvider) return matchedProvider.name;
        const preset = findCodexApiProviderPresetById(
          resolveCodexApiProviderPresetId(baseUrl),
        );
        if (preset)
          return t(`codex.api.providers.${preset.id}.name`, preset.name);
        return t("codex.api.provider.custom", "Tùy chỉnh");
      },
      [apiKeyUsageMap, managedProviders, t],
    );

    const resolveUsageProviderForApiKeyAccount = useCallback(
      (account: CodexAccount): CodexModelProvider | null => {
        if (!isCodexApiKeyAccount(account)) {
          return null;
        }
        const provider =
          findCodexModelProviderById(managedProviders, account.api_provider_id) ??
          findCodexModelProviderByBaseUrl(
            managedProviders,
            resolveAccountUsageBaseUrl(account),
          );
        return provider ?? null;
      },
      [managedProviders],
    );

    const refreshApiKeyUsage = useCallback(
      async (
        account: CodexAccount,
        provider?: CodexModelProvider | null,
      ): Promise<CodexAccountRefreshOutcome | undefined> => {
        const targetProvider =
          provider ?? resolveUsageProviderForApiKeyAccount(account);
        const cachedSummary = readCodexApiKeyUsageCache()[account.id]?.summary;
        if (!isCodexApiKeyUsageQueryEligible(account, targetProvider?.customUsage ? "custom" : targetProvider?.integrationType, cachedSummary)) return;
        const apiKey = (account.openai_api_key || "").trim();
        const baseUrl =
          resolveAccountUsageBaseUrl(account, targetProvider?.baseUrl);
        if (hideRelayQuota && !canShowCodexProviderBalance(true, baseUrl, cachedSummary?.mode)) return;
        const usageConfig = resolveOpenAIUsageConfig(targetProvider, apiKey);
        const sourceBinding = usageConfig?.binding ?? customProviderUsageBinding(targetProvider);
        if (!baseUrl || !apiKey || (isOpenAIOfficialUsageAccount(account, baseUrl) && !usageConfig)) return;
        const queryId = sourceBinding ? `${account.id}:${sourceBinding}` : account.id;
        if (apiKeyUsageInFlightRef.current.has(queryId)) return;
        apiKeyUsageInFlightRef.current.add(queryId);
        setApiKeyUsageMap((previous) => ({
          ...previous,
          [account.id]: {
            ...previous[account.id],
            loading: true,
            sourceBinding,
            summary: previous[account.id]?.sourceBinding === sourceBinding ? previous[account.id]?.summary : undefined,
            error: undefined,
            unavailable: false,
          },
        }));
        try {
          const summary = await queryCodexModelProviderUsage({
            baseUrl,
            apiKey,
            accountId: account.id,
            usageApiKey: usageConfig?.apiKey,
            integrationType: targetProvider?.integrationType ?? null,
            customUsage: customProviderUsageForRequest(targetProvider),
          });
          const updatedAt = Date.now();
          setApiKeyUsageMap((previous) => previous[account.id]?.sourceBinding !== sourceBinding ? previous : ({
            ...previous,
            [account.id]: { loading: false, sourceBinding, summary, updatedAt },
          }));
          if (
            targetProvider &&
            (summary.mode === "sub2api" || summary.mode === "new_api") &&
            summary.mode !== targetProvider.integrationType
          ) {
            void saveCodexModelProviderDetectedIntegrationType(
              targetProvider.id,
              summary.mode,
            ).then(() => reloadManagedProviders()).catch((error) => {
              console.warn('Failed to save detected provider usage integration:', error);
            });
          }
          return { ok: true };
        } catch (error) {
          const updatedAt = Date.now();
          setApiKeyUsageMap((previous) => previous[account.id]?.sourceBinding !== sourceBinding ? previous : ({
            ...previous,
            [account.id]: isRelayBalanceDisabledError(error) ? { ...previous[account.id], loading: false } : {
              loading: false,
              sourceBinding,
              summary: previous[account.id]?.sourceBinding === sourceBinding ? previous[account.id]?.summary : undefined,
              error: isModelProviderUsageUnavailableError(error)
                ? undefined
                : String(error).replace(/^Error:\s*/, ""),
              unavailable: isModelProviderUsageUnavailableError(error),
              updatedAt,
            },
          }));
          return { ok: false, error };
        } finally {
          apiKeyUsageInFlightRef.current.delete(queryId);
        }
      },
      [hideRelayQuota, reloadManagedProviders, resolveUsageProviderForApiKeyAccount],
    );

    const canRefreshApiKeyUsage = useCallback(
      (account: CodexAccount, provider?: CodexModelProvider | null): boolean => {
        const targetProvider =
          provider ?? resolveUsageProviderForApiKeyAccount(account);
        const summary = apiKeyUsageMap[account.id]?.summary;
        if (!isCodexApiKeyUsageQueryEligible(account, targetProvider?.customUsage ? "custom" : targetProvider?.integrationType, summary)) return false;
        const apiKey = (account.openai_api_key || "").trim();
        const baseUrl =
          resolveAccountUsageBaseUrl(account, targetProvider?.baseUrl);
        return Boolean(apiKey && baseUrl
          && canShowCodexProviderBalance(hideRelayQuota, baseUrl, summary?.mode)
          && (!isOpenAIOfficialUsageAccount(account, baseUrl) || resolveOpenAIUsageConfig(targetProvider, apiKey)));
      },
      [apiKeyUsageMap, hideRelayQuota, resolveUsageProviderForApiKeyAccount],
    );

    const shouldAutoRefreshApiKeyUsage = useCallback(
      (account: CodexAccount, provider?: CodexModelProvider | null): boolean => {
        if (!canRefreshApiKeyUsage(account, provider)) {
          return false;
        }
        const state = apiKeyUsageMap[account.id];
        if (state?.loading || apiKeyUsageInFlightRef.current.has(account.id)) {
          return false;
        }
        const targetProvider = provider ?? resolveUsageProviderForApiKeyAccount(account);
        const binding = resolveOpenAIUsageConfig(targetProvider, account.openai_api_key ?? '')?.binding ?? customProviderUsageBinding(targetProvider);
        if ((binding || state?.sourceBinding?.startsWith("custom:")) && state?.sourceBinding !== binding) return true;
        if (state?.unavailable) {
          return (
            (isDeepSeekAccount(account) || isOpenAIOfficialUsageAccount(account) || isApiKeyFunUsageAccount(account) ||
              isMoonshotBalanceUrl(account.api_base_url)) &&
            !state.summary &&
            !deepSeekUsageRetryIdsRef.current.has(account.id)
          );
        }
        return !state?.updatedAt;
      },
      [apiKeyUsageMap, canRefreshApiKeyUsage, resolveUsageProviderForApiKeyAccount],
    );

    useEffect(() => {
      const onConfigChanged = (event: Event) => {
        const { providerId, apiKeyId, binding } = (event as CustomEvent<{ providerId: string; apiKeyId: string; binding: string }>).detail;
        const prefix = `${providerId}:${apiKeyId}:`;
        void reloadManagedProviders().then(() => setApiKeyUsageMap(previous => Object.fromEntries(
          Object.entries(previous).map(([id, state]) => [id, state.sourceBinding?.startsWith(prefix) && state.sourceBinding !== binding ? { loading: false } : state]),
        )));
      };
      window.addEventListener(OPENAI_USAGE_CONFIG_CHANGED_EVENT, onConfigChanged);
      return () => window.removeEventListener(OPENAI_USAGE_CONFIG_CHANGED_EVENT, onConfigChanged);
    }, [reloadManagedProviders]);

    const refreshApiKeyUsageByAccountId = useCallback(
      async (accountId: string, options?: { force?: boolean }) => {
        const account = accounts.find((item) => item.id === accountId);
        if (!account) return;
        const provider = resolveUsageProviderForApiKeyAccount(account);
        if (
          options?.force === false &&
          !shouldAutoRefreshApiKeyUsage(account, provider)
        ) {
          return;
        }
        await refreshApiKeyUsage(account, provider);
      },
      [
        accounts,
        refreshApiKeyUsage,
        resolveUsageProviderForApiKeyAccount,
        shouldAutoRefreshApiKeyUsage,
      ],
    );

    useEffect(() => {
      writeCodexApiKeyUsageCache(apiKeyUsageMap);
    }, [apiKeyUsageMap]);

    useEffect(() => {
      let active = true;
      let running = false;
      const refresh = async () => {
        if (document.hidden || running) return;
        running = true;
        const cache = readCodexApiKeyUsageCache();
        const remoteAccounts = accounts.filter(account => cache[account.id]?.summary?.cockpit);
        let index = 0;
        try {
          await Promise.all(Array.from({ length: 2 }, async () => {
            while (active && !document.hidden && index < remoteAccounts.length) {
              await refreshApiKeyUsage(remoteAccounts[index++]);
            }
          }));
        } finally { running = false; }
      };
      const timer = window.setInterval(() => { void refresh().catch(() => {}); }, 30_000);
      return () => { active = false; window.clearInterval(timer); };
    }, [accounts, refreshApiKeyUsage]);

    useEffect(() => {
      for (const account of accounts) {
        const provider = resolveUsageProviderForApiKeyAccount(account);
        if (!shouldAutoRefreshApiKeyUsage(account, provider)) continue;
        if (isDeepSeekAccount(account) || isOpenAIOfficialUsageAccount(account) || isApiKeyFunUsageAccount(account) ||
          isMoonshotBalanceUrl(account.api_base_url)) {
          deepSeekUsageRetryIdsRef.current.add(account.id);
        }
        void refreshApiKeyUsage(account, provider);
      }
    }, [
      accounts,
      refreshApiKeyUsage,
      resolveUsageProviderForApiKeyAccount,
      shouldAutoRefreshApiKeyUsage,
    ]);

    useEffect(() => {
      const syncUsageCache = () => setApiKeyUsageMap(readCodexApiKeyUsageCache());
      window.addEventListener(
        CODEX_API_KEY_USAGE_REFRESHED_EVENT,
        syncUsageCache,
      );
      return () =>
        window.removeEventListener(
          CODEX_API_KEY_USAGE_REFRESHED_EVENT,
          syncUsageCache,
        );
    }, []);

    useEffect(() => {
      if (!accountsLoaded) return;
      const accountIds = new Set(accounts.map((account) => account.id));
      setApiKeyUsageMap((previous) => {
        let changed = false;
        const next: Record<string, CodexApiKeyUsageState> = {};
        for (const [accountId, state] of Object.entries(previous)) {
          if (accountIds.has(accountId)) {
            next[accountId] = state;
          } else {
            changed = true;
          }
        }
        return changed ? next : previous;
      });
    }, [accounts, accountsLoaded, setApiKeyUsageMap]);

    useCodexAccountSync({ refreshApiKeyUsageByAccountId });

    // The quota formatting has its own hook with the same signatures.
    const {
      formatApiKeyUsageMoney,
      formatApiKeyUsageQuotaValue,
      formatApiKeyUsagePercent,
      formatApiKeyUsageDetailLabel,
      formatApiKeyUsageDetailValue,
      findApiKeyUsageDetail,
      formatApiKeyUsageDetailByKey,
    } = useCodexApiKeyUsageFormatting(t, formatDate);

    // The quota panel has its own module; only its data is prepared here.
    const renderApiKeyUsagePanel = useCallback(
      (
        account: CodexAccount,
        provider: CodexModelProvider | null,
        variant: "card" | "table" = "card",
      ): ReactElement =>
        renderCodexApiKeyUsagePanel({
          account,
          provider,
          variant,
          usageState: apiKeyUsageMap[account.id],
          onRefresh: () => { void refreshApiKeyUsage(account, provider); },
          t,
          formatApiKeyUsagePercent,
          formatApiKeyUsageMoney,
          formatApiKeyUsageQuotaValue,
          formatApiKeyUsageDetailLabel,
          formatApiKeyUsageDetailValue,
          formatApiKeyUsageDetailByKey,
          findApiKeyUsageDetail,
        }),
      [
        apiKeyUsageMap,
        refreshApiKeyUsage,
        formatApiKeyUsagePercent,
        formatApiKeyUsageMoney,
        formatApiKeyUsageQuotaValue,
        formatApiKeyUsageDetailLabel,
        formatApiKeyUsageDetailValue,
        formatApiKeyUsageDetailByKey,
        findApiKeyUsageDetail,
        t,
      ],
    );

    const apiKeyEditorRead = useAccountFormLoad();
    const [apiKeyEditorReadError, setApiKeyEditorReadError] = useState<string | null>(null);
    const { start: loadApiKeyEditor, reset: resetApiKeyEditorRead } = apiKeyEditorRead;
    const closeApiKeyCredentialsModal = useCallback(() => {
      resetApiKeyEditorRead();
      setEditingApiKeyCredentialsId(null);
    }, [resetApiKeyEditorRead, setEditingApiKeyCredentialsId]);
    const openApiKeyCredentialsModal = useCallback((account: CodexAccount) => {
      if (!isCodexApiKeyAccount(account)) return;
      loadApiKeyEditor(async () => {
        const live = await readCodexAccountForEditing(account);
        if (!isCodexApiKeyAccount(live)) throw new Error(t('common.failed'));
        return live.id;
      }, setEditingApiKeyCredentialsId, error => setApiKeyEditorReadError(error ?
        t('messages.actionFailed', { action: t('common.apiKeyAccount'), error: String(error) }) : null));
    }, [loadApiKeyEditor, setEditingApiKeyCredentialsId, t]);
  return {
    activeLaunchPreviewAccount,
    apiKeyEditorRead,
    apiKeyEditorReadError,
    canRefreshApiKeyUsage,
    clearBatchImportSelection,
    clearInlineRename,
    closeApiKeyCredentialsModal,
    closeOAuthBindingModal,
    closeOAuthBindingQuotaReserveEditor,
    closeQuickSwitchModal,
    confirmOAuthBindingQuotaReserveEditor,
    findApiKeyUsageDetail,
    formatApiKeyUsageDetailByKey,
    formatApiKeyUsageDetailLabel,
    formatApiKeyUsageDetailValue,
    formatApiKeyUsageMoney,
    formatApiKeyUsagePercent,
    formatApiKeyUsageQuotaValue,
    formatCodexAuthFailureMessage,
    getCodexSwitchOrLaunchBlockedReason,
    handleAccountNameDoubleClick,
    handleApiBaseUrlInputChange,
    handleApiKeyInputChange,
    handleApiKeyLogin,
    handleBatchImportCheckQuotaChange,
    handleCancelBatchImport,
    handleChooseCodexCliWorkingDir,
    handleClearOAuthBinding,
    handleCloseBatchImport,
    handleCloseLocalImportInstancePicker,
    handleConfirmBatchImport,
    handleCopyCodexCliCommand,
    handleDismissBatchImportTask,
    handleExecuteCodexCli,
    handleExecuteLaunchPreview,
    handleFetchApiModelCatalog,
    handleImportFromFiles,
    handleImportFromLocal,
    handleLaunchCodexCli,
    handleLaunchLocalAccessCli,
    handleOAuthBindingQuotaReserveToggle,
    handleOpenProviderLink,
    handleReauthorizeOAuthBinding,
    handleResumeBatchImport,
    handleSelectApiProviderPreset,
    handleSelectLocalImportInstance,
    handleSelectManagedProvider,
    handleSelectManagedProviderApiKey,
    handleSelectQuickSwitchApiKey,
    handleSelectQuickSwitchProvider,
    handleSubmitInlineRename,
    handleSubmitOAuthBinding,
    handleSubmitQuickSwitch,
    handleSwitch,
    handleTokenImport,
    handleLaunchPreviewInstanceChange,
    launchPreviewInstanceId,
    launchPreviewInstanceLabel,
    launchPreviewInstanceOptions,
    localAccessLaunchPreviewOpen,
    localImportBusy,
    localImportError,
    localImportInstances,
    openApiKeyCredentialsModal,
    openLocalAccessOAuthBindingModal,
    openOAuthBindingModal,
    openOAuthBindingQuotaReserveEditor,
    openQuickSwitchProviderModal,
    performTokenImport,
    prepareCodexCliLaunch,
    refreshApiKeyUsage,
    refreshApiKeyUsageByAccountId,
    renderApiKeyRevealLine,
    renderApiKeyUsagePanel,
    renderOAuthBindingLine,
    resolveApiKeyDisplayText,
    resolveApiProviderDisplayName,
    resolveBoundOAuthAccount,
    resolveUsageProviderForApiKeyAccount,
    restoreLaunchPreviewInstanceId,
    selectAllBatchImportAccounts,
    selectReadyBatchImportAccounts,
    setLaunchPreviewAccount,
    setLaunchPreviewInstanceId,
    setLocalAccessLaunchPreviewOpen,
    toggleAccountApiKeyVisible,
    toggleBatchImportItem,
    updateCodexCliWorkingDir,
    validateOAuthBindingQuotaReserveField,
  };
}
