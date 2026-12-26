import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { AccountsPickBar } from './accounts/AccountsBar';
import { PlatformGroupTabs } from './PlatformGroupTabs';
import { AccountGroupModal, AddToGroupModal } from './AccountGroupModal';
import type { UsePlatformAccountGroupsReturn } from '../hooks/usePlatformAccountGroups';
import { Button } from '../ui';

interface AccountSelectionToolbarProps {
  /** The person turned picking on, even with nothing picked yet. */
  picking: boolean;
  allSelected: boolean;
  disabled?: boolean;
  onToggleSelectAll: () => void;
  onDone: () => void;
  /** More to do with the picked accounts. */
  actions?: ReactNode;
  grouping: UsePlatformAccountGroupsReturn;
  accounts: Array<{ id: string; [key: string]: any }>;
  selectedIds: string[];
}

/** Account groups, and the bar for picked accounts, of Claude and Antigravity. */
export function AccountSelectionToolbar({
  picking, allSelected, disabled, onToggleSelectAll, onDone, actions, grouping, accounts, selectedIds,
}: AccountSelectionToolbarProps) {
  const { t } = useTranslation();
  const none = selectedIds.length === 0;
  return (
    <>
      <PlatformGroupTabs groups={grouping.groups} activeGroupId={grouping.activeGroupId}
        onSelectGroup={grouping.setActiveGroupId} accounts={accounts} />
      {(picking || !none) && (
        <AccountsPickBar count={selectedIds.length} allPicked={allSelected} disabled={disabled} onPickAll={onToggleSelectAll} onDone={onDone}>
          <Button variant="quiet" disabled={none} onClick={() => grouping.setShowAddToGroupModal(true)}>
            {t('accounts.bar.toGroup', 'Vào nhóm')}
          </Button>
          {grouping.activeGroup && (
            <Button variant="quiet" disabled={none} onClick={() => void grouping.handleRemoveFromGroup(selectedIds)}>
              {t('accounts.bar.outOfGroup', 'Ra khỏi nhóm')}
            </Button>
          )}
          {actions}
        </AccountsPickBar>
      )}
      <AccountGroupModal
        isOpen={grouping.showManageModal}
        onClose={() => grouping.setShowManageModal(false)}
        platform={grouping.platform}
        onGroupsChanged={grouping.reloadGroups}
        accounts={accounts}
      />
      <AddToGroupModal
        isOpen={grouping.showAddToGroupModal}
        onClose={() => grouping.setShowAddToGroupModal(false)}
        accountIds={selectedIds}
        platform={grouping.platform}
        onAdded={() => {
          void grouping.reloadGroups();
          onDone();
        }}
      />
    </>
  );
}
