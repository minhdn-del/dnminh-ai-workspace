import { PlatformLaunchPathField } from '../components/PlatformLaunchPathField';
import { AntigravityDesktopSettingsFields } from '../components/antigravity/AntigravityDesktopSettings';
import { invoke } from '@tauri-apps/api/core';

import { AutoSwitchAccountScopeSelector } from '../components/AutoSwitchAccountScopeSelector';
import { UI_SCALE_OPTION_STRINGS as UI_SCALE_OPTIONS } from '../utils/uiScale';
import { setClaudeQuotaDisplayRemainingEnabled } from '../utils/claudeQuotaDisplayPreference';
import { SettingsAccountTransferSection } from '../components/SettingsAccountTransferSection';

import './settings/Settings.css';
import { AlertCircle, RefreshCw } from 'lucide-react';
import type { SettingsPageViewProps } from "./SettingsPageView";
import { StartupPageSetting } from "./settings/StartupPageSetting";
import { PlatformLayoutSetting } from "./settings/PlatformLayoutSetting";
import { ThemeColorSetting } from './settings/ThemeColorSetting';
import { AppBackgroundSettings } from './settings/AppBackgroundSettings';
import { DataDirectorySetting } from './settings/DataDirectorySetting';
import { SettingsCodexPlatformPanel } from "./SettingsCodexPlatformPanel";
import { PlatformSettingsSection } from "./settings/PlatformSettingsSection";
import {
  SettingsDropdown,
  SettingsRefreshPresetDropdown,
  SettingsThresholdPresetDropdown,
} from "./settings/SettingsPresetDropdowns";
import { useUiConfigStore } from "../stores/useUiConfigStore";


