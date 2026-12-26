import { Segmented } from '../../ui';
import { UI_SCALE_OPTION_STRINGS } from '../../utils/uiScale';
import type { SettingsPageViewProps } from '../SettingsPageView';
import { SettingsDropdown } from './SettingsPresetDropdowns';
import { SettingsGroup, SettingsRow, SettingsSwitchRow } from './SettingsRow';
import { ThemeColorSetting } from './ThemeColorSetting';

/** What the app looks like. The background is stored elsewhere and drawn below this panel. */
export function SettingsAppearancePanel({
  reducedMotionEnabled, setReducedMotionEnabled, setTheme, setThemeColor, setUiScale, t, theme, themeColor, uiScale,
}: SettingsPageViewProps) {
  return (
    <div className="settings-panel">
      <SettingsGroup title={t('settings.groups.display')}>
        <SettingsRow title={t('settings.general.theme')} wide>
          <Segmented
            compact
            label={t('settings.general.theme')}
            value={theme}
            options={[
              { value: 'dark', label: t('settings.general.themeDark') },
              { value: 'light', label: t('settings.general.themeLight') },
              { value: 'system', label: t('settings.general.themeSystem') },
            ]}
            onValueChange={setTheme}
          />
        </SettingsRow>
        <SettingsRow title={t('settings.general.themeColor')} hint={t('settings.general.themeColorDesc')}>
          <ThemeColorSetting value={themeColor} onChange={setThemeColor} />
        </SettingsRow>
        <SettingsSwitchRow
          title={t('settings.general.reducedMotion')}
          hint={t('settings.general.reducedMotionDesc')}
          checked={reducedMotionEnabled}
          onChange={setReducedMotionEnabled}
        />
        <SettingsRow title={t('settings.general.uiScale')} hint={t('settings.general.uiScaleDesc')}>
          <SettingsDropdown
            value={uiScale}
            options={UI_SCALE_OPTION_STRINGS.map((value) => ({
              value,
              label: `${Math.round(Number.parseFloat(value) * 100)}%`,
            }))}
            onChange={setUiScale}
            ariaLabel={t('settings.general.uiScale')}
          />
        </SettingsRow>
      </SettingsGroup>
    </div>
  );
}
