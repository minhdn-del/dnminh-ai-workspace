import type { ReactNode } from 'react';
import type { TFunction } from 'i18next';
import { ChartNoAxesCombined, FolderOpen, Globe2, Layers, PanelTop, Server } from 'lucide-react';
import type { CodexTab } from '../CodexOverviewTabsHeader';
import { CodexIcon } from '../icons/CodexIcon';

export interface CodexRegisteredPage { id: CodexTab; label: string; icon: ReactNode }
/** Header, More, layout and render guard consume this one live page registry. */
export function codexPageRegistry(t: TFunction): CodexRegisteredPage[] {
  return [
    { id: 'overview', label: t('accounts.tabs.accounts'), icon: <CodexIcon className="tab-icon" /> },
    { id: 'providers', label: t('accounts.tabs.providers'), icon: <Server className="tab-icon" /> },
    { id: 'instances', label: t('accounts.tabs.instances'), icon: <Layers className="tab-icon" /> },
    { id: 'sessions', label: t('accounts.tabs.sessions'), icon: <FolderOpen className="tab-icon" /> },
    { id: 'proxy', label: t('accounts.tabs.network'), icon: <Globe2 className="tab-icon" /> },
    { id: 'top-layout', label: t('codex.more.topLayoutTitle'), icon: <PanelTop className="tab-icon" /> },
    { id: 'quota-history', label: t('codex.quotaHistory.title'), icon: <ChartNoAxesCombined className="tab-icon" /> },
  ];
}
