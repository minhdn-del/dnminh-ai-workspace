import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';
import { useTranslation } from 'react-i18next';
import {
  BookmarkPlus,
  CheckCircle2,
  Eye,
  EyeOff,
  KeyRound,
  Trash2,
  Copy,
  Pencil,
  X,
} from 'lucide-react';
import { ModalErrorMessage, useModalErrorState } from '../components/ModalErrorMessage';
import {
  exportLegacyApiKeyFunVault,
  initializeApiKeyFunVault,
  requiresApiKeyFunRecovery,
  restoreApiKeyFunVault,
  subscribeApiKeyFunVault,
  updateApiKeyFunVault,
  type ManagedApiKey,
} from '../services/apiKeyFunVault';
import './ApiKeyFunPage.css';


function maskKey(value: string): string {
  const trimmed = value.trim();
  if (!trimmed) return '';
  if (trimmed.length <= 10) return `${trimmed.slice(0, 3)}****`;
  return `${trimmed.slice(0, 6)}****${trimmed.slice(-4)}`;
}

function buildManagedKeyName(key: string): string {
  return maskKey(key);
}

function formatManagedKeyTime(timestamp: number): string {
  if (!Number.isFinite(timestamp) || timestamp <= 0) return '--';
  return new Intl.DateTimeFormat(undefined, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  }).format(new Date(timestamp));
}

