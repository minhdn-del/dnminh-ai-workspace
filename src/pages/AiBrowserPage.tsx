import { Archive, ArrowLeft, ArrowRight, Bookmark, Check, ChevronDown, Download, ExternalLink, FolderOpen, Globe2, Home, Loader2, Minus, PanelLeftClose, PanelLeftOpen, Pencil, Plus, RefreshCw, Search, Undo2, X } from 'lucide-react';
import { useEffect, useId, useMemo, useRef, useState, type CSSProperties, type FormEvent, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { AiBrowserKind, AiBrowserOpenMode, AiBrowserProfile } from '../types/aiBrowser';
import { HeadingNote } from '../components/layout/HeadingActions';
import { ActionMenu, Button, Dialog, Field, foldText, Popover, Row, Segmented, SilkStrip, Switch } from '../ui';
import { useAiBrowserStore } from '../stores/useAiBrowserStore';
import { useEmbeddedBrowser } from '../hooks/useEmbeddedBrowser';
import { embeddedBrowserService } from '../services/embeddedBrowserService';
import { AI_BROWSER_COLORS, aiBrowserErrorKey } from '../utils/aiBrowser';
import { embeddedBrowserErrorKey, hasNativeSurfaceOverlay } from '../utils/embeddedBrowser';
import './AiBrowserPage.css';

const browserName = (kind: AiBrowserKind) => kind === 'chrome' ? 'Chrome' : 'Edge';

/** Black or white, whichever reads better on a profile colour. */
function inkOn(color: string) {
  const [r, g, b] = [1, 3, 5].map((at) => (parseInt(color.slice(at, at + 2), 16) / 255) ** 2.2);
  return .2126 * r + .7152 * g + .0722 * b > .18 ? '#17141f' : '#fff';
}

function Avatar({ profile }: { profile: AiBrowserProfile }) {
  return <span className="ai-browser-avatar" style={{ '--profile-color': profile.color, color: inkOn(profile.color) } as CSSProperties}>
    {[...profile.name][0]?.toLocaleUpperCase()}</span>;
}

/** What just happened. It stands in the page, because the web page would cover a toast. */
interface Notice { text: string; undo?: () => Promise<unknown> }

export function AiBrowserPage() {
  const { t } = useTranslation();
  const state = useAiBrowserStore();
  const [query, setQuery] = useState('');
  const [showArchived, setShowArchived] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  const [editor, setEditor] = useState<{ profile: AiBrowserProfile | null } | null>(null);
  const [releaseConfirm, setReleaseConfirm] = useState(false);
  const [outside, setOutside] = useState(false);
  const [pins, setPins] = useState(false);
  const [actionError, setActionError] = useState<unknown>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [externalBusy, setExternalBusy] = useState(false);
  const [externalError, setExternalError] = useState(false);
  const [online, setOnline] = useState(navigator.onLine);
  const viewport = useRef<HTMLDivElement>(null);
  const pinsButton = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    void useAiBrowserStore.getState().refreshProfiles();
    void useAiBrowserStore.getState().detectBrowsers();
    const updateOnline = () => setOnline(navigator.onLine);
    window.addEventListener('online', updateOnline);
    window.addEventListener('offline', updateOnline);
    return () => { window.removeEventListener('online', updateOnline); window.removeEventListener('offline', updateOnline); };
  }, []);

  const availableProfiles = useMemo(() => state.profiles.filter((profile) => profile.archived === showArchived)
    .sort((a, b) => (b.last_opened_at ?? b.created_at) - (a.last_opened_at ?? a.created_at)), [state.profiles, showArchived]);
  // Filtering the sidebar never silently switches the active account.
  const visibleProfiles = useMemo(() => availableProfiles.filter((profile) => foldText(profile.name)
    .includes(foldText(query.trim()))), [availableProfiles, query]);
  const selected = availableProfiles.find((profile) => profile.id === state.selectedId) ?? availableProfiles[0] ?? null;
  const embedded = useEmbeddedBrowser(selected && !selected.archived ? selected.id : null, viewport);
  const selectedIdRef = useRef<string | null>(null);
  selectedIdRef.current = selected?.id ?? null;
  const selectedBusy = Boolean(selected && state.busyIds.includes(selected.id));
  const selectedAvailable = Boolean(selected && state.browsers.some((browser) => browser.kind === selected.browser));
  const activeCount = state.profiles.filter((profile) => !profile.archived).length;
  const archivedCount = state.profiles.length - activeCount;
  const nativeReady = embedded.supported === true && embedded.session !== null && !embedded.released;
  const nativeBusy = embedded.actionBusy || embedded.opening;
  const zoom = embedded.session?.zoom_factor ?? 1;
  const status = !online ? 'offline' : embedded.opening ? 'opening'
    : embedded.released ? 'released' : embedded.session?.status ?? 'notOpened';
  const loading = status === 'opening' || status === 'loading';

  useEffect(() => { setPins(false); }, [selected?.id]);
  useEffect(() => { setExternalError(false); }, [embedded.externalLink?.request_id]);

  async function attempt(action: () => Promise<Notice | null>) {
    setActionError(null); setNotice(null);
    try { setNotice(await action()); } catch (error) { setActionError(error); }
  }
  const openProfile = (profile: AiBrowserProfile, mode: AiBrowserOpenMode = 'app') => attempt(async () => {
    const result = await state.openProfile(profile.id, null, mode);
    return { text: t(`aiBrowser.${result.action}`, { name: profile.name }) };
  });
  const setArchived = (profile: AiBrowserProfile, archived: boolean) =>
    state.updateProfile(profile.id, { name: profile.name, color: profile.color, archived });
  const toggleArchived = (profile: AiBrowserProfile) => attempt(async () => {
    await setArchived(profile, !profile.archived);
    if (profile.archived) { setShowArchived(false); state.selectProfile(profile.id); }
    return { text: t(profile.archived ? 'aiBrowser.restored' : 'aiBrowser.archivedNotice', { name: profile.name }),
      undo: profile.archived ? undefined : () => setArchived(profile, false) };
  });
  const removeBookmark = (profile: AiBrowserProfile, id: string) => attempt(async () => {
    const bookmark = profile.bookmarks.find((item) => item.id === id);
    await state.removeBookmark(profile.id, id);
    return bookmark ? { text: t('aiBrowser.bookmarkRemoved', { title: bookmark.title }),
      undo: () => state.saveBookmark(profile.id, bookmark.title, bookmark.url) } : null;
  });
  /** A menu that is still closing keeps the page hidden, and hiding cancels an opening with its address. */
  async function openBookmark(url: string) {
    const id = selectedIdRef.current;
    setPins(false);
    do { await new Promise((next) => requestAnimationFrame(next)); } while (hasNativeSurfaceOverlay(document));
    if (selectedIdRef.current === id) await embedded.activate(url);
  }
  async function openExternalLink() {
    if (!embedded.externalLink || externalBusy) return;
    setExternalBusy(true); setExternalError(false);
    try {
      await embeddedBrowserService.openExternal(embedded.externalLink.request_id);
      embedded.dismissExternalLink(true);
    } catch { setExternalError(true); }
    finally { setExternalBusy(false); }
  }
  const pick = (profile: AiBrowserProfile) => {
    setActionError(null); setNotice(null);
    if (selected?.id === profile.id && !profile.archived && !embedded.opening && embedded.supported) void embedded.activate();
    else state.selectProfile(profile.id);
  };
  const edit = (profile: AiBrowserProfile | null) => void embedded.withHiddenSurface(() => setEditor({ profile }));
  const refresh = () => { void state.refreshProfiles(); void state.detectBrowsers(); };
  const warm = (profile: AiBrowserProfile) => embedded.sessions.some((session) => session.profile_id === profile.id);
  const icon = (label: string, picture: ReactNode, onClick: () => void, disabled: boolean) => <Button variant="quiet" iconOnly
    aria-label={label} title={label} disabled={disabled} onClick={onClick}>{picture}</Button>;

  return <section className="ai-browser-page" data-collapsed={collapsed || undefined}>
    <HeadingNote>{t('aiBrowser.embedded.warmCount', { count: embedded.sessions.length })}</HeadingNote>
    <aside className="ai-browser-sidebar" aria-label={t('aiBrowser.profiles')}>
      {collapsed ? <>
        {icon(t('aiBrowser.embedded.expandSidebar'), <PanelLeftOpen size={18} />, () => setCollapsed(false), false)}
        <nav className="ai-browser-profile-list" aria-label={t('aiBrowser.profiles')}>{visibleProfiles.map((profile) => <Button key={profile.id} variant="quiet" iconOnly
          className="ai-browser-profile" aria-current={selected?.id === profile.id || undefined} aria-label={profile.name} title={profile.name} onClick={() => pick(profile)}><Avatar profile={profile} /></Button>)}</nav>
      </> : <>
        <div className="ai-browser-line"><Button className="ai-browser-add" disabled={state.loading} onClick={() => edit(null)}><Plus size={17} />{t('aiBrowser.addProfile')}</Button>
          <Button variant="quiet" iconOnly className="ai-browser-refresh" disabled={state.loading || state.detecting} aria-label={t('aiBrowser.refresh')} title={t('aiBrowser.refresh')} onClick={refresh}>
            <RefreshCw size={17} className={state.loading || state.detecting ? 'l-spin' : undefined} /></Button>
          {icon(t('aiBrowser.embedded.collapseSidebar'), <PanelLeftClose size={18} />, () => setCollapsed(true), false)}</div>
        <label className="ai-browser-search"><Search size={16} aria-hidden="true" /><input className="l-input" type="search" value={query} onChange={(event) => setQuery(event.target.value)}
          placeholder={t('aiBrowser.searchProfiles')} aria-label={t('aiBrowser.searchProfiles')} /></label>
        <Segmented className="ai-browser-filters" label={t('aiBrowser.profileFilter')} value={showArchived ? 'archived' : 'active'} onValueChange={(value) => setShowArchived(value === 'archived')}
          options={[{ value: 'active', label: `${t('aiBrowser.active')} ${activeCount}` }, { value: 'archived', label: `${t('aiBrowser.archived')} ${archivedCount}` }]} />
        <nav className="ai-browser-profile-list" aria-label={t('aiBrowser.profiles')}>
          {visibleProfiles.map((profile) => <Row key={profile.id} className="ai-browser-profile" aria-label={profile.name} title={profile.name} leading={<Avatar profile={profile} />}
            subtitle={t(warm(profile) ? 'aiBrowser.embedded.warm' : 'aiBrowser.embedded.notOpened')} tone={warm(profile) ? 'active' : 'muted'}
            current={selected?.id === profile.id} onPick={() => pick(profile)} trailing={state.busyIds.includes(profile.id) && <Loader2 size={15} className="l-spin" />} />)}
          {!visibleProfiles.length && <p className="ai-browser-muted ai-browser-list-empty">{t(query.trim() ? 'aiBrowser.noSearchResults' : showArchived ? 'aiBrowser.archiveEmptyTitle' : 'aiBrowser.embedded.noProfiles')}</p>}
        </nav>
        {selected && !selectedAvailable && !state.detecting && <p className="ai-browser-muted ai-browser-fallback-note">{t('aiBrowser.browserMissing', { browser: browserName(selected.browser) })}</p>}
        {state.detectionError != null && <p className="ai-browser-form-error" role="status">{t(aiBrowserErrorKey(state.detectionError))}</p>}
        <p className="ai-browser-muted">{t('aiBrowser.embedded.localSessions')}</p>
      </>}
    </aside>

    <section className="l-card ai-browser-chat" aria-label={t('aiBrowser.embedded.chatRegion')}>
      {state.loadError != null && <div className="ai-browser-message is-error" role="alert"><span>{t(aiBrowserErrorKey(state.loadError))}</span>
        <Button disabled={state.loading} onClick={() => void state.refreshProfiles()}>{t('aiBrowser.retry')}</Button></div>}
      {actionError != null && <div className="ai-browser-message is-error" role="alert"><span>{t(aiBrowserErrorKey(actionError))}</span></div>}
      {notice && <div className="ai-browser-message is-success" role="status"><span>{notice.text}</span>
        {notice.undo && <Button variant="quiet" onClick={() => void attempt(async () => { await notice.undo?.(); return null; })}>{t('aiBrowser.undo')}</Button>}
        {icon(t('aiBrowser.embedded.dismiss'), <X size={16} />, () => setNotice(null), false)}</div>}

      {selected && !selected.archived && <header className="ai-browser-chat-toolbar">
        <div className="ai-browser-line" role="group" aria-label={t('aiBrowser.embedded.navigation')}>
          {icon(t('aiBrowser.embedded.back'), <ArrowLeft size={18} />, () => void embedded.action('back'), !nativeReady || nativeBusy)}
          {icon(t('aiBrowser.embedded.forward'), <ArrowRight size={18} />, () => void embedded.action('forward'), !nativeReady || nativeBusy)}
          {icon(t('aiBrowser.embedded.reload'), <RefreshCw size={17} />, () => void embedded.action('reload'), !nativeReady || embedded.actionBusy)}
          {icon(t('aiBrowser.embedded.home'), <Home size={17} />, () => void embedded.action('home'), !nativeReady || nativeBusy)}
        </div>
        <div className="ai-browser-address"><h2 id="ai-browser-profile-title">{selected.name}</h2>
          <span>{nativeReady ? (embedded.session?.current_origin ?? 'https://chatgpt.com').replace(/^https:\/\//, '') : t('aiBrowser.embedded.notOpened')}</span></div>
        <Button variant="quiet" iconOnly className="ai-browser-open" disabled={selectedBusy || !selectedAvailable} aria-label={t('aiBrowser.embedded.openExternal')} title={t('aiBrowser.embedded.openExternal')}
          onClick={() => void embedded.withHiddenSurface(() => setOutside(true))}>{selectedBusy ? <Loader2 size={17} className="l-spin" /> : <ExternalLink size={17} />}</Button>
        <Button ref={pinsButton} variant="quiet" className="ai-browser-pins-button" aria-haspopup="dialog" aria-expanded={pins} onClick={() => setPins(!pins)}>
          <Bookmark size={16} /><span>{t('aiBrowser.bookmarks')}</span><ChevronDown size={15} /></Button>
        <ActionMenu label={t('aiBrowser.moreActions')} items={[
          { key: 'edit', label: t('aiBrowser.editProfile'), icon: <Pencil size={16} />, disabled: selectedBusy, onSelect: () => edit(selected) },
          { key: 'window', label: t('aiBrowser.openWithTabs'), hint: t('aiBrowser.openWithTabsHint'), icon: <Globe2 size={16} />, disabled: selectedBusy || !selectedAvailable, onSelect: () => void openProfile(selected, 'browser') },
          { key: 'folder', label: t('aiBrowser.embedded.downloadFolder'), icon: <FolderOpen size={16} />, disabled: !nativeReady || nativeBusy, onSelect: () => void embedded.action('downloadfolder') },
          { key: 'archive', label: t('aiBrowser.archive'), hint: t('aiBrowser.archiveHint'), icon: <Archive size={16} />, divided: true, disabled: selectedBusy, onSelect: () => void toggleArchived(selected) },
        ]} />
        <Popover open={pins} onClose={() => setPins(false)} anchorRef={pinsButton} placement="bottom-end" label={t('aiBrowser.bookmarks')} className="ai-browser-pins">
          <Pins key={selected.id} profile={selected} busy={selectedBusy} openable={embedded.supported === true && !nativeBusy} open={(url) => void openBookmark(url)}
            remove={(id) => void removeBookmark(selected, id)} />
        </Popover>
      </header>}
      {selected && !selected.archived && <SilkStrip className="ai-browser-progress" active={loading} label={t(`aiBrowser.embedded.${status}`)} />}
      {embedded.error != null && <div className="ai-browser-message is-error ai-browser-native-error" role="alert"><span>{t(embeddedBrowserErrorKey(embedded.error))}</span>
        <Button disabled={nativeBusy} onClick={() => void embedded.retry()}>{t('aiBrowser.retry')}</Button></div>}

      <div ref={viewport} className="ai-browser-native-viewport" data-testid="embedded-viewport">
        {state.loading && !state.loaded ? <Blank title={t('aiBrowser.loading')} />
          : selected?.archived ? <Blank className="ai-browser-archive-panel" title={t('aiBrowser.archivedTitle')} text={t('aiBrowser.archiveHelp')}>
            <Button variant="primary" disabled={selectedBusy} onClick={() => void toggleArchived(selected)}><Undo2 size={16} />{t('aiBrowser.restore')}</Button></Blank>
          : !selected ? <Blank title={t(showArchived ? 'aiBrowser.archiveEmptyTitle' : 'aiBrowser.emptyTitle')} text={t(showArchived ? 'aiBrowser.archiveEmptyHelp' : 'aiBrowser.embedded.emptyHelp')}>
            {!showArchived && <Button variant="primary" disabled={Boolean(state.loadError)} onClick={() => edit(null)}><Plus size={17} />{t('aiBrowser.addFirstProfile')}</Button>}</Blank>
          : embedded.supported === false ? <Blank title={t('aiBrowser.embedded.unsupportedTitle')} text={t('aiBrowser.embedded.errors.unsupported')} />
          : embedded.released ? <Blank title={t('aiBrowser.embedded.releasedTitle')} text={t('aiBrowser.embedded.releasedHelp')}>
            <Button variant="primary" onClick={() => void embedded.activate()}>{t('aiBrowser.embedded.reopen')}</Button></Blank>
          : embedded.error != null ? <Blank title={t('aiBrowser.embedded.awaitingRetry')} />
          // The page steps aside while a menu or a dialog is open, so say that it is still there.
          : nativeReady && !embedded.opening ? <Blank title={t('aiBrowser.embedded.paused')} />
          : <Blank title={t('aiBrowser.embedded.opening')} text={t('aiBrowser.embedded.firstLogin')} />}
      </div>

      {selected && !selected.archived && <footer className="ai-browser-session-toolbar">
        <span className="ai-browser-muted ai-browser-session-status" role="status" data-warn={status === 'offline' || status === 'error' || undefined}>{t(`aiBrowser.embedded.${status}`)}</span>
        <span className="ai-browser-line ai-browser-muted" title={t('aiBrowser.embedded.lightHelp')}><span aria-hidden="true">{t('aiBrowser.embedded.smoothChat')}</span>
          <Switch label={t('aiBrowser.embedded.smoothChat')} checked={embedded.session?.light_session_enabled ?? false} disabled={!nativeReady || embedded.actionBusy} onCheckedChange={(on) => void embedded.toggleLightSession(on)} /></span>
        <Button variant="quiet" className="ai-browser-downloads" disabled={!nativeReady || nativeBusy} aria-label={t('aiBrowser.embedded.downloads')} title={t('aiBrowser.embedded.downloadsHelp')} onClick={() => void embedded.action('downloads')}>
          <Download size={16} /><span>{t('aiBrowser.embedded.downloads')}</span></Button>
        <div className="ai-browser-line ai-browser-zoom" role="group" aria-label={t('aiBrowser.embedded.zoom')}>
          {icon(t('aiBrowser.embedded.zoomOut'), <Minus size={16} />, () => void embedded.action('zoom', Math.max(0.5, Math.round((zoom - 0.1) * 10) / 10)), !nativeReady || nativeBusy || zoom <= 0.5)}
          <Button variant="quiet" className="ai-browser-zoom-reset" disabled={!nativeReady || nativeBusy} aria-label={t('aiBrowser.embedded.resetZoom')} title={t('aiBrowser.embedded.resetZoom')} onClick={() => void embedded.action('zoom', 1)}>{Math.round(zoom * 100)}%</Button>
          {icon(t('aiBrowser.embedded.zoomIn'), <Plus size={16} />, () => void embedded.action('zoom', Math.min(2, Math.round((zoom + 0.1) * 10) / 10)), !nativeReady || nativeBusy || zoom >= 2)}
        </div>
        <Button variant="quiet" className="ai-browser-release" disabled={!nativeReady || nativeBusy} onClick={() => void embedded.withHiddenSurface(() => setReleaseConfirm(true))}>{t('aiBrowser.embedded.release')}</Button>
      </footer>}
    </section>

    {editor && <ProfileEditor profile={editor.profile} onClose={() => setEditor(null)} onSaved={(profile) => {
      setShowArchived(profile.archived); setQuery(''); setNotice({ text: t('aiBrowser.profileSaved', { name: profile.name }) }); setEditor(null);
    }} />}
    <Dialog open={releaseConfirm} className="ai-browser-confirm" title={t('aiBrowser.embedded.releaseTitle')} dismissible={!embedded.actionBusy} onClose={() => setReleaseConfirm(false)}
      footer={<><Button variant="quiet" disabled={embedded.actionBusy} onClick={() => setReleaseConfirm(false)}>{t('aiBrowser.cancel')}</Button>
        <Button variant="primary" disabled={embedded.actionBusy} onClick={() => void embedded.release().then((closed) => { if (closed) setReleaseConfirm(false); })}>{t('aiBrowser.embedded.releaseConfirm')}</Button></>}>
      <p>{t('aiBrowser.embedded.releaseWarning')}</p>
      {embedded.error != null && <p className="ai-browser-form-error" role="alert">{t(embeddedBrowserErrorKey(embedded.error))}</p>}
    </Dialog>
    {selected && <Dialog open={outside} className="ai-browser-confirm" title={t('aiBrowser.outsideTitle')} onClose={() => setOutside(false)}
      footer={<><Button variant="quiet" onClick={() => setOutside(false)}>{t('aiBrowser.cancel')}</Button>
        <Button variant="primary" disabled={selectedBusy} onClick={() => { setOutside(false); void openProfile(selected); }}>{t('aiBrowser.outsideConfirm', { browser: browserName(selected.browser) })}</Button></>}>
      <p>{t('aiBrowser.embedded.externalHelp')}</p>
    </Dialog>}
    {embedded.externalLink && <Dialog open className="ai-browser-confirm" title={t('aiBrowser.embedded.externalTitle')} description={t('aiBrowser.embedded.externalConfirmHelp')} dismissible={!externalBusy} onClose={() => embedded.dismissExternalLink()}
      footer={<><Button variant="quiet" disabled={externalBusy} onClick={() => embedded.dismissExternalLink()}>{t('aiBrowser.cancel')}</Button>
        <Button variant="primary" disabled={externalBusy} onClick={() => void openExternalLink()}>{t('aiBrowser.embedded.externalConfirm')}</Button></>}>
      <code className="ai-browser-external-origin">{embedded.externalLink.origin}</code>
      {externalError && <p className="ai-browser-form-error" role="alert">{t('aiBrowser.embedded.errors.external')}</p>}
    </Dialog>}
  </section>;
}

function Blank({ title, text, className = '', children }: { title: string; text?: string; className?: string; children?: ReactNode }) {
  return <div className={`ai-browser-empty ${className}`} role="status"><h2>{title}</h2>{text && <p>{text}</p>}{children}</div>;
}

/** The pages pinned to a profile. Mounted per profile, so a draft never moves to another one. */
function Pins({ profile, busy, openable, open, remove }: {
  profile: AiBrowserProfile; busy: boolean; openable: boolean; open: (url: string) => void; remove: (id: string) => void;
}) {
  const { t } = useTranslation();
  const [title, setTitle] = useState('');
  const [url, setUrl] = useState('');
  const [error, setError] = useState<unknown>(null);
  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    try { await useAiBrowserStore.getState().saveBookmark(profile.id, title, url); setTitle(''); setUrl(''); }
    catch (cause) { setError(cause); }
  }
  return <>
    {profile.bookmarks.length ? <ul className="ai-browser-bookmarks">{profile.bookmarks.map((bookmark) => <li key={bookmark.id}>
      <Row className="ai-browser-bookmark-link" title={bookmark.title} leading={<Bookmark size={16} />} disabled={busy || !openable} onPick={() => open(bookmark.url)} />
      <Button variant="quiet" iconOnly className="ai-browser-bookmark-remove" disabled={busy} aria-label={t('aiBrowser.removeBookmark', { title: bookmark.title })}
        title={t('aiBrowser.removeBookmark', { title: bookmark.title })} onClick={() => remove(bookmark.id)}><X size={16} /></Button>
    </li>)}</ul> : <p className="ai-browser-muted ai-browser-list-empty">{t('aiBrowser.noBookmarks')}</p>}
    <form className="ai-browser-bookmark-form" onSubmit={(event) => void save(event)}>
      <input className="l-input" type="text" value={title} maxLength={160} required disabled={busy} aria-label={t('aiBrowser.bookmarkTitle')} placeholder={t('aiBrowser.bookmarkTitle')} onChange={(event) => setTitle(event.target.value)} />
      <input className="l-input" type="url" value={url} maxLength={4096} required disabled={busy} aria-label={t('aiBrowser.bookmarkUrl')} placeholder="https://chatgpt.com/c/…" autoComplete="off" spellCheck={false} onChange={(event) => setUrl(event.target.value)} />
      {error != null && <p className="ai-browser-form-error" role="alert">{t(aiBrowserErrorKey(error))}</p>}
      <Button type="submit" disabled={busy}>{t('aiBrowser.addBookmark')}</Button>
    </form>
  </>;
}

