import type { ComponentType } from 'react';
import type { CodexProxySectionId } from './CodexProxyWorkspaceContext';
import { CodexProxyAccountsSection } from './CodexProxyAccountsSection';
import { CodexProxyResourcesSection } from './CodexProxyResourcesSection';
import { CodexProxySettingsSection } from './CodexProxySettingsSection';
import { CodexProxyWatchSection } from './CodexProxyWatchSection';

export const PROXY_SECTION_IDS = ['resources', 'accounts', 'watch', 'settings'] as const;
export const PROXY_SECTION_COMPONENTS: Record<CodexProxySectionId, ComponentType> = {
  resources: CodexProxyResourcesSection,
  accounts: CodexProxyAccountsSection,
  watch: CodexProxyWatchSection,
  settings: CodexProxySettingsSection,
};
