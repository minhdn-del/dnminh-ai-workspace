import { invoke } from '@tauri-apps/api/core';
import { useState } from 'react';
import { CloseConfirmDialog } from '../../components/CloseConfirmDialog';
import { Button, Segmented } from '../../ui';
import { useUiConfigStore } from '../../stores/useUiConfigStore';
import type { SettingsPageViewProps } from '../SettingsPageView';
import { PlatformLayoutSetting } from './PlatformLayoutSetting';
import { SettingsDropdown } from './SettingsPresetDropdowns';
import { SettingsGroup, SettingsRow, SettingsSwitchRow } from './SettingsRow';
import { StartupPageSetting } from './StartupPageSetting';
import { readAccountsOverviewFilterPersistenceEnabled, setAccountsOverviewFilterPersistenceEnabled } from '../../utils/accountsOverviewFilterPersistence';

/** One switch for every account screen. Each screen can still differ in its own quick settings. */
const FILTER_SCOPES = ['claude', 'codex', 'antigravity'];

export function SettingsCommonPanel(props: SettingsPageViewProps) {
  const {
    appAutoLaunchEnabled, autoImportFromLocalEnabled, autoImportScanBusy, autoImportScanSeqRef, autoImportScanStatus,
    closeBehavior, defaultTerminal, rememberMainWindowState, setAppAutoLaunchEnabled, setAutoImportFromLocalEnabled,
    setAutoImportScanBusy, setAutoImportScanStatus, setCloseBehavior, setDefaultTerminal, setRememberMainWindowState,
    setShowTrayIcon, setStartupMinimized, setStartupPage, setTokenKeeperEnabled, showTrayIcon, startupMinimized,
    startupPage, t, terminalOptions, tokenKeeperEnabled,
  } = props;
  const { timeDisplayMode, setTimeDisplayMode } = useUiConfigStore();
  const [asking, setAsking] = useState(false);
  const [rememberFilters, setRememberFilters] = useState(() => FILTER_SCOPES.every(readAccountsOverviewFilterPersistenceEnabled));
  const changeRememberFilters = (on: boolean) => {
    setRememberFilters(on);
    for (const scope of FILTER_SCOPES) setAccountsOverviewFilterPersistenceEnabled(scope, on);
  };

  const scanLocalAccounts = async (scanSeq: number) => {
    const current = () => autoImportScanSeqRef.current === scanSeq;
    try {
      // The settings are saved with a 300 ms debounce; scan after that
      await new Promise((resolve) => window.setTimeout(resolve, 450));
      if (!current()) return;
      const result = await invoke<{
        scanned: number;
        imported: number;
        failed: number;
        platforms: string[];
      }>('scan_auto_local_import');
      if (!current()) return;
      if (result.imported > 0) {
        setAutoImportScanStatus(t('settings.general.autoImportFromLocalScanDone', {
          imported: result.imported,
          scanned: result.scanned,
        }));
      } else {
        setAutoImportScanStatus(t(result.failed > 0
          ? 'settings.general.autoImportFromLocalScanPartial'
          : 'settings.general.autoImportFromLocalScanEmpty'));
      }
    } catch (error) {
      if (!current()) return;
      console.error('Không quét được tài khoản trên máy:', error);
      setAutoImportScanStatus(t('settings.general.autoImportFromLocalScanFailed', { error: String(error) }));
    } finally {
      if (current()) setAutoImportScanBusy(false);
    }
  };

  const changeAutoImport = (enabled: boolean) => {
    setAutoImportFromLocalEnabled(enabled);
    // Every switch starts a new number, so a running scan cannot report after it was turned off
    const scanSeq = ++autoImportScanSeqRef.current;
    if (!enabled) {
      setAutoImportScanBusy(false);
      setAutoImportScanStatus(autoImportScanBusy ? t('settings.general.autoImportFromLocalScanCancelled') : '');
      return;
    }
    setAutoImportScanBusy(true);
    setAutoImportScanStatus(t('settings.general.autoImportFromLocalScanning'));
    void scanLocalAccounts(scanSeq);
  };

  return (
    <div className="settings-panel">
      <SettingsGroup title={t('settings.groups.openClose')}>
        <StartupPageSetting value={startupPage} onChange={setStartupPage} />
        <SettingsSwitchRow
          title={t('settings.general.appAutoLaunch')}
          hint={t('settings.general.appAutoLaunchDesc')}
          checked={appAutoLaunchEnabled}
          onChange={setAppAutoLaunchEnabled}
        />
        <SettingsSwitchRow
          title={t('settings.general.startupMinimized')}
          hint={t('settings.general.startupMinimizedDesc')}
          checked={startupMinimized}
          onChange={setStartupMinimized}
        />
        <SettingsRow title={t('settings.general.closeBehavior')} wide>
          <Segmented
            compact
            label={t('settings.general.closeBehavior')}
            value={closeBehavior}
            options={[
              { value: 'ask', label: t('settings.general.closeBehaviorAsk') },
              { value: 'minimize', label: t('settings.general.closeBehaviorMinimize') },
              { value: 'quit', label: t('settings.general.closeBehaviorQuit') },
            ]}
            onValueChange={setCloseBehavior}
          />
        </SettingsRow>
        <SettingsRow title={t('settings.general.closePreview')} hint={t('settings.general.closePreviewDesc')}>
          <Button variant="quiet" onClick={() => setAsking(true)}>{t('settings.general.closePreviewShow')}</Button>
        </SettingsRow>
        <SettingsSwitchRow
          title={t('settings.general.rememberMainWindowState')}
          checked={rememberMainWindowState}
          onChange={setRememberMainWindowState}
        />
        <SettingsSwitchRow
          title={t('settings.general.showTrayIcon')}
          hint={t('settings.general.showTrayIconDesc')}
          checked={showTrayIcon}
          onChange={setShowTrayIcon}
        />
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.accounts')}>
        <SettingsSwitchRow
          title={t('settings.general.tokenKeeper')}
          hint={t('settings.general.tokenKeeperDesc')}
          checked={tokenKeeperEnabled}
          onChange={setTokenKeeperEnabled}
        />
        <SettingsSwitchRow
          title={t('settings.general.autoImportFromLocal')}
          hint={<span role="status">{autoImportScanStatus || t('settings.general.autoImportFromLocalDesc')}</span>}
          checked={autoImportFromLocalEnabled}
          onChange={changeAutoImport}
        />
        <SettingsSwitchRow title={t('settings.general.rememberFilters')} checked={rememberFilters} onChange={changeRememberFilters} />
        <SettingsRow title={t('settings.general.timeDisplayMode')} wide>
          <Segmented
            compact
            label={t('settings.general.timeDisplayMode')}
            value={timeDisplayMode}
            options={[
              { value: 'refresh', label: t('accounts.refreshTime') },
              { value: 'switch', label: t('accounts.lastSwitchTime') },
            ]}
            onValueChange={setTimeDisplayMode}
          />
        </SettingsRow>
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.tools')}>
        <SettingsRow title={t('settings.general.defaultTerminal')} hint={t('settings.general.defaultTerminalDesc')}>
          <SettingsDropdown
            value={defaultTerminal}
            options={terminalOptions}
            onChange={setDefaultTerminal}
            ariaLabel={t('settings.general.defaultTerminal')}
          />
        </SettingsRow>
        <PlatformLayoutSetting />
      </SettingsGroup>
      {asking && <CloseConfirmDialog preview trayVisible={showTrayIcon} onClose={() => setAsking(false)} />}
    </div>
  );
}
