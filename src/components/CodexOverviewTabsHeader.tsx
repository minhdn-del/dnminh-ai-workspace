import { useEffect, type ReactNode } from 'react';
import { PageTabs } from './PageTabs';
import { CODEX_SUITE_ENSURE_MOUNTED_EVENT } from '../utils/codexAddAccountRequest';

export type CodexTab =
  | 'overview'
  | 'instances'
  | 'sessions'
  | 'providers'
  | 'proxy'
  | 'quota-history'
  | 'top-layout';

interface CodexOverviewTabsHeaderProps {
  pageRegistry: { id: CodexTab; label: string; icon: ReactNode }[];
  active: CodexTab;
  onTabChange?: (tab: CodexTab) => void;
  tabs: CodexTab[];
  tabPlacement?: Partial<Record<CodexTab, 'top' | 'more'>>;
}

export function CodexOverviewTabsHeader({ active, onTabChange, tabs, tabPlacement, pageRegistry }: CodexOverviewTabsHeaderProps) {
  useEffect(() => {
    if (!onTabChange) return;
    const showSharedAccountModal = () => onTabChange('overview');
    window.addEventListener(CODEX_SUITE_ENSURE_MOUNTED_EVENT, showSharedAccountModal);
    return () => window.removeEventListener(CODEX_SUITE_ENSURE_MOUNTED_EVENT, showSharedAccountModal);
  }, [onTabChange]);

  // The order is changed from Settings, so its page never takes a place in the row.
  const pages = tabs.flatMap((tab) => pageRegistry.filter((page) => page.id === tab));
  return (
    <PageTabs
      tabs={pages.filter((page) => tabPlacement?.[page.id] !== 'more' && page.id !== 'top-layout')}
      more={pages.filter((page) => tabPlacement?.[page.id] === 'more' && page.id !== 'top-layout')}
      active={active}
      onSelect={onTabChange}
      label="Codex"
    />
  );
}
