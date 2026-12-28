import { PlatformLaunchPathField } from '../../components/PlatformLaunchPathField';
import type { SettingsPageViewProps } from '../SettingsPageView';
import { AppPathRow } from './AppPathRow';
import { SettingsGroup } from './SettingsRow';

export function SettingsClaudePanel(props: SettingsPageViewProps) {
  const {
    claudeAppPath, claudeAutoRefresh, claudeAutoRefreshCustomMode, claudeLaunchCandidates, claudeQuotaAlertEnabled,
    claudeQuotaAlertThreshold, claudeQuotaAlertThresholdCustomMode, getPathResetLabel,
    handlePickAppPath, handleResetAppPath, handleSelectClaudeLaunchCandidate, isAppPathResetDetecting,
    renderPlatformQuotaAlertRows, renderPlatformRefreshRows, setClaudeAppPath, setClaudeAutoRefresh,
    setClaudeAutoRefreshCustomMode, setClaudeQuotaAlertEnabled, setClaudeQuotaAlertThreshold,
    setClaudeQuotaAlertThresholdCustomMode, t,
  } = props;
  return (
    <div className="settings-panel">
      <SettingsGroup title={t('settings.groups.quota')}>
        {renderPlatformRefreshRows({
          platform: 'claude',
          title: t('settings.general.claudeAutoRefresh'),
          value: claudeAutoRefresh,
          setValue: setClaudeAutoRefresh,
          customMode: claudeAutoRefreshCustomMode,
          setCustomMode: setClaudeAutoRefreshCustomMode,
        })}
        {renderPlatformQuotaAlertRows({
          enabled: claudeQuotaAlertEnabled,
          setEnabled: setClaudeQuotaAlertEnabled,
          threshold: claudeQuotaAlertThreshold,
          setThreshold: setClaudeQuotaAlertThreshold,
          customMode: claudeQuotaAlertThresholdCustomMode,
          setCustomMode: setClaudeQuotaAlertThresholdCustomMode,
        })}
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.onSwitch')}>
        <AppPathRow
          title={t('settings.general.claudeAppPath')}
          hint={t('settings.general.claudeAppPathDesc')}
          value={claudeAppPath}
          placeholder={t('quickSettings.claude.appTargetPlaceholder')}
          onChange={setClaudeAppPath}
          onPick={() => void handlePickAppPath('claude')}
          onReset={() => void handleResetAppPath('claude')}
          resetLabel={getPathResetLabel()}
          detecting={isAppPathResetDetecting('claude')}
          candidates={claudeLaunchCandidates}
          onSelect={handleSelectClaudeLaunchCandidate}
          fallbackName="Claude Desktop"
          singleOnlyNote={t('appPath.missing.defaultOnly')}
        />
        <div className="settings-row"><PlatformLaunchPathField target="claude_cli" /></div>
      </SettingsGroup>
    </div>
  );
}
