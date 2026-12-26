import { PlatformLaunchPathField } from '../components/PlatformLaunchPathField';
import { AntigravityDesktopSettingsFields } from '../components/antigravity/AntigravityDesktopSettings';
import { MenuBarLeftClickSetting } from '../components/MenuBarLeftClickSetting';
import { invoke } from '@tauri-apps/api/core';

import { AutoSwitchAccountScopeSelector } from '../components/AutoSwitchAccountScopeSelector';
import { UI_SCALE_OPTION_STRINGS as UI_SCALE_OPTIONS } from '../utils/uiScale';
import { setClaudeQuotaDisplayRemainingEnabled } from '../utils/claudeQuotaDisplayPreference';
import { SettingsAccountTransferSection } from '../components/SettingsAccountTransferSection';

import './settings/Settings.css';
import { AlertCircle, RefreshCw } from 'lucide-react';
import type { SettingsPageViewProps } from "./SettingsPageView";
import { StartupPageSetting } from "./settings/StartupPageSetting";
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


/** 渲染 SettingsPageView 的 activeTab === 'general' 业务面板。 */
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
    claudeShareCodeSessionsOnSwitch,
    setClaudeShareCodeSessionsOnSwitch,
    closeBehavior,
    defaultTerminal,
    externalNetworkEnabled,
    generalLoaded,
    generalLoadFailed,
    getResetLabelByTarget,
    handlePickAppPath,
    handleResetAppPath,
    handleSelectClaudeLaunchCandidate,
    hideDockIcon,
    isAppPathResetDetecting,
    isMacOS,
    loadGeneralConfig,
    loadUpdateSettings,
    menuBarQuotaEnabled,
    menuBarLeftClickOpensMainWindow,
    setMenuBarLeftClickOpensMainWindow,
    menuBarQuotaPlatform,
    menuBarQuotaPlatformOptions,
    normalizeNumberInput,
    openMenuBarQuotaModal,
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
    setExternalNetworkEnabled,
    setHideDockIcon,
    setShowTrayIcon,
    setMenuBarQuotaEnabled,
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
    setTrayIconStyle,
    setUiScale,
    setWebdavAllowedDomains,
    startupMinimized,
    startupPage,
    t,
    terminalOptions,
    theme,
    themeColor,
    tokenKeeperEnabled,
    trayIconStyle,
    showTrayIcon,
    uiScale,
    updateSettingsLoadFailed,
    webdavAllowedDomains,
  } = props;

  const { timeDisplayMode, setTimeDisplayMode } = useUiConfigStore();

  return (
          <>
          {(generalLoadFailed || updateSettingsLoadFailed) && (
            <div className="settings-load-error" role="alert">
              <AlertCircle size={16} />
              <span>{t('common.failed')}</span>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => {
                  if (generalLoadFailed) void loadGeneralConfig();
                  if (updateSettingsLoadFailed) void loadUpdateSettings();
                }}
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
            <div className="group-title">{t('settings.general.commonTitle', '通用')}</div>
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
                    {t('settings.general.reducedMotion', '减少动画')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.reducedMotionDesc',
                      '降低页面淡入、弹层过渡、阴影、模糊和平滑滚动，仅保留必要加载反馈'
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
                  <div className="row-title">{t('settings.general.defaultTerminal', '默认终端')}</div>
                  <div className="row-desc">{t('settings.general.defaultTerminalDesc', 'CLI 打开时使用的终端')}</div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={defaultTerminal}
                    options={terminalOptions.map((option) => ({
                      value: option.value,
                      label: option.label,
                    }))}
                    onChange={setDefaultTerminal}
                    ariaLabel={t('settings.general.defaultTerminal', '默认终端')}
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
                    {t('settings.general.startupMinimized', '启动后自动最小化')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.startupMinimizedDesc',
                      '应用启动完成后自动最小化主窗口，可从 Dock、任务栏或托盘恢复'
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={startupMinimized ? 'true' : 'false'}
                    options={[
                      { value: 'false', label: t('common.disable', '停用') },
                      { value: 'true', label: t('common.enable', '启用') },
                    ]}
                    onChange={(nextValue) => setStartupMinimized(nextValue === 'true')}
                    ariaLabel={t('settings.general.startupMinimized', '启动后自动最小化')}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.rememberMainWindowState', '记住主窗口位置和大小')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.rememberMainWindowStateDesc',
                      '重启或从托盘重新打开时恢复主窗口位置和大小；默认关闭'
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
                  <div className="row-title">{t('settings.general.timeDisplayMode', '时间显示')}</div>
                  <div className="row-desc">{t('settings.general.timeDisplayModeDesc', '账号卡片与列表中的时间区域显示内容（默认切换时间）')}</div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={timeDisplayMode}
                    options={[
                      { value: 'switch', label: t('accounts.lastSwitchTime', '切换时间') },
                      { value: 'refresh', label: t('accounts.refreshTime', '刷新时间') },
                    ]}
                    onChange={(nextValue) => setTimeDisplayMode(nextValue as 'switch' | 'refresh')}
                    ariaLabel={t('settings.general.timeDisplayMode', '时间显示')}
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

              {isMacOS && (
                <>
                  <div className="settings-row">
                    <div className="row-label">
                      <div className="row-title">
                        {t('settings.general.hideDockIcon', '是否隐藏Dock图标（仅 macOS）')}
                      </div>
                      <div className="row-desc">
                        {t(
                          'settings.general.hideDockIconDesc',
                          '独立控制程序坞图标显示状态，不受窗口最小化行为影响'
                        )}
                      </div>
                    </div>
                    <div className="row-control">
                      <SettingsDropdown
                        value={hideDockIcon ? 'true' : 'false'}
                        options={[
                          { value: 'false', label: t('settings.general.hideDockIconOff', '否（显示Dock图标）') },
                          { value: 'true', label: t('settings.general.hideDockIconOn', '是（隐藏Dock图标）') },
                        ]}
                        onChange={(nextValue) => setHideDockIcon(nextValue === 'true')}
                        ariaLabel={t('settings.general.hideDockIcon', '是否隐藏Dock图标（仅 macOS）')}
                      />
                    </div>
                  </div>

                  <div className="settings-row">
                    <div className="row-label">
                      <div className="row-title">
                        {t('settings.general.trayIconStyle', '菜单栏图标样式（仅 macOS）')}
                      </div>
                      <div className="row-desc">
                        {t(
                          'settings.general.trayIconStyleDesc',
                          '选择系统单色图标或原彩色 App 图标'
                        )}
                      </div>
                    </div>
                    <div className="row-control">
                      <SettingsDropdown
                        value={trayIconStyle}
                        disabled={!showTrayIcon}
                        options={[
                          { value: 'template', label: t('settings.general.trayIconStyleTemplate', '单色图标') },
                          { value: 'color', label: t('settings.general.trayIconStyleColor', '彩色图标') },
                        ]}
                        onChange={(nextValue) =>
                          setTrayIconStyle(nextValue === 'color' ? 'color' : 'template')
                        }
                        ariaLabel={t('settings.general.trayIconStyle', '菜单栏图标样式（仅 macOS）')}
                      />
                    </div>
                  </div>

                  <MenuBarLeftClickSetting
                    opensMainWindow={menuBarLeftClickOpensMainWindow}
                    disabled={!showTrayIcon}
                    onChange={setMenuBarLeftClickOpensMainWindow}
                  />

                  <div className="settings-row">
                    <div className="row-label">
                      <div className="row-title">
                        {t('settings.general.menuBarQuota', '菜单栏显示实时额度')}
                      </div>
                      <div className="row-desc">
                        {showTrayIcon && menuBarQuotaEnabled
                          ? t(
                              'settings.general.menuBarQuotaEnabledDesc',
                              '已启用 · {{platform}} · 显示该平台当前账号的可用额度',
                              {
                                platform:
                                  menuBarQuotaPlatformOptions.find(
                                    (option) => option.value === menuBarQuotaPlatform
                                  )?.label ?? menuBarQuotaPlatform,
                              }
                            )
                          : t(
                              'settings.general.menuBarQuotaDesc',
                              '启用后在菜单栏图标旁显示所选平台当前账号的剩余额度；平台等专属选项在弹框中配置'
                            )}
                      </div>
                    </div>
                    <div className="row-control">
                      <SettingsDropdown
                        value={showTrayIcon && menuBarQuotaEnabled ? 'true' : 'false'}
                        disabled={!showTrayIcon}
                        options={[
                          { value: 'false', label: t('common.disable', '停用') },
                          { value: 'true', label: t('common.enable', '启用') },
                        ]}
                        onChange={(nextValue) => {
                          if (nextValue === 'true') {
                            openMenuBarQuotaModal(menuBarQuotaEnabled ? 'edit' : 'enable');
                            return;
                          }
                          setMenuBarQuotaEnabled(false);
                        }}
                        ariaLabel={t('settings.general.menuBarQuota', '菜单栏显示实时额度')}
                      />
                      {showTrayIcon && menuBarQuotaEnabled ? (
                        <button
                          type="button"
                          className="btn btn-secondary"
                          onClick={() => openMenuBarQuotaModal('edit')}
                        >
                          {t('settings.general.menuBarQuotaConfigure', '配置')}
                        </button>
                      ) : null}
                    </div>
                  </div>
                </>
              )}

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">{t('settings.general.appAutoLaunch')}</div>
                  <div className="row-desc">{t('settings.general.appAutoLaunchDesc')}</div>
                </div>
                <div className="row-control">
                  <SettingsDropdown
                    value={appAutoLaunchEnabled ? 'true' : 'false'}
                    options={[
                      { value: 'false', label: t('common.disable', '停用') },
                      { value: 'true', label: t('common.enable', '启用') },
                    ]}
                    onChange={(nextValue) => setAppAutoLaunchEnabled(nextValue === 'true')}
                    ariaLabel={t('settings.general.appAutoLaunch')}
                  />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.tokenKeeper', '后台授权保活')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.tokenKeeperDesc',
                      '仅在授权快过期时分批刷新账号 Token，降低大量账号场景下的后台请求压力。',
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
                    {t('settings.general.autoImportFromLocal', '本机账号自动导入')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.autoImportFromLocalDesc',
                      '开启后会立即扫描本机客户端登录状态并导入当前账号；之后当官方客户端更换登录时自动导入。首次可能弹出系统钥匙串授权，请选择「始终允许」。',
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
                          // 作废进行中的扫描结果，避免关了之后又刷回完成文案
                          autoImportScanSeqRef.current += 1;
                          setAutoImportScanBusy(false);
                          setAutoImportScanStatus(
                            autoImportScanBusy
                              ? t(
                                  'settings.general.autoImportFromLocalScanCancelled',
                                  '已关闭，后台扫描将忽略结果',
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
                            '正在扫描本机账号，可随时关闭…',
                          ),
                        );
                        void (async () => {
                          try {
                            // 等 patch 自动保存生效后再扫（debounce 300ms）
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
                                    '扫描完成：发现 {{scanned}} 个本机登录，已导入 {{imported}} 个',
                                }),
                              );
                            } else if (result.failed > 0) {
                              setAutoImportScanStatus(
                                t(
                                  'settings.general.autoImportFromLocalScanPartial',
                                  '扫描完成：未成功导入，部分平台失败，可到账号页手动导入',
                                ),
                              );
                            } else {
                              setAutoImportScanStatus(
                                t(
                                  'settings.general.autoImportFromLocalScanEmpty',
                                  '扫描完成：未发现可导入的本机登录',
                                ),
                              );
                            }
                          } catch (err) {
                            if (autoImportScanSeqRef.current !== scanSeq) {
                              return;
                            }
                            console.error('本机账号自动导入扫描失败:', err);
                            setAutoImportScanStatus(
                              t('settings.general.autoImportFromLocalScanFailed', {
                                error: String(err),
                                defaultValue: '扫描失败：{{error}}',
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

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.themeColor', '主题色套件')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.themeColorDesc',
                      '在浅色/深色之上叠加配色包（Nord、Tokyo Night 等）'
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <ThemeColorSetting value={themeColor} onChange={setThemeColor} />
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.externalNetwork', '允许外连')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.externalNetworkDesc',
                      '关闭后阻断 WebDAV 同步与 OpenRouter 用量刷新（不影响应用更新等其他网络）'
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <label className="switch">
                    <input
                      type="checkbox"
                      checked={externalNetworkEnabled}
                      onChange={(e) => setExternalNetworkEnabled(e.target.checked)}
                    />
                    <span className="slider"></span>
                  </label>
                </div>
              </div>

              <div className="settings-row">
                <div className="row-label">
                  <div className="row-title">
                    {t('settings.general.webdavAllowedDomains', 'WebDAV 域名白名单')}
                  </div>
                  <div className="row-desc">
                    {t(
                      'settings.general.webdavAllowedDomainsDesc',
                      '逗号分隔；留空不限制。非空时同步 URL 主机必须匹配'
                    )}
                  </div>
                </div>
                <div className="row-control">
                  <input
                    className="settings-input"
                    value={webdavAllowedDomains}
                    onChange={(e) => setWebdavAllowedDomains(e.target.value)}
                    placeholder="example.com, dav.example.org"
                  />
                </div>
              </div>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column' }}>
              <PlatformSettingsSection platformId={'antigravity'} order={platformSettingsOrder.antigravity}>
                <div className="group-title">{t('settings.general.antigravitySettingsTitle', 'Antigravity IDE 设置')}</div>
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
                          placeholder={t('quickSettings.inputMinutes', '输入分钟数')}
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
                      '切换时启动 Antigravity',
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
                        '无感双通道切号（不重启）'
                      )}
                    </div>
                    <div className="row-desc">
                      {t(
                        'settings.general.antigravityDualSwitchNoRestartDesc',
                        '切号时同时执行本地落盘与扩展无感切号，不再自动重启 Antigravity IDE。'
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
                  <div className="row-title">{t('quickSettings.autoSwitch.enable', '自动切号')}</div>
                  <div className="row-desc">{t('quickSettings.autoSwitch.hint', '命中监控的模型分组阈值时会自动切号；启用 Credits 监控后，剩余 Credits 低于阈值时也会触发。')}</div>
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
                    <div className="row-title">{t('quickSettings.autoSwitch.threshold', '切号阈值')}</div>
                    <div className="row-desc">{t('quickSettings.autoSwitch.thresholdDesc', '任意模型配额低于此百分比时触发自动切号')}</div>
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
                          placeholder={t('quickSettings.inputPercent', '输入百分比')}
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
                      {t('quickSettings.autoSwitch.creditsEnable', '监控 Credits')}
                    </div>
                    <div className="row-desc">
                      {t('quickSettings.autoSwitch.creditsThresholdDesc', '剩余 Credits 小于等于此值时也会触发自动切号')}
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
                      {t('quickSettings.autoSwitch.creditsThreshold', 'Credits 阈值')}
                    </div>
                    <div className="row-desc">
                      {t('quickSettings.autoSwitch.creditsThresholdDesc', '剩余 Credits 小于等于此值时也会触发自动切号')}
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
                          placeholder={t('quickSettings.inputCredits', '输入 Credits')}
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
                  <div className="row-title">{t('quickSettings.quotaAlert.enable', '超额预警')}</div>
                  <div className="row-desc">{t('quickSettings.quotaAlert.hint', '当当前账号任意模型配额低于阈值时，发送原生通知并在页面提示快捷切号。')}</div>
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
                    <div className="row-title">{t('quickSettings.quotaAlert.threshold', '预警阈值')}</div>
                    <div className="row-desc">{t('quickSettings.quotaAlert.thresholdDesc', '任意模型配额低于此百分比时触发预警')}</div>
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
                          placeholder={t('quickSettings.inputPercent', '输入百分比')}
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
                  {t('settings.general.claudeSettingsTitle', 'Claude 设置')}
                </div>
                <div className="settings-group">
                  <div className="settings-row"><PlatformLaunchPathField target="claude_cli" /></div>
                  {renderPlatformAutoRefreshRow({
                    title: t(
                      'settings.general.claudeAutoRefresh',
                      'Claude 自动刷新配额',
                    ),
                    description: t(
                      'settings.general.claudeAutoRefreshDesc',
                      '后台自动更新 Claude 账号配额缓存',
                    ),
                    value: claudeAutoRefresh,
                    setValue: setClaudeAutoRefresh,
                    customMode: claudeAutoRefreshCustomMode,
                    setCustomMode: setClaudeAutoRefreshCustomMode,
                    isPreset: claudeAutoRefreshIsPreset,
                  })}
                  {renderCurrentAccountRefreshRow('claude')}
                  {renderAccountLevelRefreshConfig('claude')}
                  {isMacOS && (
                    <div className="settings-row">
                      <div className="row-label">
                        <div className="row-title">{t('settings.general.claudeShareCodeSessionsOnSwitch')}</div>
                        <div className="row-desc">{t('settings.general.claudeShareCodeSessionsOnSwitchDesc')}</div>
                      </div>
                      <div className="row-control">
                        <label className="switch">
                          <input
                            type="checkbox"
                            aria-label={t('settings.general.claudeShareCodeSessionsOnSwitch')}
                            checked={claudeShareCodeSessionsOnSwitch}
                            onChange={(event) => setClaudeShareCodeSessionsOnSwitch(event.target.checked)}
                          />
                          <span className="slider" />
                        </label>
                      </div>
                    </div>
                  )}
                  <div className="settings-row">
                    <div className="row-label">
                      <div className="row-title">
                        {t(
                          'settings.general.claudeQuotaDisplayRemaining',
                          'Claude 额度显示剩余%',
                        )}
                      </div>
                      <div className="row-desc">
                        {t(
                          'settings.general.claudeQuotaDisplayRemainingDesc',
                          '默认显示已用百分比；开启后改为显示剩余百分比。自动切号与预警仍按已用比例计算。',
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
                        {t('settings.general.claudeAppPath', 'Claude Desktop 启动目标')}
                      </div>
                      <div className="row-desc">
                        {t(
                          'settings.general.claudeAppPathDesc',
                          '默认实例可使用 Microsoft Store 应用目标；应用多开请选择真实 Claude.exe。',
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
                            'Claude.exe 路径或 shell:AppsFolder\\...',
                          )}
                          onChange={(e) => setClaudeAppPath(e.target.value)}
                        />
                        <button
                          className="btn btn-secondary"
                          onClick={() => handlePickAppPath('claude')}
                          disabled={isAppPathResetDetecting('claude')}
                        >
                          {t('settings.general.codexPathSelect', '选择')}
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
                            ? t('common.loading', '加载中...')
                            : getResetLabelByTarget('claude')}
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
                                    '仅适用于默认桌面端；应用多开请选择真实 Claude.exe',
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
