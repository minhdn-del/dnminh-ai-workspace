import { useTranslation } from 'react-i18next';
import { Select, type SelectOption } from '../../ui';
import { SettingsNumber } from './SettingsRow';

interface SettingsDropdownProps<T extends string> {
  value: T;
  options: readonly SelectOption<T>[];
  onChange: (value: T) => void;
  disabled?: boolean;
  ariaLabel: string;
}

/** Dropdown used on the settings pages. */
export function SettingsDropdown<T extends string>({
  value, options, onChange, disabled, ariaLabel,
}: SettingsDropdownProps<T>) {
  return (
    <Select
      className="settings-select-field"
      label={ariaLabel}
      value={value}
      options={options}
      onValueChange={onChange}
      disabled={disabled}
      placement="bottom-end"
    />
  );
}

interface PresetProps {
  value: string;
  /** The box to type a number of your own is open. */
  customMode: boolean;
  setValue: (value: string) => void;
  setCustomMode: (enabled: boolean) => void;
  ariaLabel: string;
}

/** Refresh interval in minutes: a preset, off, or a number of your own. */
export function SettingsRefreshInterval({
  value, customMode, setValue, setCustomMode, ariaLabel,
  presets = ['2', '5', '10', '15'], allowOff = true, disabled = false,
}: PresetProps & {
  presets?: readonly string[];
  allowOff?: boolean;
  disabled?: boolean;
}) {
  const { t } = useTranslation();
  const minutes = t('settings.general.minutes');
  const off = { value: '-1', label: t('settings.general.autoRefreshDisabled') };

  if (disabled) {
    return <SettingsDropdown value="-1" options={[off]} onChange={() => {}} disabled ariaLabel={ariaLabel} />;
  }
  if (customMode) {
    return (
      <SettingsNumber
        label={ariaLabel}
        value={value}
        min={1}
        max={999}
        unit={minutes}
        placeholder={t('quickSettings.inputMinutes')}
        onCommit={(next) => {
          setValue(next);
          setCustomMode(false);
        }}
      />
    );
  }
  const known = presets.includes(value) || (allowOff && value === '-1');
  return (
    <SettingsDropdown
      value={value}
      ariaLabel={ariaLabel}
      options={[
        ...(known ? [] : [{ value, label: `${value} ${minutes}` }]),
        ...(allowOff ? [off] : []),
        ...presets.map((preset) => ({ value: preset, label: `${preset} ${minutes}` })),
        { value: 'custom', label: t('settings.general.autoRefreshCustom') },
      ]}
      onChange={(next) => {
        if (next === 'custom') {
          setCustomMode(true);
          setValue(value && value !== '-1' ? value : '1');
          return;
        }
        setCustomMode(false);
        setValue(next);
      }}
    />
  );
}

/** Threshold for quota alerts and automatic switching: a preset or a number of your own. */
export function SettingsThreshold({
  value, customMode, setValue, setCustomMode, ariaLabel,
  presets = ['0', '20', '40', '60'], defaultCustomValue = '20', unit = '%', max = 100,
}: PresetProps & {
  presets?: readonly string[];
  defaultCustomValue?: string;
  unit?: string;
  /** `null` for amounts without an upper end. */
  max?: number | null;
}) {
  const { t } = useTranslation();
  if (customMode) {
    return (
      <SettingsNumber
        label={ariaLabel}
        value={value}
        min={0}
        max={max ?? undefined}
        unit={unit}
        onCommit={(next) => {
          setValue(next);
          setCustomMode(false);
        }}
      />
    );
  }
  return (
    <SettingsDropdown
      value={value}
      ariaLabel={ariaLabel}
      options={[
        ...(presets.includes(value) ? [] : [{ value, label: `${value}${unit}` }]),
        ...presets.map((preset) => ({ value: preset, label: `${preset}${unit}` })),
        { value: 'custom', label: t('settings.general.autoRefreshCustom') },
      ]}
      onChange={(next) => {
        if (next === 'custom') {
          setCustomMode(true);
          setValue(value || defaultCustomValue);
          return;
        }
        setCustomMode(false);
        setValue(next);
      }}
    />
  );
}
