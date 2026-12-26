import { resolveCodexAccountDisplayName } from "../utils/codexAccountDisplayName";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { ImagePlus, RefreshCw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { CodexImageAccountPickerModal } from "./codex/CodexImageAccountPickerModal";
import { useCodexImageModelCatalog } from "./codex/useCodexImageModelCatalog";
import { configuredImageAccountIds } from "../utils/codexImageAccounts";
import type { CodexAccount } from "../types/codex";
import "./CodexLocalAccessModal.css";

interface CodexImageForwardConfigParams {
  accounts: CodexAccount[];
  accountIds?: string[];
  imageGenerationModel?: string | null;
  accountModels?: Record<string, string>;
  disabled: boolean;
  onSave: (accountIds: string[], models: Record<string, string>) => Promise<unknown> | unknown;
  /** Extra settings such as the image model, shown in the same dialog as the account choice. */
  imageModelControl?: ReactNode;
}

/** State and slots of "enable images", shared by the card and the row of the launch preview. */
export interface CodexImageForwardConfigController {
  enabled: boolean;
  busy: boolean;
  pending: boolean;
  statusText: string;
  selectedAccounts: CodexAccount[];
  /** Error or success text: on the left in the row, below the switch in the card. */
  feedback: ReactNode;
  /** Account picker, rendered through a portal. */
  overlay: ReactNode;
  /** Checkbox; the caller passes the className for its layout. */
  renderEnableCheckbox: (className: string) => ReactNode;
  /**
   * Button to choose the image source; the caller passes the className.
   * Text only in the launch preview, with an icon in the settings card.
   */
  renderPickButton: (
    className: string,
    options?: { showIcon?: boolean },
  ) => ReactNode;
}

/**
 * "Enable images" for the API service, the same as in the launch preview:
 * image requests go to the chosen source account.
 */
export function useCodexImageForwardConfig({
  accounts,
  accountIds,
  imageGenerationModel,
  accountModels,
  disabled,
  onSave,
  imageModelControl,
}: CodexImageForwardConfigParams): CodexImageForwardConfigController {
  const { t } = useTranslation();
  const [pickerOpen, setPickerOpen] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const feedbackRef = useRef<HTMLDivElement>(null);
  const savingRef = useRef(false);
  const busy = disabled || pending;
  const registry = useCodexImageModelCatalog(imageGenerationModel || undefined, undefined, undefined, undefined, Boolean(imageGenerationModel));

  const selectedIds = useMemo(() => {
    const seen = new Set<string>();
    const ids = (accountIds ?? [])
      .map((value) => value.trim())
      .filter((value) => {
        if (!value || seen.has(value)) return false;
        seen.add(value);
        return true;
      });
    return registry.ready ? configuredImageAccountIds(ids, accounts, imageGenerationModel, accountModels, registry.deleted) : ids;
  }, [accountIds, accounts, imageGenerationModel, accountModels, registry.ready, registry.deleted]);
  const enabled = selectedIds.length > 0;
  const selectedAccounts = useMemo(
    () =>
      selectedIds
        .map((accountId) => accounts.find((account) => account.id === accountId))
        .filter((account): account is CodexAccount => Boolean(account)),
    [accounts, selectedIds],
  );

  useEffect(() => { setError(""); }, [imageGenerationModel]);

  useEffect(() => {
    if (!error) return;
    feedbackRef.current?.scrollIntoView({ block: "nearest" });
  }, [error]);

  const persist = useCallback(
    async (nextAccountIds: string[], models: Record<string, string> = {}) => {
      if (savingRef.current) return;
      savingRef.current = true;
      setPending(true);
      setError("");
      setNotice("");
      try {
        await onSave(nextAccountIds, models);
        setNotice(t("codex.localAccess.saveSuccess", "Đã cập nhật bộ dịch vụ API"));
        return true;
      } catch (cause) {
        const message = (cause instanceof Error ? cause.message : String(cause)).replace(/^Error:\s*/, "");
        setError(message.startsWith("codex.localAccess.") ? t(message) : message);
        return false;
      } finally {
        savingRef.current = false;
        setPending(false);
      }
    },
    [onSave, t],
  );

  const statusText = enabled
    ? t("codex.deepSeek.start.imageGenSelected", {
        count: selectedIds.length,
        defaultValue: "Đã chọn {{count}} tài khoản",
      })
    : t("codex.deepSeek.start.imageGenEmpty", "Chưa chọn tài khoản");

  const overlay = pickerOpen
    ? // Mounted on body, so the overlay cannot cut it off or scroll it.
      createPortal(
        <CodexImageAccountPickerModal
          accounts={accounts}
          selectedIds={accountIds ?? []}
          selectedModels={accountModels}
          imageGenerationModel={imageGenerationModel}
          contextLabel={t("codex.localAccess.title", "Dịch vụ API")}
          imageModelControl={imageModelControl}
          saving={pending}
          errorMessage={error}
          onClearError={() => setError("")}
          onCancel={() => { setPickerOpen(false); setError(""); }}
          onConfirm={(ids, models) => {
            void persist(ids, models).then((saved) => { if (saved) setPickerOpen(false); });
          }}
        />,
        document.body,
      )
    : null;

  const feedback = (
    <div ref={feedbackRef}>
      {error && !pickerOpen && (
        <small role="alert" className="codex-local-access-image-model-error">
          {error}
        </small>
      )}
      {notice && (
        <small role="status" className="codex-local-access-config-hint">
          {notice}
        </small>
      )}
    </div>
  );

  const enableCheckbox = (className: string) => (
    <label className={className}>
      <input
        type="checkbox"
        checked={enabled}
        disabled={busy}
        onChange={(event) => {
          if (event.target.checked) {
            setError("");
            setPickerOpen(true);
            return;
          }
          void persist([]);
        }}
      />
      <span>{t("common.enable", "Bật")}</span>
    </label>
  );

  const pickButton = (
    className: string,
    options?: { showIcon?: boolean },
  ) => {
    const showIcon = options?.showIcon ?? true;
    return (
      <button
        type="button"
        className={className}
        onClick={() => { setError(""); setPickerOpen(true); }}
        disabled={busy || !enabled}
      >
        {showIcon &&
          (pending ? (
            <RefreshCw size={14} className="loading-spinner" />
          ) : (
            <ImagePlus size={14} />
          ))}
        {t("codex.deepSeek.start.imageGenPick", "Nguồn tạo ảnh")}
      </button>
    );
  };

  return {
    enabled,
    busy,
    pending,
    statusText,
    selectedAccounts,
    feedback,
    overlay,
    renderEnableCheckbox: enableCheckbox,
    renderPickButton: pickButton,
  };
}

interface Props {
  accounts: CodexAccount[];
  accountIds?: string[];
  imageGenerationModel?: string | null;
  accountModels?: Record<string, string>;
  disabled: boolean;
  maskAccountText: (value?: string | null) => string;
  onSave: (accountIds: string[], models: Record<string, string>) => Promise<unknown> | unknown;
  /** Extra settings such as the image model, shown in the same dialog as the account choice. */
  imageModelControl?: ReactNode;
}

export function CodexImageForwardConfig({
  accounts,
  accountIds,
  imageGenerationModel,
  accountModels,
  disabled,
  maskAccountText,
  onSave,
  imageModelControl,
}: Props) {
  const { t } = useTranslation();
  const controller = useCodexImageForwardConfig({
    accounts,
    accountIds,
    imageGenerationModel,
    accountModels,
    disabled,
    onSave,
    imageModelControl,
  });

  return (
    <div className="codex-local-access-config-card codex-local-access-config-card-image-forward">
      <div className="codex-local-access-config-head">
        <span className="codex-local-access-config-label">
          {t("codex.localAccess.imageForwardLabel", "Bật tạo ảnh")}
        </span>
        <div className="codex-local-access-config-actions">
          {controller.renderPickButton("btn btn-secondary btn-sm")}
        </div>
      </div>
      {controller.renderEnableCheckbox(
        "codex-local-access-free-toggle codex-local-access-image-forward-toggle",
      )}
      <div className="codex-local-access-image-forward-status">
        {controller.statusText}
      </div>
      {controller.selectedAccounts.length > 0 && (
        <div className="codex-local-access-image-forward-tags">
          {controller.selectedAccounts.map((account) => (
            <span
              key={account.id}
              className="codex-local-access-image-forward-tag"
            >
              {maskAccountText(
                resolveCodexAccountDisplayName(account, t("common.apiKeyAccount")),
              )}
            </span>
          ))}
        </div>
      )}
      {controller.feedback}
      <small className="codex-local-access-config-hint">
        {t(
          "codex.localAccess.imageForwardHint",
          "API Key cần Images API và chọn mô hình thực tế tại hàng tài khoản; OAuth chỉ hỗ trợ mô hình GPT gốc.",
        )}
      </small>
      {controller.overlay}
    </div>
  );
}
