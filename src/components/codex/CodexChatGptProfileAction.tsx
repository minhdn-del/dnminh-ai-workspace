import { Globe2, Link2 } from 'lucide-react';
import { useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useAiBrowserStore } from '../../stores/useAiBrowserStore';
import { AI_BROWSER_COLORS, aiBrowserErrorKey, findLinkedAiBrowserProfile } from '../../utils/aiBrowser';
import '../../pages/AiBrowserPage.css';

export function CodexChatGptProfileAction({ accountId, email, className }: {
  accountId: string; email: string; className: string;
}) {
  const { t } = useTranslation();
  const key = `dnminh.chatgpt-profile-for-codex.${accountId}`;
  const [linkedId, setLinkedId] = useState(() => localStorage.getItem(key));
  const [editing, setEditing] = useState(false);
  const [choice, setChoice] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const profiles = useAiBrowserStore((state) => state.profiles);
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();

  useEffect(() => {
    if (!editing) return;
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, [editing]);

  function openProfile(id: string) {
    useAiBrowserStore.getState().selectProfile(id);
    setEditing(false);
    window.dispatchEvent(new CustomEvent('app-request-navigate', { detail: 'ai-browser' }));
  }

  async function start(editLink = false) {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await useAiBrowserStore.getState().refreshProfiles();
      const state = useAiBrowserStore.getState();
      if (state.loadError != null) throw state.loadError;
      const linked = findLinkedAiBrowserProfile(state.profiles, localStorage.getItem(key));
      if (linked && !editLink) return openProfile(linked.id);
      setChoice(linked?.id ?? '');
      setEditing(true);
    } catch (cause) {
      setError(cause);
      setEditing(true);
    } finally {
      setBusy(false);
    }
  }

  async function save() {
    if (busy || !choice) return;
    setBusy(true);
    setError(null);
    try {
      const state = useAiBrowserStore.getState();
      const profile = choice === 'new'
        ? await state.createProfile({ name: [...email].slice(0, 80).join(''), browser: 'chrome', color: AI_BROWSER_COLORS[0] })
        : findLinkedAiBrowserProfile(state.profiles, choice);
      if (!profile) throw new Error('AI_BROWSER_PROFILE_NOT_FOUND');
      localStorage.setItem(key, profile.id);
      setLinkedId(profile.id);
      openProfile(profile.id);
    } catch (cause) {
      setError(cause);
    } finally {
      setBusy(false);
    }
  }

  const openLabel = t('aiBrowser.codexOpen', 'Open ChatGPT');
  const linkLabel = t('aiBrowser.codexLink', 'Link a ChatGPT profile');
  return <>
    <button type="button" className={className} title={openLabel} aria-label={openLabel} disabled={busy} onClick={() => void start()}><Globe2 size={14} /></button>
    {linkedId && <button type="button" className={className} title={linkLabel} aria-label={linkLabel} disabled={busy} onClick={() => void start(true)}><Link2 size={14} /></button>}
    {editing && <dialog ref={dialog} className="ai-browser-editor" aria-labelledby={titleId} onCancel={(event) => { event.preventDefault(); if (!busy) setEditing(false); }}>
      <form onSubmit={(event) => { event.preventDefault(); void save(); }}>
        <header><h2 id={titleId}>{linkLabel}</h2></header>
        <p>{t('aiBrowser.codexLinkHelp', 'Choose the ChatGPT profile you use with this Codex account. A new profile needs its own first sign-in.')}</p>
        <label>{t('aiBrowser.codexProfile', 'ChatGPT profile')}
          <select autoFocus required disabled={busy || useAiBrowserStore.getState().loadError != null} value={choice} onChange={(event) => setChoice(event.target.value)}>
            <option value="" disabled>{t('aiBrowser.codexChoose', 'Choose a profile')}</option>
            {profiles.filter((profile) => !profile.archived).map((profile) => <option key={profile.id} value={profile.id}>{profile.name}</option>)}
            <option value="new">{t('aiBrowser.createProfile', 'Create profile')}</option>
          </select>
        </label>
        {error != null && <p className="ai-browser-form-error" role="alert">{t(aiBrowserErrorKey(error))}</p>}
        <footer>
          <button type="button" className="btn btn-secondary" disabled={busy} onClick={() => setEditing(false)}>{t('aiBrowser.cancel', 'Cancel')}</button>
          <button type="submit" className="btn btn-primary" disabled={busy || !choice || useAiBrowserStore.getState().loadError != null}>{openLabel}</button>
        </footer>
      </form>
    </dialog>}
  </>;
}
