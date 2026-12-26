import { useTranslation } from 'react-i18next';
import { SettingsDropdown } from './SettingsPresetDropdowns';

const PACKS = [
  ['default', 'Default'], ['nord', 'Nord'], ['tokyo-night', 'TokyoNight'],
  ['catppuccin', 'Catppuccin'], ['gruvbox', 'Gruvbox'],
  ['everforest', 'Everforest'], ['oled', 'Oled'],
] as const;

export function ThemeColorSetting({ value, onChange }: {
  value: string;
  onChange: (value: string) => void;
}) {
  const { t } = useTranslation();
  return (
    <SettingsDropdown
      value={value}
      options={PACKS.map(([key, label]): { value: string; label: string } => ({
        value: key, label: t(`settings.general.themeColor${label}`),
      }))}
      ariaLabel={t('settings.general.themeColor')}
      onChange={(next) => {
        onChange(next);
        document.documentElement.setAttribute('data-theme-color', next);
      }}
    />
  );
}
