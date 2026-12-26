import { useTranslation } from 'react-i18next';
import { Segmented } from '../../ui';
import { formatTrafficBytes } from '../../utils/codexProxyTraffic';
import { PROXY_SECTION_COMPONENTS, PROXY_SECTION_IDS } from './codexProxySections';
import { useCodexProxyWorkspace, type CodexProxySectionId } from './CodexProxyWorkspaceContext';
import '../../styles/pages/codex-proxy-workspace.css';

/** Network paths of Codex: the paths themselves, who uses them, what goes through, and the tools. */
export function CodexProxyWorkspace() {
  const { t } = useTranslation();
  const { section, goSection, traffic } = useCodexProxyWorkspace();
  const Section = PROXY_SECTION_COMPONENTS[section];
  return <main className="codex-proxy-workspace" aria-label={t('codex.proxy.management')}>
    <div className="codex-proxy-lead">
      <p>{t('codex.proxy.manager.subtitle')}</p>
      {traffic.ready && !traffic.unavailable && <span>{t('codex.proxy.manager.traffic', {
        up: formatTrafficBytes(traffic.sessionUpload), down: formatTrafficBytes(traffic.sessionDownload),
      })}</span>}
    </div>
    <Segmented compact label={t('codex.proxy.workspace.navLabel')} value={section}
      options={PROXY_SECTION_IDS.map((id) => ({ value: id, label: t(`codex.proxy.manager.${id}`) }))}
      onValueChange={(value) => goSection(value as CodexProxySectionId)} />
    <Section />
  </main>;
}
