import { quotaWindowText } from "../utils/locale";
import { CodexDeviceRestrictions } from "../components/codex/CodexDeviceRestrictions";
import { resolveCodexAccountDisplayName } from "../utils/codexAccountDisplayName";
import { useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import {
  RefreshCw,
  Download,
  X,
  Database,
  Copy,
  Check,
  CircleAlert,
  Minimize2,
} from "lucide-react";
import { buildCodexAccountPresentation } from "../presentation/platformAccountPresentation";
import { CodexOverviewTabsHeader } from "../components/CodexOverviewTabsHeader";
import { CodexInstancesContent } from "./CodexInstancesPage";
import { CodexLaunchPreviewModal } from "../components/codex/CodexLaunchPreviewModal";
import { AccountFormReadDialog } from "../components/AccountFormReadDialog";
import { CodexSessionManager } from "../components/codex/CodexSessionManager";
import { CodexCliLaunchDialog } from "../components/codex/CodexCliLaunchDialog";
import { CodexModelProviderManager } from "../components/codex/CodexModelProviderManager";
import { getCodexQuotaWindowLabel, isCodexApiKeyAccount, type CodexAccount } from "../types/codex";
import type { useCodexAccountsPageController } from "./CodexAccountsPage";
import { CodexOAuthBindingModal } from "./CodexOAuthBindingModal";
import { CodexAccountsOverviewPanel } from "./CodexAccountsOverviewPanel";
import { CodexTopLayoutPage } from "../components/codex/CodexTopLayoutPage";
import { CodexEgressProxyPage } from "../components/codex/CodexEgressProxyPage";
import { CodexQuotaHistoryPage } from "../components/codex/CodexQuotaHistoryPage";
import { CODEX_API_SERVICE_PROXY_TARGET, apiServiceProxyAccount } from "../services/codexProxyTargetService";
import { CodexAccountProxyPreview } from "../components/codex/CodexAccountProxyPreview";
import { CODEX_OPEN_PROXY_EVENT, canUseCodexAccountProxy } from "../utils/codexAccountProxy";
import {
  normalizeCodexTopLayout,
} from "../utils/codexTopLayoutPreferences";


import { useCodexTopLayoutPreference } from "../hooks/useCodexTopLayoutPreference";

import { codexPageRegistry } from '../components/codex/codexPageRegistry';

export type CodexAccountsViewProps = ReturnType<typeof useCodexAccountsPageController>;

/** View of CodexAccountsPage; state and actions come from the controller. */
export function CodexAccountsView(props: CodexAccountsViewProps) {
  const {
    accounts,
    activeBatchImportCheckQuota,
    activeLaunchPreviewAccount,
    activeTab,
    batchImportBusy,
    batchImportCheckQuota,
    batchImportCounts,
    batchImportError,
    batchImportMinimumQuota,
    batchImportOpen,
    batchImportPreview,
    batchImportProgress,
    batchImportProgressCurrent,
    batchImportProgressPercent,
    batchImportProgressTotal,
    batchImportResult,
    batchImportSelectableIds,
    batchImportSelectableIdSet,
    batchImportSelectedCountLabel,
    batchImportSelectedIds,
    batchImportSelectedSelectableCount,
    batchImportTagsInput,
    batchImportVisibleItems,
    boundLocalAccessOAuthAccount,
    buildAccountLaunchPreviewActions,
    buildAccountLaunchPreviewSummary,
    buildLocalAccessLaunchPreviewActions,
    buildLocalAccessLaunchPreviewSummary,
    clearBatchImportSelection,
    cliLaunchModal,
    closeCliLaunchModal,
    closeExternalImportProgressModal,
    externalImportPercent,
    externalImportProgress,
    externalImportRunning,
    externalImportStepIndex,
    externalImportSteps,
    externalImportSyncError,
    handleBatchImportCheckQuotaChange,
    handleCancelBatchImport,
    handleChooseCodexCliWorkingDir,
    handleCloseBatchImport,
    handleConfirmBatchImport,
    handleCopyCodexCliCommand,
    handleCopyExternalImportErrors,
    handleExecuteCodexCli,
    handleExecuteLaunchPreview,
    handleExecuteLocalAccessLaunchPreview,
    handleResumeBatchImport,
    handleSyncImportedToApiServiceChange,
    handleViewExternalImportAccounts,
    launchPreviewInstanceId,
    launchPreviewInstanceLabel,
    launchPreviewInstanceOptions,
    localAccessCollection,
    localAccessLaunchPreviewOpen,
    localAccessSaving,
    maskAccountText,
    openCodexAddModal,
    openLocalAccessOAuthBindingModal,
    openOAuthBindingModal,
    overviewLayoutMode,
    prepareCodexCliLaunch,
    resolveBoundOAuthAccount,
    renderApiKeyUsageDetailModal,
    renderQuotaErrorDetailModal,
    selectAllBatchImportAccounts,
    selectedTerminal,
    selectReadyBatchImportAccounts,
    setActiveTab,
    setBatchImportOpen,
    setBatchImportMinimumQuota,
     setBatchImportTagsInput,
     setLaunchPreviewAccount,
     handleLaunchPreviewInstanceChange,
     setLocalAccessLaunchPreviewOpen,
    setManagedProviders,
    managedProviders, editingApiKeyCredentialsId, closeApiKeyCredentialsModal, apiKeyEditorRead, apiKeyEditorReadError,
    setSelectedTerminal,
    sortedAccountsForInstances,
    syncImportedToApiService,
    t,
    terminalOptions,
    toggleBatchImportItem,
    updateCodexCliWorkingDir,
  } = props;
  const { layout: savedTopLayout, changeLayout: setTopLayout, storageError, retry } = useCodexTopLayoutPreference();
  const pageRegistry = useMemo(() => codexPageRegistry(t), [t]);
  const topLayout = useMemo(() => normalizeCodexTopLayout(savedTopLayout, pageRegistry.map(page => page.id)), [savedTopLayout, pageRegistry]);
  useEffect(() => {
    if (!pageRegistry.some(page => page.id === activeTab)) setActiveTab('overview');
  }, [activeTab, pageRegistry, setActiveTab]);
  useEffect(() => {
    const openPage = (event: Event) => {
      const id = (event as CustomEvent).detail;
      if (pageRegistry.some(page => page.id === id)) setActiveTab(id);
    };
    window.addEventListener('codex:open-builtin-page', openPage);
    return () => window.removeEventListener('codex:open-builtin-page', openPage);
  }, [pageRegistry, setActiveTab]);
  const [proxyAccountId, setProxyAccountId] = useState<string | null>(null);
  const [proxyPreviewId, setProxyPreviewId] = useState<string | null>(null);
  // The shortcut opens a read-only summary; only its explicit action leaves for the page.
  const proxyPreviewAccount = proxyPreviewId === CODEX_API_SERVICE_PROXY_TARGET ? apiServiceProxyAccount(t("codex.localAccess.title")) : accounts.find(
    (account) => account.id === proxyPreviewId && canUseCodexAccountProxy(account),
  );
  useEffect(() => {
    const openProxy = (event: Event) => {
      const accountId: unknown = (event as CustomEvent).detail;
      if (typeof accountId !== 'string' || (accountId !== CODEX_API_SERVICE_PROXY_TARGET && !accounts.some((account) =>
        account.id === accountId && canUseCodexAccountProxy(account)))) return;
      // Card and table shortcuts open the account's proxy preview without leaving the list.
      setProxyPreviewId(accountId);
    };
    window.addEventListener(CODEX_OPEN_PROXY_EVENT, openProxy);
    return () => window.removeEventListener(CODEX_OPEN_PROXY_EVENT, openProxy);
  }, [accounts]);


  const launchPreviewOAuthBindingAccount =
    activeLaunchPreviewAccount && isCodexApiKeyAccount(activeLaunchPreviewAccount)
      ? resolveBoundOAuthAccount(activeLaunchPreviewAccount)
      : null;
  const launchPreviewOAuthBinding =
    activeLaunchPreviewAccount && isCodexApiKeyAccount(activeLaunchPreviewAccount)
      ? {
          boundAccountLabel: launchPreviewOAuthBindingAccount
            ? maskAccountText(
                launchPreviewOAuthBindingAccount.account_name ||
                  launchPreviewOAuthBindingAccount.email ||
                  launchPreviewOAuthBindingAccount.id,
              )
            : null,
          needsReauth: Boolean(
            launchPreviewOAuthBindingAccount?.requires_reauth,
          ),
          reauthDescription:
            launchPreviewOAuthBindingAccount?.reauth_reason?.trim() || null,
        }
      : null;

  /** OAuth binding for the API service preview, from the same data as the card. */
  const localAccessLaunchPreviewOAuthBindingAccount =
    boundLocalAccessOAuthAccount ?? null;
  const localAccessLaunchPreviewOAuthBinding = {
    boundAccountLabel: localAccessLaunchPreviewOAuthBindingAccount
      ? maskAccountText(
          localAccessLaunchPreviewOAuthBindingAccount.account_name ||
            localAccessLaunchPreviewOAuthBindingAccount.email ||
            localAccessLaunchPreviewOAuthBindingAccount.id,
        )
      : null,
    needsReauth: Boolean(
      localAccessLaunchPreviewOAuthBindingAccount?.requires_reauth,
    ),
    reauthDescription:
      localAccessLaunchPreviewOAuthBindingAccount?.reauth_reason?.trim() || null,
  };

  /** Opens the OAuth binding dialog; it belongs to the view, so it works on every tab. */
  const handlePreviewBindOAuth = (account: CodexAccount) => {
    openOAuthBindingModal(account);
  };

  /** When the bound OAuth account must sign in again, use the same entry as the account card. */
  const handlePreviewReauthorizeOAuth = (account: CodexAccount) => {
    const boundAccount = resolveBoundOAuthAccount(account);
    if (boundAccount) {
      openCodexAddModal("oauth", boundAccount);
    }
  };

  const cliLaunchAccount = cliLaunchModal?.target === "account"
    ? accounts.find((entry) => entry.id === cliLaunchModal.accountId)
    : undefined;
  const cliLaunchPlan = cliLaunchAccount ? buildCodexAccountPresentation(cliLaunchAccount, t) : null;

  return (
    <div
      className={`codex-accounts-page codex-accounts-page--${overviewLayoutMode}`}
    >
      <CodexOverviewTabsHeader
        pageRegistry={pageRegistry}
        active={activeTab}
        onTabChange={setActiveTab}
        tabs={topLayout.order}
        tabPlacement={topLayout.placement}
      />

      {activeTab === "overview" && <CodexDeviceRestrictions accounts={accounts} maskAccountText={maskAccountText} />}

      {storageError && (
        <div className="codex-top-layout-save-error" role="alert">
          <CircleAlert size={16} />
          <span>{t(`codex.more.topLayout${storageError === "read" ? "Read" : "Save"}Failed`)}</span>
          <button type="button" className="btn btn-secondary compact" onClick={retry}>{t("common.retry")}</button>
        </div>
      )}

      {activeTab === "top-layout" && <CodexTopLayoutPage
        pages={pageRegistry}
        layout={topLayout}
        onChange={setTopLayout}
        onBack={() => setActiveTab("overview")}
      />}
      {activeTab === "proxy" && <CodexEgressProxyPage
        accounts={accounts}
        accountId={proxyAccountId}
        resolveDisplayName={(account) =>
          maskAccountText(resolveCodexAccountDisplayName(account, t("common.apiKeyAccount")))
        }
        onBack={() => setActiveTab("overview")}
      />}
      {activeTab === "quota-history" && <CodexQuotaHistoryPage
        accounts={accounts}
        resolveDisplayName={(account) =>
          maskAccountText(resolveCodexAccountDisplayName(account, t("common.apiKeyAccount")))
        }
      />}

      {batchImportOpen &&
        createPortal(
          <div className="modal-overlay codex-batch-import-overlay">
            <div
              className="modal-content codex-batch-import-modal"
              onClick={(event) => event.stopPropagation()}
            >
              <div className="modal-header">
                <div>
                  <h2>{t("codex.batchImport.title", "Nhập hàng loạt Codex")}</h2>
                  <p className="codex-batch-import-subtitle">
                    {batchImportResult
                      ? t("codex.batchImport.resultSubtitle", "Kết quả nhập")
                      : batchImportProgress?.phase === "importing" ||
                          batchImportProgress?.phase === "finalizing"
                        ? t(
                            "codex.batchImport.importSubtitle",
                            "Đang lưu các tài khoản đã chọn",
                          )
                        : batchImportBusy
                          ? activeBatchImportCheckQuota
                            ? t(
                                "codex.batchImport.scanSubtitle",
                                "Đang phân tích và kiểm tra từng tài khoản",
                              )
                            : t(
                                "codex.batchImport.parseSubtitle",
                                "Đang phân tích tệp tài khoản",
                              )
                          : batchImportPreview
                            ? t(
                                "codex.batchImport.previewSubtitle",
                                "Chọn tài khoản để lưu",
                              )
                            : activeBatchImportCheckQuota
                              ? t(
                                  "codex.batchImport.scanSubtitle",
                                  "Đang phân tích và kiểm tra từng tài khoản",
                                )
                              : t(
                                  "codex.batchImport.parseSubtitle",
                                  "Đang phân tích tệp tài khoản",
                                )}
                  </p>
                </div>
                <div className="codex-batch-import-header-actions">
                  {batchImportBusy && (
                    <button
                      type="button"
                      className="btn btn-secondary compact"
                      onClick={() => setBatchImportOpen(false)}
                    >
                      <Minimize2 size={14} />
                      {t("codex.batchImport.runInBackground", "Lý lịch")}
                    </button>
                  )}
                  <button
                    className="modal-close"
                    onClick={() => void handleCloseBatchImport()}
                  >
                    <X size={18} />
                  </button>
                </div>
              </div>

              <div className="codex-batch-import-body">
                {batchImportError && (
                  <div className="codex-batch-import-error">
                    <CircleAlert size={16} />
                    <span>{batchImportError}</span>
                  </div>
                )}

                {!batchImportResult && (
                  <div className="codex-batch-import-progress-panel">
                    <div className="codex-batch-import-progress-head">
                      <span>
                        {batchImportProgress?.phase === "cancelling"
                          ? t("codex.batchImport.cancelling", "Đang hủy...")
                          : batchImportBusy
                            ? batchImportProgress?.phase === "importing" ||
                              batchImportProgress?.phase === "finalizing"
                              ? t("codex.batchImport.importing", "Nhập khẩu")
                              : activeBatchImportCheckQuota
                                ? t("codex.batchImport.scanning", "Đang quét")
                                : t("codex.batchImport.parsing", "Đang phân tích")
                            : batchImportPreview?.status === "cancelled"
                              ? t("codex.batchImport.cancelled", "Đã hủy")
                              : batchImportPreview
                                ? activeBatchImportCheckQuota
                                  ? t("codex.batchImport.scanDone", "Quét xong")
                                  : t("codex.batchImport.parseDone", "Phân tích xong")
                                : activeBatchImportCheckQuota
                                  ? t("codex.batchImport.scanning", "Đang quét")
                                  : t("codex.batchImport.parsing", "Đang phân tích")}
                      </span>
                      <strong>
                        {batchImportProgressCurrent}/{batchImportProgressTotal}
                      </strong>
                    </div>
                    <div className="codex-batch-import-progress-track">
                      <div
                        className="codex-batch-import-progress-fill"
                        style={{
                          width: `${batchImportProgressPercent}%`,
                        }}
                      />
                    </div>
                    {batchImportProgress?.currentLabel && (
                      <div className="codex-batch-import-current">
                        {t("codex.batchImport.current", "Hiện tại")}:{" "}
                        {maskAccountText(batchImportProgress.currentLabel)}
                      </div>
                    )}
                  </div>
                )}

                {batchImportResult ? (
                  <div className="codex-batch-import-result">
                    {batchImportResult.cancelled && (
                      <div className="codex-batch-import-cancelled-note">
                        {t(
                          "codex.batchImport.importCancelledSummary",
                          "Đã hủy nhập sau khi xử lý {{processed}}/{{total}} tài khoản.",
                        )
                          .replace(
                            "{{processed}}",
                            String(batchImportResult.processed),
                          )
                          .replace(
                            "{{total}}",
                            String(batchImportResult.total),
                          )}
                      </div>
                    )}
                    <div className="codex-batch-import-stat-grid">
                      <div>
                        <span>{t("codex.batchImport.imported", "Đã nhập")}</span>
                        <strong>{batchImportResult.imported.length}</strong>
                      </div>
                      <div>
                        <span>{t("codex.batchImport.failed", "Thất bại")}</span>
                        <strong>{batchImportResult.failed.length}</strong>
                      </div>
                    </div>
                    {batchImportResult.failed.length > 0 && (
                      <div className="codex-batch-import-list compact">
                        {batchImportResult.failed.map((item) => (
                          <div
                            className="codex-batch-import-row"
                            key={item.email}
                          >
                            <div>
                              <strong>{maskAccountText(item.email)}</strong>
                              <small>{item.error}</small>
                            </div>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                ) : batchImportPreview ? (
                  <>
                    <div className="codex-batch-import-stat-grid">
                      <div>
                        <span>
                          {t("codex.batchImport.groups.ready", "Có thể nhập")}
                        </span>
                        <strong>{batchImportCounts.ready}</strong>
                      </div>
                      <div>
                        <span>
                          {t("codex.batchImport.groups.quotaFailed", "Lỗi")}
                        </span>
                        <strong>{batchImportCounts.quotaFailed}</strong>
                      </div>
                      <div>
                        <span>
                          {t("codex.batchImport.groups.existing", "Đã có")}
                        </span>
                        <strong>{batchImportCounts.existing}</strong>
                      </div>
                      <div>
                        <span>
                          {t("codex.batchImport.groups.invalid", "Không hợp lệ")}
                        </span>
                        <strong>{batchImportCounts.invalid}</strong>
                      </div>
                    </div>

                    <div className="codex-batch-import-toolbar">
                      <div className="codex-batch-import-toolbar-main">
                        <span>{batchImportSelectedCountLabel}</span>
                        <label className="codex-batch-import-check-toggle">
                          <input
                            type="checkbox"
                            checked={batchImportCheckQuota}
                            disabled={batchImportBusy}
                            onChange={(event) =>
                              void handleBatchImportCheckQuotaChange(
                                event.target.checked,
                              )
                            }
                          />
                          <span className="codex-batch-import-check-switch" />
                          <span>
                            {t(
                              "codex.batchImport.checkQuotaToggle",
                              "Kiểm tra trước khi nhập",
                            )}
                          </span>
                        </label>
                        <label className="codex-batch-import-check-toggle">
                          <input
                            type="checkbox"
                            checked={syncImportedToApiService}
                            disabled={batchImportBusy}
                            onChange={(event) =>
                              handleSyncImportedToApiServiceChange(
                                event.target.checked,
                              )
                            }
                          />
                          <span className="codex-batch-import-check-switch" />
                          <span>
                            {t(
                              "codex.importApiService.toggle",
                              "Thêm vào dịch vụ API",
                            )}
                          </span>
                        </label>
                      </div>
                      <div className="codex-batch-import-actions">
                        <button
                          type="button"
                          className="btn btn-secondary compact"
                          disabled={
                            batchImportBusy ||
                            batchImportSelectableIds.length === 0
                          }
                          onClick={selectAllBatchImportAccounts}
                        >
                          {t(
                            "codex.batchImport.selectAllAccounts",
                            "Chọn tất cả",
                          )}
                        </button>
                        <button
                          type="button"
                          className="btn btn-secondary compact"
                          disabled={
                            batchImportBusy ||
                            !batchImportVisibleItems.some((item) =>
                              batchImportSelectableIdSet.has(item.itemId) &&
                              (item.status === "ready" || item.status === "existing"),
                            )
                          }
                          onClick={selectReadyBatchImportAccounts}
                        >
                          {t("codex.batchImport.selectReady", "Chọn tài khoản OK")}
                        </button>
                        <button
                          type="button"
                          className="btn btn-secondary compact"
                          disabled={
                            batchImportBusy ||
                            batchImportSelectedSelectableCount === 0
                          }
                          onClick={clearBatchImportSelection}
                        >
                          {t("codex.batchImport.clearSelection", "Bỏ chọn")}
                        </button>
                      </div>
                    </div>

                    {activeBatchImportCheckQuota && (
                      <div className="codex-batch-import-tags-row">
                        <label className="codex-batch-import-tags-label" htmlFor="codex-batch-import-minimum-quota">
                          {t("codex.batchImport.minimumQuota")}
                        </label>
                        <input
                          id="codex-batch-import-minimum-quota"
                          className="codex-batch-import-tags-input"
                          type="number"
                          min={0}
                          max={100}
                          step={1}
                          value={batchImportMinimumQuota || ""}
                          placeholder="0"
                          disabled={batchImportBusy}
                          aria-describedby="codex-batch-import-quota-hint"
                          onChange={(event) => setBatchImportMinimumQuota(
                            Math.max(0, Math.min(100, Math.round(event.currentTarget.valueAsNumber || 0))),
                          )}
                        />
                      </div>
                    )}
                    {activeBatchImportCheckQuota && (
                      <small id="codex-batch-import-quota-hint" className="codex-batch-import-quota-hint">
                        {t("codex.batchImport.minimumQuotaHint")}
                      </small>
                    )}

                    <div className="codex-batch-import-tags-row">
                      <label
                        className="codex-batch-import-tags-label"
                        htmlFor="codex-batch-import-tags"
                      >
                        {t("codex.batchImport.bulkTagsLabel", "Gắn thẻ sau nhập")}
                      </label>
                      <input
                        id="codex-batch-import-tags"
                        type="text"
                        className="codex-batch-import-tags-input"
                        value={batchImportTagsInput}
                        disabled={batchImportBusy}
                        onChange={(event) =>
                          setBatchImportTagsInput(event.target.value)
                        }
                        placeholder={t(
                          "codex.batchImport.bulkTagsPlaceholder",
                          "Tuỳ chọn; cách nhau bằng dấu phẩy/khoảng trắng",
                        )}
                      />
                    </div>

                    <div className="codex-batch-import-list">
                      {batchImportMinimumQuota > 0 && batchImportVisibleItems.length === 0 && (
                        <div className="codex-batch-import-empty">{t("codex.batchImport.minimumQuotaEmpty")}</div>
                      )}
                      {[...batchImportVisibleItems].reverse().map((item) => {
                        const selectable = batchImportSelectableIdSet.has(
                          item.itemId,
                        );
                        const checked =
                          selectable &&
                          batchImportSelectedIds.includes(item.itemId);
                        return (
                          <label
                            className={`codex-batch-import-row status-${item.status}`}
                            key={item.itemId}
                          >
                            <input
                              type="checkbox"
                              checked={checked}
                              disabled={!selectable || batchImportBusy}
                              onChange={() =>
                                toggleBatchImportItem(item.itemId)
                              }
                            />
                            <div className="codex-batch-import-row-main">
                              <div className="codex-batch-import-row-title">
                                <strong>{maskAccountText(item.label)}</strong>
                                <span>{item.accountType}</span>
                              </div>
                              <div className="codex-batch-import-row-meta">
                                <span>{item.source}</span>
                                {item.provider && <span>{item.provider}</span>}
                                {item.quotaWindows?.map(({ kind, percentage, windowMinutes }) => {
                                  const windowLabel = getCodexQuotaWindowLabel(windowMinutes ?? undefined, kind);
                                  const label = windowLabel === "Weekly" ? t("codex.quota.weekly") : quotaWindowText(windowLabel);
                                  return <span key={kind}>{label} {percentage}%</span>;
                                })}
                                {item.status === "ready" && (
                                  <span>
                                    {activeBatchImportCheckQuota
                                      ? t(
                                          "codex.batchImport.quotaOk",
                                          "Tài khoản OK",
                                        )
                                      : t(
                                          "codex.batchImport.groups.ready",
                                          "Có thể nhập",
                                        )}
                                  </span>
                                )}
                                {item.status === "quota_failed" && (
                                  <span>
                                    {t("codex.batchImport.quotaFailed", "Lỗi")}
                                  </span>
                                )}
                                {item.status === "existing" && (
                                  <span>
                                    {t(
                                      "codex.batchImport.groups.existing",
                                      "Đã có",
                                    )}
                                  </span>
                                )}
                                {item.status === "invalid" && (
                                  <span>
                                    {t(
                                      "codex.batchImport.groups.invalid",
                                      "Không hợp lệ",
                                    )}
                                  </span>
                                )}
                              </div>
                              {(item.quotaError || item.error) && (
                                <small className="codex-batch-import-row-error">
                                  {item.quotaError || item.error}
                                </small>
                              )}
                            </div>
                          </label>
                        );
                      })}
                    </div>
                  </>
                ) : (
                  <div className="codex-batch-import-empty">
                    <RefreshCw size={18} className="loading-spinner" />
                    {t("codex.batchImport.preparing", "Đang chuẩn bị nhập...")}
                  </div>
                )}
              </div>

              <div className="modal-footer codex-batch-import-footer">
                {batchImportResult ? (
                  <button
                    className="btn btn-primary"
                    onClick={() => void handleCloseBatchImport()}
                  >
                    {t("common.close", "Đóng")}
                  </button>
                ) : (
                  <>
                    <button
                      className="btn btn-secondary"
                      onClick={() =>
                        batchImportBusy
                          ? void handleCancelBatchImport()
                          : void handleCloseBatchImport()
                      }
                      disabled={batchImportProgress?.phase === "cancelling"}
                    >
                      {batchImportBusy
                        ? batchImportProgress?.phase === "importing" ||
                          batchImportProgress?.phase === "finalizing"
                          ? t("codex.batchImport.cancelImport", "Hủy nhập")
                          : activeBatchImportCheckQuota
                            ? t("codex.batchImport.cancelScan", "Hủy quét")
                            : t("codex.batchImport.cancelParse", "Hủy phân tích")
                        : t("common.close", "Đóng")}
                    </button>
                    {!batchImportBusy &&
                      batchImportPreview?.status === "cancelled" && (
                        <button
                          className="btn btn-secondary"
                          onClick={() => void handleResumeBatchImport()}
                        >
                          <RefreshCw size={16} />
                          {activeBatchImportCheckQuota
                            ? t("codex.batchImport.resumeScan", "Tiếp tục quét")
                            : t("codex.batchImport.resumeParse", "Tiếp tục phân tích")}
                        </button>
                      )}
                    {!batchImportBusy && (
                      <button
                        className="btn btn-primary"
                        onClick={() => void handleConfirmBatchImport()}
                        disabled={
                          !batchImportPreview ||
                          batchImportSelectedSelectableCount === 0
                        }
                      >
                        <Download size={16} />
                        {activeBatchImportCheckQuota
                          ? t(
                              "codex.batchImport.importChecked",
                              "Nhập các tài khoản đã kiểm tra",
                            )
                          : t(
                              "codex.batchImport.directImport",
                              "Nhập trực tiếp không kiểm tra",
                            )}
                        {batchImportSelectedSelectableCount > 0
                          ? ` (${batchImportSelectedSelectableCount})`
                          : ""}
                      </button>
                    )}
                    {!batchImportBusy && (
                      <button
                        className="btn btn-success"
                        onClick={() =>
                          void handleConfirmBatchImport({
                            addToApiService: true,
                          })
                        }
                        disabled={
                          localAccessSaving ||
                          !batchImportPreview ||
                          batchImportSelectedSelectableCount === 0
                        }
                      >
                        {localAccessSaving ? (
                          <RefreshCw size={16} className="loading-spinner" />
                        ) : (
                          <Database size={16} />
                        )}
                        {activeBatchImportCheckQuota
                          ? t(
                              "codex.batchImport.importCheckedAndAddToApiService",
                              "Nhập tài khoản đã kiểm tra và thêm vào Dịch vụ API",
                            )
                          : t(
                              "codex.batchImport.directImportAndAddToApiService",
                              "Nhập trực tiếp và thêm vào Dịch vụ API",
                            )}
                        {batchImportSelectedSelectableCount > 0
                          ? ` (${batchImportSelectedSelectableCount})`
                          : ""}
                      </button>
                    )}
                  </>
                )}
              </div>
            </div>
          </div>,
          document.body,
        )}

      {externalImportProgress.visible && (
        <div className="modal-overlay codex-external-import-overlay">
          <div
            className="modal-content codex-external-import-modal"
            onClick={(event) => event.stopPropagation()}
          >
            <div className="modal-header">
              <h2>
                {t("common.shared.externalImport.titleCodex", "Nhập hàng loạt Codex")}
              </h2>
              {!externalImportRunning && (
                <button
                  className="modal-close"
                  onClick={closeExternalImportProgressModal}
                  aria-label={t("common.close", "Đóng")}
                >
                  <X />
                </button>
              )}
            </div>
            <div className="codex-external-import-body">
              <div className="codex-external-import-main">
                <div className="codex-external-import-primary">
                  <div
                    className={`codex-external-import-status is-${externalImportProgress.status}`}
                  >
                    {externalImportRunning ? (
                      <RefreshCw size={18} className="loading-spinner" />
                    ) : externalImportProgress.status === "success" ? (
                      <Check size={18} />
                    ) : (
                      <CircleAlert size={18} />
                    )}
                    <span>{externalImportProgress.message}</span>
                  </div>

                  <div className="codex-external-import-progress-card">
                    <div className="codex-external-import-progress-head">
                      <span>{externalImportPercent}%</span>
                      <strong>
                        {externalImportProgress.current > 0 &&
                        externalImportProgress.total > 0
                          ? `${externalImportProgress.current}/${externalImportProgress.total}`
                          : ""}
                      </strong>
                    </div>
                    <div className="codex-external-import-progress-track">
                      <div
                        className="codex-external-import-progress-fill"
                        style={{ width: `${externalImportPercent}%` }}
                      />
                    </div>
                  </div>
                </div>

                <div className="codex-external-import-side">
                  <div className="codex-external-import-stats">
                    <div>
                      <span>
                        {t("common.shared.externalImport.total", "Tổng")}
                      </span>
                      <strong>{externalImportProgress.total}</strong>
                    </div>
                    <div>
                      <span>
                        {t("common.shared.externalImport.success", "Thành công")}
                      </span>
                      <strong>{externalImportProgress.success}</strong>
                    </div>
                    <div>
                      <span>
                        {t("common.shared.externalImport.failed", "Thất bại")}
                      </span>
                      <strong>{externalImportProgress.failed}</strong>
                    </div>
                  </div>
                </div>
              </div>

              <div className="codex-external-import-steps">
                {externalImportSteps.map((label, index) => {
                  const isDone = externalImportStepIndex > index;
                  const isActive = externalImportStepIndex === index;
                  return (
                    <div
                      key={label}
                      className={`codex-external-import-step ${isDone ? "is-done" : ""} ${isActive ? "is-active" : ""}`}
                    >
                      <span>{isDone ? <Check size={13} /> : index + 1}</span>
                      <strong>{label}</strong>
                    </div>
                  );
                })}
              </div>

              {externalImportProgress.failures.length > 0 && (
                <div className="codex-external-import-errors">
                  <div className="codex-external-import-errors-head">
                    <strong>
                      {t("common.shared.externalImport.errorsTitle", "Mục thất bại")}
                    </strong>
                    <button
                      className="btn btn-secondary btn-sm"
                      onClick={handleCopyExternalImportErrors}
                    >
                      <Copy size={13} />
                      {t("common.shared.externalImport.copyErrors", "Sao chép lỗi")}
                    </button>
                  </div>
                  <div className="codex-external-import-error-list">
                    {externalImportProgress.failures.map((item) => (
                      <div
                        key={`${item.index}-${item.label}`}
                        className="codex-external-import-error"
                      >
                        <span>
                          {item.index}. {item.label}
                        </span>
                        <small>{item.error}</small>
                      </div>
                    ))}
                  </div>
                </div>
              )}
              {externalImportSyncError && (
                <div className="codex-import-api-service-error" role="alert">
                  <CircleAlert size={16} />
                  <span>
                    {t(
                      "codex.importApiService.syncFailed",
                      "Tài khoản đã được nhập nhưng không thể thêm vào dịch vụ API: {{error}}",
                    ).replace("{{error}}", externalImportSyncError)}
                  </span>
                </div>
              )}
            </div>
            {!externalImportRunning && (
              <div className="modal-footer codex-external-import-footer">
                <button
                  className="btn btn-secondary"
                  onClick={closeExternalImportProgressModal}
                >
                  {t("common.close", "Đóng")}
                </button>
                <button
                  className="btn btn-primary"
                  onClick={handleViewExternalImportAccounts}
                >
                  {t(
                    "common.shared.externalImport.viewAccounts",
                    "Xem tài khoản Codex",
                  )}
                </button>
              </div>
            )}
          </div>
        </div>
      )}

      {renderApiKeyUsageDetailModal()}
      {renderQuotaErrorDetailModal()}

      {activeTab === "overview" && <CodexAccountsOverviewPanel {...props} />}

      {cliLaunchModal && (
        <CodexCliLaunchDialog
          subjectLabel={t("common.shared.columns.account", "Tài khoản")}
          subjectValue={cliLaunchModal.accountLabel}
          subjectBadge={cliLaunchPlan && <span className={`tier-badge codex-account-plan-badge ${cliLaunchPlan.planClass}`}>
            {cliLaunchPlan.planLabel}
          </span>}
          workingDir={{
            value: cliLaunchModal.workingDir,
            error: cliLaunchModal.workingDirError,
            hint: t("instances.launchDialog.rememberDirectory"),
            onChange: updateCodexCliWorkingDir,
            onBlur: () => {
              if (
                cliLaunchModal.workingDir.trim() &&
                !cliLaunchModal.instanceId &&
                !cliLaunchModal.preparing &&
                !cliLaunchModal.executing
              ) {
                void prepareCodexCliLaunch(cliLaunchModal);
              }
            },
            onChoose: () => void handleChooseCodexCliWorkingDir(),
          }}
          terminal={selectedTerminal}
          terminalOptions={terminalOptions}
          onTerminalChange={setSelectedTerminal}
          command={cliLaunchModal.launchCommand}
          commandPlaceholder={
            cliLaunchModal.preparing
              ? t("common.loading", "Đang tải...")
              : t("codex.cli.selectWorkingDir")
          }
          preparing={cliLaunchModal.preparing}
          copied={cliLaunchModal.copied}
          executing={cliLaunchModal.executing}
          successMessage={cliLaunchModal.executeMessage}
          errorMessage={cliLaunchModal.executeError}
          onClose={closeCliLaunchModal}
          onCopy={handleCopyCodexCliCommand}
          onExecute={(command) => void handleExecuteCodexCli(command)}
          showCancelButton
        />
      )}
      {activeLaunchPreviewAccount && (
        <CodexLaunchPreviewModal
          account={activeLaunchPreviewAccount}
          accountLabel={maskAccountText(
            buildCodexAccountPresentation(activeLaunchPreviewAccount, t)
              .displayName ||
              activeLaunchPreviewAccount.email ||
              activeLaunchPreviewAccount.id,
          )}
          summary={buildAccountLaunchPreviewSummary(activeLaunchPreviewAccount)}
          actions={buildAccountLaunchPreviewActions(activeLaunchPreviewAccount)}
          oauthBinding={launchPreviewOAuthBinding}
          onBindOAuth={() => handlePreviewBindOAuth(activeLaunchPreviewAccount)}
          onReauthorizeOAuth={
            launchPreviewOAuthBinding?.needsReauth
              ? () => handlePreviewReauthorizeOAuth(activeLaunchPreviewAccount)
              : undefined
          }
          instanceId={launchPreviewInstanceId}
          instanceLabel={launchPreviewInstanceLabel}
          instanceOptions={launchPreviewInstanceOptions}
          onInstanceChange={handleLaunchPreviewInstanceChange}
          onClose={() => setLaunchPreviewAccount(null)}
          onExecute={handleExecuteLaunchPreview}
        />
      )}
      {localAccessLaunchPreviewOpen && (
        <CodexLaunchPreviewModal
          accountLabel={t("codex.localAccess.title", "Dịch vụ API")}
          accountMetaLabel={t("codex.apiSwitchNotice.type.apiKey", "Khóa API")}
          summary={buildLocalAccessLaunchPreviewSummary()}
          actions={buildLocalAccessLaunchPreviewActions()}
          instanceId={launchPreviewInstanceId}
          instanceLabel={launchPreviewInstanceLabel}
          instanceOptions={launchPreviewInstanceOptions}
          onInstanceChange={handleLaunchPreviewInstanceChange}
          mode="apiService"
          oauthBinding={localAccessLaunchPreviewOAuthBinding}
          onBindOAuth={() => openLocalAccessOAuthBindingModal()}
          onReauthorizeOAuth={
            localAccessLaunchPreviewOAuthBindingAccount?.requires_reauth
              ? () =>
                  openCodexAddModal(
                    "oauth",
                    localAccessLaunchPreviewOAuthBindingAccount,
                  )
              : undefined
          }
          onClose={() => setLocalAccessLaunchPreviewOpen(false)}
          onExecute={handleExecuteLocalAccessLaunchPreview}
        />
      )}

      {/* Placed after the launch preview so it appears on top of it. */}
      <CodexOAuthBindingModal {...props} />

      {activeTab === "instances" && (
        <CodexInstancesContent
          accountsForSelect={sortedAccountsForInstances}
          resolveLaunchPreviewSummary={buildAccountLaunchPreviewSummary}
          resolveLaunchPreviewActions={buildAccountLaunchPreviewActions}
          localAccessLaunchPreviewSummary={
            localAccessCollection
              ? buildLocalAccessLaunchPreviewSummary()
              : undefined
          }
          localAccessLaunchPreviewActions={
            localAccessCollection
              ? buildLocalAccessLaunchPreviewActions()
              : undefined
          }
        />
      )}

      {activeTab === "sessions" && <CodexSessionManager />}

      {apiKeyEditorRead.status !== 'ready' && <AccountFormReadDialog title={t('common.apiKeyAccount')}
        status={apiKeyEditorRead.status} error={apiKeyEditorReadError} onRetry={apiKeyEditorRead.retry} onClose={closeApiKeyCredentialsModal} />}
      {(activeTab === "providers" || editingApiKeyCredentialsId) && <CodexModelProviderManager
          accounts={accounts}
          active={activeTab === "providers"}
          initialProviders={managedProviders}
          editingAccountId={editingApiKeyCredentialsId}
          onAccountEditorClose={closeApiKeyCredentialsModal}
          onProvidersChanged={setManagedProviders}
          resolveLaunchPreviewSummary={buildAccountLaunchPreviewSummary}
          resolveLaunchPreviewActions={buildAccountLaunchPreviewActions}
          resolveBoundOAuthAccount={resolveBoundOAuthAccount}
          onBindOAuth={handlePreviewBindOAuth}
          onReauthorizeOAuth={handlePreviewReauthorizeOAuth}
        />}

      {proxyPreviewAccount && (
        <CodexAccountProxyPreview
          key={`${proxyPreviewAccount.id}:${JSON.stringify(proxyPreviewAccount.egress_proxy)}`}
          account={proxyPreviewAccount}
          displayName={proxyPreviewAccount.id === CODEX_API_SERVICE_PROXY_TARGET ? t("codex.localAccess.title") : maskAccountText(
            resolveCodexAccountDisplayName(proxyPreviewAccount, t("common.apiKeyAccount")),
          )}
          onClose={() => setProxyPreviewId(null)}
          onManage={() => {
            setProxyAccountId(proxyPreviewAccount.id);
            setProxyPreviewId(null);
            setActiveTab("proxy");
          }}
        />
      )}
    </div>
  );
}
