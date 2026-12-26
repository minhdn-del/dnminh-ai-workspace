import { AntigravityDesktopSettingsFields } from '../../components/antigravity/AntigravityDesktopSettings';
import { AutoSwitchAccountScopeSelector } from '../../components/AutoSwitchAccountScopeSelector';
import { PlatformLaunchPathField } from '../../components/PlatformLaunchPathField';
import type { SettingsPageViewProps } from '../SettingsPageView';
import { SettingsThreshold } from './SettingsPresetDropdowns';
import { SettingsGroup, SettingsNumber, SettingsRow, SettingsSwitchRow } from './SettingsRow';

export function SettingsAntigravityPanel(props: SettingsPageViewProps) {
  const {
    agFiveHourThreshold, agWeeklyThreshold, agWindowThresholdsEnabled, antigravityAccountGroups,
    antigravityDesktopSettings, antigravityDualSwitchNoRestartEnabled, antigravityLaunchOnSwitch,
    antigravityScopeAccounts, antigravityScopeTypeOptions, antigravitySeamlessSwitchUnlocked, autoRefresh,
    autoRefreshCustomMode, autoSwitchAccountScopeMode, autoSwitchCreditsEnabled, autoSwitchCreditsThreshold,
    autoSwitchCreditsThresholdCustomMode, autoSwitchEnabled, autoSwitchSelectedAccountIds, autoSwitchThreshold,
    autoSwitchThresholdCustomMode, quotaAlertEnabled, quotaAlertThreshold, quotaAlertThresholdCustomMode,
    renderPlatformQuotaAlertRows, renderPlatformRefreshRows, setAgFiveHourThreshold, setAgWeeklyThreshold,
    setAgWindowThresholdsEnabled, setAntigravityDesktopSettings, setAntigravityDualSwitchNoRestartEnabled,
    setAntigravityLaunchOnSwitch, setAutoRefresh, setAutoRefreshCustomMode, setAutoSwitchAccountScopeMode,
    setAutoSwitchCreditsEnabled, setAutoSwitchCreditsThreshold, setAutoSwitchCreditsThresholdCustomMode,
    setAutoSwitchEnabled, setAutoSwitchSelectedAccountIds, setAutoSwitchThreshold, setAutoSwitchThresholdCustomMode,
    setQuotaAlertEnabled, setQuotaAlertThreshold, setQuotaAlertThresholdCustomMode, t,
  } = props;
  const windowThresholds = [
    ['fiveHourThreshold', agFiveHourThreshold, setAgFiveHourThreshold],
    ['weeklyThreshold', agWeeklyThreshold, setAgWeeklyThreshold],
  ] as const;
  return (
    <div className="settings-panel">
      <SettingsGroup title={t('settings.groups.quota')}>
        {renderPlatformRefreshRows({
          platform: 'antigravity',
          title: t('settings.general.autoRefresh'),
          value: autoRefresh,
          setValue: setAutoRefresh,
          customMode: autoRefreshCustomMode,
          setCustomMode: setAutoRefreshCustomMode,
        })}
        {renderPlatformQuotaAlertRows({
          enabled: quotaAlertEnabled,
          setEnabled: setQuotaAlertEnabled,
          threshold: quotaAlertThreshold,
          setThreshold: setQuotaAlertThreshold,
          customMode: quotaAlertThresholdCustomMode,
          setCustomMode: setQuotaAlertThresholdCustomMode,
        })}
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.autoSwitch')}>
        <SettingsSwitchRow
          title={t('quickSettings.autoSwitch.enable')}
          hint={t('quickSettings.autoSwitch.hint')}
          checked={autoSwitchEnabled}
          onChange={setAutoSwitchEnabled}
        />
        {autoSwitchEnabled && (
          <>
            <SettingsRow title={t('quickSettings.autoSwitch.threshold')}>
              <SettingsThreshold
                ariaLabel={t('quickSettings.autoSwitch.threshold')}
                value={autoSwitchThreshold}
                setValue={setAutoSwitchThreshold}
                customMode={autoSwitchThresholdCustomMode}
                setCustomMode={setAutoSwitchThresholdCustomMode}
              />
            </SettingsRow>
            <SettingsSwitchRow
              title={t('quickSettings.autoSwitch.windowThresholdsEnable')}
              hint={t('quickSettings.autoSwitch.windowThresholdsHint')}
              checked={agWindowThresholdsEnabled}
              onChange={setAgWindowThresholdsEnabled}
            />
            {agWindowThresholdsEnabled && windowThresholds.map(([key, value, setValue]) => {
              const title = t(`quickSettings.autoSwitch.${key}`);
              return (
                <SettingsRow key={key} title={title}>
                  <SettingsNumber label={title} value={value || '5'} min={0} max={100} unit="%" onCommit={setValue} />
                </SettingsRow>
              );
            })}
            <SettingsSwitchRow
              title={t('quickSettings.autoSwitch.creditsEnable')}
              checked={autoSwitchCreditsEnabled}
              onChange={setAutoSwitchCreditsEnabled}
            />
            {autoSwitchCreditsEnabled && (
              <SettingsRow
                title={t('quickSettings.autoSwitch.creditsThreshold')}
                hint={t('quickSettings.autoSwitch.creditsThresholdDesc')}
              >
                <SettingsThreshold
                  ariaLabel={t('quickSettings.autoSwitch.creditsThreshold')}
                  value={autoSwitchCreditsThreshold}
                  setValue={setAutoSwitchCreditsThreshold}
                  customMode={autoSwitchCreditsThresholdCustomMode}
                  setCustomMode={setAutoSwitchCreditsThresholdCustomMode}
                  presets={['0', '5', '10', '20']}
                  defaultCustomValue="5"
                  unit=""
                  max={null}
                />
              </SettingsRow>
            )}
            <SettingsRow
              title={t('settings.general.autoSwitchAccountScope')}
              hint={t('settings.general.autoSwitchAccountScopeDesc')}
              wide
            >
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
            </SettingsRow>
          </>
        )}
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.onSwitch')}>
        <SettingsSwitchRow
          title={t('settings.general.antigravityLaunchOnSwitch')}
          hint={t('antigravityLaunch.quickSwitchSetting')}
          checked={antigravityLaunchOnSwitch}
          onChange={setAntigravityLaunchOnSwitch}
        />
        {antigravitySeamlessSwitchUnlocked && (
          <SettingsSwitchRow
            title={t('settings.general.antigravityDualSwitchNoRestart')}
            hint={t('settings.general.antigravityDualSwitchNoRestartDesc')}
            checked={antigravityDualSwitchNoRestartEnabled}
            onChange={setAntigravityDualSwitchNoRestartEnabled}
          />
        )}
        <div className="settings-row"><PlatformLaunchPathField target="antigravity" /></div>
        <div className="settings-row"><PlatformLaunchPathField target="antigravity_legacy" /></div>
        <div className="settings-row"><PlatformLaunchPathField target="antigravity_cli" /></div>
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.insideAntigravity')}>
        <AntigravityDesktopSettingsFields
          settings={antigravityDesktopSettings}
          variant="general"
          onChange={(updates) => setAntigravityDesktopSettings((current) => ({ ...current, ...updates }))}
        />
        <p className="settings-note">{t('antigravityLaunch.desktopSettingsHint')}</p>
      </SettingsGroup>
    </div>
  );
}
