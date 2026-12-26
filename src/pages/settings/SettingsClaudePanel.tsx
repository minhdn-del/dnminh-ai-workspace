import { PlatformLaunchPathField } from '../../components/PlatformLaunchPathField';
import { Segmented } from '../../ui';
import { setClaudeQuotaDisplayRemainingEnabled } from '../../utils/claudeQuotaDisplayPreference';
import type { SettingsPageViewProps } from '../SettingsPageView';
import { AppPathRow } from './AppPathRow';
import { SettingsGroup, SettingsRow } from './SettingsRow';

export function SettingsClaudePanel(props: SettingsPageViewProps) {
  const {
    claudeAppPath, claudeAutoRefresh, claudeAutoRefreshCustomMode, claudeLaunchCandidates, claudeQuotaAlertEnabled,
    claudeQuotaAlertThreshold, claudeQuotaAlertThresholdCustomMode, claudeQuotaDisplayRemaining, getPathResetLabel,
    handlePickAppPath, handleResetAppPath, handleSelectClaudeLaunchCandidate, isAppPathResetDetecting,
    renderPlatformQuotaAlertRows, renderPlatformRefreshRows, setClaudeAppPath, setClaudeAutoRefresh,
    setClaudeAutoRefreshCustomMode, setClaudeQuotaAlertEnabled, setClaudeQuotaAlertThreshold,
    setClaudeQuotaAlertThresholdCustomMode, setClaudeQuotaDisplayRemaining, t,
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
        <SettingsRow
          title={t('settings.general.claudeQuotaDisplayRemaining')}
          hint={t('settings.general.claudeQuotaDisplayRemainingDesc')}
          wide
        >
          <Segmented
            compact
            label={t('settings.general.claudeQuotaDisplayRemaining')}
            value={claudeQuotaDisplayRemaining ? 'remaining' : 'used'}
            options={[
              { value: 'remaining', label: t('settings.general.quotaRemaining') },
              { value: 'used', label: t('settings.general.quotaUsed') },
            ]}
            onValueChange={(value) => {
              setClaudeQuotaDisplayRemaining(value === 'remaining');
              setClaudeQuotaDisplayRemainingEnabled(value === 'remaining');
            }}
          />
        </SettingsRow>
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
