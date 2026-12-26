import { useTranslation } from 'react-i18next';
import { openCodexPage } from '../../components/codex/openCodexPage';
import { Button } from '../../ui';
import { SettingsRow } from './SettingsRow';

/** Opens the dialog that orders and groups the platforms; App.tsx owns the dialog. */
export function PlatformLayoutSetting() {
  const { t } = useTranslation();
  return (
    <SettingsRow title={t('settings.general.arrange')} hint={t('settings.general.arrangeDesc')}>
      <Button
        onClick={() => window.dispatchEvent(new CustomEvent('app-open-platform-layout'))}
      >
        {t('settings.general.arrangeOpen')}
      </Button>
      <Button
        variant="quiet"
        onClick={() => {
          openCodexPage('top-layout');
          window.dispatchEvent(new CustomEvent('app-request-navigate', { detail: 'codex' }));
        }}
      >
        {t('settings.general.arrangeCodex')}
      </Button>
    </SettingsRow>
  );
}
