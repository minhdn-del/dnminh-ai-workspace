import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Search, X } from 'lucide-react';
import { Button, Card } from '../../ui';
import type { CodexAccount } from '../../types/codex';
import { proxySummary } from '../../utils/codexProxyPresentation';
import { canUseCodexAccountProxy } from '../../utils/codexAccountProxy';
import type { ProxyBindingValue } from '../../utils/codexProxyBatch';
import { filterProxyAccounts, resolveExitMode, unifiedFollowingIds, type CodexProxyExitFilter } from '../../utils/codexProxyDraft';
import { applyCodexProxyAccountSnapshot, type CodexProxyTargetAccount } from '../../services/codexProxyTargetService';
import { SingleSelectDropdown } from '../SingleSelectDropdown';
import { CodexProxyBatchBindDialog } from './CodexProxyBatchBindDialog';
import { CodexProxyAccountDialog, CodexProxyFollowDialog } from './CodexProxyAccountDialog';
import { useCodexProxyAccountName } from './useCodexProxyExitEditor';
import { useCodexProxyWorkspace } from './CodexProxyWorkspaceContext';
import '../../styles/pages/codex-proxy-accounts.css';

/** Full-width assignments. Account editors and runtime polling exist only while requested. */
export function CodexProxyAccountsSection() {
  const { t } = useTranslation();
  const { accounts, selectedId, entryAccountId, selectAccount, catalog, catalogLoading, catalogError, acceptCatalog, unified, reloadUnified } = useCodexProxyWorkspace();
  const resolveName = useCodexProxyAccountName();
  const eligible = useMemo(() => accounts.filter(canUseCodexAccountProxy), [accounts]);
  const [applied, setApplied] = useState<Record<string, ProxyBindingValue>>({});
  const [search, setSearch] = useState('');
  const [filter, setFilter] = useState<CodexProxyExitFilter>('all');
  const [selection, setSelection] = useState<string[]>([]);
  const [batchOpen, setBatchOpen] = useState(false);
  const [followOpen, setFollowOpen] = useState(false);
  const entryRow = useRef<HTMLDivElement>(null);
  const [dialog, setDialog] = useState<{ id: string; tab: 'edit' | 'details' } | null>(null);

  const savedValue = useCallback((account: CodexAccount): ProxyBindingValue =>
    Object.prototype.hasOwnProperty.call(applied, account.id) ? applied[account.id] : account.egress_proxy ?? null, [applied]);
  const visible = useMemo(() => filterProxyAccounts(eligible, { search, filter, saved: savedValue }), [eligible, filter, savedValue, search]);
  const following = useMemo(() => new Set(unifiedFollowingIds(eligible, savedValue, unified)), [eligible, savedValue, unified]);
  const ready = (entry: CodexAccount) => !(entry as CodexProxyTargetAccount).proxyTargetLoading && !(entry as CodexProxyTargetAccount).proxyTargetError;
  const pickedAccounts = useMemo(() => eligible.filter((entry) => selection.includes(entry.id) && ready(entry)), [selection, eligible]);
  const allVisibleSelected = visible.length > 0 && visible.every((entry) => selection.includes(entry.id));
  const unifiedLabel = unified?.binding ? [unified.binding.sourceName, unified.binding.name, unified.binding.selectedName].filter(Boolean).join(' · ') : '';
  const recordApplied = useCallback((account: CodexAccount) => {
    applyCodexProxyAccountSnapshot(account);
    setApplied((old) => ({ ...old, [account.id]: account.egress_proxy ?? null }));
  }, []);
  useEffect(() => {
    if (!entryAccountId) return;
    entryRow.current?.scrollIntoView({ block: 'nearest' });
  }, [entryAccountId, eligible.length]);
  const toggle = (id: string) => setSelection((old) => old.includes(id) ? old.filter((entry) => entry !== id) : [...old, id]);
  const toggleAll = () => {
    const ids = visible.filter(ready).map((entry) => entry.id);
    setSelection((old) => ids.every((id) => old.includes(id)) ? old.filter((id) => !ids.includes(id)) : [...new Set([...old, ...ids])]);
  };
  const open = (id: string, tab: 'edit' | 'details') => { selectAccount(id); setDialog({ id, tab }); };

  return <section className="codex-proxy-accounts" aria-label={t('codex.proxy.accounts.title')}>
    {eligible.length > 6 && <div className="codex-proxy-accounts-toolbar">
      <label className="codex-proxy-search"><Search size={16} /><input value={search} onChange={(event) => setSearch(event.target.value)}
        placeholder={t('codex.proxy.search')} aria-label={t('codex.proxy.search')} /></label>
      <SingleSelectDropdown value={filter} onChange={(next) => setFilter(next as CodexProxyExitFilter)} ariaLabel={t('codex.proxy.filter')}
        options={(['all', 'bound', 'unbound', 'disabled'] as const).map((value) => ({ value, label: t(value === 'disabled' ? 'codex.proxy.modeDisabled' : value === 'all' ? 'codex.proxy.filter_all'
          : value === 'bound' ? 'codex.proxy.modeIndependent' : 'codex.proxy.managerAccounts.following') }))} />
      <span className="codex-proxy-accounts-count">{visible.length} / {eligible.length}</span>
    </div>}
    {pickedAccounts.length > 0 && <div className="codex-proxy-accounts-selection" role="region" aria-label={t('codex.proxy.batchSelect')}>
      <strong>{t('codex.proxy.batchSelectedCount', { count: pickedAccounts.length })}</strong>
      <button type="button" className="btn btn-primary compact" onClick={() => setBatchOpen(true)}>{t('codex.proxy.batchBind')}</button>
      <button type="button" className="btn btn-secondary compact" disabled={!pickedAccounts.some((entry) => savedValue(entry) || entry.egress_proxy_disabled || entry.egress_proxy_client_defaults)}
        onClick={() => setFollowOpen(true)}>{t('codex.proxy.managerAccounts.follow')}</button>
      <button type="button" className="btn btn-secondary compact codex-proxy-accounts-clear" onClick={() => setSelection([])} aria-label={t('codex.proxy.batchClearAll')}><X size={15} /></button>
    </div>}
    {eligible.length === 0 ? <Card className="codex-proxy-blank">
      <strong>{t('codex.proxy.emptyTitle')}</strong><span>{t('codex.proxy.emptyDescription')}</span>
    </Card> : <Card title={t('codex.proxy.managerAccounts.title')} action={(
      <Button variant="quiet" disabled={visible.length === 0} onClick={toggleAll}>{t(allVisibleSelected ? 'codex.proxy.batchClearAll' : 'common.selectAll')}</Button>
    )}>
        {visible.map((entry) => {
          const binding = savedValue(entry);
          const mode = entry.egress_proxy_error ? 'stale' : resolveExitMode(binding, { catalog, loading: catalogLoading, failed: Boolean(catalogError) }, following.has(entry.id), entry.egress_proxy_disabled, entry.egress_proxy_client_defaults);
          const proxy = (entry as CodexProxyTargetAccount).proxyTargetError ? t('codex.proxy.runtimeReadFailed') : (entry as CodexProxyTargetAccount).proxyTargetLoading ? t('common.loading') : entry.egress_proxy_error ? t('codex.proxy.modeStale') : entry.egress_proxy_client_defaults ? t('codex.proxy.modeClient') : entry.egress_proxy_disabled ? t('codex.proxy.modeDisabled') : binding ? proxySummary(binding) : following.has(entry.id) ? unifiedLabel : t('codex.proxy.modeDefault');
          return <div key={entry.id} ref={entry.id === entryAccountId ? entryRow : undefined}
            data-mode={mode} className={`l-row l-row--plain${entry.id === selectedId && entry.id === entryAccountId ? ' is-current' : ''}`}>
            <input type="checkbox" checked={selection.includes(entry.id)} disabled={!ready(entry)} onChange={() => toggle(entry.id)}
              aria-label={t('codex.sessionManager.actions.selectOne', { name: resolveName(entry) })} />
            <span className="l-row__main">
              <span className="l-row__title" title={resolveName(entry)}>{resolveName(entry)}</span>
              <span className={`l-row__subtitle${mode === 'stale' ? ' is-stale' : ''}`} title={proxy}>{following.has(entry.id) && !binding && unifiedLabel
                ? t('codex.proxy.managerAccounts.sharedBy', { name: unifiedLabel }) : proxy}</span>
            </span>
            <Button variant="quiet" onClick={() => open(entry.id, 'details')}>{t('codex.proxy.managerAccounts.details')}</Button>
            <Button variant="quiet" onClick={() => open(entry.id, 'edit')}>{t('codex.proxy.managerAccounts.change')}</Button>
          </div>;
        })}
      {visible.length === 0 && <div className="codex-proxy-none"><p>{t('codex.proxy.noMatches')}</p>
        <Button variant="quiet" onClick={() => { setSearch(''); setFilter('all'); }}>{t('codex.proxy.accounts.resetFilters')}</Button></div>}
    </Card>}
    <p className="codex-proxy-accounts-scope">{t('codex.proxy.managerAccounts.scope')}
      {accounts.length > eligible.length && <> {t('codex.proxy.unified.unsupported', { count: accounts.length - eligible.length })}</>}</p>
    {dialog && eligible.some((entry) => entry.id === dialog.id) && <CodexProxyAccountDialog key={dialog.id} accountId={dialog.id} initialTab={dialog.tab}
      onClose={() => setDialog(null)} onApplied={(account) => { setApplied((old) => ({ ...old, [account.id]: account.egress_proxy ?? null })); reloadUnified(); }} />}
    {batchOpen && <CodexProxyBatchBindDialog accounts={pickedAccounts} catalog={catalog} resolveDisplayName={resolveName} savedValue={savedValue} onCatalogChange={acceptCatalog}
      onClose={() => { setBatchOpen(false); reloadUnified(); }} onApplied={recordApplied} />}
    {followOpen && <CodexProxyFollowDialog accounts={pickedAccounts.filter((entry) => savedValue(entry) || entry.egress_proxy_disabled || entry.egress_proxy_client_defaults)} onApplied={recordApplied}
      onClose={() => { setFollowOpen(false); reloadUnified(); }} />}
  </section>;
}
