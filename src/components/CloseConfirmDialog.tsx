import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { invoke } from '@tauri-apps/api/core';
import { Button, Dialog } from '../ui';

interface CloseConfirmDialogProps {
  trayVisible: boolean;
  /** Opened from the settings to look at: neither choice does anything. */
  preview?: boolean;
  onClose: () => void;
}

export function CloseConfirmDialog({ trayVisible, preview, onClose }: CloseConfirmDialogProps) {
  const { t } = useTranslation();
  const [rememberChoice, setRememberChoice] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');

  const handleAction = async (action: 'minimize' | 'quit') => {
    if (preview) { onClose(); return; }
    setError('');
    setLoading(true);
    try {
      await invoke('handle_window_close', {
        action,
        remember: rememberChoice,
      });
      onClose();
    } catch (err) {
      setError(String(err));
      setLoading(false);
    }
  };

  return (
    <Dialog
      open
      className="close-dialog"
      onClose={onClose}
      title={t('closeDialog.title')}
      closeLabel={t('common.close')}
      description={t('closeDialog.description')}
      footer={<>
        <Button variant="quiet" disabled={loading} onClick={() => void handleAction('quit')}>{t('closeDialog.quit')}</Button>
        <span style={{ flex: 1 }} />
        <Button variant="primary" disabled={loading} onClick={() => void handleAction('minimize')}>
          {t(trayVisible ? 'closeDialog.minimize' : 'closeDialog.minimizeWindow')}
        </Button>
      </>}
    >
      <label className="dialog-check">
        <input type="checkbox" checked={rememberChoice} onChange={(event) => setRememberChoice(event.target.checked)} />
        <span>{t('closeDialog.remember')}</span>
      </label>
      {error && <p className="dialog-error" role="alert">{t('common.failed')}: {error}</p>}
    </Dialog>
  );
}