function ProfileEditor({ profile, onClose, onSaved }: { profile: AiBrowserProfile | null; onClose(): void; onSaved(profile: AiBrowserProfile): void }) {
  const { t } = useTranslation();
  const browsers = useAiBrowserStore((state) => state.browsers);
  const [name, setName] = useState(profile?.name ?? '');
  const [browser, setBrowser] = useState<AiBrowserKind>(profile?.browser ?? browsers[0]?.kind ?? 'chrome');
  const [color, setColor] = useState<string>(profile?.color ?? AI_BROWSER_COLORS[0]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const form = useId();

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    setBusy(true); setError(null);
    try {
      const actions = useAiBrowserStore.getState();
      const saved = profile
        ? await actions.updateProfile(profile.id, { name, color, archived: profile.archived })
        : await actions.createProfile({ name, color, browser });
      onSaved(saved);
    } catch (cause) { setError(cause); setBusy(false); }
  }

  return <Dialog open className="ai-browser-editor" title={t(profile ? 'aiBrowser.editProfile' : 'aiBrowser.addProfile')} description={t('aiBrowser.createHelp')}
    dismissible={!busy} onClose={onClose} footer={<><Button variant="quiet" disabled={busy} onClick={onClose}>{t('aiBrowser.cancel')}</Button>
      <Button type="submit" form={form} variant="primary" disabled={busy || !name.trim()}>{busy && <Loader2 size={16} className="l-spin" />}{t(profile ? 'aiBrowser.save' : 'aiBrowser.createProfile')}</Button></>}>
    <form id={form} onSubmit={(event) => void save(event)}>
      <Field label={t('aiBrowser.profileName')}><input className="l-input" type="text" value={name} maxLength={80} required autoFocus disabled={busy} onChange={(event) => setName(event.target.value)} placeholder={t('aiBrowser.profileNamePlaceholder')} /></Field>
      <fieldset className="ai-browser-colors" disabled={busy}><legend>{t('aiBrowser.profileColor')}</legend>
        {AI_BROWSER_COLORS.map((value, index) => <label key={value} style={{ '--profile-color': value } as CSSProperties} title={t(`aiBrowser.colors.${index}`)}>
          <input type="radio" name="profile-color" value={value} checked={color === value} onChange={() => setColor(value)} aria-label={t(`aiBrowser.colors.${index}`)} />
          <span style={{ color: inkOn(value) }}>{color === value && <Check size={17} />}</span>
        </label>)}
      </fieldset>
      <div className="l-field"><span>{t('aiBrowser.browser')}</span>{profile ? <small className="ai-browser-fixed-browser">{browserName(browser)}. {t('aiBrowser.editHelp')}</small>
        : <Segmented compact label={t('aiBrowser.browser')} value={browser} onValueChange={setBrowser} options={(['chrome', 'edge'] as const).map((kind) => ({ value: kind, label: browserName(kind), disabled: busy }))} />}</div>
      {error != null && <p className="ai-browser-form-error" role="alert">{t(aiBrowserErrorKey(error))}</p>}
    </form>
  </Dialog>;
}
