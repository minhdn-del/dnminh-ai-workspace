import { CLI_PATH_LABELS, isCliPathApp, readCliLaunchPath, saveCliLaunchPath, type CliPathApp } from './utils/cliLaunchPath';
import { APP_PATH_LABELS, INSTANCE_START_COMMANDS, isLaunchPathApp, readMissingLaunchPathApp, type LaunchPathApp } from './utils/appLaunchPath';
import { hydrateDurableUiSettings } from './utils/durableUiSettings';
import { CodexAccountServiceHost } from './components/codex/CodexAccountServiceHost';
import { AppBackground } from './components/AppBackground';
import { LinuxWindowTitlebar } from './components/layout/LinuxWindowTitlebar';
import { CodexPathRecoveryDialog } from './components/codex/CodexPathRecoveryDialog';
import { recoverLegacyCodexPath } from './utils/codexPathRecoveryEvents';
import { listenSafely as listen, subscribeTauriEvent } from "./utils/tauriEventListener";
import {
  Suspense,
  lazy,
  useCallback,
  useEffect,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
} from 'react';
import './App.css';
import { getVersion } from '@tauri-apps/api/app';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { UnlistenFn } from "@tauri-apps/api/event";
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { useTranslation } from 'react-i18next';
import { FolderOpen, RefreshCw, X } from 'lucide-react';
import { SideNav } from './components/layout/SideNav';
import { BootReadyMarker, VisibleBootPage } from './components/BootReadyMarker';
import { GlobalModal } from './components/GlobalModal';
import { WindowsOperationDialog } from './components/WindowsOperationDialog';
import { CodexSwitchProgressModal } from './components/CodexSwitchProgressModal';
import { CodexCliDaemonNotice } from './components/CodexCliDaemonNotice';
import { CodexInstanceLaunchProgressModal } from './components/CodexInstanceLaunchProgressModal';
import type { QuickSettingsType } from './components/QuickSettingsPopover';
import { useMainWindowNavigation } from './hooks/useMainWindowNavigation';
import type { Page } from './types/navigation';
import { useAutoRefresh } from './hooks/useAutoRefresh';
import { useCodexQuotaSync } from './hooks/useCodexQuotaSync';
import { useGlobalModal } from './hooks/useGlobalModal';
import { changeLanguage, getCurrentLanguage, normalizeLanguage, syncLanguage } from './i18n';
import { refreshAfterAntigravityDeletion, useAccountStore } from './stores/useAccountStore';
import { useCodexAccountStore } from './stores/useCodexAccountStore';
import { useClaudeAccountStore } from './stores/useClaudeAccountStore';
import { useSideNavLayoutStore } from './stores/useSideNavLayoutStore';
import { usePlatformLayoutStore } from './stores/usePlatformLayoutStore';
import { initializeClassicSidebar } from './utils/classicSidebarStartup';
import { antigravityAppPathTarget, getAntigravityRuntimeTarget, normalizeAntigravityRuntimeTarget, resolveAntigravityStartupTarget, setAntigravityRuntimeTarget } from './utils/antigravityRuntimeTarget';
import type { VersionJumpInfo } from './types/updater';
import {
  dispatchExternalProviderImportEvent,
  normalizeExternalProviderImportPayload,
  type ExternalProviderImportPayload,
} from './utils/externalProviderImport';
import { runAutoBackupCycle } from './services/scheduledBackupService';
import {
  hydrateUserMemory,
  USER_MEMORY_FLAGS,
} from './utils/userMemory';
import { applyReducedMotion } from './utils/reducedMotion';
import { initLocalTimeZone } from './utils/localTimeZone';
import { isCodexInstanceAccountConflict } from './utils/codexInstanceLaunchConflict';
import {
  applyWebviewUiScale,
  isUiScaleResetKey,
  isUiScaleZoomInKey,
  isUiScaleZoomOutKey,
  normalizeUiScale,
  stepUiScale,
  UI_SCALE_DEFAULT,
} from './utils/uiScale';
import {
  emitAccountsChanged,
  isAntigravityDeletionRefresh,
} from './utils/accountSyncEvents';

// Load the navigation target before the first WebView2 activation.
// Profiles and native browser sessions still load only when the page mounts.
import { AiBrowserPage } from './pages/AiBrowserPage';

const AgentHubPage = lazy(() => import('./pages/agentHub/AgentHubPage'));
const AccountsPage = lazy(() =>
  import('./pages/AccountsPage').then((module) => ({ default: module.AccountsPage })),
);
const AntigravityTokenUsagePage = lazy(() =>
  import('./pages/AntigravityTokenUsagePage').then((module) => ({
    default: module.AntigravityTokenUsagePage,
  })),
);
const CodexAccountsPage = lazy(() =>
  import('./pages/CodexAccountsPage').then((module) => ({ default: module.CodexAccountsPage })),
);
const CodexApiServicePage = lazy(() =>
  import('./pages/CodexApiServicePage').then((module) => ({ default: module.CodexApiServicePage })),
);
const ClaudeAccountsPage = lazy(() =>
  import('./pages/ClaudeAccountsPage').then((module) => ({ default: module.ClaudeAccountsPage })),
);
const SettingsPage = lazy(() =>
  import('./pages/SettingsPage').then((module) => ({ default: module.SettingsPage })),
);
const InstancesPage = lazy(() =>
  import('./pages/InstancesPage').then((module) => ({ default: module.InstancesPage })),
);
const PlatformLayoutModal = lazy(() =>
  import('./components/PlatformLayoutModal').then((module) => ({
    default: module.PlatformLayoutModal,
  })),
);
const VersionJumpNotification = lazy(() =>
  import('./components/VersionJumpNotification').then((module) => ({ default: module.VersionJumpNotification })),
);
const CloseConfirmDialog = lazy(() =>
  import('./components/CloseConfirmDialog').then((module) => ({ default: module.CloseConfirmDialog })),
);
const LogViewerModal = lazy(() =>
  import('./components/LogViewerModal').then((module) => ({ default: module.LogViewerModal })),
);

const ACTIVE_PAGE_STORAGE_KEY = 'agtools.active_page';
const RENDERABLE_PAGE_VALUES: readonly Page[] = [
  'dashboard',
  'agent-hub',
  'ai-browser',
  'overview',
  'antigravity-usage',
  'codex',
  'claude',
  'claude-cli',
  'codex-api-service',
  'instances',
  'settings',
];
const RENDERABLE_PAGE_SET = new Set<string>(RENDERABLE_PAGE_VALUES);

function normalizeStoredActivePage(value: string | null): Page | null {
  const normalized = value?.trim();
  if (!normalized) {
    return null;
  }
  return RENDERABLE_PAGE_SET.has(normalized) ? (normalized as Page) : null;
}

/** 启动页偏好：`last` 表示恢复上次页面，其它为具体 Page id */
function normalizeStartupPagePreference(value: string | null | undefined): 'last' | Page {
  if (resolveAntigravityStartupTarget(value)) return 'overview';
  const normalized = value?.trim().toLowerCase();
  if (!normalized || normalized === 'last') {
    return 'last';
  }
  return RENDERABLE_PAGE_SET.has(normalized) ? (normalized as Page) : 'last';
}

interface GeneralConfigTheme {
  theme: string;
  theme_color?: string;
  reduced_motion_enabled: boolean;
  ui_scale?: number;
}

interface GeneralConfigLanguage {
  language: string;
}

