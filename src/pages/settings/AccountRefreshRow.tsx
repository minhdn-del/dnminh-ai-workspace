import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, Dialog } from '../../ui';
import { SettingsDropdown } from './SettingsPresetDropdowns';
import { SettingsNumber, SettingsRow } from './SettingsRow';

const PRESETS = ['1', '2', '5', '10', '15'];

interface AccountRefreshRowProps {
  accounts: readonly { id: string; email: string; displayLabel?: string }[];
  /** Minutes by account email; -1 turns the refresh off, no entry follows the platform. */
  overrides: Readonly<Record<string, number>>;
  /** `inherit`, or the number of minutes. */
  onChange: (email: string, value: string) => void;
}

/** One row that says how many accounts have their own interval, and a dialog to set them. */
export function AccountRefreshRow({ accounts, overrides, onChange }: AccountRefreshRowProps) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [typing, setTyping] = useState<string | null>(null);
  const title = t('settings.general.accountLevelRefreshTitle');
  const minutes = t('settings.general.minutes');
  const count = Object.keys(overrides).length;
  const close = () => {
    setTyping(null);
    setOpen(false);
  };

  return (
    <SettingsRow
      title={title}
      hint={count > 0
        ? t('settings.general.accountLevelRefreshSummaryActive', { count })
        : t('settings.general.accountLevelRefreshSummary')}
    >
      <Button variant="quiet" onClick={() => setOpen(true)}>{t('settings.general.accountLevelRefreshOpen')}</Button>
      <Dialog
        open={open}
        onClose={close}
        title={title}
        description={t('settings.general.accountLevelRefreshDesc')}
        closeLabel={t('common.close')}
        footer={<Button variant="primary" onClick={close}>{t('common.done')}</Button>}
      >
        <div className="settings-group">
          {accounts.map(({ id, email, displayLabel }) => {
            const name = displayLabel || email;
            const value = overrides[email] === undefined ? 'inherit' : String(overrides[email]);
            const known = value === 'inherit' || value === '-1' || PRESETS.includes(value);
            return (
              <SettingsRow key={id} title={name}>
                {typing === email ? (
                  <SettingsNumber
                    label={name}
                    value={value === 'inherit' || value === '-1' ? '1' : value}
                    min={1}
                    max={999}
                    unit={minutes}
                    onCommit={(next) => {
                      onChange(email, next);
                      setTyping(null);
                    }}
                  />
                ) : (
                  <SettingsDropdown
                    ariaLabel={name}
                    value={value}
                    options={[
                      { value: 'inherit', label: t('settings.general.accountLevelRefreshInherit') },
                      { value: '-1', label: t('settings.general.autoRefreshDisabled') },
                      ...PRESETS.map((preset) => ({ value: preset, label: `${preset} ${minutes}` })),
                      ...(known ? [] : [{ value, label: `${value} ${minutes}` }]),
                      { value: 'custom', label: t('settings.general.autoRefreshCustom') },
                    ]}
                    onChange={(next) => {
                      if (next === 'custom') setTyping(email);
                      else onChange(email, next);
                    }}
                  />
                )}
              </SettingsRow>
            );
          })}
        </div>
      </Dialog>
    </SettingsRow>
  );
}
