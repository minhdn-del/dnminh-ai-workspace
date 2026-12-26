import { useTranslation } from 'react-i18next';
import { MENU_VISIBLE_PLATFORM_IDS, PLATFORM_PAGE_MAP } from '../../types/platform';
import { getPlatformLabel } from '../../utils/platformMeta';
import { SettingsDropdown } from './SettingsPresetDropdowns';
import { SettingsRow } from './SettingsRow';

export function StartupPageSetting({ value, onChange }: {
  value: string;
  onChange: (value: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <SettingsRow title={t('settings.general.startupPage')}>
      <SettingsDropdown
        value={value === 'dashboard' ? 'agent-hub' : value === 'antigravity' || value === 'antigravity-ide' ? 'overview' : value}
        onChange={onChange}
        ariaLabel={t('settings.general.startupPage')}
        options={[
          { value: 'last', label: t('settings.general.startupPageLast') },
          { value: 'agent-hub', label: t('settings.general.startupPageHub') },
          { value: 'ai-browser', label: t('nav.aiBrowser') },
          ...MENU_VISIBLE_PLATFORM_IDS.map((platform) => ({
            value: PLATFORM_PAGE_MAP[platform] as string,
            label: platform === 'codex_api_service'
              ? t('settings.general.startupPageCodexApi') : getPlatformLabel(platform, t),
          })),
          { value: 'instances', label: t('nav.instances') },
          { value: 'settings', label: t('nav.settings') },
        ]}
      />
    </SettingsRow>
  );
}