export function SettingsGeneralPanel(props: SettingsPageViewProps) {
  const {
    antigravityAccountGroups,
    antigravityDualSwitchNoRestartEnabled,
    antigravityLaunchOnSwitch,
    antigravityDesktopSettings,
    antigravityScopeAccounts,
    antigravityScopeTypeOptions,
    antigravitySeamlessSwitchUnlocked,
    appAutoLaunchEnabled,
    autoImportFromLocalEnabled,
    autoImportScanBusy,
    autoImportScanSeqRef,
    autoImportScanStatus,
    autoRefresh,
    autoRefreshCustomMode,
    autoRefreshIsPreset,
    autoSwitchAccountScopeMode,
    autoSwitchCreditsEnabled,
    autoSwitchCreditsThreshold,
    autoSwitchCreditsThresholdCustomMode,
    autoSwitchCreditsThresholdIsPreset,
    autoSwitchEnabled,
    autoSwitchSelectedAccountIds,
    autoSwitchThreshold,
    agWindowThresholdsEnabled,
    agFiveHourThreshold,
    agWeeklyThreshold,
    autoSwitchThresholdCustomMode,
    autoSwitchThresholdIsPreset,
    claudeAppPath,
    claudeAutoRefresh,
    claudeAutoRefreshCustomMode,
    claudeAutoRefreshIsPreset,
    claudeLaunchCandidates,
    claudeQuotaAlertEnabled,
    claudeQuotaAlertThreshold,
    claudeQuotaAlertThresholdCustomMode,
    claudeQuotaAlertThresholdIsPreset,
    claudeQuotaDisplayRemaining,
    closeBehavior,
    defaultTerminal,
    generalLoaded,
    generalLoadFailed,
    getPathResetLabel,
    handlePickAppPath,
    handleResetAppPath,
    handleSelectClaudeLaunchCandidate,
    isAppPathResetDetecting,
    loadGeneralConfig,
    normalizeNumberInput,
    platformSettingsOrder,
    quotaAlertEnabled,
    quotaAlertThreshold,
    quotaAlertThresholdCustomMode,
    quotaAlertThresholdIsPreset,
    reducedMotionEnabled,
    rememberMainWindowState,
    renderAccountLevelRefreshConfig,
    renderCurrentAccountRefreshRow,
    renderPlatformAutoRefreshRow,
    renderPlatformQuotaAlertRows,
    sanitizeNumberInput,
    setAntigravityDualSwitchNoRestartEnabled,
    setAntigravityLaunchOnSwitch,
    setAntigravityDesktopSettings,
    setAppAutoLaunchEnabled,
    setAutoImportFromLocalEnabled,
    setAutoImportScanBusy,
    setAutoImportScanStatus,
    setAutoRefresh,
    setAutoRefreshCustomMode,
    setAutoSwitchAccountScopeMode,
    setAutoSwitchCreditsEnabled,
    setAutoSwitchCreditsThreshold,
    setAutoSwitchCreditsThresholdCustomMode,
    setAutoSwitchEnabled,
    setAutoSwitchSelectedAccountIds,
    setAutoSwitchThreshold,
    setAgWindowThresholdsEnabled,
    setAgFiveHourThreshold,
    setAgWeeklyThreshold,
    setAutoSwitchThresholdCustomMode,
    setClaudeAppPath,
    setClaudeAutoRefresh,
    setClaudeAutoRefreshCustomMode,
    setClaudeQuotaAlertEnabled,
    setClaudeQuotaAlertThreshold,
    setClaudeQuotaAlertThresholdCustomMode,
    setClaudeQuotaDisplayRemaining,
    setCloseBehavior,
    setDefaultTerminal,
    setShowTrayIcon,
    setQuotaAlertEnabled,
    setQuotaAlertThreshold,
    setQuotaAlertThresholdCustomMode,
    setReducedMotionEnabled,
    setRememberMainWindowState,
    setStartupMinimized,
    setStartupPage,
    setTheme,
    setThemeColor,
    setTokenKeeperEnabled,
    setUiScale,
    startupMinimized,
    startupPage,
    t,
    terminalOptions,
    theme,
    themeColor,
    tokenKeeperEnabled,
    showTrayIcon,
    uiScale,
  } = props;

  const { timeDisplayMode, setTimeDisplayMode } = useUiConfigStore();

  return (
          <>
          {generalLoadFailed && (
            <div className="settings-load-error" role="alert">
              <AlertCircle size={16} />
              <span>{t('common.failed')}</span>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => void loadGeneralConfig()}
              >
                <RefreshCw size={14} />
                {t('common.refresh')}
              </button>
            </div>
          )}
          <SettingsAccountTransferSection directoryEntryOnly />
          <AppBackgroundSettings />
          <fieldset
            className="settings-general-fieldset"
            disabled={!generalLoaded}
            aria-busy={!generalLoaded}
          >
            <div className="group-title">{t('settings.general.commonTitle', 'Chung')}</div>
            <div className="settings-group">
              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.theme')}</div>
                  <div className="row-desc">{t('settings.general.themeDesc')}</div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={theme}
                    options={[
                      { value: 'light', label: t('settings.general.themeLight') },
                      { value: 'dark', label: t('settings.general.themeDark') },
                      { value: 'system', label: t('settings.general.themeSystem') },
                    ]}
                    onChange={setTheme}
                    ariaLabel={t('settings.general.theme')}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.reducedMotion', 'Giảm chuyển động')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.reducedMotionDesc',
                      'Giảm fade, chuyển modal, bóng, blur và cuộn mượt; chỉ giữ phản hồi tải cần thiết'
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={reducedMotionEnabled}
                      onChange={(event) => setReducedMotionEnabled(event.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.defaultTerminal', 'Terminal mặc định')}</div>
                  <div className="row-desc">{t('settings.general.defaultTerminalDesc', 'Terminal được sử dụng khi mở CLI')}</div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={defaultTerminal}
                    options={terminalOptions.map((option) => ({
                      value: option.value,
                      label: option.label,
                    }))}
                    onChange={setDefaultTerminal}
                    ariaLabel={t('settings.general.defaultTerminal', 'Terminal mặc định')}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.uiScale')}</div>
                  <div className="row-desc">{t('settings.general.uiScaleDesc')}</div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={uiScale}
                    options={UI_SCALE_OPTIONS.map((value) => ({
                      value,
                      label: `${Math.round(Number.parseFloat(value) * 100)}%`,
                    }))}
                    onChange={setUiScale}
                    ariaLabel={t('settings.general.uiScale')}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.closeBehavior')}</div>
                  <div className="row-desc">{t('settings.general.closeBehaviorDesc')}</div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={closeBehavior}
                    options={[
                      { value: 'ask', label: t('settings.general.closeBehaviorAsk') },
                      {
                        value: 'minimize',
                        label: t(showTrayIcon ? 'settings.general.closeBehaviorMinimize' : 'closeDialog.minimizeWindow'),
                      },
                      { value: 'quit', label: t('settings.general.closeBehaviorQuit') },
                    ]}
                    onChange={(nextValue) => setCloseBehavior(nextValue as 'ask' | 'minimize' | 'quit')}
                    ariaLabel={t('settings.general.closeBehavior')}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.startupMinimized', 'Khởi động thu nhỏ')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.startupMinimizedDesc',
                      'Tự động thu nhỏ cửa sổ chính sau khi ứng dụng khởi động; khôi phục từ Dock, thanh tác vụ hoặc khay'
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={startupMinimized ? 'true' : 'false'}
                    options={[
                      { value: 'false', label: t('common.disable', 'Tắt') },
                      { value: 'true', label: t('common.enable', 'Bật') },
                    ]}
                    onChange={(nextValue) => setStartupMinimized(nextValue === 'true')}
                    ariaLabel={t('settings.general.startupMinimized', 'Khởi động thu nhỏ')}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.rememberMainWindowState', 'Ghi nhớ vị trí và kích thước cửa sổ')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.rememberMainWindowStateDesc',
                      'Khôi phục vị trí và kích thước sau khi khởi động lại hoặc mở từ khay; mặc định tắt'
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={rememberMainWindowState}
                      onChange={(event) => setRememberMainWindowState(event.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.timeDisplayMode', 'Hiển thị thời gian')}</div>
                  <div className="row-desc">{t('settings.general.timeDisplayModeDesc', 'Thời gian trên thẻ và danh sách tài khoản. Mặc định là thời gian chuyển tài khoản')}</div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={timeDisplayMode}
                    options={[
                      { value: 'switch', label: t('accounts.lastSwitchTime', 'Lần chuyển') },
                      { value: 'refresh', label: t('accounts.refreshTime', 'Lần làm mới') },
                    ]}
                    onChange={(nextValue) => setTimeDisplayMode(nextValue as 'switch' | 'refresh')}
                    ariaLabel={t('settings.general.timeDisplayMode', 'Hiển thị thời gian')}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.showTrayIcon')}</div>
                  <div className="row-desc">{t('settings.general.showTrayIconDesc')}</div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      aria-label={t('settings.general.showTrayIcon')}
                      checked={showTrayIcon}
                      onChange={(event) => setShowTrayIcon(event.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>


              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.appAutoLaunch')}</div>
                  <div className="row-desc">{t('settings.general.appAutoLaunchDesc')}</div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={appAutoLaunchEnabled ? 'true' : 'false'}
                    options={[
                      { value: 'false', label: t('common.disable', 'Tắt') },
                      { value: 'true', label: t('common.enable', 'Bật') },
                    ]}
                    onChange={(nextValue) => setAppAutoLaunchEnabled(nextValue === 'true')}
                    ariaLabel={t('settings.general.appAutoLaunch')}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.tokenKeeper', 'Giữ auth')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.tokenKeeperDesc',
                      'Chỉ làm mới Token tài khoản theo từng nhóm nhỏ khi ủy quyền sắp hết hạn, giảm áp lực yêu cầu nền khi có nhiều tài khoản.',
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={tokenKeeperEnabled}
                      onChange={(e) => setTokenKeeperEnabled(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.autoImportFromLocal', 'Tự nhập tài khoản cục bộ')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.autoImportFromLocalDesc',
                      'Bật sẽ quét và nhập đăng nhập cục bộ ngay; sau đó tự nhập khi client chính thức đổi tài khoản. Có thể hỏi quyền keychain.',
                    )}
                    {autoImportScanStatus ? (
                      <div
                        className="row-desc-extra"
                        style={{
                          marginTop: 6,
                          opacity: autoImportScanBusy ? 0.9 : 1,
                        }}
                      >
                        {autoImportScanStatus}
                      </div>
                    ) : null}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={autoImportFromLocalEnabled}
                      onChange={(e) => {
                        const enabled = e.target.checked;
                        setAutoImportFromLocalEnabled(enabled);
                        if (!enabled) {
                          // Drop the result of a running scan, so its "done" text does not appear after closing
                          autoImportScanSeqRef.current += 1;
                          setAutoImportScanBusy(false);
                          setAutoImportScanStatus(
                            autoImportScanBusy
                              ? t(
                                  'settings.general.autoImportFromLocalScanCancelled',
                                  'Đã tắt; kết quả quét đang chạy sẽ bị bỏ qua',
                                )
                              : '',
                          );
                          return;
                        }
                        const scanSeq = ++autoImportScanSeqRef.current;
                        setAutoImportScanBusy(true);
                        setAutoImportScanStatus(
                          t(
                            'settings.general.autoImportFromLocalScanning',
                            'Đang quét tài khoản cục bộ… có thể tắt bất cứ lúc nào',
                          ),
                        );
                        void (async () => {
                          try {
                            // The settings are saved with a 300 ms debounce; scan after that
                            await new Promise((resolve) => window.setTimeout(resolve, 450));
                            if (autoImportScanSeqRef.current !== scanSeq) {
                              return;
                            }
                            const result = await invoke<{
                              scanned: number;
                              imported: number;
                              failed: number;
                              platforms: string[];
                            }>('scan_auto_local_import');
                            if (autoImportScanSeqRef.current !== scanSeq) {
                              return;
                            }
                            if (result.imported > 0) {
                              setAutoImportScanStatus(
                                t('settings.general.autoImportFromLocalScanDone', {
                                  imported: result.imported,
                                  scanned: result.scanned,
                                  defaultValue:
                                    'Xong: tìm {{scanned}}, đã nhập {{imported}}',
                                }),
                              );
                            } else if (result.failed > 0) {
                              setAutoImportScanStatus(
                                t(
                                  'settings.general.autoImportFromLocalScanPartial',
                                  'Xong: một số nền tảng lỗi',
                                ),
                              );
                            } else {
                              setAutoImportScanStatus(
                                t(
                                  'settings.general.autoImportFromLocalScanEmpty',
                                  'Xong: không có đăng nhập để nhập',
                                ),
                              );
                            }
                          } catch (err) {
                            if (autoImportScanSeqRef.current !== scanSeq) {
                              return;
                            }
                            console.error('Không quét được tài khoản trên máy:', err);
                            setAutoImportScanStatus(
                              t('settings.general.autoImportFromLocalScanFailed', {
                                error: String(err),
                                defaultValue: 'Quét thất bại: {{error}}',
                              }),
                            );
                          } finally {
                            if (autoImportScanSeqRef.current === scanSeq) {
                              setAutoImportScanBusy(false);
                            }
                          }
                        })();
                      }}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>

              <DataDirectorySetting />

              <StartupPageSetting value={startupPage} onChange={setStartupPage} />
              <PlatformLayoutSetting />

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.themeColor', 'Gói màu')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.themeColorDesc',
                      'Chồng gói màu lên sáng/tối'
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <ThemeColorSetting value={themeColor} onChange={setThemeColor} />
                </div>
              </div>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column' }}>
              <PlatformSettingsSection platformId={'antigravity'} order={platformSettingsOrder.antigravity}>
                <div className="group-title">{t('settings.general.antigravitySettingsTitle', 'Cài đặt Antigravity IDE')}</div>
                <div className="settings-group">
                  <div className="settings-row"><PlatformLaunchPathField target="antigravity_cli" /></div>
              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.autoRefresh')}</div>
                  <div className="row-desc">{t('settings.general.autoRefreshDesc')}</div>
                </div>
                <div className="row-control">
                  <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
                    {autoRefreshCustomMode ? (
                      <div className="settings-inline-input" style={{ minWidth: '120px', width: 'auto' }}>
                        <input
                          type="number"
                          min={1}
                          max={999}
                          className="settings-select settings-select--input-mode settings-select--with-unit"
                          value={autoRefresh}
                          placeholder={t('quickSettings.inputMinutes', 'Nhập số phút')}
                          onChange={(e) => setAutoRefresh(sanitizeNumberInput(e.target.value))}
                        onBlur={() => {
                          const normalized = normalizeNumberInput(autoRefresh, 1, 999);
                          setAutoRefresh(normalized);
                          setAutoRefreshCustomMode(false);
                        }}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') {
                            e.preventDefault();
                            const normalized = normalizeNumberInput(autoRefresh, 1, 999);
                            setAutoRefresh(normalized);
                            setAutoRefreshCustomMode(false);
                          }
                        }}
                      />
                        <span className="settings-input-unit">{t('settings.general.minutes')}</span>
                      </div>
                    ) : (
                      <SettingsRefreshPresetDropdown
                        value={autoRefresh}
                        isPreset={autoRefreshIsPreset}
                        setValue={setAutoRefresh}
                        setCustomMode={setAutoRefreshCustomMode}
                        ariaLabel={t('settings.general.autoRefresh')}
                      />
                    )}
                  </div>
                </div>
              </div>

	              {renderCurrentAccountRefreshRow('antigravity')}
	              {renderAccountLevelRefreshConfig('antigravity')}

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t(
                      'settings.general.antigravityLaunchOnSwitch',
                      'Khởi chạy Antigravity IDE khi chuyển',
                    )}
                  </div>
                  <div className="row-desc">
                    {t(
                      'antigravityLaunch.quickSwitchSetting',
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={antigravityLaunchOnSwitch}
                      onChange={(e) => setAntigravityLaunchOnSwitch(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>

              <div className="settings-row"><PlatformLaunchPathField target="antigravity_legacy" /></div>
              <AntigravityDesktopSettingsFields
                settings={antigravityDesktopSettings}
                variant="general"
                onChange={updates => setAntigravityDesktopSettings(current => ({ ...current, ...updates }))}
              />
              <p className="row-desc">{t('antigravityLaunch.desktopSettingsHint')}</p>
              <div className="settings-row"><PlatformLaunchPathField target="antigravity" /></div>

              {antigravitySeamlessSwitchUnlocked && (
                <div className="settings-row">
                  <div className="row-label">
                    <div className="row-title">
                      {t(
                        'settings.general.antigravityDualSwitchNoRestart',
                        'Chuyển đôi không cần khởi động lại'
                      )}
                    </div>
                    <div className="row-desc">
                      {t(
                        'settings.general.antigravityDualSwitchNoRestartDesc',
                        'Khi chuyển tài khoản, việc ghi dữ liệu cục bộ và chuyển đổi liền mạch qua tiện ích mở rộng được thực hiện trong một luồng, không cần khởi động lại Antigravity IDE.'
                      )}
                    </div>
                  </div>
                  <div className="row-control">
                    <label className="switch">
                      <input
                        type="checkbox"
                        checked={antigravityDualSwitchNoRestartEnabled}
                        onChange={(e) =>
                          setAntigravityDualSwitchNoRestartEnabled(e.target.checked)
                        }
                      />
                      <span className="slider"></span>
                    </label>
                  </div>
                </div>
              )}

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('quickSettings.autoSwitch.enable', 'Tự động chuyển đổi')}</div>
                  <div className="row-desc">{t('quickSettings.autoSwitch.hint', 'Tự động chuyển khi các nhóm mô hình đang theo dõi chạm ngưỡng; nếu bật theo dõi credits, nó cũng sẽ kích hoạt khi credits còn lại thấp hơn ngưỡng.')}</div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={autoSwitchEnabled}
                      onChange={(e) => setAutoSwitchEnabled(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>
              {autoSwitchEnabled && (
                <div className="settings-row" style={{ animation: 'fadeUp 0.3s ease both' }}>
                  <div className="row-label">
                    <div className="row-title">{t('quickSettings.autoSwitch.threshold', 'Ngưỡng chuyển đổi')}</div>
                    <div className="row-desc">{t('quickSettings.autoSwitch.thresholdDesc', 'Tự động chuyển sẽ kích hoạt khi các nhóm mô hình đang theo dõi chạm ngưỡng phần trăm này')}</div>
                  </div>
                  <div className="row-control">
                    {autoSwitchThresholdCustomMode ? (
                      <div className="settings-inline-input">
                        <input
                          type="number"
                          min={0}
                          max={100}
                          className="settings-select settings-select--input-mode settings-select--with-unit"
                          value={autoSwitchThreshold}
                          placeholder={t('quickSettings.inputPercent', 'Nhập phần trăm')}
                          onChange={(e) => setAutoSwitchThreshold(sanitizeNumberInput(e.target.value))}
                        onBlur={() => {
                          const normalized = normalizeNumberInput(autoSwitchThreshold, 0, 100);
                          setAutoSwitchThreshold(normalized);
                          setAutoSwitchThresholdCustomMode(false);
                        }}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter') {
                            e.preventDefault();
                            const normalized = normalizeNumberInput(autoSwitchThreshold, 0, 100);
                            setAutoSwitchThreshold(normalized);
                            setAutoSwitchThresholdCustomMode(false);
                          }
                        }}
                      />
                        <span className="settings-input-unit">%</span>
                      </div>
                    ) : (
                      <SettingsThresholdPresetDropdown
                        value={autoSwitchThreshold}
                        isPreset={autoSwitchThresholdIsPreset}
                        setValue={setAutoSwitchThreshold}
                        setCustomMode={setAutoSwitchThresholdCustomMode}
                      />
                    )}
                  </div>
                </div>
              )}
              {autoSwitchEnabled && (
                <div className="settings-row">
                  <div className="row-label">
                    <div className="row-title">{t('quickSettings.autoSwitch.windowThresholdsEnable')}</div>
                    <div className="row-desc">{t('quickSettings.autoSwitch.windowThresholdsHint')}</div>
                  </div>
                  <div className="row-control">
                    <label className="switch">
                      <input type="checkbox" checked={agWindowThresholdsEnabled}
                        aria-label={t('quickSettings.autoSwitch.windowThresholdsEnable')}
                        onChange={(event) => setAgWindowThresholdsEnabled(event.target.checked)} />
                      <span className="slider" />
                    </label>
                  </div>
                </div>
              )}
              {autoSwitchEnabled && agWindowThresholdsEnabled && ([
                ['fiveHourThreshold', agFiveHourThreshold, setAgFiveHourThreshold],
                ['weeklyThreshold', agWeeklyThreshold, setAgWeeklyThreshold],
              ] as const).map(([key, value, setValue]) => {
                const label = t(`quickSettings.autoSwitch.${key}`);
                return (
                  <div className="settings-row" key={key}>
                    <div className="row-label"><div className="row-title">{label}</div></div>
                    <div className="row-control settings-inline-input">
                      <input type="number" min={0} max={100} value={value} aria-label={label}
                        className="settings-select settings-select--input-mode settings-select--with-unit"
                        onChange={(event) => setValue(sanitizeNumberInput(event.target.value))}
                        onBlur={() => setValue(normalizeNumberInput(value || '5', 0, 100))} />
                      <span className="settings-input-unit">%</span>
                    </div>
                  </div>
                );
              })}
              {autoSwitchEnabled && (
                <div className="settings-row">
                  <div className="row-label">
                    <div className="row-title">
                      {t('quickSettings.autoSwitch.creditsEnable', 'Theo dõi credits')}
                    </div>
                    <div className="row-desc">
                      {t('quickSettings.autoSwitch.creditsThresholdDesc', 'Cũng tự động chuyển khi credits còn lại nhỏ hơn hoặc bằng giá trị này')}
                    </div>
                  </div>
                  <div className="row-control">
                    <label className="switch">
                      <input
                        type="checkbox"
                        checked={autoSwitchCreditsEnabled}
                        onChange={(e) => setAutoSwitchCreditsEnabled(e.target.checked)}
                      />
                      <span className="slider"></span>
                    </label>
                  </div>
                </div>
              )}
              {autoSwitchEnabled && autoSwitchCreditsEnabled && (
                <div className="settings-row" style={{ animation: 'fadeUp 0.3s ease both' }}>
                  <div className="row-label">
                    <div className="row-title">
                      {t('quickSettings.autoSwitch.creditsThreshold', 'Ngưỡng credits')}
                    </div>
                    <div className="row-desc">
                      {t('quickSettings.autoSwitch.creditsThresholdDesc', 'Cũng tự động chuyển khi credits còn lại nhỏ hơn hoặc bằng giá trị này')}
                    </div>
                  </div>
                  <div className="row-control">
                    {autoSwitchCreditsThresholdCustomMode ? (
                      <div className="settings-inline-input">
                        <input
                          type="number"
                          min={0}
                          className="settings-select settings-select--input-mode"
                          value={autoSwitchCreditsThreshold}
                          placeholder={t('quickSettings.inputCredits', 'Nhập credits')}
                          onChange={(e) =>
                            setAutoSwitchCreditsThreshold(sanitizeNumberInput(e.target.value))
                          }
                          onBlur={() => {
                            const normalized = normalizeNumberInput(autoSwitchCreditsThreshold, 0);
                            setAutoSwitchCreditsThreshold(normalized);
                            setAutoSwitchCreditsThresholdCustomMode(false);
                          }}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') {
                              e.preventDefault();
                              const normalized = normalizeNumberInput(autoSwitchCreditsThreshold, 0);
                              setAutoSwitchCreditsThreshold(normalized);
                              setAutoSwitchCreditsThresholdCustomMode(false);
                            }
                          }}
                        />
                      </div>
                    ) : (
                      <SettingsThresholdPresetDropdown
                        value={autoSwitchCreditsThreshold}
                        isPreset={autoSwitchCreditsThresholdIsPreset}
                        setValue={setAutoSwitchCreditsThreshold}
                        setCustomMode={setAutoSwitchCreditsThresholdCustomMode}
                        presets={['0', '5', '10', '20']}
                        defaultCustomValue="5"
                        unit=""
                      />
                    )}
                  </div>
                </div>
              )}
              {autoSwitchEnabled && (
                <div className="settings-row settings-row--align-start" style={{ animation: 'fadeUp 0.3s ease both' }}>
                  <div className="row-label">
                    <div className="row-title">
                      {t('settings.general.autoSwitchAccountScope')}
                    </div>
                    <div className="row-desc">
                      {t('settings.general.autoSwitchAccountScopeDesc')}
                    </div>
                  </div>
                  <div className="row-control row-control--grow">
                    <AutoSwitchAccountScopeSelector
                      mode={autoSwitchAccountScopeMode}
                      onModeChange={setAutoSwitchAccountScopeMode}
                      selectedAccountIds={autoSwitchSelectedAccountIds}
                      onSelectedAccountIdsChange={setAutoSwitchSelectedAccountIds}
                      accounts={antigravityScopeAccounts}
                      groups={antigravityAccountGroups}
                      typeOptions={antigravityScopeTypeOptions}
                      useDialog
                    />
                  </div>
                </div>
              )}

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('quickSettings.quotaAlert.enable', 'Bật cảnh báo hạn mức')}</div>
                  <div className="row-desc">{t('quickSettings.quotaAlert.hint', 'Khi hạn mức của bất kỳ mô hình nào trong tài khoản hiện tại thấp hơn ngưỡng, gửi thông báo hệ thống và hiển thị thao tác chuyển tài khoản nhanh trong ứng dụng.')}</div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={quotaAlertEnabled}
                      onChange={(e) => setQuotaAlertEnabled(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>
              {quotaAlertEnabled && (
                <div className="settings-row" style={{ animation: 'fadeUp 0.3s ease both' }}>
                  <div className="row-label">
                    <div className="row-title">{t('quickSettings.quotaAlert.threshold', 'Ngưỡng cảnh báo')}</div>
                    <div className="row-desc">{t('quickSettings.quotaAlert.thresholdDesc', 'Kích hoạt cảnh báo khi hạn mức của bất kỳ mô hình nào thấp hơn tỷ lệ này')}</div>
                  </div>
                  <div className="row-control">
                    {quotaAlertThresholdCustomMode ? (
                      <div className="settings-inline-input">
                        <input
                          type="number"
                          min={0}
                          max={100}
                          className="settings-select settings-select--input-mode settings-select--with-unit"
                          value={quotaAlertThreshold}
                          placeholder={t('quickSettings.inputPercent', 'Nhập phần trăm')}
                          onChange={(e) => setQuotaAlertThreshold(sanitizeNumberInput(e.target.value))}
                          onBlur={() => {
                            const normalized = normalizeNumberInput(quotaAlertThreshold, 0, 100);
                            setQuotaAlertThreshold(normalized);
                            setQuotaAlertThresholdCustomMode(false);
                          }}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') {
                              e.preventDefault();
                              const normalized = normalizeNumberInput(quotaAlertThreshold, 0, 100);
                              setQuotaAlertThreshold(normalized);
                              setQuotaAlertThresholdCustomMode(false);
                            }
                          }}
                        />
                        <span className="settings-input-unit">%</span>
                      </div>
                    ) : (
                      <SettingsThresholdPresetDropdown
                        value={quotaAlertThreshold}
                        isPreset={quotaAlertThresholdIsPreset}
                        setValue={setQuotaAlertThreshold}
                        setCustomMode={setQuotaAlertThresholdCustomMode}
                      />
                    )}
                  </div>
                </div>
              )}
            </div>

              </PlatformSettingsSection>

              <SettingsCodexPlatformPanel {...props} />

              <PlatformSettingsSection platformId={'claude_manager'} order={platformSettingsOrder.claude_manager}>
                <div className="group-title">
                  {t('settings.general.claudeSettingsTitle', 'Cài đặt Claude')}
                </div>
                <div className="settings-group">
                  <div className="settings-row"><PlatformLaunchPathField target="claude_cli" /></div>
                  {renderPlatformAutoRefreshRow({
                    title: t(
                      'settings.general.claudeAutoRefresh',
                      'Tự động làm mới hạn mức Claude',
                    ),
                    description: t(
                      'settings.general.claudeAutoRefreshDesc',
                      'Tự động làm mới bộ nhớ đệm hạn mức cho tài khoản Claude trong nền.',
                    ),
                    value: claudeAutoRefresh,
                    setValue: setClaudeAutoRefresh,
                    customMode: claudeAutoRefreshCustomMode,
                    setCustomMode: setClaudeAutoRefreshCustomMode,
                    isPreset: claudeAutoRefreshIsPreset,
                  })}
                  {renderCurrentAccountRefreshRow('claude')}
                  {renderAccountLevelRefreshConfig('claude')}
                  <div className="settings-row">
                    <div className="row-label">
                      <div className="row-title">
                        {t(
                          'settings.general.claudeQuotaDisplayRemaining',
                          'Claude hiển thị % còn lại',
                        )}
                      </div>
                      <div className="row-desc">
                        {t(
                          'settings.general.claudeQuotaDisplayRemainingDesc',
                          'Mặc định % đã dùng. Bật = % còn lại. Tự chuyển và cảnh báo vẫn theo đã dùng.',
                        )}
                      </div>
                    </div>
                    <div className="row-control">
                      <label className="switch">
                        <input
                          type="checkbox"
                          checked={claudeQuotaDisplayRemaining}
                          onChange={(e) => {
                            const enabled = e.target.checked;
                            setClaudeQuotaDisplayRemaining(enabled);
                            setClaudeQuotaDisplayRemainingEnabled(enabled);
                          }}
                        />
                        <span className="slider" />
                      </label>
                    </div>
                  </div>
                  <div className="settings-row settings-row--align-start">
                    <div className="row-label">
                      <div className="row-title">
                        {t('settings.general.claudeAppPath', 'Mục tiêu khởi chạy Claude Desktop')}
                      </div>
                      <div className="row-desc">
                        {t(
                          'settings.general.claudeAppPathDesc',
                          'Hồ sơ mặc định có thể dùng mục tiêu Microsoft Store; hồ sơ đa phiên bản cần Claude.exe thật.',
                        )}
                      </div>
                    </div>
                    <div className="row-control row-control--grow settings-claude-launch-control">
                      <div className="settings-claude-launch-row">
                        <input
                          type="text"
                          className="settings-input settings-input--path"
                          value={claudeAppPath}
                          placeholder={t(
                            'quickSettings.claude.appTargetPlaceholder',
                            'Đường dẫn Claude.exe hoặc shell:AppsFolder\\...',
                          )}
                          onChange={(e) => setClaudeAppPath(e.target.value)}
                        />
                        <button
                          className="btn btn-secondary"
                          onClick={() => handlePickAppPath('claude')}
                          disabled={isAppPathResetDetecting('claude')}
                        >
                          {t('settings.general.codexPathSelect', 'Chọn')}
                        </button>
                        <button
                          className="btn btn-secondary"
                          onClick={() => handleResetAppPath('claude')}
                          disabled={isAppPathResetDetecting('claude')}
                        >
                          <RefreshCw
                            size={16}
                            className={isAppPathResetDetecting('claude') ? 'spin' : undefined}
                          />
                          {isAppPathResetDetecting('claude')
                            ? t('common.loading', 'Đang tải...')
                            : getPathResetLabel()}
                        </button>
                      </div>
                      {claudeLaunchCandidates.length > 0 ? (
                        <div className="settings-claude-candidate-list">
                          {claudeLaunchCandidates.map((candidate) => (
                            <button
                              key={`${candidate.target_type}:${candidate.target}`}
                              type="button"
                              className={`settings-claude-candidate-item${
                                claudeAppPath.trim() === candidate.target ? ' selected' : ''
                              }`}
                              onClick={() => handleSelectClaudeLaunchCandidate(candidate)}
                            >
                              <div className="settings-claude-candidate-main">
                                <span>{candidate.label || 'Claude Desktop'}</span>
                                <span className="settings-claude-candidate-badge">
                                  {candidate.target_type === 'windows_app'
                                    ? t('appPath.missing.windowsApp', 'Microsoft Store')
                                    : 'EXE'}
                                </span>
                              </div>
                              <div className="settings-claude-candidate-target">
                                {candidate.target}
                              </div>
                              {!candidate.supports_multi_instance ? (
                                <div className="settings-claude-candidate-note">
                                  {t(
                                    'appPath.missing.defaultOnly',
                                    'Chỉ dành cho desktop mặc định; hãy chọn Claude.exe thật cho hồ sơ đa phiên bản.',
                                  )}
                                </div>
                              ) : null}
                            </button>
                          ))}
                        </div>
                      ) : null}
                    </div>
                  </div>
                  {renderPlatformQuotaAlertRows({
                    enabled: claudeQuotaAlertEnabled,
                    setEnabled: setClaudeQuotaAlertEnabled,
                    threshold: claudeQuotaAlertThreshold,
                    setThreshold: setClaudeQuotaAlertThreshold,
                    customMode: claudeQuotaAlertThresholdCustomMode,
                    setCustomMode: setClaudeQuotaAlertThresholdCustomMode,
                    isPreset: claudeQuotaAlertThresholdIsPreset,
                  })}
                </div>
              </PlatformSettingsSection>

            </div>

          </fieldset>
          </>
        );
}
