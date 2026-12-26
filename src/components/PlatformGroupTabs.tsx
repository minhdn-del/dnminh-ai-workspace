import { useTranslation } from 'react-i18next';
import type { AccountGroup } from '../services/platformGroupService';
import { Button } from '../ui';

interface PlatformGroupTabsProps {
  groups: AccountGroup[];
  activeGroupId: string | null;
  onSelectGroup: (groupId: string | null) => void;
  /** Accounts, for the number of matches per group */
  accounts: Array<{ id: string }>;
}

/** One button per account group; nothing at all until the person has made a group. */
export function PlatformGroupTabs({ groups, activeGroupId, onSelectGroup, accounts }: PlatformGroupTabsProps) {
  const { t } = useTranslation();
  if (groups.length === 0) return null;
  const tab = (id: string | null, name: string, count: number) => (
    <Button key={id ?? 'all'} variant="quiet" aria-pressed={activeGroupId === id} onClick={() => onSelectGroup(id)}>
      {name} <small>{count}</small>
    </Button>
  );
  return (
    <div className="l-acct-groups" role="group" aria-label={t('accounts.bar.groups', 'Nhóm tài khoản')}>
      {tab(null, t('accounts.filters.all', 'Tất cả'), accounts.length)}
      {groups.map((group) => tab(group.id, group.name, accounts.filter((account) => group.accountIds.includes(account.id)).length))}
    </div>
  );
}
