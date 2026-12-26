import { OpenAIUsageKeyField, OpenAIUsageSettingsButton } from "./OpenAIUsageSettingsDialog";
import { isOpenAIOfficialUsageUrl } from "../../utils/openaiOfficialUsage";
import "./CodexModelProviderEditor.css";
import { SingleSelectDropdown } from "../SingleSelectDropdown";
import { CodexProviderModelFetch } from "./CodexProviderModelFetch";
import { createPortal } from 'react-dom';
import { useEffect, useRef, useState } from 'react';
import { useModalScrollLock } from '../../hooks/useModalScrollLock';
import { CodexAnthropicProviderFields } from "./CodexAnthropicProviderFields";
import { ModalErrorMessage, useModalErrorState } from "../ModalErrorMessage";
import { Check, Copy, Eye, EyeOff, ExternalLink, HelpCircle, KeyRound, Pencil, Trash2, X, Search } from "lucide-react";
import { CodexModelContextWindowTable } from "./CodexModelContextWindowTable";
import { CODEX_API_PROVIDER_CUSTOM_ID, CODEX_API_PROVIDER_PRESETS, DEEPSEEK_API_PROVIDER_ID, isOfferedCodexApiProviderPreset, resolveOllamaLocalPlaceholderKey } from "../../utils/codexProviderPresets";
import { canConfigureCodexProviderVision } from "../../utils/codexProviderGateway";
import type { useCodexModelProviderManagerController } from './CodexModelProviderManager';

type Props = Pick<ReturnType<typeof useCodexModelProviderManagerController>,
  'accountEditor' | 'setAccountEditor' | 'accounts' | 'providers' | 'editorModelKeyId' | 'selectEditorModelKey' | 'selectAccountEditorProvider' | 'maskAccountText' | 'closeModal' | 'currentEditingProvider' | 'editingApiKey' | 'existingApiKeySearchQuery' | 'form' | 'formError' | 'handleDeleteApiKey' | 'handleSaveApiKeyEdit' | 'handleSaveProvider' | 'handleSelectPresetEndpoint' | 'handleSelectProviderPreset' | 'maskApiKey' | 'mutateForm' | 'parseModelCatalogText' | 'previewPaths' | 'resolveEnableModePreferenceForWireApi' | 'saving' | 'selectedPreset' | 'selectedPresetId' | 'setEditingApiKey' | 'setExistingApiKeySearchQuery' | 'showModal' | 't'>;

