import { useCallback, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Server, Settings2 } from 'lucide-react';
import { useSshServerStore } from '../../stores/useSshServerStore';
import { CodexSshSyncModal } from './CodexSshSyncModal';

type ControlVariant = 'quick' | 'settings';

interface CodexSshSyncSettingsControlProps {
  variant?: ControlVariant;
}

/**
 * "Sync over SSH when switching" in the Codex settings.
 * Turning it on opens the settings; turning it off clears the chosen servers.
 */
export function CodexSshSyncSettingsControl({
  variant = 'settings',
}: CodexSshSyncSettingsControlProps) {
  const { t } = useTranslation();
  const servers = useSshServerStore((s) => s.servers);
  const selectedServerIds = useSshServerStore((s) => s.selectedServerIds);
  const fetchServers = useSshServerStore((s) => s.fetchServers);
  const selectServers = useSshServerStore((s) => s.selectServers);
  const [modalOpen, setModalOpen] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void fetchServers();
  }, [fetchServers]);

  const selectedServers = useMemo(
    () => servers.filter((server) => selectedServerIds.includes(server.id) && server.sync_on_codex_switch),
    [servers, selectedServerIds],
  );

  const enabled = selectedServers.length > 0;
  const selectedServer = selectedServers[0];

  const openModal = useCallback(() => setModalOpen(true), []);
  const closeModal = useCallback(() => setModalOpen(false), []);

  const handleToggle = async (next: boolean) => {
    if (busy) return;
    if (next) {
      setModalOpen(true);
      return;
    }
    setBusy(true);
    try {
      // Off: clear the selection, so a switch no longer pushes to any SSH host
      await selectServers([]);
    } catch (error) {
      console.warn('[Codex SSH] disable sync failed:', error);
    } finally {
      setBusy(false);
    }
  };

  const hintText = selectedServers.length > 1
    ? t('codex.ssh.syncSwitchActiveMultiple', 'Bật · {{count}} máy chủ', { count: selectedServers.length })
    : enabled && selectedServer
    ? t('codex.ssh.syncSwitchActive', 'Bật · {{name}} ({{user}}@{{host}})', {
        name: selectedServer.name,
        user: selectedServer.username,
        host: selectedServer.host,
      })
    : t(
        'codex.ssh.syncSwitchDesc',
        'Bật để định cấu hình máy chủ SSH; Công tắc Codex đồng bộ hóa tài khoản hiện tại từ xa.',
      );

  if (variant === 'quick') {
    return (
      <>
        <div className="qs-row" style={{ marginTop: 8 }}>
          <div className="qs-row-label">
            <Server size={15} />
            <span>{t('codex.ssh.syncSwitch', 'SSH trên công tắc')}</span>
          </div>
          <div className="qs-row-control" style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
            <button
              type="button"
              className="btn btn-secondary icon-only"
              title={t('codex.ssh.configure', 'Cài đặt')}
              aria-label={t('codex.ssh.configure', 'Cài đặt')}
              onClick={openModal}
            >
              <Settings2 size={14} />
            </button>
            <label className="qs-switch">
              <input
                type="checkbox"
                checked={enabled}
                disabled={busy}
                onChange={(e) => void handleToggle(e.target.checked)}
              />
              <span className="qs-switch-slider" />
            </label>
          </div>
        </div>
        <div className="qs-hint">{hintText}</div>
        <CodexSshSyncModal open={modalOpen} onClose={closeModal} />
      </>
    );
  }

  return (
    <>
      <div className="settings-row">
        <div className="row-label">
          <div className="row-title">{t('codex.ssh.syncSwitch', 'SSH trên công tắc')}</div>
          <div className="row-desc">{hintText}</div>
        </div>
        <div className="row-control" style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
          <button
            type="button"
            className="btn btn-secondary"
            onClick={openModal}
          >
            <Settings2 size={14} />
            <span>{t('codex.ssh.configure', 'Cài đặt')}</span>
          </button>
          <label className="switch">
            <input
              type="checkbox"
              checked={enabled}
              disabled={busy}
              onChange={(e) => void handleToggle(e.target.checked)}
            />
            <span className="slider" />
          </label>
        </div>
      </div>
      <CodexSshSyncModal open={modalOpen} onClose={closeModal} />
    </>
  );
}
