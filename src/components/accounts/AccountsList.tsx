import type { ReactNode } from 'react';
import { Card } from '../../ui';
import type { AccountCardLayout } from './AccountCard';
import type { AccountsView } from './AccountsBar';

/** What a saved view means for the account card. */
const LAYOUTS: Record<AccountsView, AccountCardLayout> = { grid: 'card', list: 'row', compact: 'compact' };

export interface AccountsListGroup<T> {
  key: string;
  items: readonly T[];
  /** Left out for a plain title with a count. */
  header?: ReactNode;
  title?: string;
  count?: number;
  collapsed?: boolean;
}

interface AccountsListProps<T> {
  view: AccountsView;
  items: readonly T[];
  /** Set while the accounts stand under their tags. */
  groups?: readonly AccountsListGroup<T>[] | null;
  /** Draws one account; the group key keeps an account with two tags apart from itself. */
  render: (account: T, layout: AccountCardLayout, groupKey?: string) => ReactNode;
}

/** The accounts of one platform as cards, rows or short lines. */
export function AccountsList<T>({ view, items, groups, render }: AccountsListProps<T>) {
  const layout = LAYOUTS[view];
  const list = (accounts: readonly T[], groupKey?: string) => {
    if (accounts.length === 0) return null;
    const drawn = accounts.map((account) => render(account, layout, groupKey));
    return layout === 'card' ? <div className="l-acct-grid">{drawn}</div> : <Card>{drawn}</Card>;
  };
  if (!groups) return list(items);
  return groups.map(({ key, items: accounts, header, title, count, collapsed }) => (
    <section key={key} className="l-acct-section">
      {header ?? <h3 className="l-acct-group">{title} <small>{count ?? accounts.length}</small></h3>}
      {!collapsed && list(accounts, key)}
    </section>
  ));
}
