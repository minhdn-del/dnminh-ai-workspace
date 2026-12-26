import { useTranslation } from 'react-i18next';
import { Card } from '../../ui';
import { CodexProxyDirectHosts } from './CodexProxyDirectHosts';
import { CodexProxyDisplayControl } from './CodexProxyDisplayControl';
import { CodexProxyEngineCard } from './CodexProxyEngineCard';
import '../../styles/pages/codex-proxy-resources-page.css';

/** The engine, what bypasses the paths, how they show on account cards, and what is kept private. */
export function CodexProxySettingsSection() {
  const { t } = useTranslation();
  return <>
    <CodexProxyEngineCard />
    <Card padded><CodexProxyDirectHosts /></Card>
    <Card padded><CodexProxyDisplayControl showSample={false} /></Card>
    <Card title={t('codex.proxy.settings.privacyTitle')} subtitle={t('codex.proxy.settings.privacyHint')} padded>
      <p className="codex-proxy-page-note">{t('codex.proxy.engine.privacy')} {t('codex.proxy.exportHint')} {t('codex.proxy.restartHint')}</p>
    </Card>
  </>;
}
