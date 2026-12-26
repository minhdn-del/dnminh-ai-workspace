import { ExternalLink } from 'lucide-react';
import { Button, Card, Dialog } from '../../ui';
import type { SettingsPageViewProps } from '../SettingsPageView';
import { SettingsGroup, SettingsRow } from './SettingsRow';

const REPOSITORY = 'https://github.com/minhdn-del/dnminh-ai-workspace';

export function SettingsAboutPanel({
  appVersion, handleAboutAvatarTap, handleCloseReleaseHistory, handleOpenReleaseHistory, openLink,
  releaseHistoryError, releaseHistoryItems, releaseHistoryLoading, releaseHistoryOpen, releaseHistorySections,
  renderReleaseHistoryLine, t,
}: SettingsPageViewProps) {
  const links = [
    [t('settings.about.windowsBuilds'), t('settings.about.manualWorkspaceUpdates'), `${REPOSITORY}/actions`],
    [t('settings.about.projectSource'), 'minhdn-del/dnminh-ai-workspace', REPOSITORY],
    [t('settings.about.author'), 'minhdn-del, DNMINH', 'https://github.com/minhdn-del'],
    [t('settings.about.upstreamSource'), 'jlcodes99/cockpit-tools', 'https://github.com/jlcodes99/cockpit-tools'],
  ];
  return (
    <div className="settings-panel">
      <Card padded className="settings-about">
        <img
          src="/dnminh-mark.png"
          alt=""
          width={60}
          height={60}
          draggable={false}
          onClick={handleAboutAvatarTap}
        />
        <div className="settings-about__name">
          <h2>DNMINH AI Workspace</h2>
          <p>{appVersion}</p>
          <p>{t('settings.about.slogan')}</p>
        </div>
        <Button onClick={() => void handleOpenReleaseHistory()} disabled={releaseHistoryLoading}>
          {t('settings.about.viewReleaseHistory')}
        </Button>
      </Card>

      <SettingsGroup>
        {links.map(([title, hint, url]) => (
          <SettingsRow key={url} title={title} hint={hint}>
            <Button variant="quiet" aria-label={`${t('common.open')}: ${title}`} onClick={() => openLink(url)}>
              <ExternalLink size={15} aria-hidden="true" />{t('common.open')}
            </Button>
          </SettingsRow>
        ))}
      </SettingsGroup>

      <Dialog
        open={releaseHistoryOpen}
        onClose={handleCloseReleaseHistory}
        title={t('settings.about.releaseHistoryTitle')}
        closeLabel={t('common.close')}
        className="settings-release-history"
      >
        {releaseHistoryLoading && <p role="status">{t('settings.about.releaseHistoryLoading')}</p>}
        {!releaseHistoryLoading && releaseHistoryError && (
          <p role="alert">{t('settings.about.releaseHistoryLoadFailed', { error: releaseHistoryError })}</p>
        )}
        {!releaseHistoryLoading && !releaseHistoryError && (
          releaseHistoryItems.length === 0
            ? <p>{t('settings.about.releaseHistoryEmpty')}</p>
            : releaseHistoryItems.map((item) => (
              <article key={`${item.version}-${item.date || 'unknown'}`}>
                <h3>{item.version}{item.date && <span>{item.date}</span>}</h3>
                {releaseHistorySections.map(({ key, label }) => {
                  const lines = item[key];
                  if (!Array.isArray(lines) || lines.length === 0) return null;
                  return (
                    <section key={key}>
                      <h4>{label}</h4>
                      <ul>{lines.map((line, index) => <li key={index}>{renderReleaseHistoryLine(line)}</li>)}</ul>
                    </section>
                  );
                })}
              </article>
            ))
        )}
      </Dialog>
    </div>
  );
}
