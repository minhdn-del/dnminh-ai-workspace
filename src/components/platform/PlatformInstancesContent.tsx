import { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { MenuActions } from '../../ui';
import type { InstanceStoreState } from '../../stores/createInstanceStore';
import type { InstanceLaunchMode, InstanceProfile } from '../../types/instance';
import { InstancesManager } from '../InstancesManager';

type AccountLike = {
  id: string;
  email: string;
};

type InstancesAppType =
  | 'antigravity'
  | 'antigravity_ide'
  | 'codex'
  | 'claude';

interface PlatformInstancesContentProps<TAccount extends AccountLike> {
  instanceStore: InstanceStoreState;
  accounts: TAccount[];
  fetchAccounts: () => Promise<void>;
  renderAccountQuotaPreview: (account: TAccount) => ReactNode;
  renderAccountBadge?: (account: TAccount) => ReactNode;
  getAccountDisplayText?: (account: TAccount) => string;
  getAccountSearchText: (account: TAccount) => string;
  appType: InstancesAppType;
  isSupported: boolean;
  unsupportedTitleKey: string;
  unsupportedTitleDefault: string;
  unsupportedDescKey: string;
  unsupportedDescDefault: string;
  onInstanceStarted?: (instance: InstanceProfile) => void | Promise<void>;
  onBeforeStart?: (instance: InstanceProfile) => boolean | Promise<boolean>;
  onInstanceStartError?: (
    error: unknown,
    instance: InstanceProfile,
  ) => boolean | Promise<boolean>;
  resolveStartSuccessMessage?: (instance: InstanceProfile) => string;
  isAccountAllowedForLaunchMode?: (account: TAccount, launchMode: InstanceLaunchMode) => boolean;
  toolbarExtraActions?: ReactNode;
  extraMenuActions?: MenuActions;
}

export function PlatformInstancesContent<TAccount extends AccountLike>({
  instanceStore,
  accounts,
  fetchAccounts,
  renderAccountQuotaPreview,
  renderAccountBadge,
  getAccountDisplayText,
  getAccountSearchText,
  appType,
  isSupported,
  unsupportedTitleKey,
  unsupportedTitleDefault,
  unsupportedDescKey,
  unsupportedDescDefault,
  onInstanceStarted,
  onBeforeStart,
  onInstanceStartError,
  resolveStartSuccessMessage,
  isAccountAllowedForLaunchMode,
  toolbarExtraActions,
  extraMenuActions,
}: PlatformInstancesContentProps<TAccount>) {
  const { t } = useTranslation();

  if (!isSupported) {
    return (
      <div className="instances-page">
        <div className="empty-state">
          <h3>{t(unsupportedTitleKey, unsupportedTitleDefault)}</h3>
          <p>{t(unsupportedDescKey, unsupportedDescDefault)}</p>
          <button className="btn btn-primary" disabled>
            {t('instances.actions.create')}
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="instances-page">
      <InstancesManager<TAccount>
        instanceStore={instanceStore}
        accounts={accounts}
        fetchAccounts={fetchAccounts}
        renderAccountQuotaPreview={renderAccountQuotaPreview}
        renderAccountBadge={renderAccountBadge}
        getAccountDisplayText={getAccountDisplayText}
        getAccountSearchText={getAccountSearchText}
        appType={appType}
        onInstanceStarted={onInstanceStarted}
        onBeforeStart={onBeforeStart}
        onInstanceStartError={onInstanceStartError}
        resolveStartSuccessMessage={resolveStartSuccessMessage}
        isAccountAllowedForLaunchMode={isAccountAllowedForLaunchMode}
        toolbarExtraActions={toolbarExtraActions}
        extraMenuActions={extraMenuActions}
      />
    </div>
  );
}
