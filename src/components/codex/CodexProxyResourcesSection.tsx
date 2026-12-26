import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CodexProxyResources } from './CodexProxyResources';
import { CodexProxyAssignDialog, type ProxyAssignment } from './CodexProxyAssignDialog';
import { CodexUnifiedProxyPanel } from './CodexUnifiedProxyPanel';
import { Button } from '../../ui';
import { useCodexProxyWorkspace } from './CodexProxyWorkspaceContext';
import { refreshCodexProxyAccounts } from '../../utils/codexProxyRemoval';
import '../../styles/pages/codex-proxy-resources-page.css';

/** The shared path first, then every path. Adding, selecting and assigning stay in the same list. */
export function CodexProxyResourcesSection() {
  const { t } = useTranslation();
  const { accounts, catalog, acceptCatalog, unified, unifiedErrorKey, acceptUnified, reloadCatalog, reloadUnified } = useCodexProxyWorkspace();
  const [assignment, setAssignment] = useState<ProxyAssignment | null>(null);
  return <section className="codex-proxy-resources-page" aria-label={t('codex.proxy.manager.resources')}>
    {unifiedErrorKey ? <div className="codex-proxy-page-error" role="alert">{t(unifiedErrorKey)}
      <Button variant="quiet" onClick={reloadUnified}>{t('common.retry')}</Button></div>
      : (unified?.binding || catalog.sources.length > 0) && <CodexUnifiedProxyPanel totalAccounts={accounts.length} catalog={catalog} view={unified}
        onCatalogChange={acceptCatalog} onViewChange={acceptUnified} />}
    <CodexProxyResources
      onAssign={(sourceId, itemId, selections, groupId, catalog) => setAssignment({ sourceId, itemId, groupId, selections, catalog })}
      onBindingsChanged={async () => {
        try { await refreshCodexProxyAccounts(); }
        finally { reloadCatalog(); reloadUnified(); }
      }}
    />
    {assignment && <CodexProxyAssignDialog choice={assignment} onClose={() => setAssignment(null)} />}
  </section>;
}
