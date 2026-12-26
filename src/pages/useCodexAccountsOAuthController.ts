import { useState, useEffect, useRef, useMemo, useCallback } from "react";
import { useCodexAccountStore } from "../stores/useCodexAccountStore";
import * as codexService from "../services/codexService";
import * as codexInstanceService from "../services/codexInstanceService";
import * as codexLocalAccessService from "../services/codexLocalAccessService";
import { useModalErrorState } from "../components/ModalErrorMessage";
import { isCodexApiKeyAccount, type CodexApiProviderMode } from "../types/codex";
import { isCodexOAuthBindingEligibleAccount } from "../utils/codexLocalAccessAccounts";
import { mergeIdListsPreferExisting, subscribeUserMemory } from "../utils/userMemory";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { confirm as confirmDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { CodexAccount, CodexAccountNoteUpdate } from "../types/codex";
import type { CodexLocalAccessOAuthQuotaReserve } from "../types/codexLocalAccess";
import { CODEX_ADDITIONAL_QUOTA_VISIBILITY_CHANGED_EVENT, CODEX_CODE_REVIEW_QUOTA_VISIBILITY_CHANGED_EVENT, isCodexAdditionalQuotaVisibleByDefault, isCodexCodeReviewQuotaVisibleByDefault } from "../utils/codexPreferences";
import { emitAccountsChanged } from "../utils/accountSyncEvents";
import { resolveCodexModelProviderAccountName } from "../utils/codexModelProviderAccountName";
import { CODEX_CUSTOM_SORT_RESTORED_EVENT, readCodexCustomSortActive, readCodexCustomSortOrder } from "../utils/codexAccountOverview";
import { shouldDefaultReauthProxy, oauthProxyUseAfterStart, oauthStartProxyArgs } from "../utils/codexOAuthReauthProxy";
import { CODEX_API_PROVIDER_CUSTOM_ID, DEEPSEEK_API_PROVIDER_ID, codexApiProviderPresetVisionSupport, findCodexApiProviderPresetById } from "../utils/codexProviderPresets";
import { resolveCodexProviderCapabilityProfile } from "../utils/codexProviderGateway";
import { contextWindowDraftsFromRecord } from "../utils/codexModelContextWindows";
import { resolveCodexModelProviderForApiKey } from "../utils/codexModelProviderKeyConfig";
import { findCodexModelProviderById, findCodexModelProviderByBaseUrl, listCodexModelProviders, mergeCodexModelProviderApiKeysFromAccounts, type CodexModelProvider } from "../services/codexModelProviderService";
import { readCodexApiKeyUsageCache, type CodexApiKeyUsageState } from "../services/codexApiKeyUsageRefreshService";
import { parseMfaCredentialInput } from "../utils/mfaCode";
import { parseWindowsOperationError } from "../utils/windowsOperationError";
import { isSameHttpBaseUrl, normalizeHttpBaseUrl, OPENAI_OFFICIAL_PRESET_ID, parseApiModelCatalogText, type OAuthBindingQuotaReserveFieldErrors, type OAuthBindingTargetKind } from "./codexAccountsControllerModel";
import type { useCodexAccountsBaseController } from "./useCodexAccountsBaseController";

export function useCodexAccountsOAuthController(context: Pick<ReturnType<typeof useCodexAccountsBaseController>,
  | "accounts"
  | "addStatus"
  | "addTab"
  | "apiKeyUsageDetailAccountId"
  | "applyAccountSnapshot"
  | "assignCodexAccountsToTargetGroup"
  | "fetchAccounts"
  | "fetchCurrentAccount"
  | "localAccessCollection"
  | "openPendingOAuthNoteModal"
  | "page"
  | "pendingOAuthEmailInput"
  | "pendingOAuthNoteForm"
  | "reauthRetryInstanceId"
  | "reauthRetryOAuthBinding"
  | "reauthRetryLaunchAfterSwitch"
  | "reauthRetrySwitchAccountId"
  | "reauthTargetAccountId"
  | "reloadLocalAccessState"
  | "savingPendingOAuthAccount"
  | "setAccountNoteError"
  | "setAccountNoteFieldErrors"
  | "setApiKeyUsageDetailAccountId"
  | "setPendingOAuthEmailInput"
  | "setPendingOAuthFieldErrors"
  | "setReauthTargetAccount"
  | "setSavingPendingOAuthAccount"
  | "setSortBy"
  | "showAddModal"
  | "sortBy"
  | "syncImportedAccountsToApiService"
  | "updateApiKeyBoundOAuthAccount"
  | "t"
>) {
  const {
    accounts,
    addStatus,
    addTab,
    apiKeyUsageDetailAccountId,
    applyAccountSnapshot,
    assignCodexAccountsToTargetGroup,
    fetchAccounts,
    fetchCurrentAccount,
    localAccessCollection,
    openPendingOAuthNoteModal,
    page,
    pendingOAuthEmailInput,
    pendingOAuthNoteForm,
    reauthRetryInstanceId,
    reauthRetryOAuthBinding,
    reauthRetryLaunchAfterSwitch,
    reauthRetrySwitchAccountId,
    reauthTargetAccountId,
    reloadLocalAccessState,
    savingPendingOAuthAccount,
    setAccountNoteError,
    setAccountNoteFieldErrors,
    setApiKeyUsageDetailAccountId,
    setPendingOAuthEmailInput,
    setPendingOAuthFieldErrors,
    setReauthTargetAccount,
    setSavingPendingOAuthAccount,
    setSortBy,
    showAddModal,
    sortBy,
    syncImportedAccountsToApiService,
    updateApiKeyBoundOAuthAccount,
    t,
  } = context;
  // Keep the completed exchange separate from the remaining local save steps.
  // A retry must not reuse an already consumed OAuth authorization code.
  const oauthCompletedAccountRef = useRef<{ loginId: string; account: CodexAccount } | null>(null);
  const pendingOAuthNoteFormRef = useRef(pendingOAuthNoteForm);
  pendingOAuthNoteFormRef.current = pendingOAuthNoteForm;
  const [oauthUrl, setOauthUrl] = useState<string | null>(null);
  const [oauthProxyEnabled, setOauthProxyEnabled] = useState(false);
  const [oauthProxyInput, setOauthProxyInput] = useState("");
  const [oauthProxyReady, setOauthProxyReady] = useState(false);
  const [oauthProxyFieldError, setOauthProxyFieldError] = useState<string | null>(null);
  const [oauthSessionRevision, setOauthSessionRevision] = useState(0);
  const oauthProxyChangeSequence = useRef(0);
  const oauthProxyChanging = useRef(false);
  const oauthStartTask = useRef<Promise<void> | null>(null);
  const oauthCancelTask = useRef<Promise<void> | null>(null);
  const oauthCancelLoginId = useRef<string | null>(null);
  /** Signing in again uses the account's effective proxy: the backend resolves it when the input is empty. */
  const [oauthProxyUsesAccountExit, setOauthProxyUsesAccountExit] = useState(false);
  /** Proxy confirmed by the backend; null means that the account has none. */
  const [oauthProxyExitLabel, setOauthProxyExitLabel] = useState<string | null>(null);
  /** Account whose default proxy was already applied, so it is not turned on again after the user turned it off. */
  const [oauthProxyDefaultAccountId, setOauthProxyDefaultAccountId] = useState<string | null>(null);
  const reauthProxyAccount = useMemo(
    () => accounts.find((entry) => entry.id === reauthTargetAccountId) ?? null,
    [accounts, reauthTargetAccountId],
  );
  /** Only a repeated sign-in on a supported platform starts with the account's effective proxy. */
  const reauthProxyDefault = useMemo(
    () =>
      shouldDefaultReauthProxy({
        active: showAddModal && addTab === "oauth",
        account: reauthProxyAccount,
      }),
    [showAddModal, addTab, reauthProxyAccount],
  );
    const [oauthUrlCopied, setOauthUrlCopied] = useState(false);
    const [oauthPrepareError, setOauthPrepareError] = useState<string | null>(
      null,
    );
    const [oauthPortInUse, setOauthPortInUse] = useState<number | null>(null);
    const [oauthTimeoutInfo, setOauthTimeoutInfo] = useState<{
      loginId?: string;
      callbackUrl?: string;
      timeoutSeconds?: number;
    } | null>(null);
    const [oauthCallbackInput, setOauthCallbackInput] = useState("");
    const [oauthCallbackSubmitting, setOauthCallbackSubmitting] = useState(false);
    const [oauthCallbackError, setOauthCallbackError] = useState<string | null>(
      null,
    );
    const [deviceAuthInfo, setDeviceAuthInfo] = useState<{
      loginId: string;
      userCode: string;
      verificationUrl: string;
      pollIntervalSeconds: number;
    } | null>(null);
    const [deviceAuthStarting, setDeviceAuthStarting] = useState(false);
    const [deviceAuthError, setDeviceAuthError] = useState<string | null>(null);
    const [oauthMethod, setOauthMethod] = useState<"browser" | "device">(
      "browser",
    );
    const [deviceCodeCopied, setDeviceCodeCopied] = useState(false);
    const [oauthRetryAction, setOauthRetryAction] = useState<"exchange" | "restart" | null>(null);
    const [switching, setSwitching] = useState<string | null>(null);
    const [apiKeyInput, setApiKeyInput] = useState("");
    const [apiKeyInputVisible, setApiKeyInputVisible] = useState(false);
    const [apiBaseUrlInput, setApiBaseUrlInput] = useState("");
    const [apiModelCatalogInput, setApiModelCatalogInput] = useState("");
    const [apiModelContextWindowsInput, setApiModelContextWindowsInput] =
      useState<Record<string, string>>({});
    const [apiSyncModelCatalogToCodex, setApiSyncModelCatalogToCodex] =
      useState(false);
    const [apiModelCatalogFetching, setApiModelCatalogFetching] = useState(false);
    const [apiModelCatalogError, setApiModelCatalogError] = useState<
      string | null
    >(null);
    const [apiProviderPresetId, setApiProviderPresetId] = useState(
      CODEX_API_PROVIDER_CUSTOM_ID,
    );
    const [managedProviders, setManagedProviders] = useState<
      CodexModelProvider[]
    >([]);
    const [managedProvidersLoading, setManagedProvidersLoading] = useState(false);
    const [apiKeyUsageMap, setApiKeyUsageMap] = useState<
      Record<string, CodexApiKeyUsageState>
    >(() => readCodexApiKeyUsageCache());
    const apiKeyUsageInFlightRef = useRef<Set<string>>(new Set());
    const deepSeekUsageRetryIdsRef = useRef<Set<string>>(new Set());
    const [managedProviderId, setManagedProviderId] = useState<string>("");
    const [managedProviderApiKeyId, setManagedProviderApiKeyId] =
      useState<string>("");
    const [newManagedProviderNameInput, setNewManagedProviderNameInput] =
      useState("");
    const [editingApiKeyNameId, setEditingApiKeyNameId] = useState<string | null>(
      null,
    );
    const [editingApiKeyNameValue, setEditingApiKeyNameValue] = useState("");
    const [savingApiKeyNameId, setSavingApiKeyNameId] = useState<string | null>(
      null,
    );
    const [editingApiKeyCredentialsId, setEditingApiKeyCredentialsId] = useState<
      string | null
    >(null);
    const [quickSwitchAccountId, setQuickSwitchAccountId] = useState<
      string | null
    >(null);
    const [quickSwitchProviderId, setQuickSwitchProviderId] =
      useState<string>("");
    const [quickSwitchApiKeyId, setQuickSwitchApiKeyId] = useState<string>("");
    const [quickSwitchSubmitting, setQuickSwitchSubmitting] = useState(false);
    const [quickSwitchError, setQuickSwitchError] = useState<string | null>(null);
    const [oauthBindingTargetKind, setOauthBindingTargetKind] =
      useState<OAuthBindingTargetKind | null>(null);
    const [oauthBindingAccountId, setOauthBindingAccountId] = useState<
      string | null
    >(null);
    const [oauthBindingSelectedAccountId, setOauthBindingSelectedAccountId] =
      useState("");
    const [oauthBindingSaving, setOauthBindingSaving] = useState(false);
    const [oauthBindingAutoSwitch, setOauthBindingAutoSwitch] = useState(false);
    const [oauthBindingQuotaReserve, setOauthBindingQuotaReserve] =
      useState<CodexLocalAccessOAuthQuotaReserve | null>(null);
    const [
      oauthBindingQuotaReserveEditorOpen,
      setOauthBindingQuotaReserveEditorOpen,
    ] = useState(false);
    const [oauthBindingHourlyReserveDraft, setOauthBindingHourlyReserveDraft] =
      useState("");
    const [oauthBindingWeeklyReserveDraft, setOauthBindingWeeklyReserveDraft] =
      useState("");
    const [
      oauthBindingQuotaReserveFieldErrors,
      setOauthBindingQuotaReserveFieldErrors,
    ] = useState<OAuthBindingQuotaReserveFieldErrors>({});
    const oauthBindingHourlyReserveInputRef = useRef<HTMLInputElement | null>(
      null,
    );
    const oauthBindingWeeklyReserveInputRef = useRef<HTMLInputElement | null>(
      null,
    );
    const {
      message: oauthBindingError,
      scrollKey: oauthBindingErrorScrollKey,
      set: setOauthBindingError,
    } = useModalErrorState();
    const [visibleApiKeyAccountIds, setVisibleApiKeyAccountIds] = useState<
      Set<string>
    >(() => new Set());
    const [showCodeReviewQuota, setShowCodeReviewQuota] = useState<boolean>(
      isCodexCodeReviewQuotaVisibleByDefault,
    );
    const [showAdditionalQuota, setShowAdditionalQuota] = useState<boolean>(
      isCodexAdditionalQuotaVisibleByDefault,
    );
    const [customSortOrder, setCustomSortOrder] = useState<string[]>(
      readCodexCustomSortOrder,
    );
    const [showCustomSortModal, setShowCustomSortModal] = useState(false);
    const [draggedCustomSortAccountId, setDraggedCustomSortAccountId] = useState<
      string | null
    >(null);
    const [customSortDropTargetId, setCustomSortDropTargetId] = useState<
      string | null
    >(null);
    const showAddModalRef = useRef(showAddModal);
    const addTabRef = useRef(addTab);
    const addStatusRef = useRef(addStatus);
    const oauthActiveRef = useRef(false);
    const oauthLoginIdRef = useRef<string | null>(null);
    const oauthCompletingRef = useRef(false);
    const oauthEventSeqRef = useRef(0);
    const oauthAttemptSeqRef = useRef(0);
    const inlineRenameDiscardRef = useRef(false);
  
    const selectedApiProviderPreset = useMemo(
      () => findCodexApiProviderPresetById(apiProviderPresetId),
      [apiProviderPresetId],
    );
    const selectedManagedProvider = useMemo(
      () =>
        managedProviders.find((item) => item.id === managedProviderId) ?? null,
      [managedProviderId, managedProviders],
    );
    const selectedManagedProviderApiKey = useMemo(
      () =>
        selectedManagedProvider?.apiKeys.find(
          (item) => item.id === managedProviderApiKeyId,
        ) ?? null,
      [managedProviderApiKeyId, selectedManagedProvider],
    );
    const selectedKeyCatalogIdentity = useRef({ add: "", edit: "" });
    useEffect(() => {
      const identity = `${managedProviderId}:${managedProviderApiKeyId}`;
      if (selectedKeyCatalogIdentity.current.add === identity) return;
      selectedKeyCatalogIdentity.current.add = identity;
      if (!selectedManagedProvider || !selectedManagedProviderApiKey) return;
      const effective = resolveCodexModelProviderForApiKey(selectedManagedProvider, selectedManagedProviderApiKey.apiKey);
      setApiModelCatalogInput((effective.modelCatalog ?? []).join("\n"));
      setApiModelContextWindowsInput(contextWindowDraftsFromRecord(effective.modelContextWindows, effective.modelCatalog ?? []));
    }, [managedProviderId, managedProviderApiKeyId, selectedManagedProvider, selectedManagedProviderApiKey]);
    const apiModelCatalogDraft = useMemo(
      () => parseApiModelCatalogText(apiModelCatalogInput),
      [apiModelCatalogInput],
    );
    const apiModelCatalogSyncAvailable = useMemo(
      () =>
        apiProviderPresetId !== OPENAI_OFFICIAL_PRESET_ID &&
        resolveCodexProviderCapabilityProfile({
          presetId: apiProviderPresetId,
          baseUrl: apiBaseUrlInput,
          wireApi:
            selectedManagedProvider?.wireApi ??
            null,
        }).wireApi === "responses",
      [
        apiBaseUrlInput,
        apiProviderPresetId,
        selectedManagedProvider?.wireApi,
      ],
    );
    useEffect(() => {
      if (!apiModelCatalogSyncAvailable) {
        setApiSyncModelCatalogToCodex(false);
      }
    }, [apiModelCatalogSyncAvailable]);
    const quickSwitchAccount = useMemo(
      () =>
        quickSwitchAccountId
          ? (accounts.find((item) => item.id === quickSwitchAccountId) ?? null)
          : null,
      [accounts, quickSwitchAccountId],
    );
    const selectedQuickSwitchProvider = useMemo(
      () =>
        managedProviders.find((item) => item.id === quickSwitchProviderId) ??
        null,
      [managedProviders, quickSwitchProviderId],
    );
    const selectedQuickSwitchApiKey = useMemo(
      () =>
        selectedQuickSwitchProvider?.apiKeys.find(
          (item) => item.id === quickSwitchApiKeyId,
        ) ?? null,
      [quickSwitchApiKeyId, selectedQuickSwitchProvider],
    );
    const oauthAccounts = useMemo(
      () => accounts.filter((account) => !isCodexApiKeyAccount(account)),
      [accounts],
    );
    const oauthBindingEligibleAccounts = useMemo(
      () => oauthAccounts.filter(isCodexOAuthBindingEligibleAccount),
      [oauthAccounts],
    );
    const oauthBindingAccount = useMemo(
      () =>
        oauthBindingAccountId
          ? (accounts.find((item) => item.id === oauthBindingAccountId) ?? null)
          : null,
      [accounts, oauthBindingAccountId],
    );
    const selectedOAuthBindingAccount = useMemo(
      () =>
        oauthBindingEligibleAccounts.find(
          (item) => item.id === oauthBindingSelectedAccountId,
        ) ?? null,
      [oauthBindingEligibleAccounts, oauthBindingSelectedAccountId],
    );
    const boundLocalAccessOAuthAccount = useMemo(
      () =>
        localAccessCollection?.boundOauthAccountId
          ? (oauthAccounts.find(
              (item) => item.id === localAccessCollection.boundOauthAccountId,
            ) ?? null)
          : null,
      [localAccessCollection?.boundOauthAccountId, oauthAccounts],
    );
    const oauthBindingHasExistingBinding = useMemo(() => {
      if (oauthBindingTargetKind === "local_access") {
        return Boolean(localAccessCollection?.boundOauthAccountId);
      }
      if (oauthBindingTargetKind === "api_key_account") {
        return Boolean(oauthBindingAccount?.bound_oauth_account_id?.trim());
      }
      return false;
    }, [
      localAccessCollection?.boundOauthAccountId,
      oauthBindingAccount?.bound_oauth_account_id,
      oauthBindingTargetKind,
    ]);
    const oauthBindingTargetActive =
      oauthBindingTargetKind === "local_access" ||
      (oauthBindingTargetKind === "api_key_account" &&
        Boolean(oauthBindingAccount));
    const isLocalAccessOAuthBinding = oauthBindingTargetKind === "local_access";
    const apiKeyUsageDetailAccount = useMemo(
      () =>
        apiKeyUsageDetailAccountId
          ? (accounts.find((item) => item.id === apiKeyUsageDetailAccountId) ??
            null)
          : null,
      [accounts, apiKeyUsageDetailAccountId],
    );
  
    useEffect(() => {
      if (apiKeyUsageDetailAccountId && !apiKeyUsageDetailAccount) {
        setApiKeyUsageDetailAccountId(null);
      }
    }, [apiKeyUsageDetailAccount, apiKeyUsageDetailAccountId]);
  
    useEffect(() => {
      if (
        oauthBindingTargetKind === "api_key_account" &&
        oauthBindingAccountId &&
        !oauthBindingAccount
      ) {
        setOauthBindingTargetKind(null);
        setOauthBindingAccountId(null);
        setOauthBindingSelectedAccountId("");
        setOauthBindingAutoSwitch(false);
        setOauthBindingError(null);
      }
      if (oauthBindingTargetKind === "local_access" && !localAccessCollection) {
        setOauthBindingTargetKind(null);
        setOauthBindingAccountId(null);
        setOauthBindingSelectedAccountId("");
        setOauthBindingAutoSwitch(false);
        setOauthBindingError(null);
      }
    }, [
      localAccessCollection,
      oauthBindingAccount,
      oauthBindingAccountId,
      oauthBindingTargetKind,
      setOauthBindingError,
    ]);
  
    const oauthLog = useCallback((...args: unknown[]) => {
      console.info("[CodexOAuth]", ...args);
    }, []);
  
    const reloadManagedProviders = useCallback(async () => {
      setManagedProvidersLoading(true);
      try {
        setManagedProviders(await listCodexModelProviders());
        setManagedProvidersLoading(false);
        const items = await mergeCodexModelProviderApiKeysFromAccounts(accounts);
        setManagedProviders(items);
      } catch (err) {
        console.error("[CodexModelProviders] Không tải được", err);
      } finally {
        setManagedProvidersLoading(false);
      }
    }, [accounts]);
  
    const buildApiProviderPayload = useCallback(
      (
        apiBaseUrl: string,
        providerPresetId: string,
        providerId: string,
        customProviderName: string,
        managedProviderApiKeyName?: string | null,
        managedProviderApiKey?: string | null,
      ): {
        apiProviderMode: CodexApiProviderMode;
        apiProviderId?: string;
        apiProviderName?: string;
        apiModelCatalog?: string[];
        apiWireApi?: "responses" | "chat_completions" | "anthropic";
        apiSupportsWebsockets?: boolean;
        apiSupportsVision?: boolean;
        apiModelVisionSupport?: Record<string, boolean>;
        apiVisionRoutingModel?: string;
        accountName?: string;
      } => {
        const normalizedBaseUrl = normalizeHttpBaseUrl(apiBaseUrl);
        const trimmedName = customProviderName.trim();
        if (!normalizedBaseUrl) {
          return { apiProviderMode: "openai_builtin" };
        }
        const selectedPreset = findCodexApiProviderPresetById(providerPresetId);
        const selectedPresetBaseUrlMatches = Boolean(
          selectedPreset?.baseUrls.some((baseUrl) =>
            isSameHttpBaseUrl(baseUrl, normalizedBaseUrl),
          ),
        );
        if (
          providerPresetId === OPENAI_OFFICIAL_PRESET_ID &&
          selectedPresetBaseUrlMatches
        ) {
          return { apiProviderMode: "openai_builtin" };
        }
  
        const managedProvider = findCodexModelProviderById(
          managedProviders,
          providerId,
        );
        if (
          managedProvider &&
          isSameHttpBaseUrl(managedProvider.baseUrl, normalizedBaseUrl)
        ) {
          const effective = resolveCodexModelProviderForApiKey(managedProvider, managedProviderApiKey);
          return {
            apiProviderMode: "custom",
            apiProviderId: managedProvider.id,
            apiProviderName: managedProvider.name,
            apiModelCatalog: effective.modelCatalog,
            apiWireApi: managedProvider.wireApi ?? undefined,
            apiSupportsWebsockets: managedProvider.supportsWebsockets,
            apiSupportsVision: effective.supportsVision,
            apiModelVisionSupport: Object.fromEntries(
              Object.entries(effective.modelCapabilities ?? {}).map(
                ([model, capability]) => [
                  model,
                  capability.supportsVision === true,
                ],
              ),
            ),
            apiVisionRoutingModel: effective.visionRoutingModel,
            accountName: resolveCodexModelProviderAccountName(
              managedProvider.name,
              managedProviderApiKeyName,
            ),
          };
        }
  
        const preset = selectedPreset;
        // The official preset belongs to the official endpoint. With another base URL a DeepSeek preset must not be saved as
        // provider id = deepseek, or the backend would change the address back.
        const presetRequiresEndpointMatch =
          preset?.id === DEEPSEEK_API_PROVIDER_ID ||
          preset?.id === OPENAI_OFFICIAL_PRESET_ID;
        if (
          preset &&
          providerPresetId !== CODEX_API_PROVIDER_CUSTOM_ID &&
          (selectedPresetBaseUrlMatches || !presetRequiresEndpointMatch)
        ) {
          const name = trimmedName || preset.name;
          return {
            apiProviderMode: "custom",
            apiProviderId: preset.id,
            apiProviderName: name,
            apiModelCatalog: preset.modelCatalog,
            apiWireApi: resolveCodexProviderCapabilityProfile({
              presetId: preset.id,
              baseUrl: normalizedBaseUrl,
              wireApi: null,
            }).wireApi,
            apiModelVisionSupport: codexApiProviderPresetVisionSupport(preset),
            accountName: name,
          };
        }
  
        const customProviderDisplayName = trimmedName || undefined;
        return {
          apiProviderMode: "custom",
          apiProviderName: customProviderDisplayName,
          accountName: customProviderDisplayName,
        };
      },
      [managedProviders],
    );
  
    const resolveManagedProviderIdForAccount = useCallback(
      (account: CodexAccount | null | undefined): string | null => {
        if (!account || !isCodexApiKeyAccount(account)) return null;
        return (
          (
            findCodexModelProviderById(
              managedProviders,
              account.api_provider_id,
            ) ??
            findCodexModelProviderByBaseUrl(
              managedProviders,
              account.api_base_url ?? "",
            )
          )?.id ?? null
        );
      },
      [managedProviders],
    );
  
    useEffect(() => {
      showAddModalRef.current = showAddModal;
      addTabRef.current = addTab;
      addStatusRef.current = addStatus;
    }, [showAddModal, addTab, addStatus]);
  
    useEffect(() => {
      fetchAccounts();
      fetchCurrentAccount();
    }, [fetchAccounts, fetchCurrentAccount]);
  
    useEffect(() => {
      const accountIds = new Set(accounts.map((account) => account.id));
      setVisibleApiKeyAccountIds((prev) => {
        let changed = false;
        const next = new Set<string>();
        prev.forEach((accountId) => {
          if (accountIds.has(accountId)) {
            next.add(accountId);
          } else {
            changed = true;
          }
        });
        return changed ? next : prev;
      });
    }, [accounts]);
  
    useEffect(() => {
      return subscribeUserMemory(() => {
        setCustomSortOrder((prev) =>
          mergeIdListsPreferExisting(readCodexCustomSortOrder(), prev),
        );
      });
    }, []);

    useEffect(() => {
      const restoreSortMode = () => {
        setSortBy(readCodexCustomSortActive()
          ? "custom" : sortBy === "custom" ? "created_at" : sortBy);
      };
      window.addEventListener(CODEX_CUSTOM_SORT_RESTORED_EVENT, restoreSortMode);
      return () => window.removeEventListener(CODEX_CUSTOM_SORT_RESTORED_EVENT, restoreSortMode);
    }, [setSortBy, sortBy]);
  
    useEffect(() => {
      if (accounts.length === 0) {
        return;
      }
      const accountIds = accounts.map((account) => account.id);
      setCustomSortOrder((prev) => {
        const next = [...prev];
        const seen = new Set(next);
        for (const accountId of accountIds) {
          if (!seen.has(accountId)) {
            next.push(accountId);
            seen.add(accountId);
          }
        }
        const unchanged =
          next.length === prev.length &&
          next.every((accountId, index) => accountId === prev[index]);
        return unchanged ? prev : next;
      });
    }, [accounts]);
  
    useEffect(() => {
      void reloadManagedProviders();
    }, [reloadManagedProviders]);
  
    useEffect(() => {
      if (!showAddModal) {
        setApiKeyInput("");
        setApiKeyInputVisible(false);
        setApiBaseUrlInput("");
        setApiProviderPresetId(CODEX_API_PROVIDER_CUSTOM_ID);
        setManagedProviderId("");
        setManagedProviderApiKeyId("");
        setNewManagedProviderNameInput("");
        setApiModelCatalogInput("");
        setApiModelContextWindowsInput({});
        setApiSyncModelCatalogToCodex(false);
        setApiModelCatalogFetching(false);
        setApiModelCatalogError(null);
      }
    }, [showAddModal]);
  
    useEffect(() => {
      if (showAddModal && addTab === "apikey") {
        setApiKeyInputVisible(false);
      }
    }, [addTab, showAddModal]);
  
    useEffect(() => {
      if (apiProviderPresetId === OPENAI_OFFICIAL_PRESET_ID) {
        setManagedProviderId("");
        setManagedProviderApiKeyId("");
        return;
      }
  
      // Prefer the explicitly selected provider when its base URL still matches;
      // otherwise auto-link by Base URL so multi-key pickers appear after preset/URL selection.
      const matchedById = managedProviderId
        ? findCodexModelProviderById(managedProviders, managedProviderId)
        : null;
      const matchedByUrl = apiBaseUrlInput.trim()
        ? findCodexModelProviderByBaseUrl(managedProviders, apiBaseUrlInput)
        : null;
      const matched =
        matchedById && isSameHttpBaseUrl(matchedById.baseUrl, apiBaseUrlInput)
          ? matchedById
          : matchedByUrl;
  
      if (matched) {
        if (managedProviderId !== matched.id) {
          setManagedProviderId(matched.id);
        }
      } else if (managedProviderId) {
        setManagedProviderId("");
        setManagedProviderApiKeyId("");
        return;
      } else {
        setManagedProviderApiKeyId("");
        return;
      }
  
      if (matched.apiKeys.length === 0) {
        setManagedProviderApiKeyId("");
        return;
      }
      setManagedProviderApiKeyId((prev) => {
        if (matched.apiKeys.some((item) => item.id === prev)) return prev;
        return matched.apiKeys[0]?.id ?? "";
      });
    }, [
      apiBaseUrlInput,
      apiProviderPresetId,
      managedProviderId,
      managedProviders,
    ]);
  
    useEffect(() => {
      if (!selectedManagedProviderApiKey) return;
      setApiKeyInput(selectedManagedProviderApiKey.apiKey);
      setApiKeyInputVisible(false);
    }, [managedProviderApiKeyId, selectedManagedProviderApiKey]);
  
    useEffect(() => {
      if (!quickSwitchAccountId) return;
      if (accounts.some((item) => item.id === quickSwitchAccountId)) return;
      setQuickSwitchAccountId(null);
      setQuickSwitchProviderId("");
      setQuickSwitchApiKeyId("");
      setQuickSwitchError(null);
    }, [accounts, quickSwitchAccountId]);
  
    useEffect(() => {
      if (!selectedQuickSwitchProvider) {
        setQuickSwitchApiKeyId("");
        return;
      }
      setQuickSwitchApiKeyId((prev) => {
        if (
          selectedQuickSwitchProvider.apiKeys.some((item) => item.id === prev)
        ) {
          return prev;
        }
        return selectedQuickSwitchProvider.apiKeys[0]?.id ?? "";
      });
    }, [selectedQuickSwitchProvider]);
  
    useEffect(() => {
      const syncCodeReviewVisibility = () => {
        setShowCodeReviewQuota(isCodexCodeReviewQuotaVisibleByDefault());
      };
      const syncAdditionalQuotaVisibility = () => {
        setShowAdditionalQuota(isCodexAdditionalQuotaVisibleByDefault());
      };
  
      window.addEventListener(
        CODEX_CODE_REVIEW_QUOTA_VISIBILITY_CHANGED_EVENT,
        syncCodeReviewVisibility as EventListener,
      );
      window.addEventListener(
        CODEX_ADDITIONAL_QUOTA_VISIBILITY_CHANGED_EVENT,
        syncAdditionalQuotaVisibility as EventListener,
      );
      return () => {
        window.removeEventListener(
          CODEX_CODE_REVIEW_QUOTA_VISIBILITY_CHANGED_EVENT,
          syncCodeReviewVisibility as EventListener,
        );
        window.removeEventListener(
          CODEX_ADDITIONAL_QUOTA_VISIBILITY_CHANGED_EVENT,
          syncAdditionalQuotaVisibility as EventListener,
        );
      };
    }, []);
  
    // Hook provides setAddStatus/setAddMessage but we need refs to page's versions
    const { setAddStatus, setAddMessage, resetAddModalState, setShowAddModal } =
      page;
  
    const handlePendingOAuthEmailInputChange = useCallback(
      (value: string) => {
        setPendingOAuthEmailInput(value);
        setPendingOAuthFieldErrors((prev) => ({
          ...prev,
          email: undefined,
        }));
        setAccountNoteError(null);
        setAddStatus("idle");
        setAddMessage("");
      },
      [setAccountNoteError, setAddMessage, setAddStatus],
    );
  
    const buildPendingOAuthNoteUpdate = useCallback(() => {
      setPendingOAuthFieldErrors({});
      setAccountNoteFieldErrors({});
      setAccountNoteError(null);
      const form = pendingOAuthNoteFormRef.current;
      const rawTwoFactorSecret = form.twoFactorSecret.trim();
      const parsedTwoFactorSecret = rawTwoFactorSecret
        ? parseMfaCredentialInput(rawTwoFactorSecret)
        : null;
      if (rawTwoFactorSecret && !parsedTwoFactorSecret) {
        const error = t("codex.accountNote.twoFactorSecretInvalid");
        setPendingOAuthFieldErrors({ twoFactorSecret: error });
        openPendingOAuthNoteModal();
        setAccountNoteFieldErrors({ twoFactorSecret: error });
        return null;
      }
  
      return {
        note: form.note,
        twoFactorSecret: parsedTwoFactorSecret?.secret ?? rawTwoFactorSecret,
        accountPassword: form.accountPassword,
        phoneNumber: form.phoneNumber,
        mailUrl: form.mailUrl,
      };
    }, [openPendingOAuthNoteModal, setAccountNoteError, setAccountNoteFieldErrors, setPendingOAuthFieldErrors, t]);
  
    const handleSavePendingOAuthAccount = useCallback(async () => {
      if (savingPendingOAuthAccount) return;
      const email = pendingOAuthEmailInput.trim();
      setPendingOAuthFieldErrors({});
      setOauthPrepareError(null);
      setAddStatus("idle");
      setAddMessage("");
  
      if (!email) {
        setPendingOAuthFieldErrors({
          email: t("codex.pendingAuth.emailRequired", "Nhập email tài khoản"),
        });
        return;
      }
  
      const noteUpdate = buildPendingOAuthNoteUpdate();
      if (!noteUpdate) return;
  
      setSavingPendingOAuthAccount(true);
      setAddStatus("loading");
      setAddMessage(t("codex.pendingAuth.saving", "Đang lưu tài khoản chờ xác thực..."));
      try {
        const account = await codexService.createPendingCodexOAuthAccount(
          email,
          noteUpdate,
        );
        await fetchAccounts();
        await assignCodexAccountsToTargetGroup([account]);
        await emitAccountsChanged({
          platformId: "codex",
          accountId: account.id,
          reason: "pending_oauth",
        });
        setAddStatus("success");
        setAddMessage(t("codex.pendingAuth.saved", "Đã lưu tài khoản chờ xác thực"));
        setReauthTargetAccount(account);
        window.setTimeout(() => {
          setShowAddModal(false);
          resetAddModalState();
        }, 900);
      } catch (error) {
        setAddStatus("error");
        setAddMessage(
          t("codex.pendingAuth.saveFailed", {
            defaultValue: "Không thể lưu tài khoản chờ xác thực: {{error}}",
            error: String(error).replace(/^Error:\s*/, ""),
          }),
        );
      } finally {
        setSavingPendingOAuthAccount(false);
      }
    }, [
      buildPendingOAuthNoteUpdate,
      assignCodexAccountsToTargetGroup,
      fetchAccounts,
      pendingOAuthEmailInput,
      resetAddModalState,
      savingPendingOAuthAccount,
      setAddMessage,
      setAddStatus,
      setShowAddModal,
      t,
    ]);
  
    const describeOauthProxyError = useCallback((error: unknown) => {
      const raw = String(error).replace(/^Error:\s*/, "");
      if (!oauthProxyEnabled) return raw;
      if (raw.includes("PROXY_ENGINE_MISSING")) return t("codex.proxy.engineMissing");
      if (raw.includes("PROXY_OAUTH_BROWSER_UNSUPPORTED")) return t("codex.oauthProxy.privateWindowUnavailable");
      if (raw.includes("CODEX_OAUTH_START_BUSY") || raw.includes("PROXY_OAUTH_SESSION_ACTIVE")) return t("codex.oauthProxy.busy");
      if (raw.startsWith("PROXY_")) return t("codex.oauthProxy.connectFailed");
      return raw;
    }, [oauthProxyEnabled, t]);

    const handleOauthPrepareError = useCallback(
      (e: unknown) => {
        console.error("[CodexOAuth] Không chuẩn bị được liên kết đăng nhập", { error: String(e) });
        oauthActiveRef.current = false;
        setOauthTimeoutInfo(null);
        setOauthCallbackSubmitting(false);
        setOauthCallbackError(null);
        setOauthRetryAction(null);
        setDeviceAuthInfo(null);
        setDeviceAuthError(null);
        setOauthMethod("browser");
        setDeviceCodeCopied(false);
        setOauthPortInUse(null);
        if (oauthProxyEnabled) setOauthProxyReady(false);
        if (oauthProxyEnabled && /PROXY_INVALID_URL|PROXY_UNSUPPORTED_PROTOCOL/.test(String(e))) {
          setOauthProxyFieldError(t("codex.oauthProxy.invalid"));
          return;
        }
        const match = String(e).match(/CODEX_OAUTH_PORT_IN_USE:(\d+)/);
        if (match) {
          const port = Number(match[1]);
          setOauthPortInUse(Number.isNaN(port) ? null : port);
          setOauthPrepareError(t("codex.oauth.portInUse", { port: match[1] }));
          return;
        }
        const windowsError = parseWindowsOperationError(e);
        if (windowsError?.code === "port_denied") {
          setOauthPrepareError([
            t("common.windowsOperation.portDeniedDescription"),
            !oauthProxyEnabled && t("common.shared.oauth.deviceAuthFootnote"),
            windowsError.originalReason,
          ].filter(Boolean).join(" "));
          return;
        }
        setOauthPrepareError(
          t("common.shared.oauth.failed", "Ủy quyền thất bại") + ": " + describeOauthProxyError(e),
        );
      },
      [t, oauthProxyEnabled, describeOauthProxyError],
    );
  
    const resolveCompletedOauthAccount = useCallback(async (loginId: string) => {
      const completed = oauthCompletedAccountRef.current;
      if (completed?.loginId === loginId) return completed.account;
      const account = await codexService.completeCodexOAuthLogin(
        loginId,
        reauthTargetAccountId || null,
      );
      if (oauthLoginIdRef.current !== loginId || !showAddModalRef.current || addTabRef.current !== "oauth") {
        return null;
      }
      oauthCompletedAccountRef.current = { loginId, account };
      return account;
    }, [reauthTargetAccountId]);

    const completeOauthSuccess = useCallback(
      async (account?: CodexAccount | null) => {
        if (!account) return;
        const loginId = oauthLoginIdRef.current;
        const isCurrentSession = () => oauthLoginIdRef.current === loginId
          && showAddModalRef.current && addTabRef.current === "oauth";
        if (!isCurrentSession()) return;
        if (account) {
          const note = buildPendingOAuthNoteUpdate();
          if (!note) {
            setAddStatus("error");
            setAddMessage(t("codex.accountNote.twoFactorSecretInvalid"));
            setOauthRetryAction("exchange");
            return;
          }
          // An empty draft must not clear details already stored on a reauthorized
          // or deduplicated account. Only fields entered for this login are applied.
          const update: CodexAccountNoteUpdate = Object.fromEntries(
            Object.entries(note).filter(([, value]) => value.trim().length > 0),
          );
          if (Object.keys(update).length > 0) {
            try {
              account = await codexService.updateCodexAccountNote(account.id, update);
              if (!isCurrentSession()) return;
              const completed = oauthCompletedAccountRef.current;
              if (completed?.account.id === account.id) completed.account = account;
            } catch (error) {
              if (!isCurrentSession()) return;
              applyAccountSnapshot(account);
              setAddStatus("error");
              setAddMessage(t("codex.accountNote.saveFailed", {
                error: String(error).replace(/^Error:\s*/, ""),
              }));
              setOauthRetryAction("exchange");
              return;
            }
          }
        }
        oauthLog("Đăng nhập xong và đã lưu", { loginId: oauthLoginIdRef.current });
        if (account) {
          // The OAuth callback returned the account just saved: show it at once in place of the old state,
          // then read back and refresh the quota.
          applyAccountSnapshot(account);
        }
        await fetchAccounts();
        await fetchCurrentAccount();
        // The API service binding depends on the sign-in too, so read it again in the background.
        void reloadLocalAccessState();
        // A sign-in started by a binding goes on with it after the credentials were saved,
        // the same way for the API service and API keys.
        if (reauthRetryOAuthBinding && account?.id) {
          try {
            if (reauthRetryOAuthBinding.targetKind === "local_access") {
              await codexLocalAccessService.updateCodexLocalAccessBoundOAuthAccount(
                account.id,
                reauthRetryOAuthBinding.quotaReserve ?? null,
              );
              await reloadLocalAccessState();
            } else if (reauthRetryOAuthBinding.targetAccountId) {
              await updateApiKeyBoundOAuthAccount(
                reauthRetryOAuthBinding.targetAccountId,
                account.id,
              );
            } else {
              throw new Error(
                t("codex.api.oauthBinding.saveFailed", {
                  defaultValue: "Liên kết OAuth thất bại: {{error}}",
                  error: t(
                    "codex.api.oauthBinding.validationRequired",
                    "Vui lòng chọn tài khoản OAuth",
                  ),
                }),
              );
            }
          } catch (error) {
            setAddStatus("error");
            setAddMessage(
              t("codex.api.oauthBinding.saveFailed", {
                defaultValue: "Liên kết OAuth thất bại: {{error}}",
                error: String(error).replace(/^Error:\s*/, ""),
              }),
            );
            return;
          }
        }
        if (!reauthTargetAccountId) {
          await assignCodexAccountsToTargetGroup([account]);
        }
        await emitAccountsChanged({
          platformId: "codex",
          reason: "oauth",
        });
        if (!reauthTargetAccountId && account?.id) {
          try {
            await syncImportedAccountsToApiService([account.id]);
          } catch (error) {
            setAddStatus("error");
            setAddMessage(
              t(
                "codex.importApiService.syncFailed",
                "Tài khoản đã được nhập nhưng không thể thêm vào dịch vụ API: {{error}}",
              ).replace("{{error}}", String(error).replace(/^Error:\s*/, "")),
            );
            oauthActiveRef.current = false;
            oauthCompletingRef.current = false;
            oauthLoginIdRef.current = null;
            oauthCompletedAccountRef.current = null;
            return;
          }
        }
        setAddStatus("success");
        if (reauthRetrySwitchAccountId && account?.id) {
          setAddStatus("loading");
          setAddMessage(
            t(
              "codex.switchAuth.switchingAfterReauth",
              "Đã cập nhật ủy quyền. Đang tiếp tục chuyển tài khoản...",
            ),
          );
          try {
            const refreshedAccount =
              useCodexAccountStore
                .getState()
                .accounts.find((item) => item.id === account.id) || account;
            const tokenGeneration = refreshedAccount.token_generation;
            if (
              typeof tokenGeneration !== "number" ||
              !Number.isFinite(tokenGeneration)
            ) {
              throw new Error(t("codex.switchAuth.reauthGenerationMissing"));
            }
            await useCodexAccountStore.getState().switchAccount(account.id, {
              reauthTokenGeneration: tokenGeneration,
              reconcileAfterSwitch: true,
              launchAfterSwitch: reauthRetryLaunchAfterSwitch,
            });
          } catch (error) {
            setAddStatus("error");
            setAddMessage(
              t("codex.switchAuth.switchAfterReauthFailed", {
                defaultValue: "Đã cập nhật ủy quyền nhưng chuyển tài khoản thất bại: {{error}}",
                error: String(error).replace(/^Error:\s*/, ""),
              }),
            );
            return;
          }
        }
        if (reauthRetryInstanceId && account?.id) {
          setAddStatus("loading");
          setAddMessage(
            t(
              "codex.switchAuth.startingInstanceAfterReauth",
              "Đã cập nhật ủy quyền. Đang khởi động lại phiên...",
            ),
          );
          try {
            await codexInstanceService.startInstance(reauthRetryInstanceId);
          } catch (error) {
            setAddStatus("error");
            setAddMessage(
              t("codex.switchAuth.startInstanceAfterReauthFailed", {
                defaultValue: "Đã cập nhật ủy quyền nhưng không thể khởi động phiên: {{error}}",
                error: String(error).replace(/^Error:\s*/, ""),
              }),
            );
            return;
          }
        }
        setAddStatus("success");
        setAddMessage(
          reauthRetrySwitchAccountId
            ? t("codex.switchAuth.reauthorizedAndSwitched", "Đã ủy quyền lại và chuyển")
            : reauthRetryInstanceId
              ? t(
                  "codex.switchAuth.reauthorizedAndStartedInstance",
                  "Đã ủy quyền lại và khởi động phiên",
                )
              : t("common.shared.oauth.success", "Ủy quyền thành công"),
        );
        oauthActiveRef.current = false;
        oauthCompletingRef.current = false;
        oauthLoginIdRef.current = null;
        oauthCompletedAccountRef.current = null;
        setOauthUrl("");
        setOauthUrlCopied(false);
        setOauthPrepareError(null);
        setOauthPortInUse(null);
        setOauthTimeoutInfo(null);
        setOauthCallbackInput("");
        setOauthCallbackSubmitting(false);
        setOauthCallbackError(null);
        setOauthRetryAction(null);
        setDeviceAuthInfo(null);
        setDeviceAuthError(null);
        setOauthMethod("browser");
        setDeviceCodeCopied(false);
        setTimeout(() => {
          setShowAddModal(false);
          resetAddModalState();
        }, 1200);
      },
      [
        assignCodexAccountsToTargetGroup,
        applyAccountSnapshot,
        buildPendingOAuthNoteUpdate,
        fetchAccounts,
        fetchCurrentAccount,
        reloadLocalAccessState,
        reauthTargetAccountId,
        reauthRetrySwitchAccountId,
        reauthRetryLaunchAfterSwitch,
        reauthRetryInstanceId,
        reauthRetryOAuthBinding,
        syncImportedAccountsToApiService,
        updateApiKeyBoundOAuthAccount,
        t,
        oauthLog,
        setAddStatus,
        setAddMessage,
        setShowAddModal,
        resetAddModalState,
      ],
    );
  
    const completeOauthError = useCallback(
      (error: unknown, allowTokenExchangeRetry = false, manualCallback = false) => {
        const message = describeOauthProxyError(error);
        const restartPrefix = "CODEX_OAUTH_RESTART_REQUIRED: ";
        const restartRequired = message.startsWith(restartPrefix);
        if (manualCallback && !allowTokenExchangeRetry && !restartRequired) {
          setAddStatus("idle");
          setAddMessage("");
          setOauthCallbackError(message);
          setOauthRetryAction(null);
          return;
        }
        setOauthCallbackError(null);
        setAddStatus("error");
        setAddMessage(
          t("common.shared.oauth.failed", "Ủy quyền thất bại") + ": " +
            (restartRequired ? message.slice(restartPrefix.length) : message),
        );
        setOauthRetryAction(restartRequired ? "restart" : allowTokenExchangeRetry ? "exchange" : null);
      },
      [t, setAddStatus, setAddMessage, describeOauthProxyError],
    );
  
    const isOauthTimeoutState = useMemo(
      () => !!oauthTimeoutInfo,
      [oauthTimeoutInfo],
    );
  
    useEffect(() => {
      let unlistenExtension: UnlistenFn | undefined;
      let unlistenTimeout: UnlistenFn | undefined;
      let unlistenDeviceError: UnlistenFn | undefined;
      let disposed = false;
  
      listen<{ loginId?: string }>(
        "codex-oauth-login-completed",
        async (event) => {
          ++oauthEventSeqRef.current;
          if (
            !showAddModalRef.current ||
            addTabRef.current !== "oauth" ||
            addStatusRef.current === "loading" ||
            oauthCompletingRef.current
          )
            return;
          const loginId = event.payload?.loginId;
          if (!loginId) return;
          if (oauthLoginIdRef.current !== loginId) return;
          ++oauthAttemptSeqRef.current;
          setAddStatus("loading");
          setAddMessage(t("codex.oauth.exchanging", "Đang đổi token..."));
          oauthCompletingRef.current = true;
          try {
            const account = await resolveCompletedOauthAccount(loginId);
            await completeOauthSuccess(account);
          } catch (e) {
            completeOauthError(e, true);
          } finally {
            oauthCompletingRef.current = false;
          }
        },
      ).then((fn) => {
        if (disposed) fn();
        else unlistenExtension = fn;
      });
  
      listen<{ loginId?: string; callbackUrl?: string; timeoutSeconds?: number }>(
        "codex-oauth-login-timeout",
        async (event) => {
          if (!showAddModalRef.current || addTabRef.current !== "oauth") return;
          const payload = event.payload ?? {};
          const loginId = payload.loginId;
          if (
            oauthLoginIdRef.current &&
            loginId &&
            oauthLoginIdRef.current !== loginId
          )
            return;
          oauthActiveRef.current = false;
          setOauthUrlCopied(false);
          setOauthPortInUse(null);
          setOauthTimeoutInfo(payload);
          setOauthPrepareError(null);
          setOauthCallbackSubmitting(false);
          setOauthCallbackError(null);
          setOauthRetryAction(null);
          setDeviceAuthInfo(null);
          setAddStatus("idle");
          setAddMessage("");
        },
      ).then((fn) => {
        if (disposed) fn();
        else unlistenTimeout = fn;
      });
  
      listen<{ loginId?: string; error?: string }>(
        "codex-device-auth-error",
        (event) => {
          if (
            event.payload?.loginId &&
            oauthLoginIdRef.current !== event.payload.loginId
          )
            return;
          oauthActiveRef.current = false;
          completeOauthError(event.payload?.error || t("common.shared.oauth.failed"));
          setDeviceAuthError(
            event.payload?.error || t("common.shared.oauth.failed", "Ủy quyền thất bại"),
          );
          setDeviceAuthInfo(null);
        },
      ).then((fn) => {
        if (disposed) fn();
        else unlistenDeviceError = fn;
      });
  
      return () => {
        disposed = true;
        unlistenExtension?.();
        unlistenTimeout?.();
        unlistenDeviceError?.();
      };
    }, [
      completeOauthError,
      completeOauthSuccess,
      resolveCompletedOauthAccount,
      t,
      setAddStatus,
      setAddMessage,
    ]);
  
    // Keep the old session identity until cancellation succeeds, so a failure can
    // be retried without accidentally starting a second, differently routed login.
    const cancelOauthSession = useCallback((loginId: string): Promise<void> => {
      if (oauthCancelTask.current && oauthCancelLoginId.current === loginId) {
        return oauthCancelTask.current;
      }
      oauthCancelLoginId.current = loginId;
      const task = codexService.cancelCodexOAuthLogin(loginId).then(() => {
        if (oauthCancelLoginId.current === loginId) oauthCancelLoginId.current = null;
        if (oauthLoginIdRef.current === loginId) oauthLoginIdRef.current = null;
        if (oauthCompletedAccountRef.current?.loginId === loginId) oauthCompletedAccountRef.current = null;
      });
      oauthCancelTask.current = task;
      void task.then(() => {}, () => {}).finally(() => {
        if (oauthCancelTask.current === task) oauthCancelTask.current = null;
        setOauthSessionRevision((value) => value + 1);
      });
      return task;
    }, []);

    const discardOauthForProxyChoice = async () => {
      ++oauthAttemptSeqRef.current;
      const loginId = oauthCancelLoginId.current ?? oauthLoginIdRef.current;
      oauthActiveRef.current = false;
      setOauthUrl(null);
      setOauthPrepareError(null);
      setOauthTimeoutInfo(null);
      setOauthCallbackError(null);
      setDeviceAuthInfo(null);
      setDeviceAuthError(null);
      setDeviceAuthStarting(false);
      // A start already in flight must finish its stale-session cleanup before a
      // replacement is allowed to start. Concurrent edits share cancellation.
      await Promise.all([
        loginId ? cancelOauthSession(loginId) : Promise.resolve(),
        oauthStartTask.current,
      ]);
    };

    const handleOauthProxyToggle = async (enabled: boolean) => {
      const sequence = ++oauthProxyChangeSequence.current;
      oauthProxyChanging.current = true;
      setOauthProxyReady(false);
      setOauthProxyFieldError(null);
      try {
        await discardOauthForProxyChoice();
        if (sequence !== oauthProxyChangeSequence.current || !showAddModalRef.current || addTabRef.current !== "oauth") return;
        setOauthProxyEnabled(enabled);
        if (enabled) setOauthMethod("browser");
        // In account proxy mode the input may stay empty; turning it on again uses the confirmed proxy.
        setOauthProxyUsesAccountExit(enabled && Boolean(oauthProxyExitLabel));
        if (!enabled) setOauthProxyInput("");
      } catch (error) {
        if (sequence === oauthProxyChangeSequence.current && showAddModalRef.current) {
          setOauthPrepareError(t("codex.oauthProxy.cancelFailed", { error: String(error) }));
        }
      } finally {
        if (sequence === oauthProxyChangeSequence.current) {
          oauthProxyChanging.current = false;
          setOauthSessionRevision((value) => value + 1);
        }
      }
    };

    const handleOauthProxyInputChange = (value: string) => {
      setOauthProxyInput(value);
      setOauthProxyFieldError(null);
      // The user typed another address, which now decides instead of the account's proxy.
      if (value.trim()) setOauthProxyUsesAccountExit(false);
      if (oauthProxyReady || oauthProxyChanging.current || oauthCancelLoginId.current) {
        const sequence = ++oauthProxyChangeSequence.current;
        oauthProxyChanging.current = true;
        setOauthProxyReady(false);
        void discardOauthForProxyChoice().catch((error) => {
          if (sequence === oauthProxyChangeSequence.current && showAddModalRef.current) {
            setOauthPrepareError(t("codex.oauthProxy.cancelFailed", { error: String(error) }));
          }
        }).finally(() => {
          if (sequence === oauthProxyChangeSequence.current) {
            oauthProxyChanging.current = false;
            setOauthSessionRevision((revision) => revision + 1);
          }
        });
      }
    };

    const handleOauthProxyStart = async () => {
      if (!oauthProxyInput.trim() && !oauthProxyUsesAccountExit) {
        setOauthProxyFieldError(t("codex.oauthProxy.required"));
        return;
      }
      setOauthProxyFieldError(null);
      setOauthPrepareError(null);
      if (oauthProxyChanging.current || oauthCancelLoginId.current) {
        const sequence = ++oauthProxyChangeSequence.current;
        oauthProxyChanging.current = true;
        try {
          await discardOauthForProxyChoice();
          if (sequence !== oauthProxyChangeSequence.current || !showAddModalRef.current || addTabRef.current !== "oauth") return;
        } catch (error) {
          if (sequence === oauthProxyChangeSequence.current && showAddModalRef.current) {
            setOauthPrepareError(t("codex.oauthProxy.cancelFailed", { error: String(error) }));
          }
          return;
        } finally {
          if (sequence === oauthProxyChangeSequence.current) {
            oauthProxyChanging.current = false;
            setOauthSessionRevision((value) => value + 1);
          }
        }
      }
      setOauthProxyReady(true);
    };

    const prepareOauthUrl = useCallback(() => {
      if (!showAddModalRef.current || addTabRef.current !== "oauth") return;
      if (oauthActiveRef.current || oauthProxyChanging.current || oauthStartTask.current || oauthCancelLoginId.current) return;
      const attemptSeq = ++oauthAttemptSeqRef.current;
      oauthActiveRef.current = true;
      setOauthPrepareError(null);
      setOauthPortInUse(null);
      setOauthTimeoutInfo(null);
      setOauthCallbackInput("");
      setOauthCallbackSubmitting(false);
      setOauthCallbackError(null);
      setOauthRetryAction(null);
  
      const proxyArgs = oauthStartProxyArgs({
        enabled: oauthProxyEnabled,
        input: oauthProxyInput,
        usesAccountExit: oauthProxyUsesAccountExit,
        reauthAccountId: reauthTargetAccountId,
      });
      const task = codexService
        .startCodexOAuthLogin(
          proxyArgs.proxyUrl ?? undefined,
          proxyArgs.reauthAccountId ?? undefined,
        )
        .then(async ({ loginId, authUrl, proxy }) => {
          if (attemptSeq !== oauthAttemptSeqRef.current) {
            if (loginId) {
              await cancelOauthSession(loginId);
            }
            oauthLog("Bỏ qua phản hồi OAuth start đã cũ", { loginId, attemptSeq });
            return;
          }
          // The backend decides in automatic mode: show the proxy it used, or go back to the default route.
          const proxyOutcome = oauthProxyUseAfterStart({
            usesAccountExit: oauthProxyUsesAccountExit,
            input: oauthProxyInput,
            proxy,
          });
          if (proxyOutcome) {
            setOauthProxyEnabled(proxyOutcome.enabled);
            setOauthProxyUsesAccountExit(proxyOutcome.usesAccountExit);
            setOauthProxyExitLabel(proxyOutcome.label);
            if (proxyOutcome.input) setOauthProxyInput(proxyOutcome.input);
          }
          oauthLoginIdRef.current = loginId ?? null;
          if (
            typeof authUrl === "string" &&
            authUrl.length > 0 &&
            showAddModalRef.current &&
            addTabRef.current === "oauth"
          ) {
            setOauthUrl(authUrl);
          } else {
            oauthActiveRef.current = false;
          }
        }, (e) => {
          if (attemptSeq !== oauthAttemptSeqRef.current) {
            oauthLog("Bỏ qua lỗi OAuth start đã cũ", {
              attemptSeq,
              error: String(e),
            });
            return;
          }
          handleOauthPrepareError(e);
        });
      oauthStartTask.current = task;
      void task.catch((error) => {
        if (showAddModalRef.current && addTabRef.current === "oauth") {
          setOauthPrepareError(t("codex.oauthProxy.cancelFailed", { error: String(error) }));
        }
      }).finally(() => {
        if (oauthStartTask.current === task) oauthStartTask.current = null;
        setOauthSessionRevision((value) => value + 1);
      });
    }, [
      handleOauthPrepareError,
      oauthLog,
      oauthProxyEnabled,
      oauthProxyInput,
      oauthProxyUsesAccountExit,
      reauthTargetAccountId,
      cancelOauthSession,
      t,
    ]);
  
    useEffect(() => {
      if (!reauthProxyDefault) return;
      if (oauthProxyDefaultAccountId === reauthTargetAccountId) return;
      // If a sign-in is already running (the list came late), keep it and do not show a proxy that is not in use.
      if (oauthActiveRef.current) return;
      // Signing in again uses the account's effective proxy; the address is filled in once the backend resolved it.
      setOauthProxyDefaultAccountId(reauthTargetAccountId);
      setOauthProxyEnabled(true);
      setOauthProxyUsesAccountExit(true);
      setOauthProxyReady(true);
      setOauthProxyExitLabel(null);
      setOauthProxyFieldError(null);
      setOauthPrepareError(null);
    }, [
      reauthProxyDefault,
      reauthTargetAccountId,
      oauthProxyDefaultAccountId,
    ]);

    useEffect(() => {
      if (
        !showAddModal ||
        addTab !== "oauth" ||
        oauthUrl ||
        oauthPrepareError ||
        oauthTimeoutInfo ||
        oauthMethod !== "browser" ||
        (oauthProxyEnabled && !oauthProxyReady) ||
        // Do not start a direct sign-in before the default proxy is applied.
        (reauthProxyDefault && oauthProxyDefaultAccountId !== reauthTargetAccountId) ||
        deviceAuthInfo ||
        deviceAuthStarting ||
        deviceAuthError
      )
        return;
      prepareOauthUrl();
    }, [
      showAddModal,
      addTab,
      oauthUrl,
      oauthPrepareError,
      oauthSessionRevision,
      oauthTimeoutInfo,
      oauthMethod,
      oauthProxyEnabled,
      oauthProxyReady,
      reauthProxyDefault,
      oauthProxyDefaultAccountId,
      reauthTargetAccountId,
      deviceAuthInfo,
      deviceAuthStarting,
      deviceAuthError,
      prepareOauthUrl,
    ]);
  
    useEffect(() => {
      if (showAddModal && addTab === "oauth") return;
      // Invalidate pending proxy edits even if the dialog is reopened before
      // their cancellation IPC completes.
      oauthProxyChangeSequence.current += 1;
      oauthProxyChanging.current = false;
      const loginId = oauthLoginIdRef.current ?? undefined;
      const hasOauthUiResidue =
        oauthProxyEnabled ||
        oauthProxyUsesAccountExit ||
        Boolean(oauthProxyExitLabel) ||
        Boolean(oauthProxyDefaultAccountId) ||
        oauthProxyInput.length > 0 ||
        Boolean(oauthUrl) ||
        Boolean(oauthTimeoutInfo) ||
        oauthCallbackInput.length > 0 ||
        oauthCallbackSubmitting ||
        Boolean(oauthCallbackError) ||
        Boolean(oauthPrepareError) ||
        Boolean(deviceAuthInfo) ||
        Boolean(deviceAuthError) ||
        oauthMethod !== "browser" ||
        oauthPortInUse !== null ||
        oauthUrlCopied;
      if (
        !loginId &&
        !oauthActiveRef.current &&
        !oauthCompletingRef.current &&
        !hasOauthUiResidue
      )
        return;
      oauthAttemptSeqRef.current += 1;
      if (loginId) {
        void cancelOauthSession(loginId).catch(() => {});
      }
      oauthActiveRef.current = false;
      oauthCompletingRef.current = false;
      oauthLoginIdRef.current = null;
      oauthCompletedAccountRef.current = null;
      setOauthUrl("");
      setOauthUrlCopied(false);
      setOauthTimeoutInfo(null);
      setOauthCallbackInput("");
      setOauthCallbackSubmitting(false);
      setOauthCallbackError(null);
      setOauthRetryAction(null);
      setOauthPrepareError(null);
      setOauthPortInUse(null);
      setDeviceAuthStarting(false);
      setDeviceAuthInfo(null);
      setDeviceAuthError(null);
      setOauthMethod("browser");
      setDeviceCodeCopied(false);
      setOauthProxyEnabled(false);
      setOauthProxyReady(false);
      setOauthProxyInput("");
      setOauthProxyFieldError(null);
      setOauthProxyUsesAccountExit(false);
      setOauthProxyExitLabel(null);
      setOauthProxyDefaultAccountId(null);
    }, [
      showAddModal,
      addTab,
      oauthUrl,
      oauthTimeoutInfo,
      oauthCallbackInput,
      oauthCallbackSubmitting,
      oauthCallbackError,
      oauthPrepareError,
      oauthMethod,
      deviceAuthInfo,
      deviceAuthError,
      oauthPortInUse,
      oauthUrlCopied,
      oauthRetryAction,
      oauthProxyEnabled,
      oauthProxyInput,
      oauthProxyUsesAccountExit,
      oauthProxyExitLabel,
      oauthProxyDefaultAccountId,
      cancelOauthSession,
    ]);
  
    useEffect(
      () => () => {
        oauthAttemptSeqRef.current += 1;
        const loginId = oauthLoginIdRef.current ?? undefined;
        if (loginId) {
          oauthLog("Rời trang, đang huỷ đăng nhập", { loginId });
          void cancelOauthSession(loginId).catch(() => {});
        }
        oauthActiveRef.current = false;
        oauthCompletingRef.current = false;
        oauthLoginIdRef.current = null;
        oauthCompletedAccountRef.current = null;
      },
      [oauthLog, cancelOauthSession],
    );
  
    const handleCopyOauthUrl = async () => {
      if (!oauthUrl) return;
      try {
        await navigator.clipboard.writeText(oauthUrl);
        setOauthUrlCopied(true);
        setTimeout(() => setOauthUrlCopied(false), 1200);
      } catch {
        setOauthUrlCopied(false);
        setAddStatus("error");
        setAddMessage(t("common.shared.export.copyFailed"));
      }
    };
  
    const handleReleaseOauthPort = async () => {
      const port = oauthPortInUse;
      if (!port) return;
      const confirmed = await confirmDialog(
        t("codex.oauth.portInUseConfirm", { port }),
        {
          title: t("codex.oauth.portInUseTitle"),
          kind: "warning",
          okLabel: t("common.confirm"),
          cancelLabel: t("common.cancel"),
        },
      );
      if (!confirmed) return;
      setOauthPrepareError(null);
      try {
        await codexService.closeCodexOAuthPort();
      } catch (e) {
        setOauthPrepareError(
          t("codex.oauth.portCloseFailed", { error: String(e) }),
        );
        setOauthPortInUse(port);
        return;
      }
      prepareOauthUrl();
    };
  
    const handleRetryOauthAfterTimeout = async () => {
      if (oauthProxyChanging.current || oauthCancelLoginId.current) {
        const sequence = ++oauthProxyChangeSequence.current;
        oauthProxyChanging.current = true;
        try {
          await discardOauthForProxyChoice();
          if (sequence !== oauthProxyChangeSequence.current || !showAddModalRef.current || addTabRef.current !== "oauth") return;
        } catch (error) {
          if (sequence === oauthProxyChangeSequence.current && showAddModalRef.current) {
            setOauthPrepareError(t("codex.oauthProxy.cancelFailed", { error: String(error) }));
          }
          return;
        } finally {
          if (sequence === oauthProxyChangeSequence.current) {
            oauthProxyChanging.current = false;
            setOauthSessionRevision((value) => value + 1);
          }
        }
      }
      oauthActiveRef.current = false;
      oauthLoginIdRef.current = null;
      oauthCompletedAccountRef.current = null;
      setOauthTimeoutInfo(null);
      setOauthPrepareError(null);
      setOauthPortInUse(null);
      setOauthUrl("");
      setOauthUrlCopied(false);
      setOauthCallbackInput("");
      setOauthCallbackSubmitting(false);
      setOauthCallbackError(null);
      setOauthRetryAction(null);
      setAddStatus("idle");
      setAddMessage("");
      prepareOauthUrl();
    };
  
    const handleOpenOauthUrl = async () => {
      if (!oauthUrl) return;
      if (oauthProxyEnabled) {
        await handleOpenOauthIncognitoWindow();
        return;
      }
      try {
        await openUrl(oauthUrl);
      } catch {
        await handleCopyOauthUrl();
      }
    };
  
    const handleOpenOauthIncognitoWindow = async () => {
      if (!oauthUrl) return;
      setAddStatus("idle");
      setAddMessage("");
      try {
        await codexService.openCodexOAuthIncognitoWindow(oauthUrl);
      } catch (error) {
        setAddStatus("error");
        setAddMessage(
          t("common.shared.oauth.failed", "Ủy quyền thất bại") +
            ": " +
            describeOauthProxyError(error),
        );
      }
    };

    const handleOpenAuthorizationBrowser = async (target: "oauth" | "device", incognito: boolean) => {
      const url = target === "device" ? deviceAuthInfo?.verificationUrl : oauthUrl;
      if (!url) throw new Error(t("codex.oauth.browserMode.sessionInvalid"));
      try {
        if (incognito) {
          await codexService.openCodexOAuthIncognitoBrowser(url);
        } else {
          await openUrl(url);
        }
      } catch (error) {
        switch (String(error).replace(/^Error:\s*/, "")) {
          case "CODEX_PRIVATE_BROWSER_UNAVAILABLE":
            throw new Error(t("codex.oauth.browserMode.unavailable"));
          case "CODEX_PRIVATE_BROWSER_SESSION_INVALID":
            throw new Error(t("codex.oauth.browserMode.sessionInvalid"));
          default:
            throw new Error(t("codex.oauth.browserMode.launchFailed"));
        }
      }
    };

    const handleStartDeviceAuth = async () => {
      if (oauthProxyEnabled) {
        setDeviceAuthError(t("codex.oauthProxy.deviceUnavailable"));
        return;
      }
      if (
        deviceAuthStarting ||
        oauthProxyChanging.current ||
        oauthCompletingRef.current ||
        (oauthMethod === "device" && deviceAuthInfo)
      ) return;

      const attempt = ++oauthAttemptSeqRef.current;
      const isCurrent = () => attempt === oauthAttemptSeqRef.current
        && showAddModalRef.current && addTabRef.current === "oauth";
      const pendingStart = oauthStartTask.current;
      oauthActiveRef.current = false;
      setOauthMethod("device");
      setDeviceAuthStarting(true);
      setDeviceAuthError(null);
      setOauthPrepareError(null);
      setOauthUrl(null);

      const task = (async () => {
        await pendingStart;
        if (!isCurrent()) return;
        const loginId = oauthCancelLoginId.current ?? oauthLoginIdRef.current;
        if (loginId) await cancelOauthSession(loginId);
        if (!isCurrent()) return;
        const info = await codexService.startCodexDeviceAuth().catch((error) => {
          if (isCurrent()) setDeviceAuthError(String(error).replace(/^Error:\s*/, ""));
          return null;
        });
        if (!info) return;
        if (!isCurrent()) {
          await cancelOauthSession(info.loginId);
          return;
        }
        oauthLoginIdRef.current = info.loginId;
        oauthActiveRef.current = true;
        setDeviceAuthInfo(info);
        setDeviceCodeCopied(false);
        setAddStatus("idle");
        setAddMessage("");
      })();

      oauthStartTask.current = task;
      try {
        await task;
      } catch (error) {
        if (isCurrent()) {
          setDeviceAuthError(String(error).replace(/^Error:\s*/, ""));
        }
      } finally {
        if (oauthStartTask.current === task) oauthStartTask.current = null;
        if (isCurrent()) setDeviceAuthStarting(false);
        setOauthSessionRevision((value) => value + 1);
      }
    };

    const handleSwitchBrowserOAuth = async () => {
      if (oauthMethod === "browser" || oauthCompletingRef.current) return;
      const attempt = ++oauthAttemptSeqRef.current;
      const isCurrent = () => attempt === oauthAttemptSeqRef.current
        && showAddModalRef.current && addTabRef.current === "oauth";
      oauthActiveRef.current = false;
      try {
        await oauthStartTask.current;
        if (!isCurrent()) return;
        const loginId = oauthCancelLoginId.current ?? oauthLoginIdRef.current;
        if (loginId) await cancelOauthSession(loginId);
      } catch (error) {
        if (isCurrent()) {
          setDeviceAuthStarting(false);
          setDeviceAuthError(String(error).replace(/^Error:\s*/, ""));
        }
        return;
      }
      if (!isCurrent()) return;
      setOauthMethod("browser");
      setDeviceAuthInfo(null);
      setDeviceAuthError(null);
      setDeviceAuthStarting(false);
      setDeviceCodeCopied(false);
      setOauthPrepareError(null);
      setOauthTimeoutInfo(null);
      setOauthUrl(null);
      prepareOauthUrl();
    };

    const handleCopyDeviceCode = async () => {
      if (!deviceAuthInfo?.userCode) return;
      try {
        await navigator.clipboard.writeText(deviceAuthInfo.userCode);
        setDeviceCodeCopied(true);
        window.setTimeout(() => setDeviceCodeCopied(false), 1200);
      } catch (error) {
        setDeviceAuthError(String(error).replace(/^Error:\s*/, ""));
      }
    };
  
    const handleOpenCodexSecuritySettings = async () => {
      try {
        await openUrl("https://chatgpt.com/#settings/Security");
      } catch (error) {
        setDeviceAuthError(String(error).replace(/^Error:\s*/, ""));
      }
    };
  
    const handleSubmitOauthCallbackUrl = async () => {
      if (oauthCompletingRef.current) return;
      const callbackUrl = oauthCallbackInput.trim();
      if (!callbackUrl) return;
      const loginId = oauthLoginIdRef.current;
      if (!loginId) {
        setOauthCallbackError(t("common.shared.oauth.failed", "Ủy quyền thất bại"));
        return;
      }
  
      setOauthCallbackSubmitting(true);
      setOauthCallbackError(null);
      setOauthRetryAction(null);
      oauthCompletingRef.current = true;
      let tokenExchangeStarted = false;
      try {
        if (oauthCompletedAccountRef.current?.loginId !== loginId) {
          await codexService.submitCodexOAuthCallbackUrl(loginId, callbackUrl);
        }
        setAddStatus("loading");
        setAddMessage(t("codex.oauth.exchanging", "Đang đổi token..."));
        tokenExchangeStarted = true;
        const account = await resolveCompletedOauthAccount(loginId);
        await completeOauthSuccess(account);
      } catch (e) {
        completeOauthError(e, tokenExchangeStarted, true);
      } finally {
        oauthCompletingRef.current = false;
        setOauthCallbackSubmitting(false);
      }
    };
  
    const handleRetryOauthTokenExchange = async () => {
      const loginId = oauthLoginIdRef.current;
      if (!loginId || oauthCompletingRef.current) return;
      setOauthCallbackSubmitting(true);
      setOauthCallbackError(null);
      setOauthRetryAction(null);
      setAddStatus("loading");
      setAddMessage(t(oauthCompletedAccountRef.current?.loginId === loginId
        ? "common.saving"
        : "codex.oauth.exchanging"));
      oauthCompletingRef.current = true;
      try {
        const account = await resolveCompletedOauthAccount(loginId);
        await completeOauthSuccess(account);
      } catch (e) {
        completeOauthError(e, true);
      } finally {
        oauthCompletingRef.current = false;
        setOauthCallbackSubmitting(false);
      }
    };
  return {
    apiBaseUrlInput,
    apiKeyInput,
    apiKeyInputVisible,
    apiKeyUsageDetailAccount,
    apiKeyUsageInFlightRef,
    apiKeyUsageMap,
    apiModelCatalogDraft,
    apiModelCatalogError,
    apiModelCatalogFetching,
    apiModelCatalogInput,
    apiModelCatalogSyncAvailable,
    apiModelContextWindowsInput,
    apiProviderPresetId,
    apiSyncModelCatalogToCodex,
    boundLocalAccessOAuthAccount,
    buildApiProviderPayload,
    customSortDropTargetId,
    customSortOrder,
    deepSeekUsageRetryIdsRef,
    deviceAuthError,
    deviceAuthInfo,
    deviceAuthStarting,
    deviceCodeCopied,
    draggedCustomSortAccountId,
    editingApiKeyCredentialsId,
    editingApiKeyNameId,
    editingApiKeyNameValue,
    handleCopyDeviceCode,
    handleCopyOauthUrl,
    handleOpenCodexSecuritySettings,
    handleOpenAuthorizationBrowser,
    handleOpenOauthIncognitoWindow,
    handleOpenOauthUrl,
    handleOauthProxyToggle,
    handleOauthProxyInputChange,
    handleOauthProxyStart,
    handlePendingOAuthEmailInputChange,
    handleReleaseOauthPort,
    handleRetryOauthAfterTimeout,
    handleRetryOauthTokenExchange,
    handleSavePendingOAuthAccount,
    handleStartDeviceAuth,
    handleSubmitOauthCallbackUrl,
    handleSwitchBrowserOAuth,
    inlineRenameDiscardRef,
    isLocalAccessOAuthBinding,
    isOauthTimeoutState,
    oauthRetryAction,
    managedProviderApiKeyId,
    managedProviderId,
    managedProviders,
    managedProvidersLoading,
    newManagedProviderNameInput,
    oauthAccounts,
    oauthBindingAccount,
    oauthBindingAccountId,
    oauthBindingAutoSwitch,
    oauthBindingEligibleAccounts,
    oauthBindingError,
    oauthBindingErrorScrollKey,
    oauthBindingHasExistingBinding,
    oauthBindingHourlyReserveDraft,
    oauthBindingHourlyReserveInputRef,
    oauthBindingQuotaReserve,
    oauthBindingQuotaReserveEditorOpen,
    oauthBindingQuotaReserveFieldErrors,
    oauthBindingSaving,
    oauthBindingSelectedAccountId,
    oauthBindingTargetActive,
    oauthBindingTargetKind,
    oauthBindingWeeklyReserveDraft,
    oauthBindingWeeklyReserveInputRef,
    oauthCallbackError,
    oauthCallbackInput,
    oauthCallbackSubmitting,
    oauthCompletingRef,
    oauthLoginIdRef,
    oauthMethod,
    oauthProxyEnabled,
    oauthProxyInput,
    oauthProxyReady,
    oauthProxyFieldError,
    oauthProxyUsesAccountExit,
    oauthProxyExitLabel,
    oauthPortInUse,
    oauthPrepareError,
    oauthTimeoutInfo,
    oauthUrl,
    oauthUrlCopied,
    quickSwitchAccount,
    quickSwitchAccountId,
    quickSwitchApiKeyId,
    quickSwitchError,
    quickSwitchProviderId,
    quickSwitchSubmitting,
    reloadManagedProviders,
    resolveManagedProviderIdForAccount,
    savingApiKeyNameId,
    selectedApiProviderPreset,
    selectedManagedProvider,
    selectedManagedProviderApiKey,
    selectedOAuthBindingAccount,
    selectedQuickSwitchApiKey,
    selectedQuickSwitchProvider,
    setAddMessage,
    setAddStatus,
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
    setCustomSortDropTargetId,
    setCustomSortOrder,
    setDraggedCustomSortAccountId,
    setEditingApiKeyCredentialsId,
    setEditingApiKeyNameId,
    setEditingApiKeyNameValue,
    setManagedProviderApiKeyId,
    setManagedProviderId,
    setManagedProviders,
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
    setOauthCallbackInput,
    setQuickSwitchAccountId,
    setQuickSwitchApiKeyId,
    setQuickSwitchError,
    setQuickSwitchProviderId,
    setQuickSwitchSubmitting,
    setSavingApiKeyNameId,
    setShowCustomSortModal,
    setSwitching,
    setVisibleApiKeyAccountIds,
    showAdditionalQuota,
    showCodeReviewQuota,
    showCustomSortModal,
    switching,
    visibleApiKeyAccountIds,
  };
}