interface GeneralConfig extends GeneralConfigTheme, GeneralConfigLanguage {
  antigravity_app_path: string;
  antigravity_legacy_app_path: string;
  codex_app_path: string;
  codex_launch_on_switch: boolean;
  claude_app_path: string;
  claude_app_scan_roots: string;
}

type AppPathMissingDetail = {
  pathRuntimeTarget?: string;
  app: LaunchPathApp | CliPathApp;
  resume?: () => Promise<void>;
  cancel?: () => void;
  retry?:
    | { kind: 'configure' | 'cli'; runtimeTarget?: undefined }
    | { kind: 'default'; runtimeTarget?: string }
    | { kind: 'launchOnly'; runtimeTarget?: string; instanceId?: string }
    | { kind: 'instance'; instanceId?: string; runtimeTarget?: string }
    | { kind: 'switchAccount'; accountId?: string; runtimeTarget?: string; launch?: boolean }
    | { kind: 'codexCommand'; command: 'switch_codex_account' | 'codex_local_access_activate'; args: Record<string, unknown>; runtimeTarget?: undefined; instanceId?: undefined; accountId?: undefined };
};

type AppLaunchCandidate = {
  target_type: string;
  label: string;
  target: string;
  source: string;
  supports_multi_instance: boolean;
};

function isClaudeWindowsAppLaunchTarget(value: string): boolean {
  const trimmed = value.trim().toLowerCase();
  return trimmed.startsWith('shell:appsfolder\\') || trimmed.startsWith('shell:appsfolder/');
}


const EXTERNAL_IMPORT_DEDUPE_WINDOW_MS = 30 * 1000;

type QuotaAlertPayload = {
  platform?: string;
  current_account_id: string;
  current_email: string;
  threshold: number;
  threshold_display?: string | null;
  lowest_percentage: number;
  low_models: string[];
  recommended_account_id?: string | null;
  recommended_email?: string | null;
  triggered_at: number;
};

type QuotaAlertPlatform =
  | 'antigravity'
  | 'codex'
  | 'claude';
function buildExternalImportDedupeKey(payload: {
  providerId: string;
  page: string;
  token: string;
  importUrl?: string | null;
  apiBaseUrl?: string | null;
  minAppVersion?: string | null;
  rawUrl?: string | null;
}): string {
  return [
    payload.providerId,
    payload.page,
    payload.rawUrl ?? '',
    payload.importUrl ?? '',
    payload.apiBaseUrl ?? '',
    payload.minAppVersion ?? '',
    payload.token,
  ].join('|');
}

function parseVersionParts(value: string | null | undefined): number[] {
  if (!value) return [];
  return value
    .trim()
    .replace(/^v/i, '')
    .split(/[^\d]+/)
    .filter(Boolean)
    .map((part) => Number.parseInt(part, 10))
    .filter((part) => Number.isFinite(part) && part >= 0);
}

function isVersionLowerThan(currentVersion: string, minimumVersion: string): boolean {
  const currentParts = parseVersionParts(currentVersion);
  const minimumParts = parseVersionParts(minimumVersion);
  if (currentParts.length === 0 || minimumParts.length === 0) {
    return false;
  }
  const maxLength = Math.max(currentParts.length, minimumParts.length);
  for (let index = 0; index < maxLength; index += 1) {
    const current = currentParts[index] ?? 0;
    const minimum = minimumParts[index] ?? 0;
    if (current < minimum) return true;
    if (current > minimum) return false;
  }
  return false;
}

function normalizeQuotaAlertPlatform(platform: string | undefined): QuotaAlertPlatform {
  switch (platform) {
    case 'codex':
      return 'codex';
    case 'claude':
    case 'claude-cli':
      return 'claude';
    default:
      return 'antigravity';
  }
}

function getQuotaAlertPlatformLabel(
  platform: QuotaAlertPlatform,
  t: (key: string, defaultValue: string) => string,
): string {
  switch (platform) {
    case 'codex':
      return t('nav.codex', 'Codex');
    case 'claude':
      return t('nav.claude', 'Claude');
    default:
      return t('nav.overview', 'Antigravity IDE');
  }
}

function getQuotaAlertTargetPage(platform: QuotaAlertPlatform): Page {
  switch (platform) {
    case 'codex':
      return 'codex';
    case 'claude':
      return 'claude';
    default:
      return 'overview';
  }
}

function getQuotaAlertQuickSettingsType(
  platform: QuotaAlertPlatform,
): QuickSettingsType {
  switch (platform) {
    case 'codex':
      return 'codex';
    case 'claude':
      return 'claude';
    default:
      return 'antigravity';
  }
}

function isElementVisible(element: HTMLElement): boolean {
  return element.getClientRects().length > 0;
}

function triggerPageRefreshButton(): boolean {
  const buttons = Array.from(
    document.querySelectorAll<HTMLButtonElement>('button.btn.btn-secondary.icon-only:not(:disabled)'),
  );

  const target = buttons.find((button) => {
    if (!isElementVisible(button)) {
      return false;
    }
    return !!button.querySelector('svg.lucide-refresh-cw');
  });

  if (!target) {
    return false;
  }

  target.click();
  return true;
}

function isWindowsPlatform(): boolean {
  const navWithUAData = navigator as Navigator & { userAgentData?: { platform?: string } };
  const platform = navWithUAData.userAgentData?.platform || navigator.platform || '';
  return platform.toLowerCase().includes('win');
}

