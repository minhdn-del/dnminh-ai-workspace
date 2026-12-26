import { Globe2, Link2 } from 'lucide-react';
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useAiBrowserStore } from '../../stores/useAiBrowserStore';
import { AI_BROWSER_COLORS, aiBrowserErrorKey, findLinkedAiBrowserProfile } from '../../utils/aiBrowser';
import { readCodexBrowserProfileLink, writeCodexBrowserProfileLink } from '../../utils/codexBrowserProfileLink';
import '../../pages/AiBrowserPage.css';

/** What a menu needs to offer the same two actions; the dialog stays outside the menu. */
export interface CodexChatGptProfileControls {
  openLabel: string;
  open: () => void;
  linkLabel: string;
  /** Only once a profile is linked; the first opening asks for it anyway. */
  link: (() => void) | null;
  busy: boolean;
}

export function CodexChatGptProfileAction({ accountId, email, className, children }: {
  accountId: string; email: string; className?: string;
  /** Draws its own controls instead of the two buttons. */
  children?: (controls: CodexChatGptProfileControls) => ReactNode;
}) {
  const { t } = useTranslation();
  const [linkedId, setLinkedId] = useState(() => readCodexBrowserProfileLink(accountId));
  const [editing, setEditing] = useState(false);
  const [choice, setChoice] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const profiles = useAiBrowserStore((state) => state.profiles);
  const loadError = useAiBrowserStore((state) => state.loadError);
  const dialog = useRef<HTMLDialogElement>(null);
  const busyRef = useRef(false);
  const requestEpoch = useRef(0);
  const titleId = useId();

  useEffect(() => {
    setLinkedId(readCodexBrowserProfileLink(accountId));
    setEditing(false);
    setChoice('');
    setError(null);
    setBusy(false);
    busyRef.current = false;
    return () => { requestEpoch.current++; busyRef.current = false; };
  }, [accountId]);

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
    if (busyRef.current) return;
    busyRef.current = true;
    const request = ++requestEpoch.current;
    setBusy(true);
    setError(null);
    try {
      const store = useAiBrowserStore.getState();
      await Promise.all([store.refreshProfiles(), store.detectBrowsers()]);
      if (request !== requestEpoch.current) return;
      const state = useAiBrowserStore.getState();
      if (state.loadError != null) throw state.loadError;
      const linked = findLinkedAiBrowserProfile(state.profiles, readCodexBrowserProfileLink(accountId));
      setLinkedId(linked?.id ?? null);
      if (linked && !editLink) return openProfile(linked.id);
      setChoice(linked?.id ?? '');
      setEditing(true);
    } catch (cause) {
      if (request !== requestEpoch.current) return;
      setError(cause);
      setEditing(true);
    } finally {
      if (request === requestEpoch.current) { busyRef.current = false; setBusy(false); }
    }
  }

  async function save() {
    if (busyRef.current || !choice) return;
    busyRef.current = true;
    const request = ++requestEpoch.current;
    setBusy(true);
    setError(null);
    try {
      const state = useAiBrowserStore.getState();
      const browser = state.browsers.some((item) => item.kind === 'chrome') ? 'chrome' : 'edge';
      const profile = choice === 'new'
        ? await state.createProfile({ name: [...(email.trim() || 'ChatGPT')].slice(0, 80).join(''), browser, color: AI_BROWSER_COLORS[0] })
        : findLinkedAiBrowserProfile(state.profiles, choice);
      if (request !== requestEpoch.current) return;
      if (!profile) throw new Error('AI_BROWSER_PROFILE_NOT_FOUND');
      // If saving the link fails, retry this created profile instead of making
      // another empty browser profile on every click.
      setChoice(profile.id);
      writeCodexBrowserProfileLink(accountId, profile.id);
      setLinkedId(profile.id);
      openProfile(profile.id);
    } catch (cause) {
      if (request !== requestEpoch.current) return;
      setError(cause);
    } finally {
      if (request === requestEpoch.current) { busyRef.current = false; setBusy(false); }
    }
  }

  const openLabel = t('aiBrowser.codexOpen', 'Open ChatGPT');
  const linkLabel = t('aiBrowser.codexLink', 'Link a ChatGPT profile');
  return <>
    {children ? children({
      openLabel,
      open: () => void start(),
      linkLabel,
      link: linkedId ? () => void start(true) : null,
      busy,
    }) : <>
    <button type="button" className={className} title={openLabel} aria-label={openLabel} disabled={busy} onClick={() => void start()}><Globe2 size={14} /></button>
    {linkedId && <button type="button" className={className} title={linkLabel} aria-label={linkLabel} disabled={busy} onClick={() => void start(true)}><Link2 size={14} /></button>}
    </>}
    {editing && <dialog ref={dialog} className="ai-browser-editor" aria-labelledby={titleId} onCancel={(event) => { event.preventDefault(); if (!busy) setEditing(false); }}>
      <form onSubmit={(event) => { event.preventDefault(); void save(); }}>
        <header><h2 id={titleId}>{linkLabel}</h2></header>
        <p>{t('aiBrowser.codexLinkHelp', 'Choose the ChatGPT profile you use with this Codex account. A new profile needs its own first sign-in.')}</p>
        <p>{t('aiBrowser.codexLinkedHelp', 'A linked profile reuses its saved web session. Check the account shown on ChatGPT before linking.')}</p>
        <label>{t('aiBrowser.codexProfile', 'ChatGPT profile')}
          <select autoFocus required disabled={busy || loadError != null} value={choice} onChange={(event) => setChoice(event.target.value)}>
            <option value="" disabled>{t('aiBrowser.codexChoose', 'Choose a profile')}</option>
            {profiles.filter((profile) => !profile.archived).map((profile) => <option key={profile.id} value={profile.id}>{profile.name}</option>)}
            <option value="new">{t('aiBrowser.codexCreateProfile', 'Create a new ChatGPT profile')}</option>
          </select>
        </label>
        {error != null && <p className="ai-browser-form-error" role="alert">{t(aiBrowserErrorKey(error))}</p>}
        <footer>
          <button type="button" className="btn btn-secondary" disabled={busy} onClick={() => setEditing(false)}>{t('aiBrowser.cancel', 'Cancel')}</button>
          <button type="submit" className="btn btn-primary" disabled={busy || !choice || loadError != null}>{openLabel}</button>
        </footer>
      </form>
    </dialog>}
  </>;
}
