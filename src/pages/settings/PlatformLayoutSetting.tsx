import { useTranslation } from 'react-i18next';

/** Opens the dialog that orders and groups the platforms; App.tsx owns the dialog. */
export function PlatformLayoutSetting() {
  const { t } = useTranslation();
  return (
    <div className="settings-row">
      <div className="row-label">
        <div className="row-title">{t('platformLayout.title')}</div>
        <div className="row-desc">{t('platformLayout.tipWithGroupsUnlimited')}</div>
      </div>
      <div className="row-control">
        <button className="btn btn-secondary" type="button"
          onClick={() => window.dispatchEvent(new CustomEvent('app-open-platform-layout'))}>
          {t('common.open')}
        </button>
      </div>
    </div>
  );
}
