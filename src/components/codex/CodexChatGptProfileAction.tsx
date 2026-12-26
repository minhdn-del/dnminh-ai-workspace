import { Globe2, Link2 } from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useAiBrowserStore } from '../../stores/useAiBrowserStore';
import { AI_BROWSER_COLORS, aiBrowserErrorKey, findLinkedAiBrowserProfile } from '../../utils/aiBrowser';
import { readCodexBrowserProfileLink, writeCodexBrowserProfileLink } from '../../utils/codexBrowserProfileLink';
import { Button, Dialog, Select } from '../../ui';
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
  const busyRef = useRef(false);
  const requestEpoch = useRef(0);

  useEffect(() => {
    setLinkedId(readCodexBrowserProfileLink(accountId));
    setEditing(false);
    setChoice('');
    setError(null);
    setBusy(false);
    busyRef.current = false;
    return () => { requestEpoch.current++; busyRef.current = false; };
  }, [accountId]);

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
    <Dialog open={editing} className="ai-browser-editor" title={linkLabel} description={t('aiBrowser.codexLinkHelp', 'Choose the ChatGPT profile you use with this Codex account. A new profile needs its own first sign-in.')}
      dismissible={!busy} onClose={() => setEditing(false)} footer={<>
        <Button variant="quiet" disabled={busy} onClick={() => setEditing(false)}>{t('aiBrowser.cancel', 'Cancel')}</Button>
        <Button variant="primary" disabled={busy || !choice || loadError != null} onClick={() => void save()}>{openLabel}</Button>
      </>}>
      <div className="l-field"><span>{t('aiBrowser.codexProfile', 'ChatGPT profile')}</span>
        <Select label={t('aiBrowser.codexProfile', 'ChatGPT profile')} value={choice} disabled={busy || loadError != null} placeholder={t('aiBrowser.codexChoose', 'Choose a profile')} onValueChange={setChoice}
          options={[...profiles.filter((profile) => !profile.archived).map((profile) => ({ value: profile.id, label: profile.name })),
            { value: 'new', label: t('aiBrowser.codexCreateProfile', 'Create a new ChatGPT profile') }]} />
        <small>{t('aiBrowser.codexLinkedHelp', 'A linked profile reuses its saved web session. Check the account shown on ChatGPT before linking.')}</small></div>
      {error != null && <p className="ai-browser-form-error" role="alert">{t(aiBrowserErrorKey(error))}</p>}
    </Dialog>
  </>;
}
