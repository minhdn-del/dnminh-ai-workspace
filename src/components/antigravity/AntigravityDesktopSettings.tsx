import { useTranslation } from 'react-i18next';
import { SingleSelectDropdown } from '../SingleSelectDropdown';
import './AntigravityDesktopSettings.css';

export interface AntigravityDesktopSettings {
  antigravity_desktop_layout: 'software_engineering' | 'knowledge_work';
  antigravity_desktop_permission: 'request_review' | 'default' | 'auto' | 'turbo';
  antigravity_desktop_quota_capsule_enabled: boolean;
}

const clientDefaults: AntigravityDesktopSettings = {
  antigravity_desktop_layout: 'software_engineering',
  antigravity_desktop_permission: 'request_review',
  antigravity_desktop_quota_capsule_enabled: false,
};

export function readAntigravityDesktopSettings(config?: Partial<AntigravityDesktopSettings>): AntigravityDesktopSettings {
  return {
    antigravity_desktop_layout: config?.antigravity_desktop_layout ?? 'software_engineering',
    antigravity_desktop_permission: config?.antigravity_desktop_permission ?? 'auto',
    antigravity_desktop_quota_capsule_enabled: config?.antigravity_desktop_quota_capsule_enabled ?? true,
  };
}

interface FieldsProps {
  settings: AntigravityDesktopSettings;
  onChange: (updates: Partial<AntigravityDesktopSettings>) => void;
  variant: 'general' | 'quick';
  disabled?: boolean;
}

export function AntigravityDesktopSettingsFields({ settings, onChange, variant, disabled }: FieldsProps) {
  const { t } = useTranslation();
  const fields = [
    {
      key: 'layout',
      label: t('antigravityLaunch.desktopLayout'),
      value: settings.antigravity_desktop_layout,
      options: [
        { value: 'software_engineering', label: t('antigravityLaunch.desktopLayoutEngineering') },
        { value: 'knowledge_work', label: t('antigravityLaunch.desktopLayoutKnowledge') },
      ],
      set: (value: string) => onChange({ antigravity_desktop_layout: value as AntigravityDesktopSettings['antigravity_desktop_layout'] }),
    },
    {
      key: 'permission',
      label: t('antigravityLaunch.desktopPermission'),
      value: settings.antigravity_desktop_permission,
      options: [
        { value: 'request_review', label: t('antigravityLaunch.desktopPermissionReview') },
        { value: 'default', label: t('antigravityLaunch.desktopPermissionDefault') },
        { value: 'auto', label: t('antigravityLaunch.desktopPermissionAuto') },
        { value: 'turbo', label: t('antigravityLaunch.desktopPermissionTurbo') },
      ],
      set: (value: string) => onChange({ antigravity_desktop_permission: value as AntigravityDesktopSettings['antigravity_desktop_permission'] }),
    },
    {
      key: 'quotaCapsule',
      label: t('antigravityLaunch.desktopQuotaCapsule'),
      value: settings.antigravity_desktop_quota_capsule_enabled ? 'enabled' : 'disabled',
      options: [
        { value: 'enabled', label: t('common.enabled') },
        { value: 'disabled', label: t('common.disabled') },
      ],
      set: (value: string) => onChange({ antigravity_desktop_quota_capsule_enabled: value === 'enabled' }),
    },
  ];
  const classes = {
    general: ['settings-row', 'row-label row-title', 'row-control', 'settings-dropdown'],
    quick: ['qs-row', 'qs-row-label', 'qs-row-control', 'qs-dropdown'],
  }[variant];
  const [rowClass, labelClass, controlClass, dropdownClass] = classes;
  const restoreLabel = t('antigravityLaunch.restoreDesktopDefaults');

  return (
    <>
      {fields.map(field => (
        <div className={rowClass} key={field.key}>
          <span className={labelClass} title={field.label}>{field.label}</span>
          <div className={controlClass}>
            <SingleSelectDropdown
              className={dropdownClass}
              ariaLabel={field.label}
              disabled={disabled}
              options={field.options}
              value={field.value}
              onChange={field.set}
            />
          </div>
        </div>
      ))}
      <div className={rowClass}>
        <button
          type="button"
          className="btn btn-secondary btn-sm antigravity-desktop-restore"
          disabled={disabled}
          onClick={() => onChange(clientDefaults)}
          title={restoreLabel}
        >
          <span>{restoreLabel}</span>
        </button>
      </div>
    </>
  );
}
