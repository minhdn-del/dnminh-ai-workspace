import { useTranslation } from 'react-i18next';
import { Card, Row, Select, Switch } from '../../ui';
import { canUseCodexAccountProxy } from '../../utils/codexAccountProxy';
import { CodexProxyConnectionsSection } from './CodexProxyConnectionsSection';
import { CodexProxyLogsSection } from './CodexProxyLogsSection';
import { CodexProxyTestsSection } from './CodexProxyTestsSection';
import { useCodexProxyWorkspace } from './CodexProxyWorkspaceContext';
import { useCodexProxyAccountName } from './useCodexProxyExitEditor';
import { useCodexProxyActivity } from './useCodexProxyActivity';

/** What goes through the paths. Nothing is recorded until the switch is on. */
export function CodexProxyWatchSection() {
  const { t } = useTranslation();
  const { accounts, selectedId, selectAccount } = useCodexProxyWorkspace();
  const resolveName = useCodexProxyAccountName();
  const activity = useCodexProxyActivity(selectedId);
  const snapshot = activity.snapshot;
  const eligible = accounts.filter(canUseCodexAccountProxy);
  return <>
    <Card>
      <Row title={t('codex.proxy.watch.record')}
        subtitle={!activity.loading && !snapshot?.supported ? t('codex.proxy.activity.unsupported') : t('codex.proxy.watch.recordHint')}
        trailing={<>
          {eligible.length > 0 && <Select label={t('codex.proxy.accountsTitle')} value={selectedId} onValueChange={selectAccount}
            options={eligible.map((entry) => ({ value: entry.id, label: resolveName(entry) }))} />}
          <Switch label={t('codex.proxy.watch.record')} checked={Boolean(snapshot?.enabled)}
            disabled={activity.busy || !snapshot?.supported} onCheckedChange={(on) => void activity.changeEnabled(on)} />
        </>} />
      {activity.error && <p className="codex-proxy-page-error" role="alert">{t('codex.proxy.activity.actionFailed')}</p>}
    </Card>
    {snapshot?.enabled ? <>
      <Card title={t('codex.proxy.watch.connections')} subtitle={t('codex.proxy.connections.hint')}><CodexProxyConnectionsSection /></Card>
      <Card title={t('codex.proxy.workspace.logs')} subtitle={t('codex.proxy.logs.retention')}><CodexProxyLogsSection /></Card>
    </> : <Card className="codex-proxy-blank">
      <strong>{t('codex.proxy.connections.off')}</strong>
      <span>{t('codex.proxy.connections.offHint')}</span>
    </Card>}
    <CodexProxyTestsSection />
  </>;
}
