import { useTranslation } from 'react-i18next';
import { Button } from '../../ui';
import { SettingsRow } from './SettingsRow';

/** Opens the dialog that orders and groups the platforms; App.tsx owns the dialog. */
export function PlatformLayoutSetting() {
  const { t } = useTranslation();
  return (
    <SettingsRow title={t('settings.general.arrange')} hint={t('settings.general.arrangeDesc')}>
      <Button
        variant="quiet"
        onClick={() => window.dispatchEvent(new CustomEvent('app-open-platform-layout'))}
      >
        {t('settings.general.arrangeOpen')}
      </Button>
    </SettingsRow>
  );
}
