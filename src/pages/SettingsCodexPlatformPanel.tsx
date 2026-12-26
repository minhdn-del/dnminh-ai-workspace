import { AutoSwitchAccountScopeSelector } from '../components/AutoSwitchAccountScopeSelector';
import { CodexAppEnhancementSettings } from '../components/codex/CodexAppEnhancementSettings';
import { CodexContextManagementControl } from '../components/codex/CodexContextManagementControl';
import { CodexQuotaHistorySettings } from '../components/codex/CodexQuotaHistorySettings';
import { CodexRequestPayloadSetting } from '../components/codex/CodexRequestPayloadSetting';
import { CodexSshSyncSettingsControl } from '../components/codex/CodexSshSyncSettingsControl';
import { CodexRefreshPlanScopeControl } from '../components/CodexRefreshPlanScopeControl';
import { Button } from '../ui';
import { DEFAULT_CODEX_OAUTH_APP_VERSION } from '../utils/codexOAuthClientVersion';
import type { SettingsPageViewProps } from './SettingsPageView';
import { AppPathRow } from './settings/AppPathRow';
import { SettingsDropdown } from './settings/SettingsPresetDropdowns';
import { SettingsGroup, SettingsNumber, SettingsRow, SettingsSwitchRow } from './settings/SettingsRow';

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
    renderPlatformRefreshRows,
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
  const alertThresholds = [
    ['shortCycle', codexQuotaAlertPrimaryThreshold, setCodexQuotaAlertPrimaryThreshold],
    ['weekly', codexQuotaAlertSecondaryThreshold, setCodexQuotaAlertSecondaryThreshold],
  ] as const;

  return (
    <div className="settings-panel">
      <SettingsGroup title={t('settings.groups.quota')}>
        {renderPlatformRefreshRows({
          platform: 'codex',
          title: t('settings.general.codexAutoRefresh'),
          value: codexAutoRefresh,
          setValue: setCodexAutoRefresh,
          customMode: codexAutoRefreshCustomMode,
          setCustomMode: setCodexAutoRefreshCustomMode,
        })}
        <CodexRefreshPlanScopeControl value={codexAutoRefreshPlanTypes} onChange={setCodexAutoRefreshPlanTypes} />
        <SettingsSwitchRow
          title={t('quickSettings.quotaAlert.enable')}
          hint={t('quickSettings.quotaAlert.hint')}
          checked={codexQuotaAlertEnabled}
          onChange={setCodexQuotaAlertEnabled}
        />
        {codexQuotaAlertEnabled && alertThresholds.map(([window, threshold, setThreshold]) => {
          const title = `${t('quickSettings.quotaAlert.threshold')}, ${t(`codex.thresholds.${window}`)}`;
          return (
            <SettingsRow key={window} title={title} hint={window === 'shortCycle' && t('codex.thresholds.windowHint')}>
              <SettingsNumber
                label={title}
                value={String(threshold)}
                min={0}
                max={100}
                unit="%"
                onCommit={(value) => setThreshold(Number(value))}
              />
            </SettingsRow>
          );
        })}
        <SettingsRow
          title={t('settings.general.codexAutoSwitchAccountScope')}
          hint={t('settings.general.codexAutoSwitchAccountScopeDesc', {
            status: codexAutoSwitchEnabled ? t('common.enabled') : t('common.disabled'),
          })}
          wide
        >
          <AutoSwitchAccountScopeSelector
            mode={codexAutoSwitchAccountScopeMode}
            onModeChange={setCodexAutoSwitchAccountScopeMode}
            selectedAccountIds={codexAutoSwitchSelectedAccountIds}
            onSelectedAccountIdsChange={setCodexAutoSwitchSelectedAccountIds}
            accounts={codexScopeAccounts}
            groups={codexGroups}
            useDialog
          />
        </SettingsRow>
        <CodexQuotaHistorySettings variant="settings-row" />
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.shown')}>
        <SettingsSwitchRow
          title={t('settings.general.codexLocalAccessEntryVisible')}
          hint={t('settings.general.codexLocalAccessEntryVisibleDesc')}
          checked={codexLocalAccessEntryVisible}
          onChange={setCodexLocalAccessEntryVisible}
        />
        <SettingsSwitchRow
          title={t('settings.general.codexHideRelayQuota')}
          hint={t('settings.general.codexHideRelayQuotaDesc')}
          checked={!codexHideRelayQuota}
          onChange={(shown) => setCodexHideRelayQuota(!shown)}
        />
        <SettingsSwitchRow
          title={t('settings.general.codexAppUiInjection')}
          hint={t('settings.general.codexAppUiInjectionDesc')}
          checked={codexAppUiInjectionEnabled}
          onChange={setCodexAppUiInjectionEnabled}
        />
        <CodexAppEnhancementSettings variant="settings" />
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.onSwitch')}>
        <SettingsSwitchRow
          title={t('settings.general.codexLaunchOnSwitch')}
          hint={t('settings.general.codexLaunchOnSwitchDesc')}
          checked={codexLaunchOnSwitch}
          onChange={setCodexLaunchOnSwitch}
        />
        <SettingsSwitchRow
          title={t('settings.general.codexAutoRestoreTakeoverOnLaunch')}
          hint={t('settings.general.codexAutoRestoreTakeoverOnLaunchDesc')}
          checked={codexAutoRestoreTakeoverOnLaunch}
          onChange={setCodexAutoRestoreTakeoverOnLaunch}
        />
        <SettingsRow
          title={t('settings.general.codexAutomaticSessionRepair')}
          hint={t('settings.general.codexAutomaticSessionRepairDesc')}
        >
          <SettingsDropdown
            value={codexAutomaticSessionRepair}
            ariaLabel={t('settings.general.codexAutomaticSessionRepair')}
            options={[
              { value: 'off', label: t('settings.general.codexAutomaticSessionRepairOff') },
              { value: 'index_only', label: t('settings.general.codexAutomaticSessionRepairIndexOnly') },
              { value: 'quick', label: t('settings.general.codexAutomaticSessionRepairQuick') },
            ]}
            onChange={setCodexAutomaticSessionRepair}
          />
        </SettingsRow>
        <AppPathRow
          title={t('settings.general.codexAppPath')}
          hint={t('settings.general.codexAppPathDesc')}
          value={codexAppPath}
          placeholder={t('settings.general.codexAppPathPlaceholder')}
          onChange={(value) => {
            setCodexLaunchCandidates([]);
            setCodexAppScanError('');
            setCodexAppPath(value);
          }}
          onPick={() => void handlePickAppPath('codex')}
          onReset={() => void handleResetAppPath('codex')}
          resetLabel={getPathResetLabel()}
          detecting={isAppPathResetDetecting('codex')}
          candidates={codexLaunchCandidates}
          onSelect={handleSelectCodexLaunchCandidate}
          fallbackName="Codex"
          error={codexAppScanError}
        />
        <SettingsSwitchRow
          title={t('settings.general.codexRestartSpecifiedAppOnSwitch')}
          hint={t('settings.general.codexRestartSpecifiedAppOnSwitchDesc')}
          checked={codexRestartSpecifiedAppOnSwitch}
          onChange={setCodexRestartSpecifiedAppOnSwitch}
        />
        {codexRestartSpecifiedAppOnSwitch && (
          <SettingsRow title={t('settings.general.codexSpecifiedAppPath')} wide>
            <input
              type="text"
              className="settings-input settings-input--path"
              aria-label={t('settings.general.codexSpecifiedAppPath')}
              value={codexSpecifiedAppPath}
              placeholder={t('settings.general.codexSpecifiedAppPathPlaceholder')}
              onChange={(event) => setCodexSpecifiedAppPath(event.target.value)}
            />
            <Button onClick={() => void handlePickCodexSpecifiedAppPath()}>
              {t('settings.general.codexPathSelect')}
            </Button>
            {codexSpecifiedAppPath && (
              <Button variant="quiet" onClick={() => setCodexSpecifiedAppPath('')}>
                {t('settings.general.codexSpecifiedAppPathClear')}
              </Button>
            )}
          </SettingsRow>
        )}
        <SettingsSwitchRow
          title={t('settings.general.codexSyncWsl')}
          hint={t('settings.general.codexSyncWslDesc')}
          checked={codexSyncWsl}
          onChange={setCodexSyncWsl}
        />
        {codexSyncWsl && (
          <SettingsRow title={t('settings.general.codexWslConfigDir')} wide>
            <input
              type="text"
              className="settings-input settings-input--path"
              aria-label={t('settings.general.codexWslConfigDir')}
              value={codexWslConfigDir}
              placeholder={t('settings.general.codexWslConfigDirPlaceholder')}
              onChange={(event) => setCodexWslConfigDir(event.target.value)}
            />
          </SettingsRow>
        )}
        <CodexSshSyncSettingsControl variant="settings" />
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.other')}>
        <CodexContextManagementControl variant="settings" />
        <SettingsRow
          title={t('settings.general.codexOAuthAppVersion')}
          hint={t('settings.general.codexOAuthAppVersionDesc', { version: DEFAULT_CODEX_OAUTH_APP_VERSION })}
        >
          <input
            type="text"
            className="settings-input"
            aria-label={t('settings.general.codexOAuthAppVersion')}
            value={codexOAuthAppVersion}
            placeholder={DEFAULT_CODEX_OAUTH_APP_VERSION}
            onChange={(event) => setCodexOAuthAppVersion(event.target.value)}
          />
        </SettingsRow>
        <CodexRequestPayloadSetting />
      </SettingsGroup>
    </div>
  );
}
