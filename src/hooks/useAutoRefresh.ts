import { hydrateDurableUiSettings } from '../utils/durableUiSettings';
import { readGeneralConfig } from '../utils/generalConfig';
import { createCodexAutomaticQuotaRefreshPredicate } from '../utils/codexAutoRefreshPlanScope';
import { listenSafely as listen, subscribeTauriEvent } from "../utils/tauriEventListener";
import { useCallback, useEffect, useRef, type MutableRefObject } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { type UnlistenFn } from "@tauri-apps/api/event";
import { useAccountStore } from '../stores/useAccountStore';
import { isPlatformDisabled } from '../stores/usePlatformLayoutStore';
import { useCodexAccountStore } from '../stores/useCodexAccountStore';
import { useClaudeAccountStore } from '../stores/useClaudeAccountStore';
import { getClaudeAccountDisplayEmail } from '../types/claude';
import {
  CURRENT_ACCOUNT_REFRESH_PREFERENCES_CHANGED_EVENT,
  loadCurrentAccountRefreshMinutesMap,
  getAccountRefreshMinutes,
  type CurrentAccountRefreshPlatform,
} from '../utils/currentAccountRefresh';
import {
  createAutoRefreshScheduler,
  type AutoRefreshSchedulerHandle,
  type AutoRefreshSchedulerTask,
} from '../utils/autoRefreshScheduler';
import {
  ACCOUNTS_CHANGED_EVENT,
  CURRENT_ACCOUNT_CHANGED_EVENT,
  type AccountSyncEventPayload,
} from '../utils/accountSyncEvents';
import { getAntigravityRuntimeTarget } from '../utils/antigravityRuntimeTarget';
import { refreshCodexApiKeyUsageForAccounts } from '../services/codexApiKeyUsageRefreshService';
import * as codexService from '../services/codexService';
import {
  getCodexAccountGroups,
  getCodexCustomQuotaRefreshAccountIdsByMinutes,
  getCodexInheritPlatformQuotaRefreshAccountIds,
  resolveCodexGroupQuotaAutoRefreshMinutes,
} from '../services/codexAccountGroupService';

interface GeneralConfig {
  language: string;
  theme: string;
  auto_refresh_minutes: number;
  codex_auto_refresh_minutes: number;
  codex_auto_refresh_plan_types?: string[];
  claude_auto_refresh_minutes: number;
  codex_sync_wsl: boolean;
  codex_wsl_config_dir: string;
  auto_switch_enabled: boolean;
  codex_auto_switch_enabled?: boolean;
  codex_quota_alert_enabled?: boolean;
  close_behavior: string;
  antigravity_app_path?: string;
  codex_app_path?: string;
  codex_launch_on_switch?: boolean;
}

interface PlatformRefreshDescriptor {
  key: CurrentAccountRefreshPlatform;
  label: string;
  intervalMinutes: number;
  currentMinutes: number;
  fullRefreshingRef: MutableRefObject<boolean>;
  currentRefreshingRef: MutableRefObject<boolean>;
  runFullRefresh: () => Promise<void>;
  runCurrentRefresh: () => Promise<void>;
}

const STARTUP_AUTO_REFRESH_SETUP_DELAY_MS = 2500;
const AUTO_REFRESH_TICK_MS = 5_000;
const AUTO_REFRESH_MAX_CONCURRENT = 1;
function minutesToMs(minutes: number): number {
  return minutes * 60 * 1000;
}

function buildEnabledPlatformsSummary(
  descriptors: PlatformRefreshDescriptor[],
): string {
  const fullSummary = descriptors
    .filter((descriptor) => descriptor.intervalMinutes > 0)
    .map((descriptor) => `${descriptor.key}=${descriptor.intervalMinutes}`);
  const currentSummary = descriptors
    .filter((descriptor) => descriptor.intervalMinutes > 0)
    .map((descriptor) => `${descriptor.key}:${descriptor.currentMinutes}`);

  const parts = [...fullSummary];
  if (currentSummary.length > 0) {
    parts.push(`current=${currentSummary.join('|')}`);
  }
  return parts.join(', ');
}

