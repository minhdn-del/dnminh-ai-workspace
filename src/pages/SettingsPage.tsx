import { readAntigravityDesktopSettings, type AntigravityDesktopSettings } from '../components/antigravity/AntigravityDesktopSettings';
import { resolveCodexAccountDisplayName } from "../utils/codexAccountDisplayName";
import { ALL_CODEX_AUTO_REFRESH_PLAN_KEYS, sanitizeCodexAutoRefreshPlanKeys } from '../utils/codexAutoRefreshPlanScope';
import { useState, useEffect, useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { openUrl } from '@tauri-apps/plugin-opener';
import { open } from '@tauri-apps/plugin-dialog';
import { invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { changeLanguage, getCurrentLanguage, normalizeLanguage } from '../i18n';
import * as accountService from '../services/accountService';
import * as codexService from '../services/codexService';
import { getAccountGroups, type AccountGroup } from '../services/accountGroupService';
import {
  getCodexAccountGroups,
  type CodexAccountGroup,
} from '../services/codexAccountGroupService';
import { usePlatformRuntimeSupport } from '../hooks/usePlatformRuntimeSupport';
import { usePlatformLayoutStore } from '../stores/usePlatformLayoutStore';
import { useSideNavLayoutStore } from '../stores/useSideNavLayoutStore';
import {
  type AutoSwitchAccountScopeMode,
  type AutoSwitchScopeAccount,
} from '../components/AutoSwitchAccountScopeSelector';
import {
  SettingsDropdown,
  SettingsRefreshPresetDropdown,
  SettingsThresholdPresetDropdown,
} from './settings/SettingsPresetDropdowns';
import {
  buildAccountTierCounts,
  buildAccountTierFilterOptions,
} from '../utils/accountFilters';
import {
  getUpdaterReleaseHighlightLines,
} from '../utils/updaterReleaseNotes';
import { applyReducedMotion } from '../utils/reducedMotion';
import {
  setClaudeQuotaDisplayRemainingEnabled,
} from '../utils/claudeQuotaDisplayPreference';
import { getAntigravityTierBadge, getSubscriptionTier } from '../utils/account';
import { CodexAccountPlanBadge } from '../components/codex/CodexAccountPlanBadge';
import type { Account } from '../types/account';
import type { CodexAccount, CodexAutomaticSessionRepair } from '../types/codex';
import {
  FEATURE_UNLOCK_CHANGED_EVENT,
  type FeatureUnlockChangedDetail,
  isAntigravitySeamlessSwitchFeatureUnlocked,
  persistAntigravitySeamlessSwitchFeatureUnlocked,
} from '../utils/featureUnlocks';
import {
  buildDefaultCurrentAccountRefreshMinutesMap,
  CURRENT_ACCOUNT_REFRESH_PLATFORMS,
  type CurrentAccountRefreshMinutesMap,
  type CurrentAccountRefreshPlatform,
  CURRENT_ACCOUNT_REFRESH_PREFERENCES_CHANGED_EVENT,
  loadCurrentAccountRefreshMinutesMap,
  saveCurrentAccountRefreshMinutesMap,
  loadAccountRefreshOverrides,
  setAccountRefreshMinutes,
  removeAccountRefreshOverride,
  type AccountRefreshOverrides,
} from '../utils/currentAccountRefresh';
import { useClaudeAccountStore } from '../stores/useClaudeAccountStore';
import { getClaudeAccountDisplayEmail } from '../types/claude';
import { ALL_PLATFORM_IDS, PlatformId } from '../types/platform';
import { useEscClose } from '../hooks/useEscClose';
import './settings/Settings.css';
import { SettingsPageView } from "./SettingsPageView";




/** 网络配置类型 */
interface NetworkConfig {
  ws_enabled: boolean;
  ws_port: number;
  actual_port: number | null;
  default_port: number;
  global_proxy_enabled: boolean;
  global_proxy_url: string;
  global_proxy_no_proxy: string;
}

/** 通用配置类型 */
interface GeneralConfig extends AntigravityDesktopSettings {
  language: string;
  default_terminal: string;
  theme: string;
  theme_color?: string;
  external_network_enabled?: boolean;
  webdav_allowed_domains?: string;
  reduced_motion_enabled: boolean;
  ui_scale: number;
  auto_refresh_minutes: number;
  codex_auto_refresh_minutes: number;
  codex_auto_refresh_plan_types?: string[];
  claude_auto_refresh_minutes: number;
  codex_sync_wsl: boolean;
  codex_app_ui_injection_enabled?: boolean;
  codex_oauth_app_version?: string;
  codex_wsl_config_dir: string;
  close_behavior: 'ask' | 'minimize' | 'quit';
  minimize_behavior?: 'dock_and_tray' | 'tray_only';
  hide_dock_icon?: boolean;
  show_tray_icon?: boolean;
  tray_icon_style?: 'template' | 'color';
  menu_bar_left_click_opens_main_window?: boolean;
  menu_bar_quota_enabled?: boolean;
  menu_bar_quota_layout?: 'horizontal' | 'stacked';
  menu_bar_show_account_prefix?: boolean;
  menu_bar_quota_platform?: MenuBarQuotaPlatform;
  menu_bar_antigravity_metric?: string;
  startup_minimized?: boolean;
  remember_main_window_state?: boolean;
  /** `last` = restore previous page; otherwise a page id like `dashboard` / `codex` */
  startup_page?: string;
  app_auto_launch_enabled?: boolean;
  token_keeper_enabled?: boolean;
  auto_import_from_local_enabled?: boolean;
  opencode_app_path: string;
  antigravity_app_path: string;
  antigravity_legacy_app_path: string;
  codex_app_path: string;
  claude_app_path: string;
  claude_app_scan_roots: string;
  claude_share_code_sessions_on_switch: boolean;
  codex_specified_app_path: string;
  vscode_app_path: string;
  opencode_sync_on_switch: boolean;
  opencode_auth_overwrite_on_switch: boolean;
  openclaw_auth_overwrite_on_switch: boolean;
  hermes_auth_overwrite_on_switch?: boolean;
  codex_launch_on_switch: boolean;
  codex_cli_auto_refresh_on_switch?: boolean;
  codex_automatic_session_repair?: CodexAutomaticSessionRepair;
  codex_auto_restore_takeover_on_launch?: boolean;
  antigravity_launch_on_switch: boolean;
  codex_restart_specified_app_on_switch: boolean;
  codex_local_access_entry_visible: boolean;
  codex_hide_relay_quota?: boolean;
  antigravity_dual_switch_no_restart_enabled: boolean;
  auto_switch_enabled: boolean;
  auto_switch_threshold: number;
  auto_switch_window_thresholds_enabled?: boolean;
  auto_switch_five_hour_threshold?: number;
  auto_switch_weekly_threshold?: number;
  auto_switch_credits_enabled?: boolean;
  auto_switch_credits_threshold?: number;
  auto_switch_account_scope_mode?: string;
  auto_switch_selected_account_ids?: string[];
  codex_auto_switch_enabled?: boolean;
  codex_auto_switch_primary_threshold?: number;
  codex_auto_switch_secondary_threshold?: number;
  codex_auto_switch_account_scope_mode?: string;
  codex_auto_switch_selected_account_ids?: string[];
  quota_alert_enabled: boolean;
  quota_alert_threshold: number;
  codex_quota_alert_enabled: boolean;
  codex_quota_alert_threshold?: number;
  codex_quota_alert_primary_threshold?: number;
  codex_quota_alert_secondary_threshold?: number;
  claude_quota_alert_enabled: boolean;
  claude_quota_alert_threshold: number;
  claude_quota_display_remaining?: boolean;
}

type AppPathTarget =
  | 'antigravity'
  | 'antigravity_legacy'
  | 'codex'
  | 'claude'
  | 'vscode'
  | 'opencode';

type ClaudeDesktopLaunchCandidate = {
  target_type: string;
  label: string;
  target: string;
  source: string;
  supports_multi_instance: boolean;
};
type AppLaunchCandidate = ClaudeDesktopLaunchCandidate;
const REFRESH_PRESET_VALUES = ['-1', '2', '5', '10', '15'];
const CURRENT_ACCOUNT_REFRESH_PRESET_VALUES = ['1', '2', '5', '10', '15'];
const THRESHOLD_PRESET_VALUES = ['0', '20', '40', '60'];
const CREDITS_THRESHOLD_PRESET_VALUES = ['0', '5', '10', '20'];
const ANTIGRAVITY_SEAMLESS_SWITCH_UNLOCK_REQUIRED_TAPS = 10;
const UNLOCK_FIREWORKS_VISIBLE_MS = 6000;
const AUTO_SWITCH_SCOPE_ALL_ACCOUNTS: AutoSwitchAccountScopeMode = 'all_accounts';
const AUTO_SWITCH_SCOPE_SELECTED_ACCOUNTS: AutoSwitchAccountScopeMode = 'selected_accounts';
const SETTINGS_PAGE_CONFIG_UPDATE_SOURCE_PREFIX = 'settings-page';
export type MenuBarQuotaPlatform = PlatformId | "claude_cli";

const FALLBACK_PLATFORM_SETTINGS_ORDER: Record<PlatformId, number> = {
  antigravity: 0,
  antigravity_ide: 1,
  codex: 2,
  codex_api_service: 3,
  claude_manager: 4,
};
type ConfigUpdatedEventDetail = {
  source?: string;
};
type UpdateCheckSource = 'auto' | 'manual';
type UpdateCheckFinishedDetail = {
  source: UpdateCheckSource;
  status: 'has_update' | 'up_to_date' | 'failed';
  currentVersion?: string;
  latestVersion?: string;
  error?: string;
};

type ReleaseHistorySectionKey = 'highlights' | 'added' | 'changed' | 'fixed' | 'removed';

interface ReleaseHistoryItem {
  version: string;
  date: string;
  highlights?: string[];
  added: string[];
  changed: string[];
  fixed: string[];
  removed: string[];
}

const createRandomId = () => {
  const bytes = new Uint8Array(12);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
};

const normalizeAutoSwitchAccountScopeMode = (
  value?: string | null,
): AutoSwitchAccountScopeMode =>
  value === AUTO_SWITCH_SCOPE_SELECTED_ACCOUNTS
    ? AUTO_SWITCH_SCOPE_SELECTED_ACCOUNTS
    : AUTO_SWITCH_SCOPE_ALL_ACCOUNTS;

const toCurrentAccountRefreshMinutesStringMap = (
  map: CurrentAccountRefreshMinutesMap,
): Record<CurrentAccountRefreshPlatform, string> => {
  return CURRENT_ACCOUNT_REFRESH_PLATFORMS.reduce((result, platform) => {
    result[platform] = String(map[platform]);
    return result;
  }, {} as Record<CurrentAccountRefreshPlatform, string>);
};

const buildDefaultCurrentAccountRefreshCustomModeMap = (): Record<
  CurrentAccountRefreshPlatform,
  boolean
> => {
  return CURRENT_ACCOUNT_REFRESH_PLATFORMS.reduce((result, platform) => {
    result[platform] = false;
    return result;
  }, {} as Record<CurrentAccountRefreshPlatform, boolean>);
};

const dispatchSettingsConfigUpdated = (source: string) => {
  window.dispatchEvent(
    new CustomEvent<ConfigUpdatedEventDetail>('config-updated', {
      detail: { source },
    }),
  );
};

const areGeneralConfigPayloadValuesEqual = (left: unknown, right: unknown): boolean => {
  if (Object.is(left, right)) return true;
  if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) {
    return false;
  }
  return left.every((value, index) => Object.is(value, right[index]));
};

export function useSettingsPageController() {
  const { t } = useTranslation();
  const configUpdateSource = useMemo(
    () => `${SETTINGS_PAGE_CONFIG_UPDATE_SOURCE_PREFIX}:${createRandomId()}`,
    [],
  );
  const isMacOS = usePlatformRuntimeSupport('macos-only');
  const isWindows = usePlatformRuntimeSupport('windows-only');
  const isLinux = usePlatformRuntimeSupport('linux-only');
  const sideNavLayoutMode = useSideNavLayoutStore((state) => state.mode);
  const setSideNavLayoutMode = useSideNavLayoutStore((state) => state.setMode);
  const [activeTab, setActiveTab] = useState<'general' | 'network' | 'data' | 'about'>('general');
  const [availableTerminals, setAvailableTerminals] = useState<string[]>(['system']);

  useEffect(() => {
    invoke<string[]>('get_available_terminals')
      .then(setAvailableTerminals)
      .catch(err => console.error('获取可用终端失败:', err));
  }, []);

  const terminalOptions = useMemo(() => {
    const common = [{
      value: 'system',
      label: isWindows
        ? t(
            'settings.general.terminalSystemWindowsCompatibility',
            '系统兼容（PowerShell）',
          )
        : t('settings.general.terminalSystem', '系统默认'),
    }];
    const allOptions = isMacOS ? [
      { value: 'Terminal', label: 'Terminal.app' },
      { value: 'iTerm2', label: 'iTerm2' },
      { value: 'Warp', label: 'Warp' },
      { value: 'Ghostty', label: 'Ghostty' },
      { value: 'WezTerm', label: 'WezTerm' },
      { value: 'Kitty', label: 'Kitty' },
      { value: 'Alacritty', label: 'Alacritty' },
    ] : isWindows ? [
      { value: 'cmd', label: 'Command Prompt (cmd)' },
      { value: 'PowerShell', label: 'PowerShell' },
      { value: 'pwsh', label: 'PowerShell Core (pwsh)' },
      { value: 'wt', label: 'Windows Terminal (wt)' },
    ] : isLinux ? [
      { value: 'x-terminal-emulator', label: 'x-terminal-emulator' },
      { value: 'gnome-terminal', label: 'gnome-terminal' },
      { value: 'konsole', label: 'konsole' },
      { value: 'xfce4-terminal', label: 'xfce4-terminal' },
      { value: 'xterm', label: 'xterm' },
      { value: 'alacritty', label: 'Alacritty' },
      { value: 'kitty', label: 'Kitty' },
    ] : [];

    return [
      ...common,
      ...allOptions.filter(opt => availableTerminals.includes(opt.value))
    ];
  }, [isMacOS, isWindows, isLinux, availableTerminals, t]);

  const orderedPlatformIds = usePlatformLayoutStore((state) => state.orderedPlatformIds);
  const platformSettingsOrder = useMemo<Record<PlatformId, number>>(() => {
    const next: Record<PlatformId, number> = { ...FALLBACK_PLATFORM_SETTINGS_ORDER };
    let order = 0;
    for (const id of orderedPlatformIds) {
      if (!ALL_PLATFORM_IDS.includes(id)) continue;
      next[id] = order;
      order += 1;
    }
    return next;
  }, [orderedPlatformIds]);

  const languageOptions = [{ value: 'vi', label: 'Tiếng Việt' }];

  const menuBarQuotaPlatformOptions: Array<{ value: MenuBarQuotaPlatform; label: string }> = [
    { value: 'codex', label: 'Codex' },
    { value: 'claude_manager', label: t('claude.subPlatform.desktop') },
    { value: 'claude_cli', label: t('claude.subPlatform.cli') },
    { value: 'antigravity', label: 'Antigravity' },
  ];
  
  // General Settings States
  const [language, setLanguage] = useState(getCurrentLanguage());
  const [defaultTerminal, setDefaultTerminal] = useState('system');
  const [theme, setTheme] = useState('system');
  const [themeColor, setThemeColor] = useState('default');
  const [externalNetworkEnabled, setExternalNetworkEnabled] = useState(true);
  const [webdavAllowedDomains, setWebdavAllowedDomains] = useState('');
  const [reducedMotionEnabled, setReducedMotionEnabled] = useState(false);
  const [uiScale, setUiScale] = useState('1');
  const [autoRefresh, setAutoRefresh] = useState('5');
  const [codexAutoRefresh, setCodexAutoRefresh] = useState('10');
  const [codexAutoRefreshPlanTypes, setCodexAutoRefreshPlanTypes] = useState<string[]>([...ALL_CODEX_AUTO_REFRESH_PLAN_KEYS]);
  const [claudeAutoRefresh, setClaudeAutoRefresh] = useState('10');
  const [codexSyncWsl, setCodexSyncWsl] = useState(false);
  const [codexAppUiInjectionEnabled, setCodexAppUiInjectionEnabled] = useState(true);
  const [codexWslConfigDir, setCodexWslConfigDir] = useState('');
  const [closeBehavior, setCloseBehavior] = useState<'ask' | 'minimize' | 'quit'>('ask');
  const [minimizeBehavior, setMinimizeBehavior] = useState<'dock_and_tray' | 'tray_only'>('dock_and_tray');
  const [hideDockIcon, setHideDockIcon] = useState(false);
  const [showTrayIcon, setShowTrayIcon] = useState(true);
  const [trayIconStyle, setTrayIconStyle] = useState<'template' | 'color'>('template');
  const [menuBarQuotaEnabled, setMenuBarQuotaEnabled] = useState(false);
  const [menuBarQuotaLayout, setMenuBarQuotaLayout] = useState<'horizontal' | 'stacked'>('horizontal');
  const [menuBarQuotaDraftLayout, setMenuBarQuotaDraftLayout] = useState<'horizontal' | 'stacked'>('horizontal');
  const [menuBarLeftClickOpensMainWindow, setMenuBarLeftClickOpensMainWindow] = useState(false);
  const [menuBarShowAccountPrefix, setMenuBarShowAccountPrefix] = useState(true);
  const [menuBarQuotaPlatform, setMenuBarQuotaPlatform] = useState<MenuBarQuotaPlatform>('codex');
  const [menuBarAntigravityMetric, setMenuBarAntigravityMetric] = useState('');
  const [menuBarAntigravityMetricDraft, setMenuBarAntigravityMetricDraft] = useState('');
  const [menuBarQuotaModalOpen, setMenuBarQuotaModalOpen] = useState(false);
  const [menuBarQuotaModalMode, setMenuBarQuotaModalMode] = useState<'enable' | 'edit'>('enable');
  const [menuBarQuotaDraftPlatform, setMenuBarQuotaDraftPlatform] =
    useState<MenuBarQuotaPlatform>('codex');
  const [menuBarQuotaDraftShowPrefix, setMenuBarQuotaDraftShowPrefix] = useState(true);
  const [startupMinimized, setStartupMinimized] = useState(false);
  const [rememberMainWindowState, setRememberMainWindowState] = useState(false);
  const [startupPage, setStartupPage] = useState('last');
  const [appAutoLaunchEnabled, setAppAutoLaunchEnabled] = useState(false);
  const [tokenKeeperEnabled, setTokenKeeperEnabled] = useState(true);
  const [autoImportFromLocalEnabled, setAutoImportFromLocalEnabled] = useState(false);
  const [autoImportScanStatus, setAutoImportScanStatus] = useState('');
  const [autoImportScanBusy, setAutoImportScanBusy] = useState(false);
  const autoImportScanSeqRef = useRef(0);
  const [opencodeAppPath, setOpencodeAppPath] = useState('');
  const [antigravityAppPath, setAntigravityAppPath] = useState('');
  const [antigravityLegacyAppPath, setAntigravityLegacyAppPath] = useState('');
  const [codexAppPath, setCodexAppPath] = useState('');
  const [codexOAuthAppVersion, setCodexOAuthAppVersion] = useState('');
  const [codexLaunchCandidates, setCodexLaunchCandidates] = useState<AppLaunchCandidate[]>([]);
  const [codexAppScanError, setCodexAppScanError] = useState('');
  const [claudeAppPath, setClaudeAppPath] = useState('');
  const [claudeAppScanRoots, setClaudeAppScanRoots] = useState('');
  const [claudeShareCodeSessionsOnSwitch, setClaudeShareCodeSessionsOnSwitch] = useState(false);
  const [codexSpecifiedAppPath, setCodexSpecifiedAppPath] = useState('');
  const [vscodeAppPath, setVscodeAppPath] = useState('');
  const [currentAccountRefreshMinutes, setCurrentAccountRefreshMinutes] = useState<
    Record<CurrentAccountRefreshPlatform, string>
  >(() =>
    toCurrentAccountRefreshMinutesStringMap(buildDefaultCurrentAccountRefreshMinutesMap()),
  );
  const [currentAccountRefreshCustomMode, setCurrentAccountRefreshCustomMode] = useState<
    Record<CurrentAccountRefreshPlatform, boolean>
  >(() => buildDefaultCurrentAccountRefreshCustomModeMap());
  const [accountOverrides, setAccountOverrides] = useState<AccountRefreshOverrides>(
    loadAccountRefreshOverrides,
  );
  const [accountLevelRefreshCustomMode, setAccountLevelRefreshCustomMode] = useState<
    Record<string, boolean>
  >({});
  const [appPathResetDetectingTargets, setAppPathResetDetectingTargets] = useState<Set<AppPathTarget>>(new Set());
  const [claudeLaunchCandidates, setClaudeLaunchCandidates] = useState<ClaudeDesktopLaunchCandidate[]>([]);
  const [opencodeSyncOnSwitch, setOpencodeSyncOnSwitch] = useState(false);
  const [opencodeAuthOverwriteOnSwitch, setOpencodeAuthOverwriteOnSwitch] = useState(false);
  const [openclawAuthOverwriteOnSwitch, setOpenclawAuthOverwriteOnSwitch] = useState(false);
  const [hermesAuthOverwriteOnSwitch, setHermesAuthOverwriteOnSwitch] = useState(false);
  const [codexLaunchOnSwitch, setCodexLaunchOnSwitch] = useState(true);
  const [codexCliAutoRefreshOnSwitch, setCodexCliAutoRefreshOnSwitch] = useState(false);
  const [codexAutomaticSessionRepair, setCodexAutomaticSessionRepair] = useState<CodexAutomaticSessionRepair>('quick');
  const [codexAutoRestoreTakeoverOnLaunch, setCodexAutoRestoreTakeoverOnLaunch] = useState(true);
  const [antigravityLaunchOnSwitch, setAntigravityLaunchOnSwitch] = useState(true);
  const [antigravityDesktopSettings, setAntigravityDesktopSettings] = useState(readAntigravityDesktopSettings);
  const [codexRestartSpecifiedAppOnSwitch, setCodexRestartSpecifiedAppOnSwitch] = useState(false);
  const [codexLocalAccessEntryVisible, setCodexLocalAccessEntryVisible] = useState(true);
  const [codexHideRelayQuota, setCodexHideRelayQuota] = useState(false);
  const [antigravityDualSwitchNoRestartEnabled, setAntigravityDualSwitchNoRestartEnabled] = useState(false);
  const [autoSwitchEnabled, setAutoSwitchEnabled] = useState(false);
  const [autoSwitchThreshold, setAutoSwitchThreshold] = useState('20');
  const [agWindowThresholdsEnabled, setAgWindowThresholdsEnabled] = useState(false);
  const [agFiveHourThreshold, setAgFiveHourThreshold] = useState('5');
  const [agWeeklyThreshold, setAgWeeklyThreshold] = useState('5');
  const [autoSwitchCreditsEnabled, setAutoSwitchCreditsEnabled] = useState(false);
  const [autoSwitchCreditsThreshold, setAutoSwitchCreditsThreshold] = useState('5');
  const [autoSwitchAccountScopeMode, setAutoSwitchAccountScopeMode] =
    useState<AutoSwitchAccountScopeMode>(AUTO_SWITCH_SCOPE_ALL_ACCOUNTS);
  const [autoSwitchSelectedAccountIds, setAutoSwitchSelectedAccountIds] = useState<string[]>([]);
  const [codexAutoSwitchEnabled, setCodexAutoSwitchEnabled] = useState(false);
  const [codexAutoSwitchAccountScopeMode, setCodexAutoSwitchAccountScopeMode] =
    useState<AutoSwitchAccountScopeMode>(AUTO_SWITCH_SCOPE_ALL_ACCOUNTS);
  const [codexAutoSwitchSelectedAccountIds, setCodexAutoSwitchSelectedAccountIds] = useState<
    string[]
  >([]);
  const [quotaAlertEnabled, setQuotaAlertEnabled] = useState(false);
  const [quotaAlertThreshold, setQuotaAlertThreshold] = useState('20');
  const [codexQuotaAlertEnabled, setCodexQuotaAlertEnabled] = useState(false);
  const [codexQuotaAlertPrimaryThreshold, setCodexQuotaAlertPrimaryThreshold] = useState(20);
  const [codexQuotaAlertSecondaryThreshold, setCodexQuotaAlertSecondaryThreshold] = useState(20);
  const [claudeQuotaAlertEnabled, setClaudeQuotaAlertEnabled] = useState(false);
  const [claudeQuotaAlertThreshold, setClaudeQuotaAlertThreshold] = useState('20');
  const [claudeQuotaDisplayRemaining, setClaudeQuotaDisplayRemaining] = useState(false);
  const [autoRefreshCustomMode, setAutoRefreshCustomMode] = useState(false);
  const [codexAutoRefreshCustomMode, setCodexAutoRefreshCustomMode] = useState(false);
  const [claudeAutoRefreshCustomMode, setClaudeAutoRefreshCustomMode] = useState(false);
  const [autoSwitchThresholdCustomMode, setAutoSwitchThresholdCustomMode] = useState(false);
  const [autoSwitchCreditsThresholdCustomMode, setAutoSwitchCreditsThresholdCustomMode] = useState(false);
  const [quotaAlertThresholdCustomMode, setQuotaAlertThresholdCustomMode] = useState(false);
  const [claudeQuotaAlertThresholdCustomMode, setClaudeQuotaAlertThresholdCustomMode] = useState(false);
  const [antigravitySeamlessSwitchUnlocked, setAntigravitySeamlessSwitchUnlocked] = useState(
    isAntigravitySeamlessSwitchFeatureUnlocked,
  );
  const [, setAboutAvatarTapCount] = useState(0);
  const [showUnlockFireworks, setShowUnlockFireworks] = useState(false);
  const unlockFireworksTimerRef = useRef<number | null>(null);
  const [generalLoaded, setGeneralLoaded] = useState(false);
  const [generalLoadFailed, setGeneralLoadFailed] = useState(false);
  const [generalConfigHydrationRevision, setGeneralConfigHydrationRevision] = useState(0);
  const generalSaveTimerRef = useRef<number | null>(null);
  const generalSaveQueueRef = useRef<Promise<void>>(Promise.resolve());
  const generalSaveInFlightRef = useRef(false);
  const pendingExternalConfigReloadRef = useRef(false);
  const skipNextGeneralSaveRef = useRef(false);
  const generalStateRevisionRef = useRef(0);
  const generalConfigLoadVersionRef = useRef(0);
  const generalConfigLoadInFlightRef = useRef(false);
  const hasHydratedGeneralConfigRef = useRef(false);
  const persistedGeneralPayloadRef = useRef<Record<string, unknown> | null>(null);
  
  const [appVersion, setAppVersion] = useState('');
  const [, setUpdateChecking] = useState(false);
  const [updateCheckMessage, setUpdateCheckMessage] = useState<{
    text: string;
    tone?: 'error' | 'success';
  } | null>(null);
  const [releaseHistoryOpen, setReleaseHistoryOpen] = useState(false);
  const [releaseHistoryLoading, setReleaseHistoryLoading] = useState(false);
  const [releaseHistoryError, setReleaseHistoryError] = useState('');
  const [releaseHistoryItems, setReleaseHistoryItems] = useState<ReleaseHistoryItem[]>([]);
  const [autoInstall, setAutoInstall] = useState(false);
  const [autoInstallLoaded, setAutoInstallLoaded] = useState(false);
  const autoInstallTouchedRef = useRef(false);
  const [updateRemindersEnabled, setUpdateRemindersEnabled] = useState(true);
  const [updateRemindersLoaded, setUpdateRemindersLoaded] = useState(false);
  const [updateSettingsLoadFailed, setUpdateSettingsLoadFailed] = useState(false);
  const updateRemindersTouchedRef = useRef(false);
  const updateSettingsSaveQueueRef = useRef<Promise<void>>(Promise.resolve());
  const updateSettingsSaveVersionRef = useRef(0);
  const [antigravityAccounts, setAntigravityAccounts] = useState<Account[]>([]);
  const [antigravityAccountGroups, setAntigravityAccountGroups] = useState<AccountGroup[]>([]);
  const [codexAccounts, setCodexAccounts] = useState<CodexAccount[]>([]);
  const [codexGroups, setCodexGroups] = useState<CodexAccountGroup[]>([]);

  const antigravityScopeTypeOptions = useMemo(
    () => buildAccountTierFilterOptions(t, buildAccountTierCounts(antigravityAccounts)),
    [antigravityAccounts, t],
  );
  const antigravityScopeAccounts = useMemo<AutoSwitchScopeAccount[]>(
    () =>
      antigravityAccounts.map((account) => {
        const disabledReason = account.disabled_reason || '';
        const type =
          disabledReason === 'verification_required'
            ? 'VERIFICATION_REQUIRED'
            : disabledReason === 'tos_violation'
              ? 'TOS_VIOLATION'
              : getSubscriptionTier(account.quota);
        const badge = getAntigravityTierBadge(account.quota);
        return {
          id: account.id,
          label: account.email,
          badge: <span className={`tier-badge ${badge.className}`} title={badge.rawTier || badge.label}>{badge.label}</span>,
          searchableText: account.email,
          tags: account.tags || [],
          type,
        };
      }),
    [antigravityAccounts],
  );
  const codexScopeAccounts = useMemo<AutoSwitchScopeAccount[]>(
    () =>
      codexAccounts.map((account) => ({
        id: account.id,
        label: resolveCodexAccountDisplayName(account, t("common.apiKeyAccount")),
        badge: <CodexAccountPlanBadge account={account} />,
        searchableText: [resolveCodexAccountDisplayName(account, t("common.apiKeyAccount")), account.email, account.api_base_url].join(" "),
        tags: account.tags || [],
      })),
    [codexAccounts, t],
  );

  useEffect(() => {
    let mounted = true;
    const loadAutoSwitchScopeData = async () => {
      try {
        const [nextAntigravityAccounts, nextAntigravityGroups, nextCodexAccounts, nextCodexGroups] =
          await Promise.all([
            accountService.listAccounts(),
            getAccountGroups(),
            codexService.listCodexAccounts(),
            getCodexAccountGroups(),
          ]);
        if (!mounted) return;
        setAntigravityAccounts(nextAntigravityAccounts || []);
        setAntigravityAccountGroups(nextAntigravityGroups || []);
        setCodexAccounts(nextCodexAccounts || []);
        setCodexGroups(nextCodexGroups || []);
      } catch (error) {
        console.error('加载自动切号账号范围数据失败:', error);
        if (!mounted) return;
        setAntigravityAccounts([]);
        setAntigravityAccountGroups([]);
        setCodexAccounts([]);
        setCodexGroups([]);
      }
    };

    if (activeTab === 'general') {
      void loadAutoSwitchScopeData();
    }

    return () => {
      mounted = false;
    };
  }, [activeTab]);

  const loadUpdateSettings = async () => {
    setUpdateSettingsLoadFailed(false);
    try {
      const settings = await invoke<{
        auto_check: boolean;
        last_check_time: number;
        check_interval_hours: number;
        auto_install?: boolean;
        last_run_version?: string;
        remind_on_update?: boolean;
        skipped_version?: string;
      }>('get_update_settings');
      if (!autoInstallTouchedRef.current) {
        setAutoInstall(Boolean(settings?.auto_install));
      }
      if (!updateRemindersTouchedRef.current) {
        setUpdateRemindersEnabled(settings?.remind_on_update ?? true);
      }
      setAutoInstallLoaded(true);
      setUpdateRemindersLoaded(true);
    } catch (err) {
      console.error('加载自动更新设置失败:', err);
      setUpdateSettingsLoadFailed(true);
    }
  };

  useEffect(() => {
    // Vite injects the commit at build time; tools that load this file without
    // Vite's `define` still get a readable label instead of a ReferenceError.
    const sourceCommit =
      typeof __DNMINH_SOURCE_COMMIT__ === 'string' ? __DNMINH_SOURCE_COMMIT__ : 'khong-ro';
    getVersion().then(ver => setAppVersion(`v${ver} · ${sourceCommit}`));
    // Load updater preferences before enabling their controls.
    void loadUpdateSettings();
  }, []);

  useEffect(() => {
    const handleStarted = (event: Event) => {
      const detail = (event as CustomEvent<{ source?: UpdateCheckSource }>).detail;
      if (detail?.source !== 'manual') {
        return;
      }
      setUpdateChecking(true);
      setUpdateCheckMessage(null);
    };

    const handleFinished = (event: Event) => {
      const detail = (event as CustomEvent<UpdateCheckFinishedDetail>).detail;
      if (!detail || detail.source !== 'manual') {
        return;
      }

      setUpdateChecking(false);

      if (detail.status === 'up_to_date') {
        const version = detail.latestVersion || detail.currentVersion;
        const upToDateText = t('settings.about.upToDate');
        setUpdateCheckMessage({
          text: version ? `${upToDateText} v${version}` : upToDateText,
          tone: 'success',
        });
        return;
      }

      if (detail.status === 'failed') {
        setUpdateCheckMessage({
          text: t('settings.about.checkFailed'),
          tone: 'error',
        });
        return;
      }

      setUpdateCheckMessage(null);
    };

    window.addEventListener('update-check-started', handleStarted as EventListener);
    window.addEventListener('update-check-finished', handleFinished as EventListener);
    return () => {
      window.removeEventListener('update-check-started', handleStarted as EventListener);
      window.removeEventListener('update-check-finished', handleFinished as EventListener);
    };
  }, [t]);

  useEffect(() => {
    const handleFeatureUnlockChanged = (event: Event) => {
      const detail = (event as CustomEvent<FeatureUnlockChangedDetail>).detail;
      if (!detail || detail.feature !== 'antigravity.seamless_switch') {
        return;
      }
      setAntigravitySeamlessSwitchUnlocked(Boolean(detail.unlocked));
    };

    window.addEventListener(FEATURE_UNLOCK_CHANGED_EVENT, handleFeatureUnlockChanged as EventListener);
    return () => {
      window.removeEventListener(
        FEATURE_UNLOCK_CHANGED_EVENT,
        handleFeatureUnlockChanged as EventListener,
      );
    };
  }, []);

  useEffect(() => {
    return () => {
      if (unlockFireworksTimerRef.current !== null) {
        window.clearTimeout(unlockFireworksTimerRef.current);
      }
    };
  }, []);
  
  // Network States
  const [wsEnabled, setWsEnabled] = useState(true);
  const [wsPort, setWsPort] = useState('19528');
  const [actualPort, setActualPort] = useState<number | null>(null);
  const [defaultPort, setDefaultPort] = useState(19528);
  const [globalProxyEnabled, setGlobalProxyEnabled] = useState(false);
  const [globalProxyUrl, setGlobalProxyUrl] = useState('');
  const [globalProxyNoProxy, setGlobalProxyNoProxy] = useState('');
  const [needsRestart, setNeedsRestart] = useState(false);
  const [networkSaving, setNetworkSaving] = useState(false);
  
  // 检测配额重置任务状态
  
  // 加载配置
  useEffect(() => {
    loadGeneralConfig();
    loadNetworkConfig();
  }, []);
  
  useEffect(() => {
    if (!generalLoaded) {
      return;
    }
    changeLanguage(language);
    applyTheme(theme);
  }, [generalLoaded, language, theme]);

  useEffect(() => {
    if (!generalLoaded) {
      return;
    }
    applyReducedMotion(reducedMotionEnabled);
  }, [generalLoaded, reducedMotionEnabled]);

  useEffect(() => {
    if (!generalLoaded) {
      return;
    }
    void applyUiScale(uiScale);
  }, [generalLoaded, uiScale]);

  useEffect(() => {
    if (!generalLoaded) {
      return;
    }

    if (generalSaveTimerRef.current) {
      window.clearTimeout(generalSaveTimerRef.current);
      generalSaveTimerRef.current = null;
    }

    if (
      !autoRefresh.trim() ||
      !codexAutoRefresh.trim() ||
      !claudeAutoRefresh.trim()
    ) {
      return;
    }

    const autoRefreshNum = parseInt(autoRefresh, 10) || -1;
    const codexAutoRefreshNum = parseInt(codexAutoRefresh, 10) || -1;
    const claudeAutoRefreshNum = parseInt(claudeAutoRefresh, 10) || -1;
    const parsedUiScale = Number.parseFloat(uiScale);
    const normalizedUiScale = Number.isFinite(parsedUiScale)
      ? Math.min(2, Math.max(0.3, parsedUiScale))
      : 1;
    const parsedAutoSwitchThreshold = Number.parseInt(autoSwitchThreshold, 10);
    const parsedAutoSwitchCreditsThreshold = Number.parseInt(autoSwitchCreditsThreshold, 10);
    const parsedQuotaAlertThreshold = Number.parseInt(quotaAlertThreshold, 10);
    const parsedClaudeQuotaAlertThreshold = Number.parseInt(claudeQuotaAlertThreshold, 10);
    const payload: Record<string, unknown> = {
      language,
      default_terminal: defaultTerminal,
      theme,
      theme_color: themeColor || 'default',
      external_network_enabled: externalNetworkEnabled,
      webdav_allowed_domains: webdavAllowedDomains,
      reduced_motion_enabled: reducedMotionEnabled,
      ui_scale: normalizedUiScale,
      auto_refresh_minutes: autoRefreshNum,
      codex_auto_refresh_minutes: codexAutoRefreshNum,
      codex_auto_refresh_plan_types: sanitizeCodexAutoRefreshPlanKeys(codexAutoRefreshPlanTypes),
      claude_auto_refresh_minutes: claudeAutoRefreshNum,
      codex_sync_wsl: codexSyncWsl,
      codex_app_ui_injection_enabled: codexAppUiInjectionEnabled,
      codex_wsl_config_dir: codexWslConfigDir,
      close_behavior: closeBehavior,
      minimize_behavior: minimizeBehavior,
      hide_dock_icon: hideDockIcon,
      show_tray_icon: showTrayIcon,
      tray_icon_style: isMacOS ? trayIconStyle : undefined,
      menu_bar_left_click_opens_main_window: isMacOS ? menuBarLeftClickOpensMainWindow : undefined,
      menu_bar_quota_enabled: isMacOS ? menuBarQuotaEnabled : undefined,
      menu_bar_quota_layout: isMacOS ? menuBarQuotaLayout : undefined,
      menu_bar_show_account_prefix: isMacOS ? menuBarShowAccountPrefix : undefined,
      menu_bar_quota_platform: isMacOS ? menuBarQuotaPlatform : undefined,
      menu_bar_antigravity_metric: isMacOS ? menuBarAntigravityMetric : undefined,
      startup_minimized: startupMinimized,
      remember_main_window_state: rememberMainWindowState,
      startup_page: startupPage || 'last',
      app_auto_launch_enabled: appAutoLaunchEnabled,
      token_keeper_enabled: tokenKeeperEnabled,
      auto_import_from_local_enabled: autoImportFromLocalEnabled,
      opencode_app_path: opencodeAppPath,
      antigravity_app_path: antigravityAppPath,
      antigravity_legacy_app_path: antigravityLegacyAppPath,
      codex_app_path: codexAppPath,
      codex_oauth_app_version: codexOAuthAppVersion.trim(),
      claude_app_path: claudeAppPath,
      claude_app_scan_roots: claudeAppScanRoots,
      claude_share_code_sessions_on_switch: isMacOS ? claudeShareCodeSessionsOnSwitch : undefined,
      codex_specified_app_path: codexSpecifiedAppPath,
      vscode_app_path: vscodeAppPath,
      opencode_sync_on_switch: opencodeSyncOnSwitch,
      opencode_auth_overwrite_on_switch: opencodeAuthOverwriteOnSwitch,
      openclaw_auth_overwrite_on_switch: openclawAuthOverwriteOnSwitch,
      hermes_auth_overwrite_on_switch: hermesAuthOverwriteOnSwitch,
      codex_launch_on_switch: codexLaunchOnSwitch,
      codex_cli_auto_refresh_on_switch: isMacOS ? codexCliAutoRefreshOnSwitch : undefined,
      codex_automatic_session_repair: codexAutomaticSessionRepair,
      codex_auto_restore_takeover_on_launch: codexAutoRestoreTakeoverOnLaunch,
      antigravity_launch_on_switch: antigravityLaunchOnSwitch,
      ...antigravityDesktopSettings,
      codex_restart_specified_app_on_switch: codexRestartSpecifiedAppOnSwitch,
      codex_local_access_entry_visible: codexLocalAccessEntryVisible,
      codex_hide_relay_quota: codexHideRelayQuota,
      antigravity_dual_switch_no_restart_enabled: antigravityDualSwitchNoRestartEnabled,
      auto_switch_enabled: autoSwitchEnabled,
      auto_switch_threshold: Number.isNaN(parsedAutoSwitchThreshold)
        ? 20
        : parsedAutoSwitchThreshold,
      auto_switch_window_thresholds_enabled: agWindowThresholdsEnabled,
      auto_switch_five_hour_threshold: Number(normalizeNumberInput(agFiveHourThreshold || '5', 0, 100)),
      auto_switch_weekly_threshold: Number(normalizeNumberInput(agWeeklyThreshold || '5', 0, 100)),
      auto_switch_credits_enabled: autoSwitchCreditsEnabled,
      auto_switch_credits_threshold: Number.isNaN(parsedAutoSwitchCreditsThreshold)
        ? 5
        : parsedAutoSwitchCreditsThreshold,
      auto_switch_account_scope_mode: autoSwitchAccountScopeMode,
      auto_switch_selected_account_ids: autoSwitchSelectedAccountIds,
      codex_auto_switch_account_scope_mode: codexAutoSwitchAccountScopeMode,
      codex_auto_switch_selected_account_ids: codexAutoSwitchSelectedAccountIds,
      quota_alert_enabled: quotaAlertEnabled,
      quota_alert_threshold: Number.isNaN(parsedQuotaAlertThreshold)
        ? 20
        : parsedQuotaAlertThreshold,
      codex_quota_alert_enabled: codexQuotaAlertEnabled,
      codex_quota_alert_primary_threshold: codexQuotaAlertPrimaryThreshold,
      codex_quota_alert_secondary_threshold: codexQuotaAlertSecondaryThreshold,
      claude_quota_alert_enabled: claudeQuotaAlertEnabled,
      claude_quota_alert_threshold: Number.isNaN(parsedClaudeQuotaAlertThreshold)
        ? 20
        : parsedClaudeQuotaAlertThreshold,
      claude_quota_display_remaining: (() => {
        setClaudeQuotaDisplayRemainingEnabled(claudeQuotaDisplayRemaining);
        return claudeQuotaDisplayRemaining;
      })(),
    };
    Object.keys(payload).forEach((key) => {
      if (payload[key] === undefined) delete payload[key];
    });
    if (skipNextGeneralSaveRef.current) {
      skipNextGeneralSaveRef.current = false;
      persistedGeneralPayloadRef.current = payload;
      return;
    }

    const persistedPayload = persistedGeneralPayloadRef.current;
    if (!persistedPayload) {
      persistedGeneralPayloadRef.current = payload;
      return;
    }
    const updates = Object.fromEntries(
      Object.entries(payload).filter(
        ([key, value]) =>
          !areGeneralConfigPayloadValuesEqual(value, persistedPayload[key]),
      ),
    );
    if (Object.keys(updates).length === 0) {
      return;
    }
    generalStateRevisionRef.current += 1;

    generalSaveTimerRef.current = window.setTimeout(async () => {
      generalSaveTimerRef.current = null;
      generalSaveInFlightRef.current = true;
      const operation = generalSaveQueueRef.current.then(async () => {
        try {
          await invoke('patch_general_config', { updates });
          persistedGeneralPayloadRef.current = {
            ...(persistedGeneralPayloadRef.current ?? {}),
            ...updates,
          };
          dispatchSettingsConfigUpdated(configUpdateSource);
        } catch (err) {
          console.error('保存通用配置失败:', err);
          const message = String(err) === 'common.configSaveTimeout' ? t('common.configSaveTimeout') : String(err);
          alert(`${t('settings.network.saveFailed').replace('{error}', message)}`);
          if (generalSaveQueueRef.current === operation) {
            await loadGeneralConfig();
          }
        } finally {
          if (generalSaveQueueRef.current === operation) {
            generalSaveInFlightRef.current = false;
            if (
              pendingExternalConfigReloadRef.current &&
              generalSaveTimerRef.current === null &&
              !generalConfigLoadInFlightRef.current
            ) {
              pendingExternalConfigReloadRef.current = false;
              void loadGeneralConfig();
            }
          }
        }
      });
      generalSaveQueueRef.current = operation;
      await operation;
    }, 300);

    return undefined;
  }, [
    autoRefresh,
    codexAutoRefresh,
    codexAutoRefreshPlanTypes,
    claudeAutoRefresh,
    codexSyncWsl,
    codexAppUiInjectionEnabled,
    codexWslConfigDir,
    closeBehavior,
    minimizeBehavior,
    hideDockIcon,
    showTrayIcon,
    trayIconStyle,
    menuBarQuotaEnabled,
    menuBarQuotaLayout,
    menuBarLeftClickOpensMainWindow,
    menuBarShowAccountPrefix,
    menuBarQuotaPlatform,
    menuBarAntigravityMetric,
    isMacOS,
    startupMinimized,
    rememberMainWindowState,
    startupPage,
    appAutoLaunchEnabled,
    tokenKeeperEnabled,
    autoImportFromLocalEnabled,
    generalLoaded,
    generalConfigHydrationRevision,
    language,
    defaultTerminal,
    theme,
    themeColor,
    externalNetworkEnabled,
    webdavAllowedDomains,
    reducedMotionEnabled,
    uiScale,
    opencodeAppPath,
    antigravityAppPath,
    antigravityLegacyAppPath,
    codexAppPath,
    claudeAppPath,
    claudeAppScanRoots,
    claudeShareCodeSessionsOnSwitch,
    codexSpecifiedAppPath,
    vscodeAppPath,
    opencodeSyncOnSwitch,
    opencodeAuthOverwriteOnSwitch,
    openclawAuthOverwriteOnSwitch,
    hermesAuthOverwriteOnSwitch,
    codexLaunchOnSwitch,
    codexCliAutoRefreshOnSwitch,
    codexAutomaticSessionRepair,
    codexAutoRestoreTakeoverOnLaunch,
    antigravityLaunchOnSwitch,
    antigravityDesktopSettings,
    codexRestartSpecifiedAppOnSwitch,
    codexLocalAccessEntryVisible,
    codexHideRelayQuota,
    antigravityDualSwitchNoRestartEnabled,
    autoSwitchEnabled,
    autoSwitchThreshold,
    agWindowThresholdsEnabled,
    agFiveHourThreshold,
    agWeeklyThreshold,
    autoSwitchCreditsEnabled,
    autoSwitchCreditsThreshold,
    autoSwitchAccountScopeMode,
    autoSwitchSelectedAccountIds,
    codexAutoSwitchAccountScopeMode,
    codexAutoSwitchSelectedAccountIds,
    quotaAlertEnabled,
    quotaAlertThreshold,
    codexQuotaAlertEnabled,
    codexQuotaAlertPrimaryThreshold,
    codexQuotaAlertSecondaryThreshold,
    claudeQuotaAlertEnabled,
    claudeQuotaAlertThreshold,
    claudeQuotaDisplayRemaining,
    configUpdateSource,
    t,
  ]);

  useEffect(() => {
    const reload = () => {
      const saved = toCurrentAccountRefreshMinutesStringMap(loadCurrentAccountRefreshMinutesMap());
      setCurrentAccountRefreshMinutes(previous => {
        const next = { ...saved };
        for (const platform of CURRENT_ACCOUNT_REFRESH_PLATFORMS) {
          if (currentAccountRefreshCustomMode[platform]) next[platform] = previous[platform];
        }
        return next;
      });
      setAccountOverrides(loadAccountRefreshOverrides());
    };
    window.addEventListener(CURRENT_ACCOUNT_REFRESH_PREFERENCES_CHANGED_EVENT, reload);
    return () => window.removeEventListener(CURRENT_ACCOUNT_REFRESH_PREFERENCES_CHANGED_EVENT, reload);
  }, [currentAccountRefreshCustomMode]);

  useEffect(() => {
    const handleLanguageUpdated = (event: Event) => {
      const detail = (event as CustomEvent<{ language?: string }>).detail;
      if (!detail?.language) {
        return;
      }
      setLanguage(normalizeLanguage(detail.language));
    };

    window.addEventListener('general-language-updated', handleLanguageUpdated);
    return () => {
      window.removeEventListener('general-language-updated', handleLanguageUpdated);
    };
  }, []);

  // 监听外部配置更新（如 QuickSettingsPopover 保存后同步）
  useEffect(() => {
    const handleConfigUpdated = (event: Event) => {
      const detail = (event as CustomEvent<ConfigUpdatedEventDetail>).detail;
      if (detail?.source === configUpdateSource) {
        return;
      }
      if (
        generalSaveTimerRef.current !== null ||
        generalSaveInFlightRef.current ||
        generalConfigLoadInFlightRef.current
      ) {
        pendingExternalConfigReloadRef.current = true;
        return;
      }
      void loadGeneralConfig();
    };
    window.addEventListener('config-updated', handleConfigUpdated);
    return () => {
      window.removeEventListener('config-updated', handleConfigUpdated);
    };
  }, [configUpdateSource]);

  // Serialize updater preference saves so the two toggles cannot overwrite each other.
  useEffect(() => {
    if (!autoInstallLoaded || !updateRemindersLoaded) {
      return;
    }

    const saveVersion = updateSettingsSaveVersionRef.current + 1;
    updateSettingsSaveVersionRef.current = saveVersion;
    const operation = updateSettingsSaveQueueRef.current.then(async () => {
      await invoke('patch_update_settings', {
        autoInstall,
        remindOnUpdate: updateRemindersEnabled,
      });
      window.dispatchEvent(
        new CustomEvent('update-reminder-changed', {
          detail: { enabled: updateRemindersEnabled },
        }),
      );
    }).catch(async (error: unknown) => {
      console.error('Failed to save update settings:', error);
      if (saveVersion !== updateSettingsSaveVersionRef.current) {
        return;
      }
      try {
        const settings = await invoke<{
          auto_install?: boolean;
          remind_on_update?: boolean;
        }>('get_update_settings');
        setAutoInstall(Boolean(settings.auto_install));
        setUpdateRemindersEnabled(settings.remind_on_update ?? true);
      } catch (reloadError) {
        console.error('Failed to reload update settings:', reloadError);
      }
    });
    updateSettingsSaveQueueRef.current = operation;
  }, [
    autoInstall,
    autoInstallLoaded,
    updateRemindersEnabled,
    updateRemindersLoaded,
  ]);

  const applyTheme = (newTheme: string) => {
    if (newTheme === 'system') {
      const isDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
      document.documentElement.setAttribute('data-theme', isDark ? 'dark' : 'light');
    } else {
      document.documentElement.setAttribute('data-theme', newTheme);
    }
  };

  const applyUiScale = async (rawScale: string) => {
    const parsed = Number.parseFloat(rawScale);
    const normalized = Number.isFinite(parsed) ? Math.min(2, Math.max(0.3, parsed)) : 1;
    try {
      await getCurrentWebview().setZoom(normalized);
    } catch (error) {
      console.error('应用界面缩放失败:', error);
    }
  };

  useEffect(() => {
    if (theme !== 'system') {
      return;
    }

    const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
    const handleChange = () => applyTheme('system');

    if (mediaQuery.addEventListener) {
      mediaQuery.addEventListener('change', handleChange);
    } else {
      mediaQuery.addListener(handleChange);
    }

    return () => {
      if (mediaQuery.removeEventListener) {
        mediaQuery.removeEventListener('change', handleChange);
      } else {
        mediaQuery.removeListener(handleChange);
      }
    };
  }, [theme]);
  
  const loadGeneralConfig = async () => {
    const loadVersion = generalConfigLoadVersionRef.current + 1;
    generalConfigLoadVersionRef.current = loadVersion;
    const stateRevisionAtStart = generalStateRevisionRef.current;
    generalConfigLoadInFlightRef.current = true;
    setGeneralLoadFailed(false);
    try {
      const config = await invoke<GeneralConfig>('get_general_config');
      if (loadVersion !== generalConfigLoadVersionRef.current) {
        return;
      }
      if (
        hasHydratedGeneralConfigRef.current &&
        stateRevisionAtStart !== generalStateRevisionRef.current
      ) {
        pendingExternalConfigReloadRef.current = true;
        setGeneralLoaded(true);
        return;
      }
      skipNextGeneralSaveRef.current = true;
      setGeneralConfigHydrationRevision((revision) => revision + 1);
      setLanguage('vi');
      const configuredTerminal = config.default_terminal || 'system';
      setDefaultTerminal(
        configuredTerminal.toLowerCase() === 'powershell'
          ? 'PowerShell'
          : configuredTerminal,
      );
      setTheme(config.theme);
      setThemeColor((config.theme_color || 'default').trim() || 'default');
      setExternalNetworkEnabled(config.external_network_enabled ?? true);
      setWebdavAllowedDomains(config.webdav_allowed_domains || '');
      setReducedMotionEnabled(Boolean(config.reduced_motion_enabled ?? false));
      setUiScale(String(config.ui_scale ?? 1));
      setAutoRefresh(String(config.auto_refresh_minutes));
      setCodexAutoRefresh(String(config.codex_auto_refresh_minutes ?? 10));
      setCodexAutoRefreshPlanTypes(sanitizeCodexAutoRefreshPlanKeys(config.codex_auto_refresh_plan_types));
      setClaudeAutoRefresh(String(config.claude_auto_refresh_minutes ?? 10));
      setCodexSyncWsl(Boolean(config.codex_sync_wsl ?? false));
      setCodexAppUiInjectionEnabled(Boolean(config.codex_app_ui_injection_enabled ?? false));
      setCodexWslConfigDir(config.codex_wsl_config_dir || '');
      setCloseBehavior(config.close_behavior || 'ask');
      setMinimizeBehavior(config.minimize_behavior || 'dock_and_tray');
      setHideDockIcon(Boolean(config.hide_dock_icon));
      setShowTrayIcon(config.show_tray_icon ?? true);
      setMenuBarLeftClickOpensMainWindow(config.menu_bar_left_click_opens_main_window ?? false);
      setTrayIconStyle(config.tray_icon_style === 'color' ? 'color' : 'template');
      setMenuBarQuotaEnabled(config.menu_bar_quota_enabled ?? false);
      setMenuBarQuotaLayout(config.menu_bar_quota_layout === 'stacked' ? 'stacked' : 'horizontal');
      setMenuBarShowAccountPrefix(config.menu_bar_show_account_prefix ?? true);
      setMenuBarQuotaPlatform(config.menu_bar_quota_platform ?? 'codex');
      setMenuBarAntigravityMetric(config.menu_bar_antigravity_metric ?? '');
      setStartupMinimized(config.startup_minimized ?? false);
      setRememberMainWindowState(config.remember_main_window_state ?? false);
      setStartupPage((config.startup_page || 'last').trim() || 'last');
      setAppAutoLaunchEnabled(config.app_auto_launch_enabled ?? false);
      setTokenKeeperEnabled(config.token_keeper_enabled ?? true);
      setAutoImportFromLocalEnabled(config.auto_import_from_local_enabled ?? false);
      setOpencodeAppPath(config.opencode_app_path || '');
      setAntigravityAppPath(config.antigravity_app_path || '');
      setAntigravityLegacyAppPath(config.antigravity_legacy_app_path || '');
      setCodexAppPath(config.codex_app_path || '');
      setCodexOAuthAppVersion(config.codex_oauth_app_version || '');
      setClaudeAppPath(config.claude_app_path || '');
      setClaudeAppScanRoots(config.claude_app_scan_roots || '');
      setClaudeShareCodeSessionsOnSwitch(config.claude_share_code_sessions_on_switch ?? false);
      setClaudeLaunchCandidates([]);
      setCodexSpecifiedAppPath(config.codex_specified_app_path || '');
      setVscodeAppPath(config.vscode_app_path || '');
      setCurrentAccountRefreshMinutes(
        toCurrentAccountRefreshMinutesStringMap(loadCurrentAccountRefreshMinutesMap()),
      );
      setOpencodeSyncOnSwitch(config.opencode_sync_on_switch ?? false);
      setOpencodeAuthOverwriteOnSwitch(config.opencode_auth_overwrite_on_switch ?? false);
      setOpenclawAuthOverwriteOnSwitch(config.openclaw_auth_overwrite_on_switch ?? false);
      setHermesAuthOverwriteOnSwitch(config.hermes_auth_overwrite_on_switch ?? false);
      setCodexLaunchOnSwitch(config.codex_launch_on_switch ?? true);
      setCodexCliAutoRefreshOnSwitch(config.codex_cli_auto_refresh_on_switch ?? false);
      setCodexAutomaticSessionRepair(config.codex_automatic_session_repair ?? 'quick');
      setCodexAutoRestoreTakeoverOnLaunch(config.codex_auto_restore_takeover_on_launch ?? true);
      setAntigravityLaunchOnSwitch(config.antigravity_launch_on_switch ?? true);
      setAntigravityDesktopSettings(readAntigravityDesktopSettings(config));
      setCodexRestartSpecifiedAppOnSwitch(
        config.codex_restart_specified_app_on_switch ?? false,
      );
      setCodexLocalAccessEntryVisible(config.codex_local_access_entry_visible ?? true);
      setCodexHideRelayQuota(config.codex_hide_relay_quota ?? false);
      setAntigravityDualSwitchNoRestartEnabled(
        config.antigravity_dual_switch_no_restart_enabled ?? false
      );
      setAutoSwitchEnabled(config.auto_switch_enabled ?? false);
      setAutoSwitchThreshold(String(config.auto_switch_threshold ?? 20));
      setAgWindowThresholdsEnabled(config.auto_switch_window_thresholds_enabled ?? false);
      setAgFiveHourThreshold(String(config.auto_switch_five_hour_threshold ?? 5));
      setAgWeeklyThreshold(String(config.auto_switch_weekly_threshold ?? 5));
      setAutoSwitchCreditsEnabled(config.auto_switch_credits_enabled ?? false);
      setAutoSwitchCreditsThreshold(String(config.auto_switch_credits_threshold ?? 5));
      setAutoSwitchAccountScopeMode(
        normalizeAutoSwitchAccountScopeMode(config.auto_switch_account_scope_mode),
      );
      setAutoSwitchSelectedAccountIds(config.auto_switch_selected_account_ids ?? []);
      setCodexAutoSwitchEnabled(config.codex_auto_switch_enabled ?? false);
      setCodexAutoSwitchAccountScopeMode(
        normalizeAutoSwitchAccountScopeMode(config.codex_auto_switch_account_scope_mode),
      );
      setCodexAutoSwitchSelectedAccountIds(config.codex_auto_switch_selected_account_ids ?? []);
      setQuotaAlertEnabled(config.quota_alert_enabled ?? false);
      setQuotaAlertThreshold(String(config.quota_alert_threshold ?? 20));
      setCodexQuotaAlertEnabled(config.codex_quota_alert_enabled ?? false);
      setCodexQuotaAlertPrimaryThreshold(
        config.codex_quota_alert_primary_threshold ?? config.codex_quota_alert_threshold ?? 20,
      );
      setCodexQuotaAlertSecondaryThreshold(
        config.codex_quota_alert_secondary_threshold ?? config.codex_quota_alert_threshold ?? 20,
      );
      setClaudeQuotaAlertEnabled(config.claude_quota_alert_enabled ?? false);
      setClaudeQuotaAlertThreshold(String(config.claude_quota_alert_threshold ?? 20));
      const claudeRemainingDisplay = config.claude_quota_display_remaining ?? false;
      setClaudeQuotaDisplayRemaining(claudeRemainingDisplay);
      setClaudeQuotaDisplayRemainingEnabled(claudeRemainingDisplay);

      setAutoRefreshCustomMode(false);
      setCodexAutoRefreshCustomMode(false);
      setClaudeAutoRefreshCustomMode(false);
      setAutoSwitchThresholdCustomMode(false);
      setAutoSwitchCreditsThresholdCustomMode(false);
      setQuotaAlertThresholdCustomMode(false);
      setClaudeQuotaAlertThresholdCustomMode(false);
      setCurrentAccountRefreshCustomMode(buildDefaultCurrentAccountRefreshCustomModeMap());
      // 同步语言
      changeLanguage('vi');
      applyTheme(config.theme);
      hasHydratedGeneralConfigRef.current = true;
      setGeneralLoadFailed(false);
      setGeneralLoaded(true);
    } catch (err) {
      if (loadVersion !== generalConfigLoadVersionRef.current) {
        return;
      }
      console.error('加载通用配置失败:', err);
      setGeneralLoadFailed(true);
      if (hasHydratedGeneralConfigRef.current) {
        setGeneralLoaded(true);
      }
    } finally {
      if (loadVersion !== generalConfigLoadVersionRef.current) {
        return;
      }
      generalConfigLoadInFlightRef.current = false;
      if (
        pendingExternalConfigReloadRef.current &&
        generalSaveTimerRef.current === null &&
        !generalSaveInFlightRef.current
      ) {
        pendingExternalConfigReloadRef.current = false;
        void loadGeneralConfig();
      }
    }
  };

  const loadNetworkConfig = async () => {
    try {
      const config = await invoke<NetworkConfig>('get_network_config');
      setWsEnabled(config.ws_enabled);
      setWsPort(String(config.ws_port));
      setActualPort(config.actual_port);
      setDefaultPort(config.default_port);
      setGlobalProxyEnabled(Boolean(config.global_proxy_enabled));
      setGlobalProxyUrl(config.global_proxy_url || '');
      setGlobalProxyNoProxy(config.global_proxy_no_proxy || '');
      setNeedsRestart(false);
    } catch (err) {
      console.error('加载网络配置失败:', err);
    }
  };

  // 保存网络配置
  const handleSaveNetworkConfig = async () => {
    setNetworkSaving(true);
    try {
      const portNum = parseInt(wsPort, 10) || defaultPort;

      const normalizedGlobalProxyUrl = globalProxyUrl.trim();
      const normalizedGlobalProxyNoProxy = globalProxyNoProxy.trim();
      if (globalProxyEnabled && !normalizedGlobalProxyUrl) {
        alert(t('settings.network.proxyUrlRequired'));
        return;
      }

      const result = await invoke<{
        needsRestart: boolean;
      }>('save_network_config', {
        wsEnabled,
        wsPort: portNum,
        globalProxyEnabled,
        globalProxyUrl: normalizedGlobalProxyUrl,
        globalProxyNoProxy: normalizedGlobalProxyNoProxy,
      });
      
      if (result.needsRestart) setNeedsRestart(true);
      if (result.needsRestart) {
        alert(t('settings.network.saveSuccessRestart'));
      } else {
        alert(t('settings.network.saveSuccess'));
      }
    } catch (err) {
      const message = String(err) === 'common.configSaveTimeout' ? t('common.configSaveTimeout') : String(err);
      alert(t('settings.network.saveFailed').replace('{error}', message));
    } finally {
      setNetworkSaving(false);
    }
  };

  const openLink = (url: string) => {
    openUrl(url);
  };

  const isAppPathResetDetecting = (target: AppPathTarget) => appPathResetDetectingTargets.has(target);

  const setAppPathForTarget = (target: AppPathTarget, path: string) => {
    if (target === 'antigravity') {
      setAntigravityAppPath(path);
    } else if (target === 'antigravity_legacy') {
      setAntigravityLegacyAppPath(path);
    } else if (target === 'codex') {
      setCodexAppPath(path);
      setCodexLaunchCandidates([]);
      setCodexAppScanError('');
    } else if (target === 'claude') {
      setClaudeAppPath(path);
    } else if (target === 'vscode') {
      setVscodeAppPath(path);
    } else {
      setOpencodeAppPath(path);
    }
  };

  const getAppPathDisplayName = (target: AppPathTarget) => {
    switch (target) {
      case 'antigravity':
        return 'Antigravity IDE';
      case 'antigravity_legacy':
        return 'Antigravity';
      case 'codex':
        return 'ChatGPT / Codex';
      case 'claude':
        return 'Claude Desktop';
      case 'vscode':
        return 'Visual Studio Code';
      case 'opencode':
        return 'OpenCode';
    }
  };

  const getResetLabelByTarget = (target: AppPathTarget) => {
    if (isWindows) {
      return t('appPath.missing.scanApps', '检测运行中应用');
    }
    if (target === 'vscode') {
      return t('settings.general.vscodePathReset', '重置默认');
    }
    if (target === 'opencode') {
      return t('settings.general.opencodePathReset', '重置默认');
    }
    if (target === 'claude') {
      return t('settings.general.codexPathReset', '重置默认');
    }
    return t('settings.general.codexPathReset', '重置默认');
  };

  const handlePickAppPath = async (target: AppPathTarget) => {
    try {
      const selected = await open({
        multiple: false,
        directory: false,
      });

      const path = Array.isArray(selected) ? selected[0] : selected;
      if (!path) return;

      setAppPathForTarget(target, path);
    } catch (err) {
      console.error('选择启动路径失败:', err);
    }
  };

  const handlePickCodexSpecifiedAppPath = async () => {
    try {
      const selected = await open({
        multiple: false,
        directory: false,
      });
      const path = Array.isArray(selected) ? selected[0] : selected;
      if (!path) return;
      setCodexSpecifiedAppPath(path);
    } catch (err) {
      console.error('选择指定应用路径失败:', err);
    }
  };

  const handleResetAppPath = async (target: AppPathTarget) => {
    if (isAppPathResetDetecting(target)) return;
    setAppPathResetDetectingTargets((prev) => {
      const next = new Set(prev);
      next.add(target);
      return next;
    });
    try {
      if (isWindows) {
        const candidates = await invoke<AppLaunchCandidate[]>('scan_app_launch_targets', {
          app: target,
        });
        if (target === 'codex') {
          setCodexAppScanError('');
          setCodexLaunchCandidates(candidates);
        } else if (target === 'claude') {
          setClaudeLaunchCandidates(candidates);
        }

        if (candidates.length > 0) {
          if (target !== 'codex' && target !== 'claude') {
            setAppPathForTarget(target, candidates[0].target);
          }
        } else {
          const message = t('appPath.missing.scanEmptyGeneric', { app: getAppPathDisplayName(target) });
          if (target === 'codex') {
            setCodexAppScanError(message);
          } else {
            alert(message);
          }
        }
        return;
      }
      const detected = await invoke<string | null>('detect_app_path', { app: target, force: true });
      setAppPathForTarget(target, detected || '');
    } catch (err) {
      console.error('重置启动路径失败:', err);
      if (target === 'codex' && isWindows) {
        setCodexAppScanError(String(err));
      } else {
        setAppPathForTarget(target, '');
      }
    } finally {
      setAppPathResetDetectingTargets((prev) => {
        const next = new Set(prev);
        next.delete(target);
        return next;
      });
    }
  };

  const handleSelectClaudeLaunchCandidate = (candidate: ClaudeDesktopLaunchCandidate) => {
    setClaudeAppPath(candidate.target);
  };

  const handleSelectCodexLaunchCandidate = (candidate: AppLaunchCandidate) => {
    setCodexAppScanError('');
    setCodexAppPath(candidate.target);
  };

  const sanitizeNumberInput = (value: string) => value.replace(/[^\d]/g, '');

  const normalizeNumberInput = (value: string, min: number, max?: number): string => {
    const parsed = Number.parseInt(value, 10);
    if (Number.isNaN(parsed)) {
      return String(min);
    }
    const bounded = Math.max(min, max ? Math.min(parsed, max) : parsed);
    return String(bounded);
  };

  const setCurrentAccountRefreshValue = (
    platform: CurrentAccountRefreshPlatform,
    value: string,
    commit = true,
  ) => {
    setCurrentAccountRefreshMinutes((prev) => ({ ...prev, [platform]: value }));
    if (commit) {
      saveCurrentAccountRefreshMinutesMap({
        ...loadCurrentAccountRefreshMinutesMap(),
        [platform]: Number.parseInt(value, 10),
      });
    }
  };

  const setCurrentAccountRefreshCustomModeValue = (
    platform: CurrentAccountRefreshPlatform,
    enabled: boolean,
  ) => {
    setCurrentAccountRefreshCustomMode((prev) => ({
      ...prev,
      [platform]: enabled,
    }));
  };

  const isCurrentAccountRefreshAvailable = (
    platform: CurrentAccountRefreshPlatform,
  ): boolean => {
    const parseRefresh = (value: string): number => Number.parseInt(value, 10) || -1;
    switch (platform) {
      case 'antigravity':
        return parseRefresh(autoRefresh) > 0;
      case 'codex':
        return parseRefresh(codexAutoRefresh) > 0;
      case 'claude':
        return parseRefresh(claudeAutoRefresh) > 0;
    }
  };

  const renderCurrentAccountRefreshRow = (platform: CurrentAccountRefreshPlatform) => {
    const value = currentAccountRefreshMinutes[platform];
    const currentRefreshAvailable = isCurrentAccountRefreshAvailable(platform);
    const customMode = currentAccountRefreshCustomMode[platform] && currentRefreshAvailable;
    const isPreset = CURRENT_ACCOUNT_REFRESH_PRESET_VALUES.includes(value);
    const displayValue = currentRefreshAvailable ? value : '-1';

    return (
      <div className="settings-row">
        <div className="row-label">
          <div className="row-title">{t('settings.general.currentAccountRefreshTitle')}</div>
          <div className="row-desc">
            {currentRefreshAvailable
              ? t('settings.general.currentAccountRefreshItemDesc')
              : t(
                'settings.general.currentAccountRefreshRequiresAutoRefresh',
                '需先开启“配额自动刷新”后，才能设置当前账号刷新。',
              )}
          </div>
        </div>
        <div className="row-control">
          <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
            {customMode ? (
              <div className="settings-inline-input" style={{ minWidth: '120px', width: 'auto' }}>
                <input
                  type="number"
                  min={1}
                  max={999}
                  className="settings-select settings-select--input-mode settings-select--with-unit"
                  value={value}
                  placeholder={t('quickSettings.inputMinutes', '输入分钟数')}
                  onChange={(event) =>
                    setCurrentAccountRefreshValue(platform, sanitizeNumberInput(event.target.value), false)
                  }
                  onBlur={() => {
                    const normalized = normalizeNumberInput(value, 1, 999);
                    setCurrentAccountRefreshValue(platform, normalized);
                    setCurrentAccountRefreshCustomModeValue(platform, false);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                      event.preventDefault();
                      const normalized = normalizeNumberInput(value, 1, 999);
                      setCurrentAccountRefreshValue(platform, normalized);
                      setCurrentAccountRefreshCustomModeValue(platform, false);
                    }
                  }}
                  disabled={!currentRefreshAvailable}
                />
                <span className="settings-input-unit">{t('settings.general.minutes')}</span>
              </div>
            ) : (
              <SettingsDropdown
                value={displayValue}
                ariaLabel={t('settings.general.currentAccountRefreshTitle')}
                disabled={!currentRefreshAvailable}
                onChange={(nextValue) => {
                  if (!currentRefreshAvailable) {
                    return;
                  }
                  if (nextValue === 'custom') {
                    setCurrentAccountRefreshCustomModeValue(platform, true);
                    setCurrentAccountRefreshValue(
                      platform,
                      value || String(CURRENT_ACCOUNT_REFRESH_PRESET_VALUES[0]),
                      false,
                    );
                    return;
                  }
                  setCurrentAccountRefreshCustomModeValue(platform, false);
                  setCurrentAccountRefreshValue(platform, nextValue);
                }}
                options={[
                  ...(!currentRefreshAvailable
                    ? [{ value: '-1', label: t('settings.general.autoRefreshDisabled') }]
                    : []),
                  ...(!isPreset
                    ? [{ value, label: `${value} ${t('settings.general.minutes')}` }]
                    : []),
                  { value: '1', label: `1 ${t('settings.general.minutes')}` },
                  { value: '2', label: `2 ${t('settings.general.minutes')}` },
                  { value: '5', label: `5 ${t('settings.general.minutes')}` },
                  { value: '10', label: `10 ${t('settings.general.minutes')}` },
                  { value: '15', label: `15 ${t('settings.general.minutes')}` },
                  { value: 'custom', label: t('settings.general.autoRefreshCustom') },
                ]}
              />
            )}
          </div>
        </div>
      </div>
    );
  };

  const getAccountsForPlatform = (
    platform: CurrentAccountRefreshPlatform,
  ): Array<{ id: string; email: string; displayLabel?: string }> => {
    const getProviderAccounts = <T extends { id: string; email?: string | null }>(
      store: { getState: () => { accounts: T[] } },
      getDisplayEmail: (account: T) => string,
    ): Array<{ id: string; email: string }> =>
      store.getState().accounts.map((a) => ({
        id: a.id,
        email: getDisplayEmail(a),
      }));

    switch (platform) {
      case 'antigravity':
        return antigravityAccounts.map((a) => ({ id: a.id, email: a.email }));
      case 'codex':
        return codexAccounts.map((a) => ({ id: a.id, email: a.email, displayLabel: resolveCodexAccountDisplayName(a, t("common.apiKeyAccount")) }));
      case 'claude':
        return getProviderAccounts(useClaudeAccountStore, getClaudeAccountDisplayEmail);
      default:
        return [];
    }
  };

  const handleAccountOverrideChange = (
    platform: CurrentAccountRefreshPlatform,
    email: string,
    value: string,
  ) => {
    if (value === 'inherit') {
      removeAccountRefreshOverride(platform, email);
      setAccountLevelRefreshCustomMode((prev) => {
        const next = { ...prev };
        delete next[`${platform}:${email}`];
        return next;
      });
    } else if (value === 'custom') {
      setAccountLevelRefreshCustomMode((prev) => ({
        ...prev,
        [`${platform}:${email}`]: true,
      }));
      const currentValue = accountOverrides[platform]?.[email];
      if (currentValue !== undefined) {
        setAccountRefreshMinutes(platform, email, currentValue);
      } else {
        setAccountRefreshMinutes(platform, email, 1);
      }
    } else {
      setAccountRefreshMinutes(platform, email, Number(value));
      setAccountLevelRefreshCustomMode((prev) => {
        const next = { ...prev };
        delete next[`${platform}:${email}`];
        return next;
      });
    }
    setAccountOverrides(loadAccountRefreshOverrides());
    dispatchSettingsConfigUpdated(configUpdateSource);
  };

  const renderAccountLevelRefreshConfig = (platform: CurrentAccountRefreshPlatform) => {
    const accounts = getAccountsForPlatform(platform);
    if (accounts.length === 0) {
      return null;
    }

    const platformOverrides = accountOverrides[platform] ?? {};
    const hasAnyOverride = Object.keys(platformOverrides).length > 0;

    return (
      <div className="settings-row">
        <div className="row-label">
          <div className="row-title">
            {t('settings.general.accountLevelRefreshTitle')}
          </div>
          <div className="row-desc">
            {t('settings.general.accountLevelRefreshDesc')}
          </div>
        </div>
        <div className="row-control">
          <details>
            <summary style={{ cursor: 'pointer', fontSize: '13px', color: 'var(--text-secondary)' }}>
              {hasAnyOverride
                ? t('settings.general.accountLevelRefreshSummaryActive', {
                    count: Object.keys(platformOverrides).length,
                  })
                : t('settings.general.accountLevelRefreshSummary')}
            </summary>
            <div style={{ marginTop: '8px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
              {accounts.map((account) => {
                const overrideValue = platformOverrides[account.email];
                const isCustomMode = accountLevelRefreshCustomMode[`${platform}:${account.email}`];
                const isPreset = overrideValue !== undefined && [1, 2, 5, 10, 15, -1].includes(overrideValue);
                const selectValue = isCustomMode
                  ? 'custom'
                  : (overrideValue !== undefined ? String(overrideValue) : 'inherit');
                return (
                  <div
                    key={account.id}
                    style={{ display: 'flex', alignItems: 'center', gap: '8px' }}
                  >
                    <span
                      style={{
                        flex: 1,
                        fontSize: '13px',
                        overflow: 'hidden',
                        textOverflow: 'ellipsis',
                        whiteSpace: 'nowrap',
                      }}
                      title={account.displayLabel || account.email}
                    >
                      {account.displayLabel || account.email}
                    </span>
                    {isCustomMode ? (
                      <div className="settings-inline-input" style={{ minWidth: '100px', width: 'auto' }}>
                        <input
                          type="number"
                          min={1}
                          max={999}
                          className="settings-select settings-select--input-mode settings-select--with-unit"
                          value={overrideValue !== undefined ? String(overrideValue) : '1'}
                          placeholder={t('quickSettings.inputMinutes', '输入分钟数')}
                          onChange={(e) => {
                            const sanitized = sanitizeNumberInput(e.target.value);
                            if (sanitized) {
                              setAccountRefreshMinutes(platform, account.email, Number(sanitized));
                              setAccountOverrides(loadAccountRefreshOverrides());
                            }
                          }}
                          onBlur={() => {
                            const currentValue = overrideValue !== undefined ? String(overrideValue) : '1';
                            const normalized = normalizeNumberInput(currentValue, 1, 999);
                            setAccountRefreshMinutes(platform, account.email, Number(normalized));
                            setAccountOverrides(loadAccountRefreshOverrides());
                            setAccountLevelRefreshCustomMode((prev) => {
                              const next = { ...prev };
                              delete next[`${platform}:${account.email}`];
                              return next;
                            });
                            dispatchSettingsConfigUpdated(configUpdateSource);
                          }}
                          onKeyDown={(event) => {
                            if (event.key === 'Enter') {
                              event.preventDefault();
                              const currentValue = overrideValue !== undefined ? String(overrideValue) : '1';
                              const normalized = normalizeNumberInput(currentValue, 1, 999);
                              setAccountRefreshMinutes(platform, account.email, Number(normalized));
                              setAccountOverrides(loadAccountRefreshOverrides());
                              setAccountLevelRefreshCustomMode((prev) => {
                                const next = { ...prev };
                                delete next[`${platform}:${account.email}`];
                                return next;
                              });
                              dispatchSettingsConfigUpdated(configUpdateSource);
                            }
                          }}
                        />
                        <span className="settings-input-unit">{t('settings.general.minutes')}</span>
                      </div>
                    ) : (
                      <SettingsDropdown
                        className="settings-dropdown--compact"
                        value={selectValue}
                        ariaLabel={account.email}
                        onChange={(nextValue) =>
                          handleAccountOverrideChange(platform, account.email, nextValue)
                        }
                        options={[
                          { value: 'inherit', label: t('settings.general.accountLevelRefreshInherit') },
                          { value: '-1', label: t('settings.general.autoRefreshDisabled', '禁用') },
                          { value: '1', label: `1 ${t('settings.general.minutes')}` },
                          { value: '2', label: `2 ${t('settings.general.minutes')}` },
                          { value: '5', label: `5 ${t('settings.general.minutes')}` },
                          { value: '10', label: `10 ${t('settings.general.minutes')}` },
                          { value: '15', label: `15 ${t('settings.general.minutes')}` },
                          ...(!isPreset && overrideValue !== undefined && overrideValue > 0
                            ? [{
                                value: String(overrideValue),
                                label: `${overrideValue} ${t('settings.general.minutes')}`,
                              }]
                            : []),
                          { value: 'custom', label: t('settings.general.autoRefreshCustom', '自定义') },
                        ]}
                      />
                    )}
                  </div>
                );
              })}
            </div>
          </details>
        </div>
      </div>
    );
  };

  const renderPlatformAutoRefreshRow = ({
    title,
    description,
    value,
    setValue,
    customMode,
    setCustomMode,
    isPreset,
  }: {
    title: string;
    description: string;
    value: string;
    setValue: (value: string) => void;
    customMode: boolean;
    setCustomMode: (enabled: boolean) => void;
    isPreset: boolean;
  }) => (
    <div className="settings-row">
      <div className="row-label">
        <div className="row-title">{title}</div>
        <div className="row-desc">{description}</div>
      </div>
      <div className="row-control">
        <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
          {customMode ? (
            <div className="settings-inline-input" style={{ minWidth: '120px', width: 'auto' }}>
              <input
                type="number"
                min={1}
                max={999}
                className="settings-select settings-select--input-mode settings-select--with-unit"
                value={value}
                placeholder={t('quickSettings.inputMinutes', '输入分钟数')}
                onChange={(event) => setValue(sanitizeNumberInput(event.target.value))}
                onBlur={() => {
                  setValue(normalizeNumberInput(value, 1, 999));
                  setCustomMode(false);
                }}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    event.preventDefault();
                    setValue(normalizeNumberInput(value, 1, 999));
                    setCustomMode(false);
                  }
                }}
              />
              <span className="settings-input-unit">{t('settings.general.minutes')}</span>
            </div>
          ) : (
            <SettingsRefreshPresetDropdown
              value={value}
              isPreset={isPreset}
              setValue={setValue}
              setCustomMode={setCustomMode}
              ariaLabel={title}
            />
          )}
        </div>
      </div>
    </div>
  );

  const renderPlatformQuotaAlertRows = ({
    enabled,
    setEnabled,
    threshold,
    setThreshold,
    customMode,
    setCustomMode,
    isPreset,
  }: {
    enabled: boolean;
    setEnabled: (enabled: boolean) => void;
    threshold: string;
    setThreshold: (value: string) => void;
    customMode: boolean;
    setCustomMode: (enabled: boolean) => void;
    isPreset: boolean;
  }) => (
    <>
      <div className="settings-row">
        <div className="row-label">
          <div className="row-title">{t('quickSettings.quotaAlert.enable', '超额预警')}</div>
          <div className="row-desc">
            {t(
              'quickSettings.quotaAlert.hint',
              '当当前账号任意模型配额低于阈值时，发送原生通知并在页面提示快捷切号。',
            )}
          </div>
        </div>
        <div className="row-control">
          <label className="switch">
            <input
              type="checkbox"
              checked={enabled}
              onChange={(event) => setEnabled(event.target.checked)}
            />
            <span className="slider"></span>
          </label>
        </div>
      </div>
      {enabled && (
        <div className="settings-row" style={{ animation: 'fadeUp 0.3s ease both' }}>
          <div className="row-label">
            <div className="row-title">{t('quickSettings.quotaAlert.threshold', '预警阈值')}</div>
            <div className="row-desc">
              {t('quickSettings.quotaAlert.thresholdDesc', '任意模型配额低于此百分比时触发预警')}
            </div>
          </div>
          <div className="row-control">
            {customMode ? (
              <div className="settings-inline-input">
                <input
                  type="number"
                  min={0}
                  max={100}
                  className="settings-select settings-select--input-mode settings-select--with-unit"
                  value={threshold}
                  placeholder={t('quickSettings.inputPercent', '输入百分比')}
                  onChange={(event) => setThreshold(sanitizeNumberInput(event.target.value))}
                  onBlur={() => {
                    setThreshold(normalizeNumberInput(threshold, 0, 100));
                    setCustomMode(false);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') {
                      event.preventDefault();
                      setThreshold(normalizeNumberInput(threshold, 0, 100));
                      setCustomMode(false);
                    }
                  }}
                />
                <span className="settings-input-unit">%</span>
              </div>
            ) : (
              <SettingsThresholdPresetDropdown
                value={threshold}
                isPreset={isPreset}
                setValue={setThreshold}
                setCustomMode={setCustomMode}
                ariaLabel={t('quickSettings.quotaAlert.threshold', '预警阈值')}
              />
            )}
          </div>
        </div>
      )}
    </>
  );

  const renderSessionSharingRow = (
    platform: string,
    enabled: boolean,
    setEnabled: (enabled: boolean) => void,
    fullSessionContent: boolean,
  ) => (
    <div className="settings-row">
      <div className="row-label">
        <div className="row-title">
          {t('common.sessionSharing.title', { platform })}
        </div>
        <div className="row-desc">
          {t(
            fullSessionContent
              ? 'common.sessionSharing.fullDesc'
              : 'common.sessionSharing.workspaceDesc',
            { platform },
          )}
        </div>
      </div>
      <div className="row-control">
        <label className="switch">
          <input
            type="checkbox"
            checked={enabled}
            onChange={(event) => setEnabled(event.target.checked)}
          />
          <span className="slider"></span>
        </label>
      </div>
    </div>
  );

  const autoRefreshIsPreset = REFRESH_PRESET_VALUES.includes(autoRefresh);
  const codexAutoRefreshIsPreset = REFRESH_PRESET_VALUES.includes(codexAutoRefresh);
  const claudeAutoRefreshIsPreset = REFRESH_PRESET_VALUES.includes(claudeAutoRefresh);
    const autoSwitchThresholdIsPreset = THRESHOLD_PRESET_VALUES.includes(autoSwitchThreshold);
  const autoSwitchCreditsThresholdIsPreset = CREDITS_THRESHOLD_PRESET_VALUES.includes(
    autoSwitchCreditsThreshold,
  );
  const quotaAlertThresholdIsPreset = THRESHOLD_PRESET_VALUES.includes(quotaAlertThreshold);
  const claudeQuotaAlertThresholdIsPreset = THRESHOLD_PRESET_VALUES.includes(claudeQuotaAlertThreshold);
  const releaseHistorySections = useMemo<
    Array<{ key: ReleaseHistorySectionKey; label: string }>
  >(
    () => [
      { key: 'highlights', label: t('settings.about.releaseHistorySectionHighlights', '重要更新') },
      { key: 'added', label: t('settings.about.releaseHistorySectionAdded', '新增') },
      { key: 'changed', label: t('settings.about.releaseHistorySectionChanged', '变更') },
      { key: 'fixed', label: t('settings.about.releaseHistorySectionFixed', '修复') },
      { key: 'removed', label: t('settings.about.releaseHistorySectionRemoved', '移除') },
    ],
    [t],
  );

  const loadReleaseHistory = async () => {
    setReleaseHistoryLoading(true);
    setReleaseHistoryError('');
    try {
      const items = await invoke<ReleaseHistoryItem[]>('get_release_history', {
        locale: language,
        limit: 30,
      });
      setReleaseHistoryItems(
        Array.isArray(items)
          ? items.map((item) => ({
              ...item,
              highlights: getUpdaterReleaseHighlightLines(item.version, language),
            }))
          : [],
      );
    } catch (error) {
      console.error('加载更新记录失败:', error);
      setReleaseHistoryItems([]);
      setReleaseHistoryError(
        error instanceof Error ? error.message : String(error || ''),
      );
    } finally {
      setReleaseHistoryLoading(false);
    }
  };

  const handleOpenReleaseHistory = () => {
    setReleaseHistoryOpen(true);
    void loadReleaseHistory();
  };

  const handleCloseReleaseHistory = () => {
    setReleaseHistoryOpen(false);
  };

  useEscClose(releaseHistoryOpen, handleCloseReleaseHistory);

  const openMenuBarQuotaModal = (mode: 'enable' | 'edit') => {
    setMenuBarQuotaDraftLayout(menuBarQuotaLayout);
    setMenuBarQuotaDraftPlatform(menuBarQuotaPlatform);
    setMenuBarAntigravityMetricDraft(menuBarAntigravityMetric);
    setMenuBarQuotaDraftShowPrefix(menuBarShowAccountPrefix);
    setMenuBarQuotaModalMode(mode);
    setMenuBarQuotaModalOpen(true);
  };

  const handleCloseMenuBarQuotaModal = () => {
    setMenuBarQuotaModalOpen(false);
  };

  const handleConfirmMenuBarQuotaModal = () => {
    setMenuBarQuotaLayout(menuBarQuotaDraftLayout);
    setMenuBarQuotaPlatform(menuBarQuotaDraftPlatform);
    setMenuBarAntigravityMetric(menuBarAntigravityMetricDraft);
    setMenuBarShowAccountPrefix(menuBarQuotaDraftShowPrefix);
    setMenuBarQuotaEnabled(true);
    setMenuBarQuotaModalOpen(false);
  };

  useEscClose(menuBarQuotaModalOpen, handleCloseMenuBarQuotaModal);

  const renderReleaseHistoryLine = (line: string) => {
    const parts = line.split(/\*\*(.*?)\*\*/g);
    return parts.map((part, index) =>
      index % 2 === 1 ? (
        <strong key={index}>{part}</strong>
      ) : (
        <span key={index}>{part}</span>
      ),
    );
  };

  const triggerUnlockFireworks = () => {
    if (unlockFireworksTimerRef.current !== null) {
      window.clearTimeout(unlockFireworksTimerRef.current);
      unlockFireworksTimerRef.current = null;
    }
    setShowUnlockFireworks(true);
    unlockFireworksTimerRef.current = window.setTimeout(() => {
      setShowUnlockFireworks(false);
      unlockFireworksTimerRef.current = null;
    }, UNLOCK_FIREWORKS_VISIBLE_MS);
  };

  const handleAboutAvatarTap = () => {
    setAboutAvatarTapCount((prev) => {
      const next = prev + 1;
      if (next % ANTIGRAVITY_SEAMLESS_SWITCH_UNLOCK_REQUIRED_TAPS === 0) {
        if (!antigravitySeamlessSwitchUnlocked) {
          persistAntigravitySeamlessSwitchFeatureUnlocked(true);
          setAntigravitySeamlessSwitchUnlocked(true);
        }
        triggerUnlockFireworks();
      }
      return next;
    });
  };

  return {
    activeTab,
    actualPort,
    antigravityAccountGroups,
    antigravityAppPath,
    antigravityLegacyAppPath,
    antigravityDualSwitchNoRestartEnabled,
    antigravityLaunchOnSwitch,
    antigravityDesktopSettings,
    antigravityScopeAccounts,
    antigravityScopeTypeOptions,
    antigravitySeamlessSwitchUnlocked,
    appAutoLaunchEnabled,
    appVersion,
    autoImportFromLocalEnabled,
    autoImportScanBusy,
    autoImportScanSeqRef,
    autoImportScanStatus,
    autoInstall,
    autoInstallLoaded,
    autoInstallTouchedRef,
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
    codexAppPath,
    codexOAuthAppVersion,
    codexAppScanError,
    codexAppUiInjectionEnabled,
    codexAutoRefresh,
    codexAutoRefreshPlanTypes,
    codexAutoRefreshCustomMode,
    codexAutoRefreshIsPreset,
    codexAutoSwitchAccountScopeMode,
    codexAutoSwitchEnabled,
    codexAutoSwitchSelectedAccountIds,
    codexGroups,
    codexHideRelayQuota,
    codexCliAutoRefreshOnSwitch,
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
    defaultPort,
    defaultTerminal,
    externalNetworkEnabled,
    generalLoaded,
    generalLoadFailed,
    getResetLabelByTarget,
    globalProxyEnabled,
    globalProxyNoProxy,
    globalProxyUrl,
    handleAboutAvatarTap,
    handleCloseMenuBarQuotaModal,
    handleCloseReleaseHistory,
    handleConfirmMenuBarQuotaModal,
    handleOpenReleaseHistory,
    handlePickAppPath,
    handlePickCodexSpecifiedAppPath,
    handleResetAppPath,
    handleSaveNetworkConfig,
    handleSelectClaudeLaunchCandidate,
    handleSelectCodexLaunchCandidate,
    hermesAuthOverwriteOnSwitch,
    hideDockIcon,
    isAppPathResetDetecting,
    isMacOS,
    isWindows,
    language,
    languageOptions,
    loadGeneralConfig,
    loadUpdateSettings,
    menuBarQuotaDraftLayout,
    menuBarQuotaDraftPlatform,
    menuBarAntigravityAccounts: antigravityAccounts,
    menuBarAntigravityMetricDraft,
    menuBarLeftClickOpensMainWindow,
    setMenuBarLeftClickOpensMainWindow,
    menuBarQuotaDraftShowPrefix,
    menuBarQuotaEnabled,
    menuBarQuotaModalMode,
    menuBarQuotaModalOpen,
    menuBarQuotaPlatform,
    menuBarQuotaPlatformOptions,
    needsRestart,
    networkSaving,
    normalizeNumberInput,
    openclawAuthOverwriteOnSwitch,
    opencodeAppPath,
    opencodeAuthOverwriteOnSwitch,
    opencodeSyncOnSwitch,
    openLink,
    openMenuBarQuotaModal,
    platformSettingsOrder,
    quotaAlertEnabled,
    quotaAlertThreshold,
    quotaAlertThresholdCustomMode,
    quotaAlertThresholdIsPreset,
    reducedMotionEnabled,
    REFRESH_PRESET_VALUES,
    releaseHistoryError,
    releaseHistoryItems,
    releaseHistoryLoading,
    releaseHistoryOpen,
    releaseHistorySections,
    rememberMainWindowState,
    renderAccountLevelRefreshConfig,
    renderCurrentAccountRefreshRow,
    renderPlatformAutoRefreshRow,
    renderPlatformQuotaAlertRows,
    renderReleaseHistoryLine,
    renderSessionSharingRow,
    sanitizeNumberInput,
    setActiveTab,
    setAntigravityAppPath,
    setAntigravityLegacyAppPath,
    setAntigravityDualSwitchNoRestartEnabled,
    setAntigravityLaunchOnSwitch,
    setAntigravityDesktopSettings,
    setAppAutoLaunchEnabled,
    setAutoImportFromLocalEnabled,
    setAutoImportScanBusy,
    setAutoImportScanStatus,
    setAutoInstall,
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
    setCodexAppPath,
    setCodexOAuthAppVersion,
    setCodexAppScanError,
    setCodexAppUiInjectionEnabled,
    setCodexAutoRefresh,
    setCodexAutoRefreshPlanTypes,
    setCodexAutoRefreshCustomMode,
    setCodexAutoSwitchAccountScopeMode,
    setCodexAutoSwitchSelectedAccountIds,
    setCodexHideRelayQuota,
    setCodexLaunchCandidates,
    setCodexLaunchOnSwitch,
    setCodexCliAutoRefreshOnSwitch,
    setCodexAutomaticSessionRepair,
    setCodexLocalAccessEntryVisible,
    setCodexQuotaAlertEnabled,
    setCodexQuotaAlertPrimaryThreshold,
    setCodexQuotaAlertSecondaryThreshold,
    setCodexRestartSpecifiedAppOnSwitch,
    setCodexSpecifiedAppPath,
    setCodexSyncWsl,
    setCodexWslConfigDir,
    setDefaultTerminal,
    setExternalNetworkEnabled,
    setGlobalProxyEnabled,
    setGlobalProxyNoProxy,
    setGlobalProxyUrl,
    setHermesAuthOverwriteOnSwitch,
    setHideDockIcon,
    setShowTrayIcon,
    setLanguage,
    setMenuBarQuotaDraftLayout,
    setMenuBarQuotaDraftPlatform,
    setMenuBarAntigravityMetricDraft,
    setMenuBarQuotaDraftShowPrefix,
    setMenuBarQuotaEnabled,
    setOpenclawAuthOverwriteOnSwitch,
    setOpencodeAppPath,
    setOpencodeAuthOverwriteOnSwitch,
    setOpencodeSyncOnSwitch,
    setQuotaAlertEnabled,
    setQuotaAlertThreshold,
    setQuotaAlertThresholdCustomMode,
    setReducedMotionEnabled,
    setRememberMainWindowState,
    setSideNavLayoutMode,
    setStartupMinimized,
    setStartupPage,
    setTheme,
    setThemeColor,
    setTokenKeeperEnabled,
    setTrayIconStyle,
    setUiScale,
    setUpdateRemindersEnabled,
    setVscodeAppPath,
    setWebdavAllowedDomains,
    setWsEnabled,
    setWsPort,
    showUnlockFireworks,
    sideNavLayoutMode,
    startupMinimized,
    startupPage,
    t,
    terminalOptions,
    theme,
    themeColor,
    THRESHOLD_PRESET_VALUES,
    tokenKeeperEnabled,
    trayIconStyle,
    showTrayIcon,
    uiScale,
    updateCheckMessage,
    updateRemindersEnabled,
    updateRemindersLoaded,
    updateRemindersTouchedRef,
    updateSettingsLoadFailed,
    vscodeAppPath,
    webdavAllowedDomains,
    wsEnabled,
    wsPort,
  };
}

/** 组合业务 Controller 与独立 View，保持原组件公开调用入口不变。 */
export function SettingsPage() {
  const controller = useSettingsPageController();
  return <SettingsPageView {...controller} />;
}
