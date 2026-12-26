import { AlertCircle } from 'lucide-react';
import { CodexProxyDirectHosts } from '../../components/codex/CodexProxyDirectHosts';
import { Button } from '../../ui';
import type { SettingsPageViewProps } from '../SettingsPageView';
import { SettingsGroup, SettingsRow, SettingsSwitchRow } from './SettingsRow';

/** Proxy and the local port. These are saved together with one button, because a new port needs a restart. */
export function SettingsNetworkPanel({
  actualPort, defaultPort, globalProxyEnabled, globalProxyNoProxy, globalProxyUrl, handleSaveNetworkConfig,
  needsRestart, networkSaving, setGlobalProxyEnabled, setGlobalProxyNoProxy, setGlobalProxyUrl, setWsEnabled,
  setWsPort, t, wsEnabled, wsPort,
}: SettingsPageViewProps) {
  const onWantedPort = actualPort === Number.parseInt(wsPort, 10);
  return (
    <div className="settings-panel">
      <SettingsGroup title={t('settings.network.proxyTitle')}>
        <SettingsSwitchRow
          title={t('settings.network.proxyEnabled')}
          hint={t('settings.network.proxyEnabledDesc')}
          checked={globalProxyEnabled}
          onChange={setGlobalProxyEnabled}
        />
        {globalProxyEnabled && (
          <>
            <SettingsRow title={t('settings.network.proxyUrl')} hint={t('settings.network.proxyUrlDesc')} wide>
              <input
                type="text"
                className="settings-input settings-input--path"
                aria-label={t('settings.network.proxyUrl')}
                value={globalProxyUrl}
                onChange={(event) => setGlobalProxyUrl(event.target.value)}
                placeholder={t('settings.network.proxyUrlPlaceholder')}
              />
            </SettingsRow>
            <SettingsRow title={t('settings.network.proxyNoProxy')} hint={t('settings.network.proxyNoProxyDesc')} wide>
              <input
                type="text"
                className="settings-input settings-input--path"
                aria-label={t('settings.network.proxyNoProxy')}
                value={globalProxyNoProxy}
                onChange={(event) => setGlobalProxyNoProxy(event.target.value)}
                placeholder={t('settings.network.proxyNoProxyPlaceholder')}
              />
            </SettingsRow>
          </>
        )}
        <div className="settings-row"><CodexProxyDirectHosts /></div>
      </SettingsGroup>

      <SettingsGroup title={t('settings.groups.otherApps')}>
        <SettingsSwitchRow
          title={t('settings.network.wsService')}
          hint={t('settings.network.wsServiceDesc')}
          checked={wsEnabled}
          onChange={setWsEnabled}
        />
        {wsEnabled && (
          <SettingsRow
            title={t('settings.network.preferredPort')}
            hint={t('settings.network.preferredPortDesc', { port: defaultPort })}
          >
            <input
              type="number"
              className="settings-input"
              aria-label={t('settings.network.preferredPort')}
              value={wsPort}
              onChange={(event) => setWsPort(event.target.value)}
              placeholder={String(defaultPort)}
              min={1024}
              max={65535}
            />
          </SettingsRow>
        )}
        {wsEnabled && actualPort && (
          <SettingsRow
            title={t('settings.network.currentPort')}
            hint={onWantedPort
              ? t('settings.network.portNormal')
              : t('settings.network.portFallback', { configured: wsPort, actual: actualPort })}
          >
            <code className="settings-code">ws://127.0.0.1:{actualPort}</code>
          </SettingsRow>
        )}
      </SettingsGroup>

      <div className="settings-actions">
        <Button variant="primary" onClick={() => void handleSaveNetworkConfig()} disabled={networkSaving}>
          {networkSaving ? t('common.saving') : t('common.save')}
        </Button>
        {needsRestart ? (
          <p className="settings-restart" role="status">
            <AlertCircle size={16} aria-hidden="true" />
            {t('settings.network.restartRequired')}
          </p>
        ) : <span className="row-desc">{t('settings.network.portHint')}</span>}
      </div>
    </div>
  );
}
