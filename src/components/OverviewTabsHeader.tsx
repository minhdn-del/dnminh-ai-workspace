import { useTranslation } from 'react-i18next';
import { BarChart3, Layers, Users } from 'lucide-react';
import type { Page } from '../types/navigation';
import { AntigravityInstalledVersionBadge } from './AntigravityInstalledVersionBadge';
import { PageTabs, type PageTab } from './PageTabs';

interface OverviewTabsHeaderProps {
  active: Page;
  onNavigate?: (page: Page) => void;
}

export function OverviewTabsHeader({ active, onNavigate }: OverviewTabsHeaderProps) {
  const { t } = useTranslation();
  const tabs: PageTab<Page>[] = [
    { id: 'overview', label: t('overview.title'), icon: <Users /> },
    { id: 'antigravity-usage', label: t('antigravityTokenUsage.tab', 'Mức dùng phiên'), icon: <BarChart3 /> },
    { id: 'instances', label: t('instances.title', 'Nhiều phiên bản'), icon: <Layers /> },
  ];
  return <PageTabs tabs={tabs} active={active} onSelect={onNavigate} label="Antigravity" trailing={<AntigravityInstalledVersionBadge />} />;
}
