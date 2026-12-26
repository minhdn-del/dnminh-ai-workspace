import { useEffect, useState } from 'react';
import { SettingsAccountTransferSection } from '../components/SettingsAccountTransferSection';
import { SettingsInstanceCleanupSection } from '../components/SettingsInstanceCleanupSection';
import { DataDirectorySetting } from './settings/DataDirectorySetting';
import { SettingsAboutPanel } from './settings/SettingsAboutPanel';
import { LogViewer } from '../components/LogViewer';
import { SettingsNav } from './settings/SettingsNav';
import { SettingsNetworkPanel } from './settings/SettingsNetworkPanel';
import { SettingsGroup } from './settings/SettingsRow';
import { SettingsGeneralPanel } from './SettingsGeneralPanel';
import type { useSettingsPageController } from './SettingsPage';
import './settings/Settings.css';

export type SettingsPageViewProps = ReturnType<typeof useSettingsPageController>;

/** View of SettingsPage; state and actions come from the controller. */
export function SettingsPageView(props: SettingsPageViewProps) {
  const { activeTab, platformSettingsOrder, setActiveTab, t } = props;
  const [dataVisited, setDataVisited] = useState(activeTab === 'data');
  useEffect(() => {
    if (activeTab === 'data') setDataVisited(true);
  }, [activeTab]);
  return (
    <main className="main-content">
      <div className="settings-layout">
        <SettingsNav active={activeTab} onSelect={setActiveTab} order={platformSettingsOrder} />
        <div className="settings-content">
          <SettingsGeneralPanel {...props} />

          {activeTab === 'data' && (
            <SettingsGroup title={t('settings.groups.storage')}>
              <DataDirectorySetting />
              <SettingsAccountTransferSection directoryEntryOnly />
            </SettingsGroup>
          )}
          {/* Kept once opened: a scan or a backup that is running goes on while another part is shown. */}
          {(dataVisited || activeTab === 'data') && (
            <div className="settings-panel" hidden={activeTab !== 'data'}>
              <SettingsInstanceCleanupSection />
              <section className="settings-section"><SettingsAccountTransferSection /></section>
            </div>
          )}

          {activeTab === 'network' && <SettingsNetworkPanel {...props} />}
          {activeTab === 'logs' && <LogViewer />}
          {activeTab === 'about' && <SettingsAboutPanel {...props} />}
        </div>
      </div>
    </main>
  );
}
