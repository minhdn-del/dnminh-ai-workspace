import { AlertCircle, RefreshCw } from 'lucide-react';
import { Button } from '../ui';
import { AppBackgroundSettings } from './settings/AppBackgroundSettings';
import { SettingsAntigravityPanel } from './settings/SettingsAntigravityPanel';
import { SettingsAppearancePanel } from './settings/SettingsAppearancePanel';
import { SettingsClaudePanel } from './settings/SettingsClaudePanel';
import { SettingsCommonPanel } from './settings/SettingsCommonPanel';
import { SettingsCodexPlatformPanel } from './SettingsCodexPlatformPanel';
import type { SettingsPageViewProps } from './SettingsPageView';
import './settings/Settings.css';

const PANELS = {
  general: SettingsCommonPanel,
  appearance: SettingsAppearancePanel,
  claude: SettingsClaudePanel,
  codex: SettingsCodexPlatformPanel,
  antigravity: SettingsAntigravityPanel,
};

/** The parts saved in the general config. They stay locked until that config has been read. */
export function SettingsGeneralPanel(props: SettingsPageViewProps) {
  const { activeTab, generalLoaded, generalLoadFailed, loadGeneralConfig, t } = props;
  if (activeTab === 'network' || activeTab === 'data' || activeTab === 'logs' || activeTab === 'about') return null;
  const Panel = PANELS[activeTab];
  return (
    <>
      {generalLoadFailed && (
        <div className="settings-load-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <span>{t('common.failed')}</span>
          <Button onClick={() => void loadGeneralConfig()}>
            <RefreshCw size={14} aria-hidden="true" />
            {t('common.refresh')}
          </Button>
        </div>
      )}
      <fieldset className="settings-general-fieldset" disabled={!generalLoaded} aria-busy={!generalLoaded}>
        <Panel key={activeTab} {...props} />
      </fieldset>
      {activeTab === 'appearance' && <AppBackgroundSettings />}
    </>
  );
}