export function ApiKeyFunPage() {
  const { t } = useTranslation();
  const [apiKey, setApiKey] = useState('');
  const [showApiKey, setShowApiKey] = useState(false);
  const [usageError, setUsageError] = useState<string | null>(null);
  const [saveFlash, setSaveFlash] = useState(false);
  const [managedKeys, setManagedKeys] = useState<ManagedApiKey[]>([]);
  const [vaultLoading, setVaultLoading] = useState(true);
  const [vaultLoadFailed, setVaultLoadFailed] = useState(false);
  const [vaultNeedsRecovery, setVaultNeedsRecovery] = useState(false);
  const [vaultRestoreFailed, setVaultRestoreFailed] = useState(false);
  const [vaultExporting, setVaultExporting] = useState(false);
  const [vaultExportFailed, setVaultExportFailed] = useState(false);
  const [vaultWriteFailed, setVaultWriteFailed] = useState(false);
  const initialManagedKeySelectedRef = useRef(false);

  // 别名编辑状态
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editNameValue, setEditNameValue] = useState('');

  // 复制状态
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [pendingDeleteKey, setPendingDeleteKey] = useState<ManagedApiKey | null>(null);
  const [deletingKey, setDeletingKey] = useState(false);
  const deletingKeyRef = useRef(false);
  const deleteError = useModalErrorState();

  const maskedApiKey = useMemo(() => maskKey(apiKey), [apiKey]);
  const currentKey = apiKey.trim();
  const currentSavedKey = useMemo(
    () => managedKeys.find((item) => item.key === currentKey),
    [currentKey, managedKeys],
  );
  const loadSavedKeys = useCallback(async () => {
    setVaultLoading(true);
    setVaultLoadFailed(false);
    setVaultNeedsRecovery(false);
    setVaultRestoreFailed(false);
    try {
      await initializeApiKeyFunVault();
    } catch (error) {
      if (requiresApiKeyFunRecovery(error)) setVaultNeedsRecovery(true);
      else setVaultLoadFailed(true);
    } finally {
      setVaultLoading(false);
    }
  }, []);

  const restoreSavedKeys = async () => {
    setVaultLoading(true);
    setVaultRestoreFailed(false);
    try {
      await restoreApiKeyFunVault();
      setVaultNeedsRecovery(false);
      setVaultLoadFailed(false);
      setVaultWriteFailed(false);
    } catch (error) {
      if (String(error).includes('apikey_fun_vault_already_exists')) await loadSavedKeys();
      else setVaultRestoreFailed(true);
    } finally {
      setVaultLoading(false);
    }
  };

  const exportSavedKeys = async () => {
    setVaultExporting(true);
    setVaultExportFailed(false);
    try {
      const path = await save({
        defaultPath: 'apikey_fun_legacy_keys.json',
        filters: [{ name: 'JSON', extensions: ['json'] }],
      });
      if (path) await exportLegacyApiKeyFunVault(path);
    } catch {
      setVaultExportFailed(true);
    } finally {
      setVaultExporting(false);
    }
  };

  useEffect(() => {
    const unsubscribe = subscribeApiKeyFunVault(setManagedKeys);
    void loadSavedKeys();
    return unsubscribe;
  }, [loadSavedKeys]);

  useEffect(() => {
    if (initialManagedKeySelectedRef.current) return;
    if (apiKey.trim()) {
      initialManagedKeySelectedRef.current = true;
      return;
    }
    const firstKey = managedKeys[0]?.key.trim();
    if (firstKey) {
      initialManagedKeySelectedRef.current = true;
      setApiKey(firstKey);
    }
  }, [apiKey, managedKeys]);

  const changeSavedKeys = useCallback(async (
    update: (keys: ManagedApiKey[]) => ManagedApiKey[],
    reportFailure?: (needsRecovery: boolean) => void,
  ) => {
    setVaultWriteFailed(false);
    try {
      await updateApiKeyFunVault(update);
      setVaultLoadFailed(false);
      return true;
    } catch (error) {
      const needsRecovery = requiresApiKeyFunRecovery(error);
      if (needsRecovery) setVaultNeedsRecovery(true);
      if (reportFailure) reportFailure(needsRecovery);
      else if (!needsRecovery) setVaultWriteFailed(true);
      return false;
    }
  }, []);

  useEffect(() => {
    if (!saveFlash) return undefined;
    const timer = window.setTimeout(() => setSaveFlash(false), 1500);
    return () => window.clearTimeout(timer);
  }, [saveFlash]);

  // 保存密钥
  const handleSaveCurrentKey = useCallback(async () => {
    const key = apiKey.trim();
    if (!key) {
      setUsageError(t('apiKeyFun.error.missingApiKey', '请输入 API Key。'));
      return;
    }
    const now = Date.now();
    const saved = await changeSavedKeys((items) => {
      const existing = items.find((item) => item.key === key);
      if (existing) {
        return items.map((item) => (
          item.key === key
            ? {
                ...item,
                name: buildManagedKeyName(key),
                lastUsedAt: now,
              }
            : item
        ));
      }
      return [
        {
          id: `${now}-${Math.random().toString(36).slice(2, 8)}`,
          key,
          name: buildManagedKeyName(key),
          createdAt: now,
          lastUsedAt: now,
        },
        ...items,
      ];
    });
    if (!saved) return;
    setUsageError(null);
    setSaveFlash(true);
  }, [apiKey, changeSavedKeys, t]);

  // 切换密钥
  const handleUseManagedKey = useCallback((item: ManagedApiKey) => {
    setApiKey(item.key);
    setUsageError(null);
    void changeSavedKeys((items) => items.map((nextItem) => (
      nextItem.id === item.id ? { ...nextItem, lastUsedAt: Date.now() } : nextItem
    )));
  }, [changeSavedKeys]);

  const closeDeleteKeyDialog = () => {
    if (deletingKeyRef.current) return;
    deleteError.clear();
    setPendingDeleteKey(null);
  };

  const handleDeleteManagedKey = async () => {
    if (!pendingDeleteKey || deletingKeyRef.current) return;
    const targetId = pendingDeleteKey.id;
    deletingKeyRef.current = true;
    setDeletingKey(true);
    deleteError.clear();
    try {
      const saved = await changeSavedKeys(
        (items) => items.filter((item) => item.id !== targetId),
        (needsRecovery) => deleteError.report(t(needsRecovery
          ? 'apiKeyFun.keyManager.checkpointAvailable'
          : 'apiKeyFun.keyManager.vaultWriteFailed')),
      );
      if (saved) setPendingDeleteKey(null);
    } finally {
      deletingKeyRef.current = false;
      setDeletingKey(false);
    }
  };

  // 行内重命名密钥管理
  const handleStartRename = useCallback((item: ManagedApiKey, e: React.MouseEvent) => {
    e.stopPropagation();
    setEditingId(item.id);
    setEditNameValue(item.name);
  }, []);

  const handleSaveRename = useCallback(async (id: string, e?: React.FormEvent) => {
    e?.preventDefault();
    const trimmed = editNameValue.trim();
    if (!trimmed) return;
    const saved = await changeSavedKeys((items) => items.map((item) => (
      item.id === id && item.name !== trimmed ? { ...item, name: trimmed } : item
    )));
    if (saved) setEditingId(current => current === id ? null : current);
  }, [changeSavedKeys, editNameValue]);

  const handleCancelRename = useCallback(() => {
    setEditingId(null);
  }, []);

  // 复制剪贴板逻辑
  const handleCopyToClipboard = useCallback((text: string, id: string, e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (!text) return;
    navigator.clipboard.writeText(text)
      .then(() => {
        setCopiedId(id);
        setTimeout(() => setCopiedId(null), 2000);
      })
      .catch(() => {
        try {
          const textarea = document.createElement('textarea');
          textarea.value = text;
          textarea.style.position = 'fixed';
          document.body.appendChild(textarea);
          textarea.select();
          document.execCommand('copy');
          document.body.removeChild(textarea);
          setCopiedId(id);
          setTimeout(() => setCopiedId(null), 2000);
        } catch (err) {
          console.error('Failed to copy key', err);
        }
      });
  }, []);

  return (
    <div className="apikey-fun-page">

      <div className="apikey-fun-dashboard-grid">
        <main className="apikey-fun-main-col">
          <section className="apikey-fun-dashboard-panel apikey-fun-config-panel">
            <div className="apikey-fun-panel-head">
              <div>
                <h2>{t('nav.apiKeyVault', 'API key vault')}</h2>
              </div>
              <div className="apikey-fun-key-preview">
                <KeyRound size={14} />
                <span>{maskedApiKey || t('apiKeyFun.keyNotSet', '未输入秘钥')}</span>
              </div>
            </div>

            <div className="apikey-fun-form-grid apikey-fun-form-grid-single">
              <label className="apikey-fun-field apikey-fun-field-wide">
                <span>{t('apiKeyFun.apiKeyLabel', 'API Key')}</span>
                <div className="apikey-fun-secret-input">
                  <input
                    value={apiKey}
                    type={showApiKey ? 'text' : 'password'}
                    placeholder={t('apiKeyVault.placeholder', 'Paste an API key')}
                    onChange={(event) => {
                      setApiKey(event.target.value);
                      setUsageError(null);
                    }}
                  />
                  {apiKey && (
                    <button
                      type="button"
                      className="apikey-fun-icon-button copy-btn"
                      onClick={(e) => handleCopyToClipboard(apiKey, 'input', e)}
                      title={t('apiKeyFun.copyKey', '复制密钥')}
                    >
                      {copiedId === 'input' ? <CheckCircle2 size={16} className="success-icon" /> : <Copy size={16} />}
                    </button>
                  )}
                  {apiKey && (
                    <button
                      type="button"
                      className="apikey-fun-icon-button clear-btn"
                      onClick={() => {
                      setApiKey('');
                      setUsageError(null);
                    }}
                    title={t('apiKeyFun.clearKey', '清空输入')}
                  >
                      <X size={16} />
                    </button>
                  )}
                  <button
                    type="button"
                    className="apikey-fun-icon-button"
                    onClick={() => setShowApiKey((value) => !value)}
                    title={showApiKey ? t('apiKeyFun.hideKey', '隐藏') : t('apiKeyFun.showKey', '显示')}
                  >
                    {showApiKey ? <EyeOff size={16} /> : <Eye size={16} />}
                  </button>
                </div>
              </label>
            </div>

            <div className="apikey-fun-action-row apikey-fun-key-actions">
              <div className="apikey-fun-primary-actions">
                <button className="btn apikey-fun-save-btn" disabled={!currentKey} onClick={handleSaveCurrentKey}>
                  {currentSavedKey ? <CheckCircle2 size={16} /> : <BookmarkPlus size={16} />}
                  <span>
                    {currentSavedKey
                      ? t('apiKeyFun.keyManager.savedButton', '已保存')
                      : t('apiKeyFun.keyManager.saveButton', '保存密钥')}
                  </span>
                </button>
                {saveFlash && (
                  <span className="apikey-fun-save-flash">
                    {t('apiKeyFun.keyManager.saveFlash', '刚刚保存')}
                  </span>
                )}
              </div>
            </div>

            {usageError && (
              <div className="apikey-fun-message error">
                {usageError}
              </div>
            )}
          </section>

        </main>

        <aside className="apikey-fun-sidebar-col">
          <section className="apikey-fun-dashboard-panel apikey-fun-manager-panel">
            <div className="apikey-fun-panel-head">
              <div>
                <h2>{t('apiKeyFun.keyManager.title', '密钥管理')}</h2>
                <p>{t('apiKeyFun.keyManager.desc', '保存常用 API Key，点击即可切换并自动查询额度。')}</p>
              </div>
            </div>
            {isTauri() && !vaultLoadFailed && !vaultNeedsRecovery && (
              <div>
                <button type="button" className="btn btn-secondary btn-sm"
                  disabled={vaultLoading || vaultExporting} onClick={exportSavedKeys}>
                  {t(vaultExporting ? 'common.loading' : 'apiKeyFun.keyManager.exportLegacy')}
                </button>
              </div>
            )}
            {vaultLoadFailed && (
              <div className="apikey-fun-empty-keys" role="alert">
                <span>{t('apiKeyFun.keyManager.vaultLoadFailed')}</span>
                <button className="btn btn-secondary btn-sm" onClick={() => void loadSavedKeys()}>
                  {t('common.retry')}
                </button>
              </div>
            )}
            {vaultNeedsRecovery && !pendingDeleteKey && (
              <div className="apikey-fun-empty-keys" role="alert">
                <span>{t('apiKeyFun.keyManager.checkpointAvailable')}</span>
                <button type="button" className="btn btn-secondary btn-sm" disabled={vaultLoading} onClick={restoreSavedKeys}>
                  {t('apiKeyFun.keyManager.restoreCheckpoint')}
                </button>
              </div>
            )}
            {vaultRestoreFailed && <p role="alert">{t('apiKeyFun.keyManager.checkpointRestoreFailed')}</p>}
            {vaultExportFailed && <p role="alert">{t('apiKeyFun.keyManager.legacyExportFailed')}</p>}
            {vaultWriteFailed && <p role="alert">{t('apiKeyFun.keyManager.vaultWriteFailed')}</p>}
            {vaultLoading && <p role="status">{t('common.loading')}</p>}
            {managedKeys.length === 0 ? !vaultLoading && !vaultLoadFailed && !vaultNeedsRecovery && (
              <div className="apikey-fun-empty-keys">
                <KeyRound size={16} />
                <span>{t('apiKeyFun.keyManager.empty', '暂无保存的密钥。')}</span>
              </div>
            ) : (
              <div className="apikey-fun-key-list">
                {managedKeys.map((item) => {
                  const isEditing = editingId === item.id;
                  return (
                    <div className={`apikey-fun-key-item ${item.key === currentKey ? 'active' : ''} ${isEditing ? 'editing' : ''}`} key={item.id}>
                      {isEditing ? (
                        <form className="apikey-fun-rename-form" onSubmit={(e) => handleSaveRename(item.id, e)}>
                          <input
                            ref={(el) => el?.focus()}
                            className="apikey-fun-rename-input"
                            value={editNameValue}
                            placeholder={t('apiKeyFun.keyManager.renamePlaceholder', '输入新别名...')}
                            onChange={(e) => setEditNameValue(e.target.value)}
                            onBlur={() => handleSaveRename(item.id)}
                            onKeyDown={(e) => {
                              if (e.key === 'Escape') handleCancelRename();
                            }}
                          />
                        </form>
                      ) : (
                        <button className="apikey-fun-key-select" onClick={() => handleUseManagedKey(item)}>
                          <span className="apikey-fun-key-name-row">
                            <span className="name-text">{item.name}</span>
                            <span
                              className="edit-icon-btn"
                              title={t('apiKeyFun.keyManager.editAlias', '修改别名')}
                              onClick={(e) => handleStartRename(item, e)}
                            >
                              <Pencil size={12} />
                            </span>
                          </span>
                          <span className="apikey-fun-key-meta">
                            <small>
                              {item.lastRemaining
                                ? t('apiKeyFun.keyManager.lastRemaining', {
                                    defaultValue: '上次余额 {{value}}',
                                    value: item.lastRemaining,
                                  })
                                : t('apiKeyFun.keyManager.notQueried', '未查询')}
                            </small>
                            <small>
                              {t('apiKeyFun.keyManager.createdAt', {
                                defaultValue: '添加于 {{time}}',
                                time: formatManagedKeyTime(item.createdAt),
                              })}
                            </small>
                          </span>
                        </button>
                      )}
                      
                      <div className="apikey-fun-key-item-actions">
                        <button
                          type="button"
                          className="apikey-fun-key-copy"
                          onClick={(e) => handleCopyToClipboard(item.key, item.id, e)}
                          title={t('apiKeyFun.copyKey', '复制密钥')}
                        >
                          {copiedId === item.id ? (
                            <CheckCircle2 size={14} className="success-icon" />
                          ) : (
                            <Copy size={14} />
                          )}
                        </button>
                        <button
                          type="button"
                          className="apikey-fun-key-delete"
                          disabled={isEditing}
                          onClick={(e) => {
                            e.stopPropagation();
                            if (pendingDeleteKey) return;
                            deleteError.clear();
                            setPendingDeleteKey(item);
                          }}
                          title={t('apiKeyFun.keyManager.deleteButton', '删除')}
                        >
                          <Trash2 size={14} />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        </aside>
      </div>
      {pendingDeleteKey && (
        <div className="modal-overlay">
          <div className="modal-content apikey-fun-delete-modal" role="alertdialog" aria-modal="true" aria-labelledby="apikey-fun-delete-title" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h2 id="apikey-fun-delete-title">{t('common.delete', '删除')}</h2>
              <button
                type="button"
                className="modal-close"
                onClick={closeDeleteKeyDialog}
                disabled={deletingKey}
                aria-label={t('common.close', '关闭')}
              >
                <X />
              </button>
            </div>
            <div className="modal-body">
              <p>
                {t(
                  'apiKeyFun.keyManager.deleteConfirm',
                  '确定删除已保存密钥“{{name}}”吗？此操作无法撤销。',
                  { name: pendingDeleteKey.name },
                )}
              </p>
              <ModalErrorMessage message={deleteError.message} scrollKey={deleteError.scrollKey} position="bottom" />
            </div>
            <div className="modal-footer">
              <button
                type="button"
                className="btn btn-secondary"
                onClick={closeDeleteKeyDialog}
                disabled={deletingKey}
              >
                {t('common.cancel', '取消')}
              </button>
              <button
                type="button"
                className="btn btn-danger"
                onClick={() => void handleDeleteManagedKey()}
                disabled={deletingKey}
              >
                {deletingKey ? t('common.processing') : t('common.delete', '删除')}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