function resolveCurrentMinutes(
  platform: CurrentAccountRefreshPlatform,
  email: string | null,
  defaultMap: Record<CurrentAccountRefreshPlatform, number>,
): number {
  return email
    ? getAccountRefreshMinutes(platform, email, defaultMap[platform])
    : defaultMap[platform];
}

type OtherRefreshPlatform = Exclude<CurrentAccountRefreshPlatform, 'antigravity'>;

function getCurrentAccountEmails(): Record<OtherRefreshPlatform, string | null> {
  const getProviderEmail = <T extends { id: string; email?: string | null }>(
    store: { getState: () => { currentAccountId: string | null; accounts: T[] } },
    getDisplayEmail: (account: T) => string,
  ): string | null => {
    const state = store.getState();
    const account = state.accounts.find((a) => a.id === state.currentAccountId);
    if (!account) return null;
    return getDisplayEmail(account);
  };
  return {
    codex: useCodexAccountStore.getState().currentAccount?.email ?? null,
    claude: getProviderEmail(useClaudeAccountStore, getClaudeAccountDisplayEmail),
  };
}

export function useAutoRefresh() {

  const fetchCodexAccounts = useCodexAccountStore((state) => state.fetchAccounts);
  const fetchCurrentCodexAccount = useCodexAccountStore((state) => state.fetchCurrentAccount);
  const refreshAllClaudeQuotas = useClaudeAccountStore((state) => state.refreshAllTokens);
  const fetchCurrentClaudeAccountId = useClaudeAccountStore((state) => state.fetchCurrentAccountId);
  const refreshClaudeQuota = useClaudeAccountStore((state) => state.refreshToken);

  const codexRefreshingRef = useRef(false);
  const codexCurrentRefreshingRef = useRef(false);
  const claudeRefreshingRef = useRef(false);
  const claudeCurrentRefreshingRef = useRef(false);

  const schedulerRef = useRef<AutoRefreshSchedulerHandle | null>(null);
  const setupRunningRef = useRef(false);
  const setupPendingRef = useRef(false);
  const destroyedRef = useRef(false);

  const stopScheduler = useCallback(() => {
    schedulerRef.current?.stop();
    schedulerRef.current = null;
  }, []);

  const executeWithGuard = useCallback(
    async (
      refreshingRef: MutableRefObject<boolean>,
      task: () => Promise<void>,
      startMessage: string | null,
      errorMessage: string,
    ) => {
      if (refreshingRef.current) {
        return;
      }

      refreshingRef.current = true;
      try {
        if (startMessage) {
          console.log(startMessage);
        }
        await task();
      } catch (error) {
        console.error(errorMessage, error);
      } finally {
        refreshingRef.current = false;
      }
    },
    [],
  );

  const setupAutoRefresh = useCallback(async () => {
    const setupStartedAt = performance.now();
    console.log('[StartupPerf][AutoRefresh] setupAutoRefresh start');

    if (destroyedRef.current) {
      console.log('[StartupPerf][AutoRefresh] setupAutoRefresh aborted: destroyed flag set');
      return;
    }

    if (setupRunningRef.current) {
      setupPendingRef.current = true;
      console.log('[StartupPerf][AutoRefresh] setupAutoRefresh skipped: previous run still active');
      return;
    }

    setupRunningRef.current = true;

    try {
      do {
        setupPendingRef.current = false;

        try {
          const configInvokeStartedAt = performance.now();
          const config = await readGeneralConfig<GeneralConfig>();
          console.log(
            `[StartupPerf][AutoRefresh] get_general_config completed in ${(performance.now() - configInvokeStartedAt).toFixed(2)}ms`,
          );

          if (destroyedRef.current) {
            console.log('[StartupPerf][AutoRefresh] setupAutoRefresh aborted after config load: destroyed flag set');
            return;
          }

          await hydrateDurableUiSettings().catch(error => {
            console.warn('[AutoRefresh] Không đọc được tuỳ chọn làm mới:', error);
          });
          if (destroyedRef.current) {
            console.log('[StartupPerf][AutoRefresh] setupAutoRefresh aborted before scheduler setup: destroyed flag set');
            return;
          }

          if (destroyedRef.current) return;

          const currentRefreshMinutesMap = loadCurrentAccountRefreshMinutesMap();
          const currentAccountEmails = getCurrentAccountEmails();
          const eligibleCodexQuotaAccount = createCodexAutomaticQuotaRefreshPredicate(config.codex_auto_refresh_plan_types);
          const runProviderCurrentRefresh = async (
            fetchCurrentProviderAccountId: () => Promise<string | null>,
            refreshProviderToken: (accountId: string) => Promise<void>,
          ) => {
            const accountId = await fetchCurrentProviderAccountId();
            if (!accountId) {
              return;
            }
            await refreshProviderToken(accountId);
          };

          // Group quota policy: follow the platform / own interval / no refresh (highest priority)
          const codexGroups = await getCodexAccountGroups().catch(() => []);
          const codexCurrentAccount = useCodexAccountStore.getState().currentAccount;
          let codexCurrentMinutes = resolveCurrentMinutes(
            'codex',
            currentAccountEmails.codex,
            currentRefreshMinutesMap,
          );
          if (codexCurrentAccount?.id) {
            const group = codexGroups.find((item) =>
              item.accountIds.includes(codexCurrentAccount.id),
            );
            const policy = resolveCodexGroupQuotaAutoRefreshMinutes(group);
            if (policy === -1) {
              codexCurrentMinutes = -1;
            } else if (typeof policy === 'number' && policy > 0) {
              codexCurrentMinutes = policy;
            }
          }
          const codexCustomRefreshByMinutes =
            await getCodexCustomQuotaRefreshAccountIdsByMinutes().catch(
              () => new Map<number, string[]>(),
            );

          const descriptors: PlatformRefreshDescriptor[] = [
            {
              key: 'codex',
              label: 'Codex',
              intervalMinutes: config.codex_auto_refresh_minutes,
              currentMinutes: codexCurrentMinutes,
              fullRefreshingRef: codexRefreshingRef,
              currentRefreshingRef: codexCurrentRefreshingRef,
              runFullRefresh: async () => {
                try {
                  // The platform interval covers only ungrouped accounts and groups that follow it; other groups have their own task
                  const accounts = useCodexAccountStore.getState().accounts;
                  const refreshableIds = accounts
                    .filter(eligibleCodexQuotaAccount)
                    .map((account) => account.id);
                  const inheritIds =
                    await getCodexInheritPlatformQuotaRefreshAccountIds(refreshableIds);
                  if (inheritIds.length > 0) {
                    await codexService.refreshCodexQuotasBatch(inheritIds, {
                      respectGroupQuotaRefresh: true,
                      background: true,
                    });
                  }
                } finally {
                  await refreshCodexApiKeyUsageForAccounts(
                    useCodexAccountStore.getState().accounts,
                  ).catch((error) => {
                    console.error('[AutoRefresh] Codex API Key usage refresh failed:', error);
                  });
                  await fetchCodexAccounts();
                  await fetchCurrentCodexAccount();
                }
              },
              runCurrentRefresh: async () => {
                if (!useCodexAccountStore.getState().currentAccount?.id) {
                  await fetchCurrentCodexAccount();
                }
                if (!useCodexAccountStore.getState().currentAccount?.id) {
                  return;
                }
                try {
                  await invoke('refresh_current_codex_quota', { background: true });
                  await fetchCodexAccounts();
                  await fetchCurrentCodexAccount();
                } finally {
                  const currentAccount = useCodexAccountStore.getState().currentAccount;
                  if (currentAccount) {
                    await refreshCodexApiKeyUsageForAccounts([currentAccount]).catch((error) => {
                      console.error('[AutoRefresh] Codex API Key usage refresh failed:', error);
                    });
                  }
                }
              },
            },
            {
              key: 'claude',
              label: 'Claude',
              intervalMinutes: config.claude_auto_refresh_minutes,
              currentMinutes: resolveCurrentMinutes('claude', currentAccountEmails.claude, currentRefreshMinutesMap),
              fullRefreshingRef: claudeRefreshingRef,
              currentRefreshingRef: claudeCurrentRefreshingRef,
              runFullRefresh: async () => {
                await refreshAllClaudeQuotas();
              },
              runCurrentRefresh: async () => {
                await runProviderCurrentRefresh(fetchCurrentClaudeAccountId, refreshClaudeQuota);
              },
            },
          ];

          const tasks: AutoRefreshSchedulerTask[] = [];
          for (const descriptor of descriptors) {
            if (descriptor.intervalMinutes > 0) {
              console.log(`[AutoRefresh] ${descriptor.label} đang bật: mỗi ${descriptor.intervalMinutes} phút`);
              tasks.push({
                key: `full:${descriptor.key}`,
                label: `${descriptor.label} làm mới tất cả`,
                intervalMs: minutesToMs(descriptor.intervalMinutes),
                // A disabled platform does nothing at all (hiding only affects the display)
                shouldSkip: () => isPlatformDisabled(descriptor.key),
                run: () =>
                  executeWithGuard(
                    descriptor.fullRefreshingRef,
                    descriptor.runFullRefresh,
                    `[AutoRefresh] Bắt đầu làm mới ${descriptor.label}...`,
                    `[AutoRefresh] Làm mới ${descriptor.label} thất bại:`,
                  ),
              });
            } else {
              console.log(`[AutoRefresh] ${descriptor.label} đang tắt`);
            }

            if (descriptor.intervalMinutes > 0 && descriptor.currentMinutes > 0) {
              console.log(`[AutoRefresh] ${descriptor.label} làm mới tài khoản đang dùng: mỗi ${descriptor.currentMinutes} phút`);
              tasks.push({
                key: `current:${descriptor.key}`,
                label: `${descriptor.label} làm mới tài khoản đang dùng`,
                intervalMs: minutesToMs(descriptor.currentMinutes),
                shouldSkip: () =>
                  descriptor.fullRefreshingRef.current || isPlatformDisabled(descriptor.key),
                run: () =>
                  executeWithGuard(
                    descriptor.currentRefreshingRef,
                    descriptor.runCurrentRefresh,
                    null,
                    `[AutoRefresh] ${descriptor.label} làm mới tài khoản đang dùng thất bại:`,
                  ),
              });
            } else {
              console.log(`[AutoRefresh] ${descriptor.label} đã tắt làm mới tài khoản đang dùng${descriptor.currentMinutes === -1 ? ' (tắt theo tài khoản)' : ' (chưa bật tự làm mới hạn mức)'}`);
            }
          }

          // Groups with their own interval have their own schedule, even if the platform interval is off
          for (const [minutes, accountIds] of codexCustomRefreshByMinutes.entries()) {
            if (minutes <= 0 || accountIds.length === 0) {
              continue;
            }
            const uniqueIds = [...new Set(accountIds.filter(Boolean))];
            if (uniqueIds.length === 0) {
              continue;
            }
            console.log(
              `[AutoRefresh] Làm mới nhóm Codex theo giờ riêng: mỗi ${minutes} phút, accounts=${uniqueIds.length}`,
            );
            tasks.push({
              key: `full:codex-group:${minutes}`,
              label: `Làm mới nhóm Codex theo giờ riêng (${minutes}m)`,
              intervalMs: minutesToMs(minutes),
              // A disabled platform does nothing at all (hiding only affects the display)
              shouldSkip: () => isPlatformDisabled('codex'),
              run: () =>
                executeWithGuard(
                  codexRefreshingRef,
                  async () => {
                    try {
                      // The plan filter applies here too; manual refreshes and the current account are not affected
                      const accountById = new Map(useCodexAccountStore.getState().accounts.map((account) => [account.id, account]));
                      const eligibleIds = uniqueIds.filter((id) => {
                        const account = accountById.get(id);
                        return account && eligibleCodexQuotaAccount(account);
                      });
                      if (eligibleIds.length === 0) return;
                      await codexService.refreshCodexQuotasBatch(eligibleIds, {
                        respectGroupQuotaRefresh: false,
                        background: true,
                      });
                    } finally {
                      await fetchCodexAccounts();
                      await fetchCurrentCodexAccount();
                    }
                  },
                  `[AutoRefresh] Bắt đầu làm mới nhóm Codex theo giờ riêng (${minutes}m)...`,
                  `[AutoRefresh] Làm mới nhóm Codex theo giờ riêng thất bại (${minutes}m):`,
                ),
            });
          }

          if (destroyedRef.current) return;
          const scheduler = schedulerRef.current;
          if (scheduler) {
            scheduler.replaceTasks(tasks);
            scheduler.start();
          } else if (tasks.length > 0) {
            schedulerRef.current = createAutoRefreshScheduler(tasks, {
              tickMs: AUTO_REFRESH_TICK_MS,
              maxConcurrent: AUTO_REFRESH_MAX_CONCURRENT,
            });
            schedulerRef.current.start();
          }

          const enabledPlatforms = buildEnabledPlatformsSummary(descriptors);
          console.log(
            `[StartupPerf][AutoRefresh] setupAutoRefresh completed in ${(performance.now() - setupStartedAt).toFixed(2)}ms; enabled=${enabledPlatforms || 'none'}`,
          );
        } catch (err) {
          console.error('[AutoRefresh] Không tải được cấu hình:', err);
          console.error(
            `[StartupPerf][AutoRefresh] setupAutoRefresh failed after ${(performance.now() - setupStartedAt).toFixed(2)}ms:`,
            err,
          );
        }
      } while (setupPendingRef.current && !destroyedRef.current);
    } finally {
      setupRunningRef.current = false;
      console.log(
        `[StartupPerf][AutoRefresh] setupAutoRefresh exit after ${(performance.now() - setupStartedAt).toFixed(2)}ms`,
      );
    }
  }, [
    executeWithGuard,
    fetchCodexAccounts,
    fetchCurrentClaudeAccountId,
    fetchCurrentCodexAccount,
    refreshAllClaudeQuotas,
    refreshClaudeQuota,
  ]);

  useEffect(() => {
    let disposed = false;
    const unsubscribe = subscribeTauriEvent<AccountSyncEventPayload>(ACCOUNTS_CHANGED_EVENT, async ({ payload }) => {
      if (disposed || payload?.platformId !== 'antigravity' || payload.reason !== 'automatic-quota-refresh') {
        return;
      }
      const store = useAccountStore.getState();
      await store.fetchAccounts({ background: true });
      if (disposed) return;
      const selected = getAntigravityRuntimeTarget();
      await store.fetchCurrentAccount(selected === 'antigravity' ? 'antigravity_ide' : 'antigravity');
      if (!disposed) await store.fetchCurrentAccount(getAntigravityRuntimeTarget());
    });
    return () => {
      disposed = true;
      unsubscribe();
    };
  }, []);

  useEffect(() => {
    destroyedRef.current = false;
    let disposed = false;
    let unlistenCurrentAccount: UnlistenFn | undefined;
    let startupTimer = window.setTimeout(() => {
      startupTimer = 0;
      console.log(
        `[StartupPerf][AutoRefresh] deferred startup setup triggered after ${STARTUP_AUTO_REFRESH_SETUP_DELAY_MS}ms`,
      );
      void setupAutoRefresh();
    }, STARTUP_AUTO_REFRESH_SETUP_DELAY_MS);

    const handleConfigUpdate = () => {
      if (startupTimer) {
        window.clearTimeout(startupTimer);
        startupTimer = 0;
      }
      console.log('[AutoRefresh] Cấu hình đổi, đặt lại lịch chạy');
      void setupAutoRefresh();
    };

    window.addEventListener('config-updated', handleConfigUpdate);
    window.addEventListener(CURRENT_ACCOUNT_REFRESH_PREFERENCES_CHANGED_EVENT, handleConfigUpdate);
    void listen(CURRENT_ACCOUNT_CHANGED_EVENT, handleConfigUpdate).then((unlisten) => {
      if (disposed) {
        unlisten();
      } else {
        unlistenCurrentAccount = unlisten;
      }
    });

    return () => {
      disposed = true;
      destroyedRef.current = true;
      setupPendingRef.current = false;
      if (startupTimer) {
        window.clearTimeout(startupTimer);
      }
      stopScheduler();
      unlistenCurrentAccount?.();
      window.removeEventListener('config-updated', handleConfigUpdate);
      window.removeEventListener(CURRENT_ACCOUNT_REFRESH_PREFERENCES_CHANGED_EVENT, handleConfigUpdate);
    };
  }, [setupAutoRefresh, stopScheduler]);
}
