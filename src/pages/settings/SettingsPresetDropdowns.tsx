import { useTranslation } from 'react-i18next';
import { SingleSelectDropdown, type SingleSelectOption } from '../../components/SingleSelectDropdown';

interface SettingsDropdownProps {
  value: string;
  options: SingleSelectOption[];
  onChange: (value: string) => void;
  disabled?: boolean;
  ariaLabel?: string;
  className?: string;
  menuWidth?: number;
  menuMaxHeight?: number;
}

/** Dropdown used on the settings pages. */
export function SettingsDropdown({
  value,
  options,
  onChange,
  disabled = false,
  ariaLabel,
  className,
  menuWidth,
  menuMaxHeight = 280,
}: SettingsDropdownProps) {
  return (
    <SingleSelectDropdown
      value={value}
      options={options}
      onChange={onChange}
      disabled={disabled}
      ariaLabel={ariaLabel}
      className={['settings-dropdown', className ?? ''].filter(Boolean).join(' ')}
      menuWidth={menuWidth}
      menuMaxHeight={menuMaxHeight}
    />
  );
}

interface SettingsRefreshPresetDropdownProps {
  value: string;
  isPreset: boolean;
  setValue: (value: string) => void;
  setCustomMode: (enabled: boolean) => void;
  ariaLabel?: string;
}

/** Preset or custom refresh interval of a platform. */
export function SettingsRefreshPresetDropdown({
  value,
  isPreset,
  setValue,
  setCustomMode,
  ariaLabel,
}: SettingsRefreshPresetDropdownProps) {
  const { t } = useTranslation();
  const minutesLabel = t('settings.general.minutes');
  const options: SingleSelectOption[] = [
    ...(!isPreset ? [{ value, label: `${value} ${minutesLabel}` }] : []),
    { value: '-1', label: t('settings.general.autoRefreshDisabled') },
    { value: '2', label: `2 ${minutesLabel}` },
    { value: '5', label: `5 ${minutesLabel}` },
    { value: '10', label: `10 ${minutesLabel}` },
    { value: '15', label: `15 ${minutesLabel}` },
    { value: 'custom', label: t('settings.general.autoRefreshCustom') },
  ];

  return (
    <SettingsDropdown
      value={value}
      options={options}
      ariaLabel={ariaLabel}
      onChange={(nextValue) => {
        if (nextValue === 'custom') {
          setCustomMode(true);
          setValue(value !== '-1' ? value : '1');
          return;
        }
        setCustomMode(false);
        setValue(nextValue);
      }}
    />
  );
}

interface SettingsThresholdPresetDropdownProps {
  value: string;
  isPreset: boolean;
  setValue: (value: string) => void;
  setCustomMode: (enabled: boolean) => void;
  presets?: readonly string[];
  defaultCustomValue?: string;
  unit?: string;
  ariaLabel?: string;
}

/** Preset or custom threshold for quota alerts and automatic switching. */
export function SettingsThresholdPresetDropdown({
  value,
  isPreset,
  setValue,
  setCustomMode,
  presets = ['0', '20', '40', '60'],
  defaultCustomValue = '20',
  unit = '%',
  ariaLabel,
}: SettingsThresholdPresetDropdownProps) {
  const { t } = useTranslation();
  const options: SingleSelectOption[] = [
    ...(!isPreset ? [{ value, label: `${value}${unit}` }] : []),
    ...presets.map((preset) => ({ value: preset, label: `${preset}${unit}` })),
    { value: 'custom', label: t('settings.general.autoRefreshCustom') },
  ];

  return (
    <SettingsDropdown
      value={value}
      options={options}
      ariaLabel={ariaLabel}
      onChange={(nextValue) => {
        if (nextValue === 'custom') {
          setCustomMode(true);
          setValue(value || defaultCustomValue);
          return;
        }
        setCustomMode(false);
        setValue(nextValue);
      }}
    />
  );
}
