import { CodexAppEnhancementSettings } from '../components/codex/CodexAppEnhancementSettings';
import { CodexRefreshPlanScopeControl } from '../components/CodexRefreshPlanScopeControl';
import { CodexRequestPayloadSetting } from '../components/codex/CodexRequestPayloadSetting';
import { CodexQuotaHistorySettings } from '../components/codex/CodexQuotaHistorySettings';
import { AutoSwitchAccountScopeSelector } from '../components/AutoSwitchAccountScopeSelector';
import { CodexContextManagementControl } from '../components/codex/CodexContextManagementControl';
import { CodexSshSyncSettingsControl } from '../components/codex/CodexSshSyncSettingsControl';
import { SingleSelectDropdown } from '../components/SingleSelectDropdown';
import './settings/Settings.css';
import { RefreshCw } from 'lucide-react';
import type { CodexAutomaticSessionRepair } from '../types/codex';
import type { SettingsPageViewProps } from "./SettingsPageView";
import { DEFAULT_CODEX_OAUTH_APP_VERSION } from '../utils/codexOAuthClientVersion';
import { PlatformSettingsSection } from "./settings/PlatformSettingsSection";

/** 渲染 SettingsGeneralPanel 的 jsx:platformSettingsOrder.codex 业务面板。 */
export function SettingsCodexPlatformPanel(props: SettingsPageViewProps) {
  const {
    codexAppPath,
    codexAppScanError,
    codexAppUiInjectionEnabled,
    codexOAuthAppVersion,
    codexAutoRefresh,
    codexAutoRefreshPlanTypes,
    setCodexAutoRefreshPlanTypes,
    codexAutoRefreshCustomMode,
    codexAutoRefreshIsPreset,
    codexAutoSwitchAccountScopeMode,
    codexAutoSwitchEnabled,
    codexAutoSwitchSelectedAccountIds,
    codexGroups,
    codexHideRelayQuota,
    codexLaunchCandidates,
    codexLaunchOnSwitch,
    codexAutomaticSessionRepair,
    codexAutoRestoreTakeoverOnLaunch,
    setCodexAutoRestoreTakeoverOnLaunch,
    codexLocalAccessEntryVisible,
    codexQuotaAlertEnabled,
    codexQuotaAlertPrimaryThreshold,
    codexQuotaAlertSecondaryThreshold,
    codexRestartSpecifiedAppOnSwitch,
    codexScopeAccounts,
    codexSpecifiedAppPath,
    codexSyncWsl,
    codexWslConfigDir,
    getPathResetLabel,
    handlePickAppPath,
    handlePickCodexSpecifiedAppPath,
    handleResetAppPath,
    handleSelectCodexLaunchCandidate,
    isAppPathResetDetecting,
    normalizeNumberInput,
    platformSettingsOrder,
    renderAccountLevelRefreshConfig,
    renderCurrentAccountRefreshRow,
    sanitizeNumberInput,
    setCodexAppPath,
    setCodexAppScanError,
    setCodexAppUiInjectionEnabled,
    setCodexOAuthAppVersion,
    setCodexAutoRefresh,
    setCodexAutoRefreshCustomMode,
    setCodexAutoSwitchAccountScopeMode,
    setCodexAutoSwitchSelectedAccountIds,
    setCodexHideRelayQuota,
    setCodexLaunchCandidates,
    setCodexLaunchOnSwitch,
    setCodexAutomaticSessionRepair,
    setCodexLocalAccessEntryVisible,
    setCodexQuotaAlertEnabled,
    setCodexQuotaAlertPrimaryThreshold,
    setCodexQuotaAlertSecondaryThreshold,
    setCodexRestartSpecifiedAppOnSwitch,
    setCodexSpecifiedAppPath,
    setCodexSyncWsl,
    setCodexWslConfigDir,
    t,
  } = props;
  return <PlatformSettingsSection platformId={'codex'} order={platformSettingsOrder.codex}>
                <div className="group-title">{t('settings.general.codexSettingsTitle', 'Cài đặt Codex')}</div>
                <div className="settings-group">
              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.codexLocalAccessEntryVisible', 'Hiển thị mục Dịch vụ API')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.codexLocalAccessEntryVisibleDesc',
                      'Chỉ kiểm soát việc mục Dịch vụ API có hiển thị trong tổng quan Codex hay không. Thao tác này không dừng dịch vụ API cục bộ; bạn có thể bật lại tại đây hoặc trong Cài đặt nhanh.',
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={codexLocalAccessEntryVisible}
                      onChange={(e) => setCodexLocalAccessEntryVisible(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>
              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.codexAutoRefresh')}</div>
                  <div className="row-desc">{t('settings.general.codexAutoRefreshDesc')}</div>
                </div>
                <div className="row-control">
                  <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
                    {codexAutoRefreshCustomMode ? (
                      <div className="settings-inline-input" style={{ minWidth: '120px', width: 'auto' }}>
                        <input
                          type="number"
                          min={1}
                          max={999}
                          className="settings-select settings-select--input-mode settings-select--with-unit"
                          value={codexAutoRefresh}
                          placeholder={t('quickSettings.inputMinutes', 'Nhập số phút')}
                          onChange={(e) => setCodexAutoRefresh(sanitizeNumberInput(e.target.value))}
                        onBlur={() => {
                          const normalized = normalizeNumberInput(codexAutoRefresh, 1, 999);
                          setCodexAutoRefresh(normalized);
                          setCodexAutoRefreshCustomMode(false);
                        }}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') {
                            e.preventDefault();
                            const normalized = normalizeNumberInput(codexAutoRefresh, 1, 999);
                            setCodexAutoRefresh(normalized);
                            setCodexAutoRefreshCustomMode(false);
                          }
                        }}
                      />
                        <span className="settings-input-unit">{t('settings.general.minutes')}</span>
                      </div>
                    ) : (
                      <SingleSelectDropdown
                        className="settings-dropdown"
                        value={codexAutoRefresh}
                        ariaLabel={t('settings.general.autoRefresh', 'Tự động làm mới hạn mức Antigravity IDE')}
                        options={[
                          ...(!codexAutoRefreshIsPreset
                            ? [{ value: codexAutoRefresh, label: `${codexAutoRefresh} ${t('settings.general.minutes')}` }]
                            : []),
                          { value: '-1', label: t('settings.general.autoRefreshDisabled') },
                          { value: '2', label: `2 ${t('settings.general.minutes')}` },
                          { value: '5', label: `5 ${t('settings.general.minutes')}` },
                          { value: '10', label: `10 ${t('settings.general.minutes')}` },
                          { value: '15', label: `15 ${t('settings.general.minutes')}` },
                          { value: 'custom', label: t('settings.general.autoRefreshCustom') },
                        ]}
                        onChange={(val) => {
                          if (val === 'custom') {
                            setCodexAutoRefreshCustomMode(true);
                            setCodexAutoRefresh(codexAutoRefresh !== '-1' ? codexAutoRefresh : '1');
                            return;
                          }
                          setCodexAutoRefreshCustomMode(false);
                          setCodexAutoRefresh(val);
                        }}
                      />
                    )}
                  </div>
                </div>
              </div>

              <CodexRefreshPlanScopeControl value={codexAutoRefreshPlanTypes} onChange={setCodexAutoRefreshPlanTypes} />
              <CodexRequestPayloadSetting />
              {renderCurrentAccountRefreshRow('codex')}
              {renderAccountLevelRefreshConfig('codex')}

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.codexOAuthAppVersion', 'Phiên bản máy khách OAuth')}
                  </div>
                  <div className="row-desc">
                    {t('settings.general.codexOAuthAppVersionDesc', {
                      defaultValue: 'Để trống để dùng giá trị mặc định {{version}}; giá trị nhập vào chỉ ghi đè trường phiên bản trong URL ủy quyền OAuth.',
                      version: DEFAULT_CODEX_OAUTH_APP_VERSION,
                    })}
                  </div>
                </div>
                <div className="row-control row-control--grow">
                  <input
                    type="text"
                    className="settings-input"
                    value={codexOAuthAppVersion}
                    placeholder={t('settings.general.codexOAuthAppVersionPlaceholder', {
                      defaultValue: 'Để trống để dùng {{version}}',
                      version: DEFAULT_CODEX_OAUTH_APP_VERSION,
                    })}
                    onChange={(event) => setCodexOAuthAppVersion(event.target.value)}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.codexSyncWsl')}</div>
                  <div className="row-desc">{t('settings.general.codexSyncWslDesc')}</div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={codexSyncWsl}
                      onChange={(e) => setCodexSyncWsl(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>

              {codexSyncWsl && (
                <div className="settings-row">
                  <div className="row-label">
                    <div className="row-title">{t('settings.general.codexWslConfigDir')}</div>
                    <div className="row-desc">{t('settings.general.codexWslConfigDirDesc')}</div>
                  </div>
                  <div className="row-control row-control--grow">
                    <input
                      type="text"
                      className="settings-input settings-input--path"
                      value={codexWslConfigDir}
                      placeholder={t('settings.general.codexWslConfigDirPlaceholder')}
                      onChange={(e) => setCodexWslConfigDir(e.target.value)}
                    />
                  </div>
                </div>
              )}

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.codexAppUiInjection')}</div>
                  <div className="row-desc">{t('settings.general.codexAppUiInjectionDesc')}</div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={codexAppUiInjectionEnabled}
                      onChange={(event) => setCodexAppUiInjectionEnabled(event.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>

              <CodexAppEnhancementSettings variant="settings" />

              <CodexSshSyncSettingsControl variant="settings" />

              <CodexContextManagementControl variant="settings" />

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.codexAppPath', 'Đường dẫn ứng dụng Codex')}</div>
                  <div className="row-desc">{t('settings.general.codexAppPathDesc', 'Để trống để dùng đường dẫn mặc định')}</div>
                </div>
                <div className="row-control row-control--grow settings-claude-launch-control">
                  <div className="settings-claude-launch-row">
                    <input
                      type="text"
                      className="settings-input settings-input--path"
                      value={codexAppPath}
                      placeholder={t('settings.general.codexAppPathPlaceholder', 'Đường dẫn mặc định')}
                      onChange={(e) => {
                        setCodexLaunchCandidates([]);
                        setCodexAppScanError('');
                        setCodexAppPath(e.target.value);
                      }}
                    />
                    <button
                      className="btn btn-secondary"
                      onClick={() => handlePickAppPath('codex')}
                      disabled={isAppPathResetDetecting('codex')}
                    >
                      {t('settings.general.codexPathSelect', 'Chọn')}
                    </button>
                    <button
                      className="btn btn-secondary"
                      onClick={() => handleResetAppPath('codex')}
                      disabled={isAppPathResetDetecting('codex')}
                    >
                      <RefreshCw size={16} className={isAppPathResetDetecting('codex') ? 'spin' : undefined} />
                      {isAppPathResetDetecting('codex')
                        ? t('common.loading', 'Đang tải...')
                        : getPathResetLabel()}
                    </button>
                  </div>
                  {codexLaunchCandidates.length > 0 ? (
                    <div className="settings-claude-candidate-list">
                      {codexLaunchCandidates.map((candidate) => (
                        <button
                          key={`${candidate.target_type}:${candidate.target}`}
                          type="button"
                          className={`settings-claude-candidate-item${
                            codexAppPath.trim() === candidate.target ? ' selected' : ''
                          }`}
                          onClick={() => handleSelectCodexLaunchCandidate(candidate)}
                        >
                          <div className="settings-claude-candidate-main">
                            <span>{candidate.label || t('nav.codex', 'Codex')}</span>
                            <span className="settings-claude-candidate-badge">EXE</span>
                          </div>
                          <div className="settings-claude-candidate-target">
                            {candidate.target}
                          </div>
                        </button>
                      ))}
                    </div>
                  ) : null}
                  {codexAppScanError ? (
                    <p className="settings-app-path-error" role="alert">
                      {codexAppScanError}
                    </p>
                  ) : null}
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.codexLaunchOnSwitch', 'Tự động khởi chạy Codex App khi chuyển Codex')}</div>
                  <div className="row-desc">{t('settings.general.codexLaunchOnSwitchDesc', 'Tự động khởi động hoặc khởi động lại Codex App sau khi chuyển tài khoản')}</div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={codexLaunchOnSwitch}
                      onChange={(e) => setCodexLaunchOnSwitch(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>


              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.codexAutomaticSessionRepair')}</div>
                  <div className="row-desc">{t('settings.general.codexAutomaticSessionRepairDesc')}</div>
                </div>
                <div className="row-control">
                  <SingleSelectDropdown
                    className="settings-dropdown"
                    value={codexAutomaticSessionRepair}
                    ariaLabel={t('settings.general.codexAutomaticSessionRepair')}
                    options={[
                      { value: 'off', label: t('common.disabled') },
                      { value: 'index_only', label: t('settings.general.codexAutomaticSessionRepairIndexOnly') },
                      { value: 'quick', label: t('settings.general.codexAutomaticSessionRepairQuick') },
                    ]}
                    onChange={(value) => setCodexAutomaticSessionRepair(value as CodexAutomaticSessionRepair)}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.codexAutoRestoreTakeoverOnLaunch')}
                  </div>
                  <div className="row-desc">
                    {t('settings.general.codexAutoRestoreTakeoverOnLaunchDesc')}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={codexAutoRestoreTakeoverOnLaunch}
                      onChange={(e) => setCodexAutoRestoreTakeoverOnLaunch(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>


              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t(
                      'settings.general.codexRestartSpecifiedAppOnSwitch',
                      'Khởi động lại ứng dụng chỉ định khi chuyển Codex',
                    )}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.codexRestartSpecifiedAppOnSwitchDesc',
                      'Khi bật, sẽ khởi động lại ứng dụng ở đường dẫn bên dưới (cho luồng dùng host plugin).',
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={codexRestartSpecifiedAppOnSwitch}
                      onChange={(e) =>
                        setCodexRestartSpecifiedAppOnSwitch(e.target.checked)
                      }
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.codexSpecifiedAppPath', 'Đường dẫn ứng dụng chỉ định')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.codexSpecifiedAppPathDesc',
                      'Đường dẫn ứng dụng được khởi động lại cùng lúc chuyển Codex.',
                    )}
                  </div>
                </div>
                <div className="row-control row-control--grow">
                  <div style={{ display: 'flex', gap: '8px', alignItems: 'center', flex: 1 }}>
                    <input
                      type="text"
                      className="settings-input settings-input--path"
                      value={codexSpecifiedAppPath}
                      placeholder={t(
                        'settings.general.codexSpecifiedAppPathPlaceholder',
                        'Ví dụ /Applications/Host.app',
                      )}
                      onChange={(e) => setCodexSpecifiedAppPath(e.target.value)}
                    />
                    <button className="btn btn-secondary" onClick={handlePickCodexSpecifiedAppPath}>
                      {t('settings.general.codexPathSelect', 'Chọn')}
                    </button>
                    <button
                      className="btn btn-secondary"
                      onClick={() => setCodexSpecifiedAppPath('')}
                    >
                      {t('settings.general.codexSpecifiedAppPathClear', 'Xóa')}
                    </button>
                  </div>
                </div>
              </div>
              <div className="settings-row settings-row--align-start">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.codexAutoSwitchAccountScope')}</div>
                  <div className="row-desc">
                    {t('settings.general.codexAutoSwitchAccountScopeDesc', {
                      status: codexAutoSwitchEnabled ? t('common.enabled') : t('common.disabled'),
                    })}
                  </div>
                  <div className="row-desc">{t('codex.thresholds.windowHint')}</div>
                </div>
                <div className="row-control row-control--grow">
                  <AutoSwitchAccountScopeSelector
                    mode={codexAutoSwitchAccountScopeMode}
                    onModeChange={setCodexAutoSwitchAccountScopeMode}
                    selectedAccountIds={codexAutoSwitchSelectedAccountIds}
                    onSelectedAccountIdsChange={setCodexAutoSwitchSelectedAccountIds}
                    accounts={codexScopeAccounts}
                    groups={codexGroups}
                    useDialog
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('quickSettings.quotaAlert.enable', 'Bật cảnh báo hạn mức')}</div>
                  <div className="row-desc">{t('quickSettings.quotaAlert.hint', 'Khi hạn mức của bất kỳ mô hình nào trong tài khoản hiện tại thấp hơn ngưỡng, gửi thông báo hệ thống và hiển thị thao tác chuyển tài khoản nhanh trong ứng dụng.')}</div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={codexQuotaAlertEnabled}
                      onChange={(e) => setCodexQuotaAlertEnabled(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>
              {codexQuotaAlertEnabled && (
                <>
                  {([
                    ['shortCycle', codexQuotaAlertPrimaryThreshold, setCodexQuotaAlertPrimaryThreshold],
                    ['weekly', codexQuotaAlertSecondaryThreshold, setCodexQuotaAlertSecondaryThreshold],
                  ] as const).map(([window, threshold, setThreshold]) => {
                    const label = `${t(`codex.thresholds.${window}`)} ${t('quickSettings.quotaAlert.threshold', 'Ngưỡng cảnh báo')}`;
                    return (
                      <div className="settings-row" key={window}>
                        <div className="row-label">
                          <div className="row-title">{label}</div>
                          {window === 'shortCycle' && (
                            <div className="row-desc">{t('codex.thresholds.windowHint')}</div>
                          )}
                        </div>
                        <div className="row-control">
                          <div className="settings-inline-input">
                            <input
                              key={threshold}
                              type="number"
                              min={0}
                              max={100}
                              aria-label={label}
                              className="settings-select settings-select--input-mode settings-select--with-unit"
                              defaultValue={threshold}
                              onBlur={({ currentTarget }) => {
                                const entered = currentTarget.valueAsNumber;
                                const value = Number.isFinite(entered)
                                  ? Math.max(0, Math.min(100, Math.trunc(entered)))
                                  : threshold;
                                currentTarget.value = String(value);
                                setThreshold(value);
                              }}
                              onKeyDown={(event) => {
                                if (event.key === 'Enter') {
                                  event.preventDefault();
                                  event.currentTarget.blur();
                                }
                              }}
                            />
                            <span className="settings-input-unit">%</span>
                          </div>
                        </div>
                      </div>
                    );
                  })}
                </>
              )}

              <CodexQuotaHistorySettings variant="settings-row" />

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.codexHideRelayQuota', 'Số dư')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.codexHideRelayQuotaDesc',
                      'Tắt để ẩn số dư dịch vụ trung gian trong Codex và dừng kiểm tra số dư tự động lẫn thủ công.',
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={!codexHideRelayQuota}
                      onChange={(e) => setCodexHideRelayQuota(!e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>
            </div>

              </PlatformSettingsSection>;
}