function MainApp() {
  useEffect(() => {
    // Only the main window can boot scheduled reads. The hint contains no
    // account, task or permission. The encrypted board must still authorize it.
    try {
      if (localStorage.getItem('dnminh.agentHub.hasRecurring') === '1')
        void import('./pages/agentHub/hub').then(({bootAgentHub})=>bootAgentHub()).catch(()=>{});
    } catch { /* Agent Hub will load when opened. */ }
  }, []);
  const { t } = useTranslation();
  const isLinux = /^linux\b/i.test(navigator.platform);
  const sideNavLayoutMode = useSideNavLayoutStore((state) => state.mode);
  const sideNavClassicCollapsed = useSideNavLayoutStore((state) => state.classicCollapsed);
  const sideNavClassicFirstSyncDone = useSideNavLayoutStore((state) => state.classicFirstSyncDone);
  const markSideNavClassicFirstSyncDone = useSideNavLayoutStore((state) => state.markClassicFirstSyncDone);
  const syncSidebarEntriesFromDashboard = usePlatformLayoutStore((state) => state.syncSidebarEntriesFromDashboard);
  const [route, setCurrentPage] = useState<Page>(() => {
    try {
      const saved = normalizeStoredActivePage(localStorage.getItem(ACTIVE_PAGE_STORAGE_KEY));
      if (saved) {
        return saved;
      }
      localStorage.removeItem(ACTIVE_PAGE_STORAGE_KEY);
    } catch {}
    return 'dashboard';
  });
  const page = route === 'dashboard' ? 'agent-hub' : route;
  const applyStartupPreference = useCallback((preference?: string) => {
    const preferred = normalizeStartupPagePreference(preference);
    const antigravityTarget = resolveAntigravityStartupTarget(preference);
    if (antigravityTarget) setAntigravityRuntimeTarget(antigravityTarget);
    if (preferred !== 'last') setCurrentPage(preferred);
  }, []);
  const setPage = useMainWindowNavigation(setCurrentPage, applyStartupPreference);
  const isCodexSuitePage = page === 'codex' || page === 'codex-api-service';
  const [codexSuiteKeepAlive, setCodexSuiteKeepAlive] = useState(isCodexSuitePage);
  const shouldMountCodexSuite = isCodexSuitePage || codexSuiteKeepAlive;

  useEffect(() => {
    if (isCodexSuitePage) {
      setCodexSuiteKeepAlive(true);
    }
  }, [isCodexSuitePage]);

  useEffect(() => {
    const ensureMounted = () => setCodexSuiteKeepAlive(true);
    window.addEventListener('codex-suite-ensure-mounted', ensureMounted);
    return () => {
      window.removeEventListener('codex-suite-ensure-mounted', ensureMounted);
    };
  }, []);

  useEffect(() => {
    void hydrateUserMemory().then((memory) => {
      const store = useSideNavLayoutStore.getState();
      if (
        memory.dismissed[USER_MEMORY_FLAGS.classicSwitchPrompt] ||
        store.hideClassicSwitchPrompt
      ) {
        store.setHideClassicSwitchPrompt(true);
      }
    }).catch(error => console.warn('[User memory]', error));
  }, []);

  useEffect(() => {
    try {
      const normalized = normalizeStoredActivePage(page);
      if (normalized) {
        localStorage.setItem(ACTIVE_PAGE_STORAGE_KEY, normalized);
      } else {
        localStorage.removeItem(ACTIVE_PAGE_STORAGE_KEY);
        setCurrentPage('dashboard');
      }
    } catch (e) {
      console.warn('Failed to save active page to localStorage:', e);
    }
  }, [page]);

  // 冷启动：根据用户配置自动恢复 Codex 代理接管状态
  useEffect(() => {
    void useCodexAccountStore.getState().restoreActiveTakeoverIfNeeded();
  }, []);
  const [closeDialogTrayVisible, setCloseDialogTrayVisible] = useState<boolean | null>(null);
  const [showLogViewer, setShowLogViewer] = useState(false);
  const [showPlatformLayoutModal, setShowPlatformLayoutModal] = useState(false);
  const [platformLayoutRequestedGroupId, setPlatformLayoutRequestedGroupId] = useState<string | null>(null);
  const [appPathMissing, setAppPathMissing] = useState<AppPathMissingDetail | null>(null);
  const appPathRequests = useRef<AppPathMissingDetail[]>([]);
  const advanceAppPathRequest = () => {
    appPathRequests.current.shift();
    setAppPathMissing(appPathRequests.current[0] ?? null);
  };
  const antigravityRecoveryTarget = normalizeAntigravityRuntimeTarget(appPathMissing?.retry?.runtimeTarget);
  const antigravityRecoveryApp = antigravityAppPathTarget(normalizeAntigravityRuntimeTarget(
    appPathMissing?.pathRuntimeTarget ?? antigravityRecoveryTarget,
  ));
  const [appPathSetting, setAppPathSetting] = useState(false);
  const [appPathDetecting, setAppPathDetecting] = useState(false);
  const [appPathDraft, setAppPathDraft] = useState('');
  const [appLaunchCandidates, setAppLaunchCandidates] = useState<AppLaunchCandidate[]>([]);
  const [appPathActionError, setAppPathActionError] = useState('');
  const [appPathScanError, setAppPathScanError] = useState('');
  const [versionJumpInfo, setVersionJumpInfo] = useState<VersionJumpInfo | null>(null);
  const externalImportHandledAtRef = useRef<Map<string, number>>(new Map());
  const { showModal, closeModal } = useGlobalModal();
  const trayRefreshInFlightRef = useRef(false);
  const openPlatformLayoutModal = useCallback(() => {
    setPlatformLayoutRequestedGroupId(null);
    setShowPlatformLayoutModal(true);
  }, []);
  const ensureExternalImportVersionCompatible = useCallback(
    async (payload: ExternalProviderImportPayload): Promise<boolean> => {
      const requiredVersion = payload.minAppVersion?.trim().replace(/^v/i, '');
      if (!requiredVersion) return true;

      let currentVersion = '';
      try {
        currentVersion = await getVersion();
      } catch (error) {
        console.warn('[ExternalImport][App] 读取当前应用版本失败，已终止外部导入', error);
      }

      if (currentVersion && !isVersionLowerThan(currentVersion, requiredVersion)) {
        return true;
      }

      showModal({
        title: t('common.shared.externalImport.versionUnsupportedTitle', '应用版本过低'),
        description: t(
          'common.shared.externalImport.versionUnsupportedDesc',
          '暂不支持此方式，请下载最新版。',
        ),
        width: 'sm',
        actions: [
          {
            id: 'close',
            label: t('common.close', '关闭'),
            variant: 'secondary',
          },
        ],
      });
      console.warn('[ExternalImport][App] 当前版本不支持外部导入方式，已终止导入', {
        currentVersion: currentVersion || null,
        requiredVersion,
        providerId: payload.providerId,
      });
      return false;
    },
    [showModal, t],
  );

  const handleExternalProviderImportRawPayload = useCallback(async (rawPayload: unknown) => {
    console.info('[ExternalImport][App] 收到原始 payload:', rawPayload);
    const normalized = normalizeExternalProviderImportPayload(rawPayload);
    if (!normalized) {
      console.warn('[ExternalImport][App] payload 归一化失败，已忽略');
      return;
    }
    if (!(await ensureExternalImportVersionCompatible(normalized))) {
      return;
    }
    const now = Date.now();
    for (const [key, handledAt] of externalImportHandledAtRef.current) {
      if (now - handledAt > EXTERNAL_IMPORT_DEDUPE_WINDOW_MS) {
        externalImportHandledAtRef.current.delete(key);
      }
    }
    const dedupeKey = buildExternalImportDedupeKey(normalized);
    if (externalImportHandledAtRef.current.has(dedupeKey)) {
      console.info('[ExternalImport][App] 重复外部导入 payload 已忽略');
      return;
    }
    externalImportHandledAtRef.current.set(dedupeKey, now);
    console.info('[ExternalImport][App] payload 归一化成功:', {
      providerId: normalized.providerId,
      page: normalized.page,
      autoImport: normalized.autoImport,
      tokenLength: normalized.token.length,
      hasImportUrl: Boolean(normalized.importUrl),
      apiBaseUrl: normalized.apiBaseUrl ?? null,
      minAppVersion: normalized.minAppVersion ?? null,
      source: normalized.source ?? null,
    });
    setPage(normalized.page);
    window.setTimeout(() => {
      console.info('[ExternalImport][App] 分发前端外部导入事件');
      dispatchExternalProviderImportEvent(normalized);
    }, 0);
  }, [ensureExternalImportVersionCompatible]);
  
  // 启用自动刷新 hook
  useAutoRefresh();
  useCodexQuotaSync();

  useEffect(() => {
    let disposed = false;

    const syncLanguageFromConfig = async () => {
      try {
        const config = await invoke<GeneralConfigLanguage>('get_general_config');
        const nextLanguage = await syncLanguage(config.language);
        if (disposed) {
          return;
        }
        window.dispatchEvent(
          new CustomEvent('general-language-updated', { detail: { language: nextLanguage } }),
        );
      } catch (error) {
        console.error('Failed to sync language config:', error);
      }
    };

    void syncLanguageFromConfig();
    void initLocalTimeZone();
    window.addEventListener('config-updated', syncLanguageFromConfig);
    return () => {
      disposed = true;
      window.removeEventListener('config-updated', syncLanguageFromConfig);
    };
  }, []);

  useEffect(() => {
    const handleRefreshShortcut = (event: KeyboardEvent) => {
      const isRefreshKey = event.key.toLowerCase() === 'r';
      const isWindowsF5 = isWindowsPlatform() && event.key === 'F5';
      const hasMainModifier = event.metaKey || event.ctrlKey;
      const matchMainRefresh = isRefreshKey && hasMainModifier && !event.altKey && !event.shiftKey;
      const matchWindowsRefresh = isWindowsF5 && !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey;
      if ((!matchMainRefresh && !matchWindowsRefresh) || event.repeat) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      triggerPageRefreshButton();
    };

    window.addEventListener('keydown', handleRefreshShortcut, true);
    return () => {
      window.removeEventListener('keydown', handleRefreshShortcut, true);
    };
  }, []);

  // ⌘+/⌘-（Windows/Linux: Ctrl+/Ctrl-）步进界面缩放；⌘0 / Ctrl+0 重置。
  useEffect(() => {
    let disposed = false;
    let currentScale = UI_SCALE_DEFAULT;
    let saveTimer: number | null = null;
    let pendingScale: number | null = null;
    let saveQueue: Promise<void> = Promise.resolve();

    const loadCurrentScale = async () => {
      try {
        const config = await invoke<{ ui_scale?: number }>('get_general_config');
        if (disposed) return;
        currentScale = normalizeUiScale(config.ui_scale);
      } catch (error) {
        console.error('Failed to load UI scale for shortcuts:', error);
      }
    };

    const persistScale = (scale: number) => {
      pendingScale = scale;
      if (saveTimer !== null) {
        window.clearTimeout(saveTimer);
      }
      saveTimer = window.setTimeout(() => {
        saveTimer = null;
        const toSave = pendingScale;
        pendingScale = null;
        if (toSave == null) return;
        saveQueue = saveQueue
          .catch(() => undefined)
          .then(async () => {
            if (disposed) return;
            try {
              await invoke('patch_general_config', {
                updates: { ui_scale: toSave },
              });
              window.dispatchEvent(new Event('config-updated'));
            } catch (error) {
              console.error('Failed to save UI scale:', error);
            }
          });
      }, 250);
    };

    const handleZoomShortcut = (event: KeyboardEvent) => {
      const hasMainModifier = event.metaKey || event.ctrlKey;
      if (!hasMainModifier || event.altKey) {
        return;
      }

      const zoomIn = isUiScaleZoomInKey(event);
      const zoomOut = isUiScaleZoomOutKey(event);
      const reset = isUiScaleResetKey(event);
      if (!zoomIn && !zoomOut && !reset) {
        return;
      }
      // 重置不需要连发；放大缩小允许按住连按。
      if (reset && event.repeat) {
        return;
      }

      event.preventDefault();
      event.stopPropagation();

      const nextScale = reset
        ? UI_SCALE_DEFAULT
        : stepUiScale(currentScale, zoomIn ? 1 : -1);
      if (nextScale === currentScale) {
        return;
      }
      currentScale = nextScale;
      void applyWebviewUiScale(nextScale).catch((error) => {
        console.error('Failed to apply UI scale shortcut:', error);
      });
      persistScale(nextScale);
    };

    void loadCurrentScale();
    window.addEventListener('keydown', handleZoomShortcut, true);
    window.addEventListener('config-updated', loadCurrentScale);
    return () => {
      disposed = true;
      window.removeEventListener('keydown', handleZoomShortcut, true);
      window.removeEventListener('config-updated', loadCurrentScale);
      if (saveTimer !== null) {
        window.clearTimeout(saveTimer);
      }
    };
  }, []);

  useEffect(() => {
    if (sideNavLayoutMode !== 'classic' || sideNavClassicFirstSyncDone) {
      return;
    }
    let current = true;
    void hydrateDurableUiSettings().then(() => initializeClassicSidebar({
      isCurrent: () => current
        && useSideNavLayoutStore.getState().mode === 'classic'
        && !useSideNavLayoutStore.getState().classicFirstSyncDone,
      initialize: syncSidebarEntriesFromDashboard,
      markInitialized: markSideNavClassicFirstSyncDone,
    })).catch(error => console.warn('[Sidebar] failed to read saved preferences:', error));
    return () => { current = false; };
  }, [
    sideNavLayoutMode,
    sideNavClassicFirstSyncDone,
    syncSidebarEntriesFromDashboard,
    markSideNavClassicFirstSyncDone,
  ]);

  const openQuickSettingsForPlatform = useCallback((platform: QuotaAlertPlatform) => {
    const targetPage = getQuotaAlertTargetPage(platform);
    const targetType = getQuotaAlertQuickSettingsType(platform);
    closeModal();
    setPage(targetPage);
    window.requestAnimationFrame(() => {
      window.requestAnimationFrame(() => {
        window.dispatchEvent(new CustomEvent('quick-settings:open', { detail: { type: targetType } }));
      });
    });
  }, [closeModal]);

  useEffect(() => {
    let cleanup: (() => void) | null = null;
    let disposed = false;

    const applyTheme = (newTheme: string) => {
      if (newTheme === 'system') {
        const isDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
        document.documentElement.setAttribute('data-theme', isDark ? 'dark' : 'light');
      } else {
        document.documentElement.setAttribute('data-theme', newTheme);
      }
    };

    const applyUiScale = async (rawScale?: number) => {
      try {
        await applyWebviewUiScale(rawScale);
      } catch (error) {
        console.error('Failed to apply UI scale:', error);
      }
    };

    const watchSystemTheme = () => {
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
    };

    const syncVisualConfig = async () => {
      try {
        const config = await invoke<GeneralConfigTheme>('get_general_config');
        if (disposed) {
          return;
        }
        applyTheme(config.theme);
        try {
          document.documentElement.setAttribute(
            'data-theme-color',
            (config.theme_color || 'default').trim() || 'default',
          );
        } catch {
          /* ignore */
        }
        applyReducedMotion(config.reduced_motion_enabled);
        void applyUiScale(config.ui_scale);
        cleanup?.();
        cleanup = null;
        if (config.theme === 'system') {
          cleanup = watchSystemTheme();
        }
      } catch (error) {
        console.error('Failed to load theme config:', error);
      }
    };

    void syncVisualConfig();
    window.addEventListener('config-updated', syncVisualConfig);

    return () => {
      disposed = true;
      window.removeEventListener('config-updated', syncVisualConfig);
      cleanup?.();
    };
  }, []);

  useEffect(() => {
    const AUTO_BACKUP_STARTUP_DELAY_MS = 5 * 60 * 1000;
    const AUTO_BACKUP_POLL_INTERVAL_MS = 60 * 60 * 1000;
    let startupTimerId: number | undefined;
    let intervalId: number | undefined;
    let inFlight = false;

    const checkAutoBackup = async () => {
      if (inFlight) {
        return;
      }
      inFlight = true;
      try {
        await runAutoBackupCycle();
      } catch (error) {
        console.warn('[AutoBackup] 定期备份执行失败:', error);
      } finally {
        inFlight = false;
      }
    };

    startupTimerId = window.setTimeout(() => {
      void checkAutoBackup();
      intervalId = window.setInterval(() => {
        void checkAutoBackup();
      }, AUTO_BACKUP_POLL_INTERVAL_MS);
    }, AUTO_BACKUP_STARTUP_DELAY_MS);

    return () => {
      if (startupTimerId !== undefined) {
        window.clearTimeout(startupTimerId);
      }
      if (intervalId !== undefined) {
        window.clearInterval(intervalId);
      }
    };
  }, []);

  // Show what changed after a new version was installed.
  useEffect(() => {
    const detectVersionJump = async () => {
      try {
        const jumpInfo = await invoke<VersionJumpInfo | null>('check_version_jump');
        if (jumpInfo) setVersionJumpInfo(jumpInfo);
      } catch (error) {
        console.error('Failed to check for a version change:', error);
      }
    };
    const timer = setTimeout(detectVersionJump, 1000);
    return () => clearTimeout(timer);
  }, []);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;

    listen<string>('settings:language_changed', (event) => {
      const nextLanguage = normalizeLanguage(String(event.payload || ''));
      if (!nextLanguage || nextLanguage === getCurrentLanguage()) {
        return;
      }
      void changeLanguage(nextLanguage);
      window.dispatchEvent(new CustomEvent('general-language-updated', { detail: { language: nextLanguage } }));
    }).then((fn) => { unlisten = fn; });

    return () => {
      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    let disposed = false;

    listen<QuotaAlertPayload>('quota:alert', (event) => {
      const payload = event.payload;
      if (!payload || !payload.current_account_id) {
        return;
      }

      const platform = normalizeQuotaAlertPlatform(payload.platform);
      const platformLabel = getQuotaAlertPlatformLabel(platform, t);
      const hasRecommendation = Boolean(payload.recommended_account_id && payload.recommended_email);
      const lowQuotaItemsText = payload.low_models.length > 0
        ? payload.low_models.join(', ')
        : t('quotaAlert.modal.unknownModel', '未知模型');

      showModal({
        title: t('quotaAlert.modal.title', '配额预警'),
        description: t(
          'quotaAlert.modal.desc',
          '当前账号配额已达到预警阈值，请尽快处理。'
        ),
        width: 'md',
        content: (
          <div className="quota-alert-modal-content">
            <div className="quota-alert-modal-row">
              <span>{t('quotaAlert.modal.platform', '平台')}</span>
              <strong>{platformLabel}</strong>
            </div>
            <div className="quota-alert-modal-row">
              <span>{t('quotaAlert.modal.account', '当前账号')}</span>
              <strong>{payload.current_email}</strong>
            </div>
            <div className="quota-alert-modal-row">
              <span>{t('quotaAlert.modal.threshold', '预警阈值')}</span>
              <strong>{payload.threshold_display || `${payload.threshold}%`}</strong>
            </div>
            <div className="quota-alert-modal-row">
              <span>{t('quotaAlert.modal.lowest', '当前最低')}</span>
              <strong>{payload.lowest_percentage}%</strong>
            </div>
            <div className="quota-alert-modal-row quota-alert-modal-row--stack">
              <span>
                {t('quotaAlert.modal.models', '触发模型')}
              </span>
              <strong>{lowQuotaItemsText}</strong>
            </div>
            <div className="quota-alert-modal-row">
              <span>{t('quotaAlert.modal.recommended', '建议切换')}</span>
              <strong>
                {payload.recommended_email || t('quotaAlert.modal.noRecommendation', '暂无可切换账号')}
              </strong>
            </div>
          </div>
        ),
        actions: [
          {
            id: 'quota-alert-later',
            label: t('quotaAlert.modal.later', '稍后处理'),
            variant: 'secondary',
          },
          {
            id: 'quota-alert-open-settings',
            label: t('quotaAlert.modal.openSettings', '调整预警设置'),
            variant: 'secondary',
            autoClose: false,
            onClick: () => {
              openQuickSettingsForPlatform(platform);
            },
          },
          ...(hasRecommendation
            ? [{
                id: 'quota-alert-switch',
                label: t('quotaAlert.modal.switchNow', '快捷切号到 {{email}}', {
                  email: payload.recommended_email as string,
                }),
                variant: 'primary' as const,
                autoClose: false,
                onClick: async () => {
                  try {
                    const targetAccountId = payload.recommended_account_id as string;
                    if (platform === 'codex') {
                      await useCodexAccountStore.getState().switchAccount(targetAccountId);
                      setPage('codex');
                    } else if (platform === 'claude') {
                      await useClaudeAccountStore.getState().switchAccount(targetAccountId);
                      setPage('claude');
                    } else {
                      await useAccountStore.getState().switchAccount(targetAccountId);
                      setPage('overview');
                    }
                    closeModal();
                  } catch (error) {
                    showModal({
                      title: t('quotaAlert.modal.switchFailedTitle', '切号失败'),
                      description: t('quotaAlert.modal.switchFailedBody', '快捷切号失败：{{error}}', {
                        error: String(error),
                      }),
                      width: 'sm',
                      actions: [
                        {
                          id: 'quota-alert-switch-failed-ok',
                          label: t('common.confirm', '确定'),
                          variant: 'primary',
                        },
                      ],
                    });
                  }
                },
              }]
            : []),
        ],
      });
    }).then((fn) => {
      if (disposed) {
        fn();
        return;
      }
      unlisten = fn;
    });

    return () => {
      disposed = true;
      if (unlisten) {
        unlisten();
      }
    };
  }, [closeModal, openQuickSettingsForPlatform, showModal, t]);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;

    const refreshTasks = [
      {
        command: 'refresh_current_quota',
        errorMessage: 'Failed to refresh Antigravity IDE quotas:',
      },
      {
        command: 'refresh_current_codex_quota',
        errorMessage: 'Failed to refresh Codex quotas:',
      },
      {
        command: 'refresh_all_claude_quotas',
        errorMessage: 'Failed to refresh Claude quotas:',
      },
    ] as const;

    listen('tray:refresh_quota', async () => {
      if (trayRefreshInFlightRef.current) {
        return;
      }
      trayRefreshInFlightRef.current = true;

      try {
        await Promise.all(
          refreshTasks.map(({ command, errorMessage }) =>
            invoke(command, command === 'refresh_current_quota'
              ? { runtimeTarget: getAntigravityRuntimeTarget() }
              : undefined).catch((error) => {
              console.error(errorMessage, error);
            }),
          ),
        );
      } finally {
        trayRefreshInFlightRef.current = false;
      }
    }).then((fn) => { unlisten = fn; });

    return () => {
      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    const handlePayload = (payload: unknown) => {
      if (!payload || typeof payload !== 'object') return;
      const detail = payload as AppPathMissingDetail;
      if (detail.app === 'codex') {
        const retry = detail.retry;
        if (!retry || retry.kind === 'instance' || retry.kind === 'default'
          || retry.kind === 'switchAccount' || retry.kind === 'codexCommand') {
          recoverLegacyCodexPath(retry);
        }
        return;
      }
      if (!isLaunchPathApp(detail.app) && !isCliPathApp(detail.app)) return;
      const queue = appPathRequests.current;
      if (!detail.resume && queue.some((current) => current.app === detail.app
        && JSON.stringify(current.retry) === JSON.stringify(detail.retry))) return;
      queue.push(detail);
      if (queue.length === 1) setAppPathMissing(detail);
    };

    listen('app:path_missing', (event) => {
      handlePayload(event.payload);
    }).then((fn) => { unlisten = fn; });

    const handleWindowEvent = (event: Event) => {
      const custom = event as CustomEvent<AppPathMissingDetail>;
      if (isCliPathApp(custom.detail?.app) && custom.detail.resume) custom.preventDefault();
      handlePayload(custom.detail);
    };
    window.addEventListener('app-path-missing', handleWindowEvent as EventListener);

    return () => {
      if (unlisten) {
        unlisten();
      }
      window.removeEventListener('app-path-missing', handleWindowEvent as EventListener);
    };
  }, []);

  useEffect(() => {
    let active = true;
    if (!appPathMissing) {
      setAppPathDraft('');
      setAppLaunchCandidates([]);
      setAppPathDetecting(false);
      setAppPathActionError('');
      setAppPathScanError('');
      return () => {
        active = false;
      };
    }
    setAppPathDraft('');
    setAppPathActionError('');
    setAppPathScanError('');
    setAppLaunchCandidates([]);
    (async () => {
      try {
        const app = appPathMissing.app;
        const currentPath = isCliPathApp(app)
          ? await readCliLaunchPath(app)
          : await invoke<GeneralConfig>('get_general_config').then((config) =>
            config[app === 'antigravity'
              ? antigravityRecoveryApp === 'antigravity_legacy' ? 'antigravity_legacy_app_path' : 'antigravity_app_path'
              : `${app}_app_path` as const]);
        if (active) {
          const normalizedPath = currentPath || '';
          const shouldClearClaudeDefaultTarget =
            appPathMissing.app === 'claude' &&
            appPathMissing.retry?.kind === 'instance' &&
            isClaudeWindowsAppLaunchTarget(normalizedPath);
          setAppPathDraft(shouldClearClaudeDefaultTarget ? '' : normalizedPath);
        }
      } catch (error) {
        console.error('Failed to load app path config:', error);
      }
    })();
    return () => {
      active = false;
    };
  }, [appPathMissing, antigravityRecoveryApp]);

  const handlePickMissingAppPath = async () => {
    if (appPathSetting) return;
    try {
      const selected = await open({
        multiple: false,
        directory: false,
      });
      const path = Array.isArray(selected) ? selected[0] : selected;
      if (path) {
        setAppPathActionError('');
        setAppPathScanError('');
        setAppPathDraft(path);
        setAppLaunchCandidates([]);
      }
    } catch (error) {
      console.error('选择应用路径失败:', error);
    }
  };

  const closeMissingAppPath = () => {
    appPathMissing?.cancel?.();
    advanceAppPathRequest();
  };

  const handleSaveMissingAppPath = async () => {
    if (!appPathMissing || appPathSetting || appPathDetecting) return;
    const path = appPathDraft.trim();
    if (!path && appPathMissing.retry?.kind !== 'configure') return;
    setAppPathScanError('');
    if (
      appPathMissing.app === 'claude' &&
      appPathMissing.retry?.kind === 'instance' &&
      isClaudeWindowsAppLaunchTarget(path)
    ) {
      setAppPathActionError(
        t(
          'appPath.missing.claudeMultiInstanceRequiresExe',
          'Claude 应用多开需要真实 Claude.exe 路径；Microsoft Store 启动目标仅适用于默认桌面端。',
        ),
      );
      return;
    }
    setAppPathSetting(true);
    setAppPathActionError('');
    setAppPathScanError('');
    try {
      const app = appPathMissing.app;
      const retry = appPathMissing.retry;
      const antigravityInstanceStartCommand =
        antigravityRecoveryTarget === 'antigravity'
          ? 'antigravity_legacy_start_instance'
          : 'start_instance';
      if (isCliPathApp(app)) {
        await saveCliLaunchPath(app, path);
        await appPathMissing.resume?.();
        window.dispatchEvent(new Event('config-updated'));
        advanceAppPathRequest();
        return;
      }
      await invoke('set_app_path', { app: app === 'antigravity' ? antigravityRecoveryApp : app, path, validate: true });
      window.dispatchEvent(new Event('config-updated'));
      if (retry?.kind === 'configure') {
        advanceAppPathRequest();
        return;
      }
      if (retry?.kind === 'switchAccount' && retry.accountId) {
        const store = app === 'claude' ? useClaudeAccountStore
          : undefined;
        if (store) {
          await store.getState().switchAccount(retry.accountId);
        } else if (app === 'antigravity') {
          await invoke('switch_account', {
            accountId: retry.accountId,
            runtimeTarget: retry.runtimeTarget,
            launch: retry.launch,
          });
          await Promise.allSettled([
            useAccountStore.getState().fetchAccounts(),
            useAccountStore.getState().fetchCurrentAccount(antigravityRecoveryTarget),
          ]);
        }
      } else {
        const instanceId = retry?.kind === 'instance' || retry?.kind === 'launchOnly'
          ? retry.instanceId ?? '__default__' : '__default__';
        const instanceCommand = INSTANCE_START_COMMANDS[app];
        if (instanceCommand) {
          await invoke(instanceCommand, { instanceId });
        } else if (app === 'antigravity') {
          if (retry?.kind === 'launchOnly') {
            await invoke('antigravity_launch_current', { runtimeTarget: antigravityRecoveryTarget });
          } else {
            await invoke(antigravityInstanceStartCommand, { instanceId });
          }
        }
      }
      advanceAppPathRequest();
      setAppPathSetting(false);
    } catch (error) {
      if (isCodexInstanceAccountConflict(error)) {
        advanceAppPathRequest();
        setAppPathSetting(false);
        return;
      }
      console.error('设置应用路径失败:', error);
      setAppPathActionError((readMissingLaunchPathApp(error) || /^CLI_PATH_NOT_FOUND:/.test(String(error).replace(/^Error: /, '')))
        ? t('appPath.missing.invalidPath', { app: appPathMissingAppName })
        : String(error));
      setAppPathSetting(false);
    } finally {
      setAppPathSetting(false);
    }
  };

  const handleResetMissingAppPath = async () => {
    if (!appPathMissing || appPathSetting || appPathDetecting) return;
    const scanApp = appPathMissing.app === 'antigravity' ? antigravityRecoveryApp : appPathMissing.app;

    if (isWindowsPlatform() && !isCliPathApp(scanApp)) {
      setAppPathDetecting(true);
      setAppPathActionError('');
      setAppPathScanError('');
      try {
        const candidates = await invoke<AppLaunchCandidate[]>('scan_app_launch_targets', {
          app: scanApp,
        });
        setAppLaunchCandidates(candidates);
        if (appPathMissing.app === 'claude' && appPathMissing.retry?.kind === 'instance') {
          const hasMultiInstanceCandidate = candidates.some(
            (candidate) => candidate.supports_multi_instance,
          );
          if (!hasMultiInstanceCandidate && candidates.length > 0) {
            setAppPathScanError(
              t(
                'appPath.missing.claudeMultiInstanceRequiresExe',
                'Claude 应用多开需要真实 Claude.exe 路径；Microsoft Store 启动目标仅适用于默认桌面端。',
              ),
            );
          }
        }
        if (candidates.length === 0) {
          const detected = await invoke<string | null>('detect_app_path', { app: scanApp, force: true });
          if (detected) {
            setAppPathDraft(detected.trim());
            return;
          }
          setAppPathScanError(
            t('appPath.missing.scanEmptyGeneric', { app: appPathMissingAppName }),
          );
        }
      } catch (error) {
        console.error('Scanning client launch targets failed:', error);
        setAppPathScanError(String(error));
      } finally {
        setAppPathDetecting(false);
      }
      return;
    }
    setAppPathDetecting(true);
    try {
      const detected = isCliPathApp(scanApp) ? await readCliLaunchPath(scanApp, true)
        : await invoke<string | null>('detect_app_path', { app: scanApp, force: true });
      setAppPathActionError('');
      setAppPathScanError('');
      if (detected) setAppPathDraft(detected.trim());
      else setAppPathScanError(t('appPath.missing.scanEmptyGeneric', { app: appPathMissingAppName }));
    } catch (error) {
      console.error('自动探测应用路径失败:', error);
    } finally {
      setAppPathDetecting(false);
    }
  };

  const handleSelectAppLaunchCandidate = (candidate: AppLaunchCandidate) => {
    if (
      appPathMissing?.app === 'claude' &&
      appPathMissing.retry?.kind === 'instance' &&
      !candidate.supports_multi_instance
    ) {
      return;
    }
    setAppPathActionError('');
    setAppPathScanError('');
    setAppPathDraft(candidate.target);
  };

  // 监听窗口关闭请求事件
  useEffect(() => {
    let unlisten: UnlistenFn | undefined;

    listen<boolean>('window:close_requested', ({ payload }) => {
      setCloseDialogTrayVisible(payload);
    }).then((fn) => { unlisten = fn; });

    return () => {
      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  useEffect(() => subscribeTauriEvent<string>('accounts:refresh', ({ payload }) => {
    if (isAntigravityDeletionRefresh(payload)) {
      void refreshAfterAntigravityDeletion().then(() =>
        emitAccountsChanged({ platformId: 'antigravity', reason: 'delete' }),
      );
    }
  }), []);

  useEffect(() => subscribeTauriEvent('cursor:index-recovered', () => {
  }), []);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen('external:provider-import', (event) => {
      console.info('[ExternalImport][App] 收到 Tauri 事件 external:provider-import');
      void handleExternalProviderImportRawPayload(event.payload);
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      if (unlisten) {
        unlisten();
      }
    };
  }, [handleExternalProviderImportRawPayload]);

  useEffect(() => {
    let canceled = false;
    void invoke<unknown>('external_import_take_pending')
      .then((payload) => {
        if (canceled) return;
        if (!payload) {
          console.info('[ExternalImport][App] 启动时无待处理导入 payload');
          return;
        }
        console.info('[ExternalImport][App] 启动时读取到待处理导入 payload');
        void handleExternalProviderImportRawPayload(payload);
      })
      .catch((error) => {
        console.warn('[ExternalImport] 读取待处理导入请求失败:', error);
      });
    return () => {
      canceled = true;
    };
  }, [handleExternalProviderImportRawPayload]);

  // 窗口拖拽处理
  const handleDragStart = (event: ReactMouseEvent<HTMLDivElement>) => {
    if (event.button !== 0) {
      return;
    }
    void getCurrentWindow().startDragging().catch((error) => {
      console.warn('[Window] startDragging failed:', error);
    });
  };

  useEffect(() => {
    const handleRequestNavigate = (e: Event) => {
      const custom = e as CustomEvent<Page>;
      if (custom.detail) {
        setPage(custom.detail);
      }
    };
    window.addEventListener('app-request-navigate', handleRequestNavigate as EventListener);
    return () => {
      window.removeEventListener('app-request-navigate', handleRequestNavigate as EventListener);
    };
  }, []);

  useEffect(() => {
    const handleOpenPlatformLayout = (e: Event) => {
      const custom = e as CustomEvent<{ groupId?: string | null }>;
      const groupId =
        custom.detail && typeof custom.detail.groupId === 'string' && custom.detail.groupId.trim()
          ? custom.detail.groupId.trim()
          : null;
      setPlatformLayoutRequestedGroupId(groupId);
      setShowPlatformLayoutModal(true);
    };

    window.addEventListener('app-open-platform-layout', handleOpenPlatformLayout as EventListener);
    return () => {
      window.removeEventListener('app-open-platform-layout', handleOpenPlatformLayout as EventListener);
    };
  }, []);
  const suspenseFallback = (
    <div className="loading-state">
      {t('common.loading', '加载中...')}
    </div>
  );

  const appPathMissingAppName = appPathMissing
    ? appPathMissing.app === 'antigravity' && antigravityRecoveryApp === 'antigravity'
      ? 'Antigravity IDE'
      : isCliPathApp(appPathMissing.app) ? CLI_PATH_LABELS[appPathMissing.app] : APP_PATH_LABELS[appPathMissing.app]
    : '';
  const appPathMissingPathLabel = t('appPath.missing.pathLabel', { app: appPathMissingAppName });
  const appPathMissingBusy = appPathSetting || appPathDetecting;
  const claudeMultiInstanceNeedsExe =
    appPathMissing?.app === 'claude' && appPathMissing.retry?.kind === 'instance';

  return (
    <div
      className={`app-container dn-workspace${isWindowsPlatform() ? ' app-container-windows' : ''}${isLinux ? ' app-container-linux' : ''}${sideNavLayoutMode === 'classic' ? ' app-container-side-nav-classic' : ''}${sideNavLayoutMode === 'classic' && sideNavClassicCollapsed ? ' app-container-side-nav-classic-collapsed' : ''}`}
    >
      <AppBackground />
      <ClientInitializationStatus />
      {/* 版本跳跃通知（更新后首次启动） */}
      {versionJumpInfo && (
        <Suspense fallback={null}>
          <VersionJumpNotification info={versionJumpInfo} onClose={() => setVersionJumpInfo(null)} />
        </Suspense>
      )}
      <GlobalModal />
      <CodexSwitchProgressModal />
      <CodexCliDaemonNotice />
      <CodexInstanceLaunchProgressModal />
      <WindowsOperationDialog />

      {/* 关闭确认对话框 */}
      {closeDialogTrayVisible !== null && (
        <Suspense fallback={null}>
          <CloseConfirmDialog trayVisible={closeDialogTrayVisible} onClose={() => setCloseDialogTrayVisible(null)} />
        </Suspense>
      )}

      {appPathMissing && (
        <div className="modal-overlay" style={{ zIndex: 10100 }}>
          <div className="modal app-path-missing-modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h2>
                {appPathMissing.retry?.kind === 'configure'
                  ? appPathMissingPathLabel
                  : t('appPath.missing.title')}
              </h2>
              <button
                className="modal-close"
                onClick={closeMissingAppPath}
                aria-label={t('common.close', '关闭')}
                disabled={appPathMissingBusy}
              >
                <X size={16} />
              </button>
            </div>

            <div className="modal-body qs-body">
              <div className="qs-section">
                <p className="app-path-missing-desc">
                  {appPathMissing.retry?.kind === 'configure' ? t('appPath.missing.configureHint')
                    : isCliPathApp(appPathMissing.app) ? t('appPath.missing.cliHint', { app: appPathMissingAppName })
                    : t('appPath.missing.desc', { app: appPathMissingAppName })}
                </p>
                {appPathMissing.retry?.kind === 'launchOnly' && (
                  <p className="app-path-missing-hint">{t('appPath.missing.accountAlreadySwitched')}</p>
                )}
                {claudeMultiInstanceNeedsExe ? (
                  <p className="app-path-missing-hint">
                    {t(
                      'appPath.missing.claudeMultiInstanceRequiresExe',
                      'Claude 应用多开需要真实 Claude.exe 路径；Microsoft Store 启动目标仅适用于默认桌面端。',
                    )}
                  </p>
                ) : null}
              </div>

              <div className="qs-section">
                <div className="qs-section-header">
                  <FolderOpen size={15} />
                  <span>{appPathMissingPathLabel}</span>
                </div>
                <div className="qs-path-control">
                  <input
                    type="text"
                    className="qs-path-input"
                    aria-label={appPathMissingPathLabel}
                    autoFocus
                    value={appPathDraft}
                    placeholder={
                      appPathMissing.app === 'claude'
                        ? t(
                            'appPath.missing.claudeTargetPlaceholder',
                            'Claude.exe 路径或 shell:AppsFolder\\...',
                          )
                        : t('settings.general.codexAppPathPlaceholder', '默认路径')
                    }
                    onChange={(e) => {
                      setAppPathActionError('');
                      setAppPathScanError('');
                      setAppLaunchCandidates([]);
                      setAppPathDraft(e.target.value);
                    }}
                    disabled={appPathMissingBusy}
                  />
                  <div className="qs-path-actions">
                    <button
                      className="qs-btn"
                      onClick={handlePickMissingAppPath}
                      disabled={appPathMissingBusy}
                    >
                      {t('settings.general.codexPathSelect', '选择')}
                    </button>
                    <button
                      className="qs-btn"
                      onClick={handleResetMissingAppPath}
                      disabled={appPathMissingBusy}
                      title={
                        appPathDetecting
                          ? t('common.loading', '加载中...')
                          : isWindowsPlatform()
                            ? t('appPath.missing.scanApps', '检测运行中应用')
                            : t('settings.general.codexPathReset', '重置默认')
                      }
                    >
                      {isWindowsPlatform() ? (
                        appPathDetecting
                          ? t('common.loading', '加载中...')
                          : t('appPath.missing.scanApps', '检测运行中应用')
                      ) : (
                        <RefreshCw size={12} className={appPathDetecting ? 'spin' : undefined} />
                      )}
                    </button>
                  </div>
                </div>
                {isWindowsPlatform() ? (
                  <>
                    {appLaunchCandidates.length > 0 ? (
                      <div className="app-path-candidate-list">
                        {appLaunchCandidates.map((candidate) => (
                          <button
                            key={`${candidate.target_type}:${candidate.target}`}
                            type="button"
                            className={`app-path-candidate-item${
                              appPathDraft.trim() === candidate.target ? ' selected' : ''
                            }`}
                            onClick={() => handleSelectAppLaunchCandidate(candidate)}
                            disabled={
                              appPathMissingBusy ||
                              (claudeMultiInstanceNeedsExe && !candidate.supports_multi_instance)
                            }
                          >
                            <div className="app-path-candidate-main">
                              <span>{candidate.label || appPathMissingAppName}</span>
                              <span className="app-path-candidate-badge">
                                {candidate.target_type === 'windows_app'
                                  ? t('appPath.missing.windowsApp', 'Microsoft Store')
                                  : 'EXE'}
                              </span>
                            </div>
                            <div className="app-path-candidate-target">{candidate.target}</div>
                            {!candidate.supports_multi_instance ? (
                              <div className="app-path-candidate-note">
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
                  </>
                ) : null}
                {appPathScanError || appPathActionError ? (
                  <p className="app-path-missing-error">
                    {appPathScanError || appPathActionError}
                  </p>
                ) : null}
              </div>
            </div>

            <div className="modal-footer">
              <button
                className="btn btn-secondary"
                onClick={closeMissingAppPath}
                disabled={appPathMissingBusy}
              >
                {t('common.cancel', '取消')}
              </button>
              <button
                className="btn btn-primary"
                onClick={handleSaveMissingAppPath}
                disabled={appPathMissingBusy || (!appPathDraft.trim() && appPathMissing.retry?.kind !== 'configure')}
              >
                {t(appPathMissing.retry?.kind === 'configure' ? 'common.save' : 'appPath.missing.saveAndRetry')}
              </button>
            </div>
          </div>
        </div>
      )}
      
      {isLinux ? <LinuxWindowTitlebar /> : (
        <div className="drag-region" data-tauri-drag-region onMouseDown={handleDragStart} />
      )}

      {/* 左侧悬浮导航 */}
      <SideNav
        page={page}
        setPage={setPage}
        onOpenPlatformLayout={openPlatformLayoutModal}
        onOpenLogViewer={() => setShowLogViewer(true)}
      />


      <Suspense fallback={null}>
        <PlatformLayoutModal
          open={showPlatformLayoutModal}
          requestedEditGroupId={platformLayoutRequestedGroupId}
          onClose={() => {
            setShowPlatformLayoutModal(false);
            setPlatformLayoutRequestedGroupId(null);
          }}
        />
        <LogViewerModal
          open={showLogViewer}
          onClose={() => setShowLogViewer(false)}
        />
      </Suspense>

      <div className="main-wrapper">
        {/* overview 现在是合并后的账号总览页面 */}
        <Suspense fallback={suspenseFallback}>
          <VisibleBootPage when={page === 'agent-hub'}>
            <AgentHubPage />
          </VisibleBootPage>
          <VisibleBootPage when={page === 'ai-browser'}>
            <AiBrowserPage />
          </VisibleBootPage>
          <VisibleBootPage when={page === 'overview'}>
            <AccountsPage onNavigate={setPage} />
          </VisibleBootPage>
          <VisibleBootPage when={page === 'antigravity-usage'}>
            <AntigravityTokenUsagePage onNavigate={setPage} />
          </VisibleBootPage>
          {/* Codex suite: keep both pages mounted after first visit to avoid empty flash when switching. */}
          {shouldMountCodexSuite && (
            <Suspense fallback={page === 'codex' ? suspenseFallback : null}>
              <div
                className="app-page-keep-alive"
                hidden={page !== 'codex'}
                aria-hidden={page !== 'codex'}
              >
                <CodexAccountsPage />
                {page === 'codex' ? <BootReadyMarker /> : null}
              </div>
            </Suspense>
          )}
          {shouldMountCodexSuite && (
            <Suspense fallback={page === 'codex-api-service' ? suspenseFallback : null}>
              <div
                className="app-page-keep-alive"
                hidden={page !== 'codex-api-service'}
                aria-hidden={page !== 'codex-api-service'}
              >
                <CodexApiServicePage />
                {page === 'codex-api-service' ? <BootReadyMarker /> : null}
              </div>
            </Suspense>
          )}
          <VisibleBootPage when={page === 'claude'}>
            <ClaudeAccountsPage subPlatform="desktop" />
          </VisibleBootPage>
          <VisibleBootPage when={page === 'claude-cli'}>
            <ClaudeAccountsPage subPlatform="cli" />
          </VisibleBootPage>
          <VisibleBootPage when={page === 'instances'}>
            <InstancesPage onNavigate={setPage} />
          </VisibleBootPage>
          <VisibleBootPage when={page === 'settings'}>
            <SettingsPage />
          </VisibleBootPage>
        </Suspense>
        <CodexAccountServiceHost activePage={page === 'codex' || page === 'codex-api-service'} />
      </div>
    </div>
  );
}

function App() {
  return <>
    <MainApp />
    <CodexPathRecoveryDialog />
  </>;
}

export default App;
import { ClientInitializationStatus } from './components/ClientInitializationStatus';