export function CodexModelProviderEditor(props: Props) {
  const { accountEditor, setAccountEditor, accounts, providers, editorModelKeyId, selectEditorModelKey, selectAccountEditorProvider, maskAccountText, closeModal, currentEditingProvider, editingApiKey, existingApiKeySearchQuery, form, formError, handleDeleteApiKey, handleSaveApiKeyEdit, handleSaveProvider, handleSelectPresetEndpoint, handleSelectProviderPreset, maskApiKey, mutateForm, parseModelCatalogText, previewPaths, resolveEnableModePreferenceForWireApi, saving, selectedPreset, selectedPresetId, setEditingApiKey, setExistingApiKeySearchQuery, showModal, t } = props;
  useModalScrollLock(showModal);
  const [apiKeyVisible, setApiKeyVisible] = useState(false);
  const [apiKeyCopied, setApiKeyCopied] = useState(false);
  const copyError = useModalErrorState();
  const copyVersion = useRef(0);
  useEffect(() => {
    setApiKeyVisible(false);
  }, [showModal, editingApiKey?.providerId, editingApiKey?.apiKeyId]);
  useEffect(() => {
    setApiKeyCopied(false);
    copyError.clear();
    return () => { copyVersion.current++; };
  }, [showModal, editingApiKey?.providerId, editingApiKey?.apiKeyId, editingApiKey?.apiKey, saving, copyError.clear]);
  const copyEditingApiKey = async () => {
    if (!editingApiKey) return;
    const version = ++copyVersion.current;
    copyError.clear();
    setApiKeyCopied(false);
    try {
      await navigator.clipboard.writeText(editingApiKey.apiKey);
      if (version === copyVersion.current) setApiKeyCopied(true);
    } catch {
      if (version === copyVersion.current) copyError.report(t('common.shared.export.copyFailed'));
    }
  };
  const selectedKey = currentEditingProvider?.apiKeys.find(key => key.id === (editorModelKeyId ?? accountEditor?.apiKeyId));
  const localPlaceholderKey = resolveOllamaLocalPlaceholderKey(form.baseUrl);
  const queryKey = form.newApiKey.trim() || selectedKey?.apiKey || currentEditingProvider?.apiKeys[0]?.apiKey || localPlaceholderKey;
  const boundAccount = accounts.find(account => account.id === accountEditor?.accountId);
  let officialDeepSeek = false;
  try { officialDeepSeek = new URL(form.baseUrl.trim()).hostname.toLowerCase() === "api.deepseek.com"; } catch { /* incomplete URL */ }
  const effectiveWireApi = officialDeepSeek ? "responses" : form.wireApi;
  return showModal ? createPortal((
        <div className="modal-overlay">
          <div
            className="modal codex-provider-modal"
            onClick={(event) => event.stopPropagation()}
          >
            <div className="modal-header">
              <h2>
                {form.providerId
                  ? t("codex.modelProviders.editTitle", "Chỉnh sửa nhà cung cấp mô hình")
                  : t("codex.modelProviders.createTitle", "Thêm nhà cung cấp mô hình")}
              </h2>
              <button
                className="modal-close"
                onClick={closeModal}
                aria-label={t("common.close", "Đóng")}
                disabled={saving}
              >
                <X />
              </button>
            </div>
            <div className="modal-body">
              {accountEditor && <section className="form-group">
                <label>{maskAccountText(boundAccount?.account_name || boundAccount?.email || accountEditor.accountId)}</label>
                <SingleSelectDropdown value={form.providerId ?? ""} options={providers.map(provider => ({ value: provider.id, label: provider.name }))}
                  onChange={selectAccountEditorProvider} disabled={saving} placeholder={t("codex.modelProviders.selectSavedProvider")} />
                <label>{t("codex.modelProviders.selectSavedApiKey")}</label>
                <SingleSelectDropdown value={accountEditor.apiKeyId}
                  options={[...(currentEditingProvider?.apiKeys ?? []).map(key => ({ value: key.id, label: key.name || maskApiKey(key.apiKey) })), { value: "__new__", label: t("codex.modelProviders.fields.newApiKey") }]}
                  onChange={apiKeyId => { setAccountEditor(current => current ? { ...current, apiKeyId } : null); selectEditorModelKey(apiKeyId); }} disabled={saving} />
                {effectiveWireApi === "responses" && selectedPresetId !== "openai_official" && <label className="provider-vision-toggle">
                  <span className="provider-vision-toggle-copy"><span>{t("codex.api.modelCatalog.syncToggle")}</span><small>{t("codex.api.modelCatalog.syncDescription")}</small></span>
                  <span className="provider-vision-switch"><input type="checkbox" checked={accountEditor.syncModels} onChange={event => { mutateForm({}); setAccountEditor(current => current ? { ...current, syncModels: event.target.checked } : null); }} disabled={saving} /><span className="provider-vision-switch-track" /></span>
                </label>}
              </section>}
              {currentEditingProvider && <div className="form-group">
                <label>{t("codex.modelProviders.editor.modelScope")}</label>
                <SingleSelectDropdown value={editorModelKeyId ?? ""} options={[{ value: "", label: t("codex.modelProviders.editor.providerDefault") }, ...currentEditingProvider.apiKeys.map(key => ({ value: key.id, label: key.name || maskApiKey(key.apiKey) })), { value: "__new__", label: t("codex.modelProviders.fields.newApiKey") }]}
                  onChange={selectEditorModelKey} disabled={saving} />
                <p className="api-provider-hint">{t("codex.modelProviders.editor.sharedSettings")}</p>
              </div>}
              <div className="form-group">
                <label>{t("codex.api.provider.label", "Nhà cung cấp")}</label>
                <div className="api-provider-chip-list">
                  <button
                    className={`api-provider-chip ${!isOfferedCodexApiProviderPreset(selectedPresetId) ? "active" : ""}`}
                    onClick={() =>
                      handleSelectProviderPreset(CODEX_API_PROVIDER_CUSTOM_ID)
                    }
                    type="button"
                    disabled={saving}
                  >
                    <span>{t("codex.api.provider.custom", "Tùy chỉnh")}</span>
                  </button>
                  {CODEX_API_PROVIDER_PRESETS.map((preset) => (
                    <button
                      key={preset.id}
                      className={`api-provider-chip ${selectedPresetId === preset.id ? "active" : ""}`}
                      onClick={() => handleSelectProviderPreset(preset.id)}
                      type="button"
                      disabled={saving}
                    >
                      <span>
                        {t(
                          `codex.api.providers.${preset.id}.name`,
                          preset.name,
                        )}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
              {selectedPreset && selectedPreset.baseUrls.length > 1 && (
                <div className="form-group">
                  <label>
                    {t("codex.api.provider.endpoint", "Điểm cuối nhà cung cấp")}
                  </label>
                  <div className="api-provider-endpoint-list">
                    {selectedPreset.baseUrls.map((baseUrl) => (
                      <button
                        key={baseUrl}
                        className={`api-provider-endpoint-chip ${form.baseUrl === baseUrl ? "active" : ""}`}
                        onClick={() => handleSelectPresetEndpoint(baseUrl)}
                        type="button"
                        disabled={saving}
                      >
                        {baseUrl}
                      </button>
                    ))}
                  </div>
                </div>
              )}
              {selectedPreset && (
                <div className="api-provider-hint-block">
                  <p className="api-provider-hint">
                    {t(
                      "codex.api.provider.hint",
                      "Base URL tương thích đã được điền tự động. Bạn vẫn có thể chỉnh sửa thủ công.",
                    )}
                  </p>
                  <div className="api-provider-links">
                    {selectedPreset.website && (
                      <a
                        className="btn btn-secondary"
                        href={selectedPreset.website}
                        target="_blank"
                        rel="noreferrer"
                      >
                        <ExternalLink size={14} />
                        {t("codex.api.provider.website", "Trang web")}
                      </a>
                    )}
                    {selectedPreset.apiKeyUrl && (
                      <a
                        className="btn btn-secondary"
                        href={selectedPreset.apiKeyUrl}
                        target="_blank"
                        rel="noreferrer"
                      >
                        <KeyRound size={14} />
                        {t("codex.api.provider.apiKeyPage", "Trang API Key")}
                      </a>
                    )}
                  </div>
                </div>
              )}
              <div className="form-group">
                <label>
                  {t("codex.modelProviders.fields.name", "Tên nhà cung cấp")}
                </label>
                <input
                  className="form-input"
                  type="text"
                  value={form.name}
                  onChange={(event) => mutateForm({ name: event.target.value })}
                  disabled={saving}
                />
              </div>
              <div className="form-group">
                <label>
                  {t("codex.modelProviders.fields.baseUrl", "Base URL")}
                </label>
                <input
                  className="form-input"
                  type="text"
                  value={form.baseUrl}
                  onChange={(event) =>
                    mutateForm({ baseUrl: event.target.value })
                  }
                  disabled={saving}
                />
              </div>
              {!officialDeepSeek && <div className="form-group">
                <label className="codex-provider-label-with-help">
                  <span>{t("codex.modelProviders.fields.wireApi", "Giao thức")}</span>
                  <span
                    className="codex-provider-inline-help"
                    title={t(
                      "codex.modelProviders.wireApi.help",
                      "Hãy dùng Responses cho hầu hết nhà cung cấp. Chỉ chuyển sang Chat Completions khi nhà cung cấp nói rõ chỉ hỗ trợ giao thức đó. Nếu chưa chắc, hãy chọn Responses trước.",
                    )}
                    aria-label={t(
                      "codex.modelProviders.wireApi.helpAria",
                      "Xem trợ giúp giao thức",
                    )}
                  >
                    <HelpCircle size={14} />
                  </span>
                </label>
                <div className="api-provider-chip-list">
                  <button
                    type="button"
                    className={`api-provider-chip ${effectiveWireApi === "responses" ? "active" : ""}`}
                    onClick={() =>
                      mutateForm({
                        wireApi: "responses",
                        enableModePreference:
                          resolveEnableModePreferenceForWireApi(
                            "responses",
                            selectedPresetId,
                          ),
                      })
                    }
                    disabled={saving}
                  >
                    <span>
                      {t("codex.modelProviders.wireApi.responses", "Responses gốc")}
                    </span>
                  </button>
                  <button
                    type="button"
                    className={`api-provider-chip ${effectiveWireApi === "chat_completions" ? "active" : ""}`}
                    onClick={() =>
                      mutateForm({
                        wireApi: "chat_completions",
                        supportsWebsockets: false,
                        enableModePreference:
                          resolveEnableModePreferenceForWireApi(
                            "chat_completions",
                            selectedPresetId,
                          ),
                      })
                    }
                    disabled={saving}
                  >
                    <span>
                      {t(
                        "codex.modelProviders.wireApi.chatCompletions",
                        "Giao thức Chat Completions",
                      )}
                    </span>
                  </button>
                  <button type="button" className={`api-provider-chip ${effectiveWireApi === "anthropic" ? "active" : ""}`}
                    disabled={saving} onClick={() => mutateForm({ wireApi: "anthropic", supportsWebsockets: false, enableModePreference: "gateway" })}>
                    {t("codex.modelProviders.wireApi.anthropic")}
                  </button>
                </div>
                {selectedPresetId === DEEPSEEK_API_PROVIDER_ID && (
                  <p className="api-provider-hint">
                    {effectiveWireApi === "responses"
                      ? t(
                          "codex.modelProviders.wireApi.deepseekResponsesHint",
                          "Khởi động DeepSeek để chọn cổng kết nối hoặc kết nối trực tiếp chính thức, sau đó chọn Flash hoặc Pro. Cổng kết nối liệt kê mô hình trong Codex; kết nối trực tiếp bỏ qua cổng.",
                        )
                      : t(
                          "codex.modelProviders.wireApi.deepseekChatHint",
                          "DeepSeek Chat Completions dùng cầu cổng cục bộ cho các đường dẫn cũ. Chọn Responses khi bạn cần hành vi công cụ chính thức của Codex.",
                        )}
                  </p>
                )}
              </div>}
              {/* The official DeepSeek Responses API is direct only and has no WebSocket, so this switch is hidden. */}
              {effectiveWireApi === "responses" &&
                selectedPresetId !== DEEPSEEK_API_PROVIDER_ID && (
                <div className="form-group">
                  <label>
                    {t(
                      "codex.modelProviders.fields.supportsWebsockets",
                      "Truyền tải WebSocket",
                    )}
                  </label>
                  <label className="provider-vision-toggle">
                    <span className="provider-vision-toggle-copy">
                      <span className="provider-vision-toggle-title">
                        {t(
                          "codex.modelProviders.websockets.title",
                          "Cho phép Codex dùng Responses qua WebSocket",
                        )}
                      </span>
                      <span className="provider-vision-toggle-desc">
                        {t(
                          "codex.modelProviders.websockets.help",
                          "Chỉ bật khi nhà cung cấp hỗ trợ rõ ràng Responses qua WebSocket; hãy xác nhận phương thức truyền trong nhật ký Codex hoặc dịch vụ proxy.",
                        )}
                      </span>
                    </span>
                    <span className="provider-vision-switch">
                      <input
                        type="checkbox"
                        checked={form.supportsWebsockets}
                        onChange={(event) =>
                          mutateForm({ supportsWebsockets: event.target.checked })
                        }
                        disabled={
                          saving ||
                          selectedPresetId === "openai_official" ||
                          selectedPresetId === DEEPSEEK_API_PROVIDER_ID
                        }
                      />
                      <span className="provider-vision-switch-track" />
                    </span>
                  </label>
                </div>
              )}
              {effectiveWireApi === "anthropic" && <CodexAnthropicProviderFields
                baseUrl={form.baseUrl} apiKey={queryKey}
                authScheme={form.authScheme} disabled={saving}
                onAuthScheme={authScheme => mutateForm({ authScheme })}
                onImport={config => mutateForm({ baseUrl: config.baseUrl, newApiKey: config.apiKey, authScheme: config.authScheme,
                  modelCatalogText: config.models.join("\n"), supportsWebsockets: false, enableModePreference: "gateway" })}
                onModels={models => mutateForm({ modelCatalogText: [...new Set([...parseModelCatalogText(form.modelCatalogText), ...models])].join("\n") })} />}
              {(
                <>
                  <div className="form-group">
                    <label>
                      {t("codex.modelProviders.fields.modelCatalog", "Danh mục mô hình")}
                    </label>
                    <textarea
                      className="form-input"
                      rows={4}
                      value={form.modelCatalogText}
                      onChange={(event) =>
                        mutateForm({ modelCatalogText: event.target.value })
                      }
                      placeholder={effectiveWireApi === "anthropic" ? "claude-sonnet-5-5\nclaude-opus-5-5" : "deepseek-flash\ndeepseek-v4-pro"}
                      disabled={saving}
                    />
                    {effectiveWireApi !== "anthropic" && <CodexProviderModelFetch baseUrl={form.baseUrl} apiKey={queryKey} wireApi={effectiveWireApi} authScheme={form.authScheme} disabled={saving}
                      onModels={models => mutateForm({ modelCatalogText: models.join("\n") })} />}
                    <CodexModelContextWindowTable
                      models={parseModelCatalogText(form.modelCatalogText)}
                      drafts={form.modelContextWindowsDraft}
                      showContextWindow={true}
                      onChange={(model, value) =>
                        mutateForm({
                          modelContextWindowsDraft: {
                            ...form.modelContextWindowsDraft,
                            [model]: value,
                          },
                        })
                      }
                      visionStates={form.visionModelStates}
                      visionDefault={form.supportsVision}
                      onVisionChange={(model, value) =>
                        mutateForm({
                          visionModelStates: {
                            ...form.visionModelStates,
                            [model]: value,
                          },
                        })
                      }
                      disabled={saving}
                    />
                  </div>
                  {/* DeepSeek Responses only has abilities per model; other protocols can have a default. */}
                  {canConfigureCodexProviderVision({ presetId: selectedPresetId, wireApi: effectiveWireApi }) && (
                    <>
                  <div className="form-group">
                    <label>
                      {t(
                        "codex.modelProviders.fields.visionCapability",
                        "Nhập ảnh",
                      )}
                    </label>
                    <label className="provider-vision-toggle">
                      <span className="provider-vision-toggle-copy">
                        <span className="provider-vision-toggle-title">
                          {t(
                            "codex.modelProviders.vision.allModels",
                            "Ảnh",
                          )}
                        </span>
                        <span className="provider-vision-toggle-desc">
                          {t(
                            "codex.modelProviders.vision.providerDefaultHint",
                            "Mô hình chưa có cài đặt riêng dùng giá trị mặc định này; các mô hình như GPT-5.6 Sol và GPT-5.6 Luna mặc định hỗ trợ ảnh. Có thể tắt từng mô hình trong danh sách. Nếu cổng không tìm thấy mô hình hỗ trợ ảnh, ảnh sẽ bị bỏ qua và văn bản tiếp tục được xử lý.",
                          )}
                        </span>
                      </span>
                      <span className="provider-vision-switch">
                        <input
                          type="checkbox"
                          checked={form.supportsVision}
                          onChange={(event) =>
                            mutateForm({ supportsVision: event.target.checked })
                          }
                          disabled={saving}
                        />
                        <span className="provider-vision-switch-track" />
                      </span>
                    </label>
                  </div>
                  <div className="form-group">
                    <label>
                      {t(
                        "codex.modelProviders.fields.visionModels",
                        "Mẫu hỗ trợ ảnh",
                      )}
                    </label>
                    {parseModelCatalogText(form.modelCatalogText).length === 0 ? (
                      <>
                        <textarea
                          className="form-input"
                          rows={3}
                          value={form.visionModelText}
                          onChange={(event) =>
                            mutateForm({ visionModelText: event.target.value })
                          }
                          placeholder={"qwen-vl-plus\ngpt-6.1-sol"}
                          disabled={saving}
                        />
                        <p className="api-provider-hint">
                          {t(
                            "codex.modelProviders.vision.modelsHint",
                            "Mỗi dòng một mẫu. Dùng khi chỉ một số mẫu của nhà cung cấp hỗ trợ ảnh dán vào.",
                          )}
                        </p>
                      </>
                    ) : null}
                </div>
                <div className="form-group">
                  <label>
                    {t(
                      "codex.modelProviders.fields.visionRoutingModel",
                      "Mẫu xử lý ảnh",
                    )}
                  </label>
                  <input
                    className="form-input"
                    value={form.visionRoutingModel}
                    onChange={(event) =>
                      mutateForm({ visionRoutingModel: event.target.value })
                    }
                    placeholder={"mimo-v2.5"}
                    disabled={saving}
                  />
                  <p className="api-provider-hint">
                    {t(
                      "codex.modelProviders.vision.routingModelHint",
                      "Khi mô hình hiện tại không đọc được ảnh, cổng dùng mô hình này. Để trống để dùng mô hình hỗ trợ ảnh duy nhất nếu có; nếu không, ảnh bị bỏ qua và văn bản tiếp tục được xử lý.",
                    )}
                  </p>
                </div>
                    </>
                  )}
                {effectiveWireApi === "chat_completions" && (
                  <p className="api-provider-hint">
                    {t(
                      "codex.modelProviders.gatewayHint",
                      "Nhà cung cấp bên thứ ba khởi động qua cổng cục bộ để tách phiên bản và chuyển đổi giao thức. Nhà cung cấp OpenAI chính thức vẫn dùng kết nối trực tiếp.",
                    )}
                  </p>
                )}
                </>
              )}
              <div className="form-group">
                <label>
                  {t("codex.modelProviders.fields.website", "Trang web (tùy chọn)")}
                </label>
                <input
                  className="form-input"
                  type="text"
                  value={form.website}
                  onChange={(event) =>
                    mutateForm({ website: event.target.value })
                  }
                  disabled={saving}
                />
              </div>
              <div className="form-group">
                <label>
                  {t(
                    "codex.modelProviders.fields.apiKeyUrl",
                    "Trang API Key (tùy chọn)",
                  )}
                </label>
                <input
                  className="form-input"
                  type="text"
                  value={form.apiKeyUrl}
                  onChange={(event) =>
                    mutateForm({ apiKeyUrl: event.target.value })
                  }
                  disabled={saving}
                />
              </div>

              {currentEditingProvider &&
                currentEditingProvider.apiKeys.length > 0 && (
                  <div className="form-group">
                    <label>
                      {t(
                        "codex.modelProviders.existingApiKeys",
                        "API Key hiện có",
                      )}
                    </label>
                    {currentEditingProvider.apiKeys.length > 5 && (
                      <div className="search-box codex-provider-key-search">
                        <Search className="search-icon" size={16} />
                        <input
                          type="text"
                          placeholder={t(
                            "codex.modelProviders.existingApiKeysSearch",
                            "Tìm API Key…",
                          )}
                          value={existingApiKeySearchQuery}
                          onChange={(event) =>
                            setExistingApiKeySearchQuery(event.target.value)
                          }
                          disabled={saving}
                        />
                      </div>
                    )}
                    <div className="codex-provider-key-list inline">
                      {currentEditingProvider.apiKeys
                        .filter((item) => {
                          const query = existingApiKeySearchQuery
                            .trim()
                            .toLowerCase();
                          if (!query) return true;
                          const label = (
                            item.name ||
                            t("codex.modelProviders.unnamedKey", "Key chưa có tên")
                          ).toLowerCase();
                          const masked = maskApiKey(item.apiKey).toLowerCase();
                          return (
                            label.includes(query) ||
                            masked.includes(query) ||
                            item.apiKey.toLowerCase().includes(query)
                          );
                        })
                        .map((item) => {
                          const isEditing = editingApiKey?.apiKeyId === item.id;
                          if (isEditing && editingApiKey) {
                            return (
                              <div
                                className="codex-provider-key-row is-editing"
                                key={item.id}
                              >
                                <div className="codex-provider-key-edit-fields">
                                  <input
                                    className="form-input"
                                    type="text"
                                    value={editingApiKey.name}
                                    onChange={(event) =>
                                      setEditingApiKey((current) =>
                                        current
                                          ? { ...current, name: event.target.value }
                                          : current,
                                      )
                                    }
                                    placeholder={t(
                                      "codex.modelProviders.fields.newApiKeyName",
                                      "API Key name (optional)",
                                    )}
                                    disabled={saving}
                                  />
                                  <div className="codex-provider-key-input">
                                    <input
                                      className="form-input"
                                      type={apiKeyVisible ? "text" : "password"}
                                      aria-label={t("codex.addModal.token")}
                                      value={editingApiKey.apiKey}
                                      onChange={(event) =>
                                        setEditingApiKey((current) =>
                                          current
                                            ? { ...current, apiKey: event.target.value }
                                            : current,
                                        )
                                      }
                                      placeholder={t("codex.addModal.token")}
                                      autoComplete="off"
                                      spellCheck={false}
                                      disabled={saving}
                                    />
                                    <button
                                      type="button"
                                      className="btn btn-secondary"
                                      onClick={() => { copyError.clear(); setApiKeyVisible(current => !current); }}
                                      disabled={saving}
                                      title={t(apiKeyVisible ? "codex.api.hideApiKey" : "codex.api.showApiKey")}
                                      aria-label={t(apiKeyVisible ? "codex.api.hideApiKey" : "codex.api.showApiKey")}
                                      aria-pressed={apiKeyVisible}
                                    >
                                      {apiKeyVisible ? <EyeOff size={16} /> : <Eye size={16} />}
                                    </button>
                                    <button
                                      type="button"
                                      className="btn btn-secondary"
                                      onClick={() => void copyEditingApiKey()}
                                      disabled={saving}
                                      title={t(apiKeyCopied ? "common.copied" : "common.copy")}
                                      aria-label={t(apiKeyCopied ? "common.copied" : "common.copy")}
                                    >
                                      {apiKeyCopied ? <Check size={16} /> : <Copy size={16} />}
                                    </button>
                                  </div>
                                </div>
                                <div className="codex-provider-key-edit-actions">
                                  <button
                                    type="button"
                                    className="action-btn success"
                                    onClick={() => { copyError.clear(); void handleSaveApiKeyEdit(); }}
                                    disabled={saving}
                                    title={t("common.save", "Save")}
                                  >
                                    <Check size={12} />
                                  </button>
                                  <button
                                    type="button"
                                    className="action-btn"
                                    onClick={() => setEditingApiKey(null)}
                                    disabled={saving}
                                    title={t("common.cancel", "Cancel")}
                                  >
                                    <X size={12} />
                                  </button>
                                </div>
                              </div>
                            );
                          }
                          return (
                            <div className="codex-provider-key-row" key={item.id}>
                          <div className="codex-provider-key-text">
                            <span className="codex-provider-key-name">
                              {item.name ||
                                t(
                                  "codex.modelProviders.unnamedKey",
                                  "Key chưa có tên",
                                )}
                            </span>
                            <code>{maskApiKey(item.apiKey)}</code>
                          </div>
                          <button
                            type="button"
                            className="action-btn"
                            onClick={() =>
                              setEditingApiKey({
                                providerId: currentEditingProvider.id,
                                apiKeyId: item.id,
                                originalApiKey: item.apiKey,
                                apiKey: item.apiKey,
                                name: item.name,
                              })
                            }
                            disabled={saving}
                            title={t("codex.modelProviders.editApiKey")}
                          >
                            <KeyRound size={12} />
                          </button>
                          <button
                            type="button"
                            className="action-btn"
                            onClick={() =>
                              setEditingApiKey({ providerId: currentEditingProvider.id, apiKeyId: item.id,
                                originalApiKey: item.apiKey, apiKey: item.apiKey, name: item.name })
                            }
                            disabled={saving}
                            title={t("common.rename", "Đổi tên")}
                          >
                            <Pencil size={12} />
                          </button>
                          <button
                            type="button"
                            className="action-btn danger"
                            onClick={() =>
                              void handleDeleteApiKey(
                                currentEditingProvider,
                                item,
                              )
                            }
                            disabled={saving}
                            title={t("common.delete", "Xóa")}
                          >
                            <Trash2 size={12} />
                          </button>
                            </div>
                          );
                        })}
                    </div>
                  </div>
                )}

              <div className="form-group">
                <label>
                  {t(
                    "codex.modelProviders.fields.newApiKeyName",
                    "Tên key mới (tùy chọn)",
                  )}
                </label>
                <input
                  className="form-input"
                  type="text"
                  value={form.newApiKeyName}
                  onChange={(event) =>
                    mutateForm({ newApiKeyName: event.target.value })
                  }
                  disabled={saving}
                />
              </div>
              <div className="form-group">
                <label>
                  {t(isOpenAIOfficialUsageUrl(form.baseUrl) ? "codex.openaiUsage.callKey" : "codex.modelProviders.fields.newApiKey")}
                </label>
                <input
                  className="form-input"
                  type="text"
                  value={form.newApiKey}
                  placeholder={localPlaceholderKey}
                  onChange={(event) =>
                    mutateForm({ newApiKey: event.target.value, newUsageApiKey: "" })
                  }
                  disabled={saving}
                />
              </div>

              {isOpenAIOfficialUsageUrl(form.baseUrl) && <details className="openai-usage-optional">
                <summary>{t('codex.openaiUsage.optional')}</summary>
                {form.newApiKey.trim() || !currentEditingProvider
                  ? <OpenAIUsageKeyField value={form.newUsageApiKey} onChange={newUsageApiKey => mutateForm({ newUsageApiKey })} disabled={saving} t={t} />
                  : <OpenAIUsageSettingsButton provider={currentEditingProvider} apiKey={queryKey} t={t} />}
              </details>}

              {!accountEditor && !isOpenAIOfficialUsageUrl(form.baseUrl) && <details className="openai-usage-optional" open={form.customUsageText.trim() ? true : undefined}>
                <summary>{t("codex.customProviderUsage.title", "Truy vấn hạn mức tùy chỉnh")}</summary>
                <div className="form-group">
                  <label htmlFor="codex-custom-provider-usage">{t("codex.customProviderUsage.settings", "Cài đặt truy vấn (JSON)")}</label>
                  <textarea
                    id="codex-custom-provider-usage"
                    className="form-input"
                    rows={7}
                    disabled={saving}
                    value={form.customUsageText}
                    onChange={event => mutateForm({ customUsageText: event.target.value })}
                    placeholder={'{\n  "endpoint": "/v1/usage",\n  "mappings": {"remaining": "remaining | quota.remaining | balance"},\n  "unit": "CNY"\n}'}
                  />
                  <p className="api-provider-hint">{t("codex.customProviderUsage.hint", "Để trống để tự động phát hiện. Dùng headers để thêm tiêu đề yêu cầu. Phân cách các đường dẫn thay thế bằng | để dùng giá trị đầu tiên khác null.")}</p>
                </div>
              </details>}

              <div className="provider-save-preview">
                <strong>{t("codex.modelProviders.preview.providerStoreTitle")}</strong>
                <code>{previewPaths.providerStorePath}</code>
                <p className="provider-save-preview-desc">{t("codex.modelProviders.editor.saveScope")}</p>
              </div>

              <ModalErrorMessage message={copyError.message || formError} scrollKey={copyError.scrollKey} position="bottom" />
            </div>

            <div className="modal-footer">
              <button
                className="btn btn-secondary"
                onClick={closeModal}
                disabled={saving}
              >
                {t("common.cancel", "Hủy")}
              </button>
              <button
                className="btn btn-primary codex-provider-save-button"
                onClick={() => { copyError.clear(); void handleSaveProvider(); }}
                disabled={saving}
              >
                <span className="codex-provider-save-button-label">
                  <span aria-hidden={saving}>
                    {t("common.save", "Lưu")}
                  </span>
                  <span aria-hidden={!saving}>
                    {t("common.saving", "Đang lưu...")}
                  </span>
                </span>
              </button>
            </div>
          </div>
        </div>
      ), document.body) : null;
}
