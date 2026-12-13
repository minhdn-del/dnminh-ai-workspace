import { Archive, ArrowLeft, ArrowRight, ArrowUpRight, Bookmark, Check, ChevronRight, Download, ExternalLink, FolderOpen, Globe2, Home, Info, Loader2, Maximize2, Minus, Monitor, PanelLeftClose, PanelLeftOpen, Pencil, Plus, RefreshCw, Search, ShieldCheck, Undo2, X, Zap } from 'lucide-react';
import { useEffect, useId, useMemo, useRef, useState, type CSSProperties, type FormEvent, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { AiBrowserKind, AiBrowserOpenMode, AiBrowserProfile } from '../types/aiBrowser';
import { useAiBrowserStore } from '../stores/useAiBrowserStore';
import { useEmbeddedBrowser } from '../hooks/useEmbeddedBrowser';
import { useEmbeddedDownloads } from '../hooks/useEmbeddedDownloads';
import { downloadBytes, downloadPercent, isRetainedDownload } from '../utils/embeddedDownloads';
import { embeddedBrowserService } from '../services/embeddedBrowserService';
import { AI_BROWSER_COLORS, aiBrowserErrorKey } from '../utils/aiBrowser';
import { embeddedBrowserErrorKey } from '../utils/embeddedBrowser';
import './AiBrowserPage.css';

const browserName = (kind: AiBrowserKind) => kind === 'chrome' ? 'Google Chrome' : 'Microsoft Edge';

export function AiBrowserPage() {
  const { t } = useTranslation();
  const state = useAiBrowserStore();
  const [query, setQuery] = useState('');
  const [showArchived, setShowArchived] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  const [editor, setEditor] = useState<{ profile: AiBrowserProfile | null } | null>(null);
  const [releaseConfirm, setReleaseConfirm] = useState(false);
  const [showDownloads, setShowDownloads] = useState(false);
  const [actionError, setActionError] = useState<unknown>(null);
  const [notice, setNotice] = useState('');
  const [showBookmarkForm, setShowBookmarkForm] = useState(false);
  const [bookmarkTitle, setBookmarkTitle] = useState('');
  const [bookmarkUrl, setBookmarkUrl] = useState('');
  const [bookmarkError, setBookmarkError] = useState<unknown>(null);
  const [externalBusy, setExternalBusy] = useState(false);
  const [externalError, setExternalError] = useState(false);
  const [online, setOnline] = useState(navigator.onLine);
  const viewport = useRef<HTMLDivElement>(null);
  const bookmarkTitleRef = useRef<HTMLInputElement>(null);
  const bookmarkEpoch = useRef(0);
  const selectedIdRef = useRef<string | null>(null);
  const bookmarkFormId = useId();
  const isWindows = /^win/i.test(navigator.platform);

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
  const visibleProfiles = useMemo(() => availableProfiles.filter((profile) => profile.name.toLocaleLowerCase()
    .includes(query.trim().toLocaleLowerCase())), [availableProfiles, query]);
  const selected = availableProfiles.find((profile) => profile.id === state.selectedId) ?? availableProfiles[0] ?? null;
  const embedded = useEmbeddedBrowser(selected && !selected.archived ? selected.id : null, viewport);
  const downloads = useEmbeddedDownloads(embedded.supported);
  const downloadingCount = downloads.items.filter((item) => item.state === 'downloading').length;
  const latestDownload = downloads.items[0];
  selectedIdRef.current = selected?.id ?? null;
  const selectedBusy = Boolean(selected && state.busyIds.includes(selected.id));
  const selectedAvailable = Boolean(selected && state.browsers.some((browser) => browser.kind === selected.browser));
  const activeCount = state.profiles.filter((profile) => !profile.archived).length;
  const archivedCount = state.profiles.length - activeCount;
  const nativeReady = embedded.supported === true && embedded.session !== null && !embedded.released;
  const nativeBusy = embedded.actionBusy || embedded.opening;
  const status = !online ? 'offline' : embedded.opening ? 'opening'
    : embedded.released ? 'released' : embedded.session?.status ?? 'notOpened';

  useEffect(() => {
    bookmarkEpoch.current++;
    setShowBookmarkForm(false); setBookmarkTitle(''); setBookmarkUrl(''); setBookmarkError(null);
    setActionError(null); setNotice('');
  }, [selected?.id]);
  useEffect(() => { if (showBookmarkForm) bookmarkTitleRef.current?.focus(); }, [showBookmarkForm]);
  useEffect(() => { setExternalError(false); }, [embedded.externalLink?.request_id]);

  async function openProfile(profile: AiBrowserProfile, mode: AiBrowserOpenMode = 'app') {
    setActionError(null); setNotice('');
    try {
      const result = await state.openProfile(profile.id, null, mode);
      setNotice(t(`aiBrowser.${result.action}`, { name: profile.name }));
    } catch (error) { setActionError(error); }
  }

  async function toggleArchived(profile: AiBrowserProfile) {
    setActionError(null); setNotice('');
    try {
      await state.updateProfile(profile.id, { name: profile.name, color: profile.color, archived: !profile.archived });
      setNotice(t(profile.archived ? 'aiBrowser.restored' : 'aiBrowser.archivedNotice', { name: profile.name }));
    } catch (error) { setActionError(error); }
  }

  async function saveBookmark(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!selected) return;
    const profileId = selected.id;
    const actionEpoch = ++bookmarkEpoch.current;
    setBookmarkError(null);
    try {
      await state.saveBookmark(profileId, bookmarkTitle, bookmarkUrl);
      if (selectedIdRef.current !== profileId || bookmarkEpoch.current !== actionEpoch) return;
      setShowBookmarkForm(false); setBookmarkTitle(''); setBookmarkUrl('');
    } catch (error) {
      if (selectedIdRef.current === profileId && bookmarkEpoch.current === actionEpoch) setBookmarkError(error);
    }
  }

  async function removeBookmark(profile: AiBrowserProfile, bookmarkId: string) {
    setActionError(null); setNotice('');
    try { await state.removeBookmark(profile.id, bookmarkId); }
    catch (error) { setActionError(error); }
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

  return <main className={`ai-browser-page${collapsed ? ' is-sidebar-collapsed' : ''}`}>
    <header className="ai-browser-header">
      <div className="ai-browser-header-copy"><span className="ai-browser-eyebrow">DNMINH AI WORKSPACE</span>
        <h1>{t('aiBrowser.embedded.title')}</h1><p>{t('aiBrowser.embedded.subtitle')}</p></div>
      <button type="button" className="btn btn-primary" disabled={state.loading || !isWindows}
        onClick={() => void embedded.withHiddenSurface(() => setEditor({ profile: null }))}>
        <Plus size={16} />{t('aiBrowser.addProfile')}
      </button>
    </header>

    {state.loadError != null && <div className="ai-browser-message is-error" role="alert">
      <span>{t(aiBrowserErrorKey(state.loadError))}</span><button type="button" className="btn btn-secondary" disabled={state.loading}
        onClick={() => void state.refreshProfiles()}>{t('aiBrowser.retry')}</button></div>}
    {actionError != null && <p className="ai-browser-message is-error" role="alert">{t(aiBrowserErrorKey(actionError))}</p>}
    {notice && <p className="ai-browser-message is-success" role="status"><Check size={15} />{notice}
      <button type="button" className="ai-browser-icon-button" aria-label={t('aiBrowser.embedded.dismiss')} onClick={() => setNotice('')}><X size={15} /></button></p>}

    <div className="ai-browser-workspace">
      <aside className="ai-browser-sidebar" aria-label={t('aiBrowser.profiles')}>
        <div className="ai-browser-sidebar-heading"><span>{t('aiBrowser.active')}<small>{activeCount}</small></span>
          <button type="button" className="ai-browser-icon-button" aria-expanded={!collapsed} title={t(collapsed ? 'aiBrowser.embedded.expandSidebar' : 'aiBrowser.embedded.collapseSidebar')}
            aria-label={t(collapsed ? 'aiBrowser.embedded.expandSidebar' : 'aiBrowser.embedded.collapseSidebar')} onClick={() => setCollapsed((value) => !value)}>
            {collapsed ? <PanelLeftOpen size={17} /> : <PanelLeftClose size={17} />}</button></div>
        {!collapsed && <>
          <div className="ai-browser-toolbar"><label className="ai-browser-search"><Search size={14} aria-hidden="true" />
            <input type="search" value={query} onChange={(event) => setQuery(event.target.value)} placeholder={t('aiBrowser.searchProfiles')} aria-label={t('aiBrowser.searchProfiles')} /></label>
            <button type="button" className="ai-browser-icon-button ai-browser-refresh" disabled={state.loading || state.detecting} aria-label={t('aiBrowser.refresh')} title={t('aiBrowser.refresh')}
              onClick={() => { void state.refreshProfiles(); void state.detectBrowsers(); }}><RefreshCw size={14} className={state.loading || state.detecting ? 'ai-browser-spin' : ''} /></button></div>
          <div className="ai-browser-filters" role="group" aria-label={t('aiBrowser.profileFilter')}>
            <button type="button" aria-pressed={!showArchived} className={!showArchived ? 'is-active' : ''} onClick={() => setShowArchived(false)}>{t('aiBrowser.active')}<span>{activeCount}</span></button>
            <button type="button" aria-pressed={showArchived} className={showArchived ? 'is-active' : ''} onClick={() => setShowArchived(true)}>{t('aiBrowser.archived')}<span>{archivedCount}</span></button>
          </div>
        </>}
        <nav className="ai-browser-profile-list" aria-label={t('aiBrowser.profiles')}>
          {visibleProfiles.map((profile) => {
            const warm = embedded.sessions.some((session) => session.profile_id === profile.id);
            return <button type="button" key={profile.id} className={`ai-browser-profile${selected?.id === profile.id ? ' is-selected' : ''}`}
              aria-current={selected?.id === profile.id ? 'true' : undefined} title={collapsed ? profile.name : undefined}
              aria-label={profile.name} onClick={() => {
                if (selected?.id === profile.id && !profile.archived && !embedded.opening && embedded.supported) void embedded.activate();
                else state.selectProfile(profile.id);
              }}>
              <span className="ai-browser-avatar" style={{ '--profile-color': profile.color } as CSSProperties}>{[...profile.name][0]?.toLocaleUpperCase()}</span>
              <span className="ai-browser-profile-copy"><strong>{profile.name}</strong><span>{t(warm ? 'aiBrowser.embedded.warm' : 'aiBrowser.embedded.notOpened')}</span></span>
              {state.busyIds.includes(profile.id) ? <Loader2 size={14} className="ai-browser-spin" /> : warm ? <span className="ai-browser-warm-dot" aria-label={t('aiBrowser.embedded.warm')} /> : <ChevronRight size={13} />}
            </button>;
          })}
          {!visibleProfiles.length && !collapsed && <p className="ai-browser-list-empty">{t(query.trim() ? 'aiBrowser.noSearchResults' : showArchived ? 'aiBrowser.archiveEmptyTitle' : 'aiBrowser.embedded.noProfiles')}</p>}
        </nav>

        {selected && !collapsed && <div className="ai-browser-profile-tools">
          <div className="ai-browser-profile-heading"><span>{t('aiBrowser.embedded.profileTools')}</span>
            <button type="button" className="ai-browser-icon-button" disabled={selectedBusy} title={t('aiBrowser.editNamedProfile', { name: selected.name })}
              aria-label={t('aiBrowser.editNamedProfile', { name: selected.name })} onClick={() => void embedded.withHiddenSurface(() => setEditor({ profile: selected }))}><Pencil size={14} /></button></div>
          <div className="ai-browser-section-heading"><h3><Bookmark size={14} />{t('aiBrowser.bookmarks')}<span>{selected.bookmarks.length}</span></h3>
            {!selected.archived && <button type="button" className="ai-browser-icon-button" disabled={selectedBusy} onClick={() => { setShowBookmarkForm((value) => !value); setBookmarkError(null); }}
              aria-expanded={showBookmarkForm} aria-controls={bookmarkFormId} title={t(showBookmarkForm ? 'aiBrowser.cancel' : 'aiBrowser.addBookmark')}
              aria-label={t(showBookmarkForm ? 'aiBrowser.cancel' : 'aiBrowser.addBookmark')}>
              {showBookmarkForm ? <X size={15} /> : <Plus size={15} />}<span className="ai-browser-sr-only">{t(showBookmarkForm ? 'aiBrowser.cancel' : 'aiBrowser.addBookmark')}</span></button>}
          </div>
          {showBookmarkForm && !selected.archived && <form id={bookmarkFormId} className="ai-browser-bookmark-form" onSubmit={(event) => void saveBookmark(event)}>
            <label>{t('aiBrowser.bookmarkTitle')}<input ref={bookmarkTitleRef} type="text" value={bookmarkTitle} maxLength={160} required disabled={selectedBusy} onChange={(event) => setBookmarkTitle(event.target.value)} placeholder={t('aiBrowser.bookmarkTitlePlaceholder')} /></label>
            <label>{t('aiBrowser.bookmarkUrl')}<input type="url" value={bookmarkUrl} maxLength={4096} required disabled={selectedBusy} onChange={(event) => setBookmarkUrl(event.target.value)} placeholder="https://chatgpt.com/c/…" autoComplete="off" spellCheck={false} /></label>
            {bookmarkError != null && <p className="ai-browser-form-error" role="alert">{t(aiBrowserErrorKey(bookmarkError))}</p>}
            <button type="submit" className="btn btn-primary" disabled={selectedBusy}>{selectedBusy && <Loader2 size={14} className="ai-browser-spin" />}{t('aiBrowser.saveBookmark')}</button>
          </form>}
          {selected.bookmarks.length ? <ul className="ai-browser-bookmarks">{selected.bookmarks.map((bookmark) => <li key={bookmark.id}>
            <button type="button" className="ai-browser-bookmark-link" disabled={selectedBusy || selected.archived || !embedded.supported || nativeBusy}
              onClick={() => void embedded.activate(bookmark.url)} title={bookmark.title}>
              <Bookmark size={14} /><span><strong>{bookmark.title}</strong></span><ArrowUpRight size={13} /></button>
            {!selected.archived && <button type="button" className="ai-browser-icon-button ai-browser-bookmark-remove" disabled={selectedBusy}
              aria-label={t('aiBrowser.removeBookmark', { title: bookmark.title })} title={t('aiBrowser.removeBookmark', { title: bookmark.title })}
              onClick={() => void removeBookmark(selected, bookmark.id)}><X size={13} /></button>}
          </li>)}</ul> : <p className="ai-browser-bookmarks-empty">{t('aiBrowser.noBookmarks')}</p>}
          {!selected.archived && <footer className="ai-browser-profile-footer">
            <button type="button" className="ai-browser-text-button" disabled={selectedBusy || !isWindows || !selectedAvailable} onClick={() => void openProfile(selected, 'browser')}><ExternalLink size={13} />{t('aiBrowser.openWithTabs')}</button>
            <button type="button" className="ai-browser-text-button" disabled={selectedBusy} onClick={() => void toggleArchived(selected)}><Archive size={13} />{t('aiBrowser.archive')}</button>
          </footer>}
          {!selectedAvailable && !state.detecting && isWindows && <p className="ai-browser-fallback-note">{t('aiBrowser.browserMissing', { browser: browserName(selected.browser) })}</p>}
          {state.detectionError != null && <p className="ai-browser-form-error" role="status">{t(aiBrowserErrorKey(state.detectionError))}</p>}
        </div>}
        {!collapsed && <div className="ai-browser-sidebar-foot"><ShieldCheck size={15} /><p>{t('aiBrowser.embedded.localSessions')}</p></div>}
      </aside>

      <section className="ai-browser-chat" aria-label={t('aiBrowser.embedded.chatRegion')}>
        <header className="ai-browser-chat-toolbar">
          <div className="ai-browser-history-controls" role="group" aria-label={t('aiBrowser.embedded.navigation')}>
            <button type="button" className="ai-browser-icon-button" disabled={!nativeReady || nativeBusy} aria-label={t('aiBrowser.embedded.back')} title={t('aiBrowser.embedded.back')} onClick={() => void embedded.action('back')}><ArrowLeft size={16} /></button>
            <button type="button" className="ai-browser-icon-button" disabled={!nativeReady || nativeBusy} aria-label={t('aiBrowser.embedded.forward')} title={t('aiBrowser.embedded.forward')} onClick={() => void embedded.action('forward')}><ArrowRight size={16} /></button>
            <button type="button" className="ai-browser-icon-button" disabled={!nativeReady || embedded.actionBusy} aria-label={t('aiBrowser.embedded.reload')} title={t('aiBrowser.embedded.reload')} onClick={() => void embedded.action('reload')}><RefreshCw size={15} className={embedded.session?.status === 'loading' ? 'ai-browser-spin' : ''} /></button>
            <button type="button" className="ai-browser-icon-button" disabled={!nativeReady || nativeBusy} aria-label={t('aiBrowser.embedded.home')} title={t('aiBrowser.embedded.home')} onClick={() => void embedded.action('home')}><Home size={15} /></button>
          </div>
          <div className="ai-browser-current-profile"><span className="ai-browser-profile-indicator" style={{ background: selected?.color ?? 'var(--primary)' }} />
            <h2 id="ai-browser-profile-title">{selected?.name ?? t('aiBrowser.embedded.noSelection')}</h2><span className="ai-browser-site-label" title={embedded.session?.current_origin ?? 'https://chatgpt.com'}>{(embedded.session?.current_origin ?? 'https://chatgpt.com').replace(/^https:\/\//, '')}</span></div>
          <button type="button" className="btn btn-secondary ai-browser-open" disabled={!selected || selected.archived || selectedBusy || !isWindows || !selectedAvailable}
            onClick={() => selected && void openProfile(selected)} title={t('aiBrowser.embedded.externalHelp')}>
            {selectedBusy ? <Loader2 size={14} className="ai-browser-spin" /> : <ExternalLink size={14} />}<span>{t('aiBrowser.embedded.openExternal')}</span></button>
        </header>
        <div className="ai-browser-session-toolbar">
          <div className={`ai-browser-session-status is-${status}`} role="status"><span />{t(`aiBrowser.embedded.${status}`)}</div>
          <button type="button" className={`ai-browser-download-button${downloadingCount ? ' is-downloading' : ''}`} disabled={embedded.supported !== true}
            title={t('aiBrowser.embedded.downloads.title')} aria-label={t('aiBrowser.embedded.downloads.title')}
            onClick={() => void embedded.withHiddenSurface(() => setShowDownloads(true))}>
            <Download size={14} /><span>{downloadingCount ? t('aiBrowser.embedded.downloads.activeCount', { count: downloadingCount })
              : latestDownload ? t(`aiBrowser.embedded.downloads.states.${latestDownload.state}`) : t('aiBrowser.embedded.downloads.title')}</span>
            {latestDownload && !downloadingCount && <small title={latestDownload.file_name}>{latestDownload.file_name}</small>}
          </button>
          <button type="button" role="switch" aria-checked={embedded.session?.light_session_enabled ?? false} className={`ai-browser-light-toggle${embedded.session?.light_session_enabled ? ' is-enabled' : ''}`}
            disabled={!nativeReady || embedded.actionBusy} onClick={() => void embedded.toggleLightSession(!embedded.session?.light_session_enabled)} title={t('aiBrowser.embedded.lightHelp')}>
            <Zap size={14} /><span>LightSession</span><small>{t('aiBrowser.embedded.safeMode')}</small><span className="ai-browser-switch-track" aria-hidden="true"><span /></span>
          </button>
          <div className="ai-browser-zoom" role="group" aria-label={t('aiBrowser.embedded.zoom')}>
            <button type="button" className="ai-browser-icon-button" disabled={!nativeReady || nativeBusy || (embedded.session?.zoom_factor ?? 1) <= 0.5} aria-label={t('aiBrowser.embedded.zoomOut')}
              onClick={() => void embedded.action('zoom', Math.max(0.5, Math.round(((embedded.session?.zoom_factor ?? 1) - 0.1) * 10) / 10))}><Minus size={13} /></button>
            <button type="button" className="ai-browser-zoom-reset" disabled={!nativeReady || nativeBusy} aria-label={t('aiBrowser.embedded.resetZoom')} title={t('aiBrowser.embedded.resetZoom')}
              onClick={() => void embedded.action('zoom', 1)}>{Math.round((embedded.session?.zoom_factor ?? 1) * 100)}%</button>
            <button type="button" className="ai-browser-icon-button" disabled={!nativeReady || nativeBusy || (embedded.session?.zoom_factor ?? 1) >= 2} aria-label={t('aiBrowser.embedded.zoomIn')}
              onClick={() => void embedded.action('zoom', Math.min(2, Math.round(((embedded.session?.zoom_factor ?? 1) + 0.1) * 10) / 10))}><Plus size={13} /></button>
          </div>
          <button type="button" className="ai-browser-icon-button ai-browser-release" disabled={!nativeReady || nativeBusy} aria-label={t('aiBrowser.embedded.release')} title={t('aiBrowser.embedded.release')}
            onClick={() => void embedded.withHiddenSurface(() => setReleaseConfirm(true))}><X size={16} /></button>
        </div>
        {embedded.error != null && <div className="ai-browser-message is-error ai-browser-native-error" role="alert"><span>{t(embeddedBrowserErrorKey(embedded.error))}</span>
          <button type="button" className="btn btn-secondary" disabled={nativeBusy} onClick={() => void embedded.retry()}>{t('aiBrowser.retry')}</button></div>}
        <div ref={viewport} className="ai-browser-native-viewport" data-testid="embedded-viewport">
          {state.loading && !state.loaded ? <div className="ai-browser-empty" role="status"><Loader2 size={25} className="ai-browser-spin" /><p>{t('aiBrowser.loading')}</p></div>
            : selected?.archived ? <div className="ai-browser-empty ai-browser-archive-panel"><Archive size={30} /><h2>{t('aiBrowser.archivedTitle')}</h2><p>{t('aiBrowser.archiveHelp')}</p>
              <button type="button" className="btn btn-primary" disabled={selectedBusy} onClick={() => void toggleArchived(selected)}><Undo2 size={15} />{t('aiBrowser.restore')}</button></div>
            : !selected ? <div className="ai-browser-empty"><div className="ai-browser-empty-icon"><Globe2 size={31} /></div><span className="ai-browser-eyebrow">CHATGPT · DNMINH</span>
              <h2>{t('aiBrowser.emptyTitle')}</h2><p>{t(showArchived ? 'aiBrowser.archiveEmptyHelp' : 'aiBrowser.embedded.emptyHelp')}</p>
              {!showArchived && <button type="button" className="btn btn-primary" disabled={!isWindows || Boolean(state.loadError)} onClick={() => void embedded.withHiddenSurface(() => setEditor({ profile: null }))}><Plus size={16} />{t('aiBrowser.addFirstProfile')}</button>}
              <div className="ai-browser-empty-features"><span><Monitor size={14} />{t('aiBrowser.embedded.inApp')}</span><span><ShieldCheck size={14} />{t('aiBrowser.embedded.separateSessions')}</span><span><Zap size={14} />{t('aiBrowser.embedded.quickSwitch')}</span></div>
            </div>
            : embedded.supported === false ? <div className="ai-browser-empty"><Monitor size={30} /><h2>{t('aiBrowser.embedded.unsupportedTitle')}</h2><p>{t('aiBrowser.embedded.errors.unsupported')}</p></div>
            : embedded.released ? <div className="ai-browser-empty"><Maximize2 size={30} /><h2>{t('aiBrowser.embedded.releasedTitle')}</h2><p>{t('aiBrowser.embedded.releasedHelp')}</p>
              <button type="button" className="btn btn-primary" onClick={() => void embedded.activate()}>{t('aiBrowser.embedded.reopen')}</button></div>
            : <div className="ai-browser-surface-placeholder" role="status"><Loader2 size={24} className="ai-browser-spin" /><p>{t(embedded.error != null ? 'aiBrowser.embedded.awaitingRetry' : 'aiBrowser.embedded.opening')}</p><span>{t('aiBrowser.embedded.firstLogin')}</span></div>}
        </div>
        <footer className="ai-browser-chat-footer"><span><ShieldCheck size={12} />{t('aiBrowser.embedded.isolationNote')}</span>
          <span>{t('aiBrowser.embedded.warmCount', { count: embedded.sessions.length })}</span></footer>
      </section>
    </div>
    <footer className="ai-browser-browser-status"><Info size={13} /><span>{t('aiBrowser.embedded.externalHelp')}</span></footer>

    {editor && <ProfileEditor profile={editor.profile} onClose={() => setEditor(null)} onSaved={(profile) => {
      setShowArchived(profile.archived); setQuery(''); setNotice(t('aiBrowser.profileSaved', { name: profile.name })); setEditor(null);
    }} />}
    {showDownloads && <WorkspaceDialog title={t('aiBrowser.embedded.downloads.title')} onClose={() => setShowDownloads(false)}>
      <div className="ai-browser-download-destination"><span>{t('aiBrowser.embedded.downloads.destination')}</span>
        <code>{downloads.directory ?? t('aiBrowser.embedded.downloads.systemDefault')}</code>
        <button type="button" className="btn btn-secondary" disabled={downloads.busy} onClick={() => void downloads.action('folder')}><FolderOpen size={14} />{t('aiBrowser.embedded.downloads.openFolder')}</button>
      </div>
      <p className="ai-browser-download-help">{t('aiBrowser.embedded.downloads.help')}</p>
      {downloads.error != null && <p className="ai-browser-form-error" role="alert">{t(String(downloads.error).includes('AI_BROWSER_DOWNLOAD_MISSING')
        ? 'aiBrowser.embedded.downloads.missing' : 'aiBrowser.embedded.downloads.error')}</p>}
      {downloads.items.length ? <ul className="ai-browser-download-list">{downloads.items.map((item) => <li key={item.id} className={`is-${item.state}`}>
        <div className="ai-browser-download-item-heading"><Download size={16} /><strong>{item.file_name || t('aiBrowser.embedded.downloads.unnamed')}</strong>
          <span>{t(`aiBrowser.embedded.downloads.states.${item.state}`)}</span></div>
        <small className="ai-browser-download-profile">{state.profiles.find((profile) => profile.id === item.profile_id)?.name ?? t('aiBrowser.embedded.downloads.profile')}
          {' · '}{downloadBytes(item.received_bytes)}{item.total_bytes !== null ? ` / ${downloadBytes(item.total_bytes)}` : ''}</small>
        {item.state === 'downloading' && <progress max={100} value={downloadPercent(item)} aria-label={t('aiBrowser.embedded.downloads.progress')} />}
        {item.path && <code className="ai-browser-download-path">{item.path}</code>}
        {item.state === 'blocked' && <p className="ai-browser-download-help">{t(item.reason === 'limit' ? 'aiBrowser.embedded.downloads.limit' : 'aiBrowser.embedded.downloads.blocked')}</p>}
        {item.state === 'interrupted' && <p className="ai-browser-download-help">{t('aiBrowser.embedded.downloads.interruptedHelp')}</p>}
        <div className="ai-browser-download-actions">
          {item.state === 'completed' && item.path && <button type="button" className="btn btn-secondary" disabled={downloads.busy} onClick={() => void downloads.action('reveal', item.id)}><FolderOpen size={14} />{t('aiBrowser.embedded.downloads.reveal')}</button>}
          {item.can_resume && <button type="button" className="btn btn-secondary" disabled={downloads.busy} onClick={() => void downloads.action('resume', item.id)}>{t('aiBrowser.embedded.downloads.resume')}</button>}
          {isRetainedDownload(item) && <button type="button" className="btn btn-ghost" disabled={downloads.busy} onClick={() => void downloads.action('cancel', item.id)}>{t('aiBrowser.embedded.downloads.cancel')}</button>}
        </div>
      </li>)}</ul> : <p className="ai-browser-download-empty">{t('aiBrowser.embedded.downloads.empty')}</p>}
      <footer><button type="button" className="btn btn-ghost" disabled={downloads.busy || !downloads.items.some((item) => !isRetainedDownload(item))} onClick={() => void downloads.action('clear')}>{t('aiBrowser.embedded.downloads.clear')}</button>
        <button type="button" className="btn btn-primary" onClick={() => setShowDownloads(false)}>{t('aiBrowser.embedded.downloads.close')}</button></footer>
    </WorkspaceDialog>}
    {releaseConfirm && <WorkspaceDialog title={t('aiBrowser.embedded.releaseTitle')} onClose={() => { if (!embedded.actionBusy) setReleaseConfirm(false); }}>
      <p>{t('aiBrowser.embedded.releaseWarning')}</p>
      {embedded.error != null && <p className="ai-browser-form-error" role="alert">{t(embeddedBrowserErrorKey(embedded.error))}</p>}
      <footer><button type="button" className="btn btn-secondary" disabled={embedded.actionBusy} onClick={() => setReleaseConfirm(false)}>{t('aiBrowser.cancel')}</button>
        <button type="button" className="btn btn-primary" disabled={embedded.actionBusy} onClick={() => void embedded.release().then((closed) => { if (closed) setReleaseConfirm(false); })}>{t('aiBrowser.embedded.releaseConfirm')}</button></footer>
    </WorkspaceDialog>}
    {embedded.externalLink && <WorkspaceDialog title={t('aiBrowser.embedded.externalTitle')} onClose={() => { if (!externalBusy) embedded.dismissExternalLink(); }}>
      <p>{t('aiBrowser.embedded.externalConfirmHelp')}</p><code className="ai-browser-external-origin">{embedded.externalLink.origin}</code>
      {externalError && <p className="ai-browser-form-error" role="alert">{t('aiBrowser.embedded.errors.external')}</p>}
      <footer><button type="button" className="btn btn-secondary" disabled={externalBusy} onClick={() => embedded.dismissExternalLink()}>{t('aiBrowser.cancel')}</button>
        <button type="button" className="btn btn-primary" disabled={externalBusy} onClick={() => void openExternalLink()}>{t('aiBrowser.embedded.externalConfirm')}</button></footer>
    </WorkspaceDialog>}
  </main>;
}

function WorkspaceDialog({ title, onClose, children }: { title: string; onClose(): void; children: ReactNode }) {
  const { t } = useTranslation();
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  useEffect(() => { const element = dialog.current; element?.showModal(); return () => element?.close(); }, []);
  return <dialog ref={dialog} className="ai-browser-editor ai-browser-confirm" aria-labelledby={titleId} onCancel={(event) => { event.preventDefault(); onClose(); }}>
    <header><h2 id={titleId}>{title}</h2><button type="button" className="ai-browser-icon-button" aria-label={t('aiBrowser.cancel')} onClick={onClose}><X size={18} /></button></header>{children}
  </dialog>;
}
function ProfileEditor({ profile, onClose, onSaved }: { profile: AiBrowserProfile | null; onClose(): void; onSaved(profile: AiBrowserProfile): void }) {
  const { t } = useTranslation();
  const browsers = useAiBrowserStore((state) => state.browsers);
  const [name, setName] = useState(profile?.name ?? '');
  const [browser, setBrowser] = useState<AiBrowserKind>(profile?.browser ?? browsers[0]?.kind ?? 'chrome');
  const [color, setColor] = useState(profile?.color ?? AI_BROWSER_COLORS[0]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();

  useEffect(() => {
    const element = dialog.current;
    const focused = document.activeElement;
    if (element && !element.open) element.showModal();
    return () => {
      element?.close();
      if (focused instanceof HTMLElement && focused.isConnected) focused.focus();
    };
  }, []);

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

  return <dialog ref={dialog} className="ai-browser-editor" aria-labelledby={titleId} onCancel={(event) => { event.preventDefault(); if (!busy) onClose(); }}>
    <form onSubmit={(event) => void save(event)}>
      <header><h2 id={titleId}>{t(profile ? 'aiBrowser.editProfile' : 'aiBrowser.addProfile')}</h2>
        <button type="button" className="btn btn-ghost" disabled={busy} aria-label={t('aiBrowser.cancel')} onClick={onClose}><X size={19} /></button>
      </header>
      <p>{t(profile ? 'aiBrowser.editHelp' : 'aiBrowser.createHelp')}</p>
      <label>{t('aiBrowser.profileName')}<input type="text" value={name} maxLength={80} required autoFocus disabled={busy} onChange={(event) => setName(event.target.value)} placeholder={t('aiBrowser.profileNamePlaceholder')} /></label>
      <label>{t('aiBrowser.browser')}{profile ? <span className="ai-browser-fixed-browser">{browserName(browser)}</span> :
        <select value={browser} disabled={busy} onChange={(event) => setBrowser(event.target.value as AiBrowserKind)}>
          {(['chrome', 'edge'] as const).map((kind) => <option key={kind} value={kind}>{browserName(kind)}</option>)}
        </select>}
      </label>
      <fieldset className="ai-browser-colors" disabled={busy}><legend>{t('aiBrowser.profileColor')}</legend>
        {AI_BROWSER_COLORS.map((value, index) => <label key={value} style={{ '--profile-color': value } as CSSProperties} title={t(`aiBrowser.colors.${index}`)}>
          <input type="radio" name="profile-color" value={value} checked={color === value} onChange={() => setColor(value)} aria-label={t(`aiBrowser.colors.${index}`)} />
          <span>{color === value && <Check size={17} />}</span>
        </label>)}
      </fieldset>
      {error != null && <p className="ai-browser-form-error" role="alert">{t(aiBrowserErrorKey(error))}</p>}
      <footer><button type="button" className="btn btn-secondary" disabled={busy} onClick={onClose}>{t('aiBrowser.cancel')}</button>
        <button type="submit" className="btn btn-primary" disabled={busy}>{busy && <Loader2 size={16} className="ai-browser-spin" />}{t(profile ? 'aiBrowser.save' : 'aiBrowser.createProfile')}</button>
      </footer>
    </form>
  </dialog>;
}
