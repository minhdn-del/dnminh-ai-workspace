import { Archive, ArrowUpRight, Bookmark, Check, ChevronRight, ExternalLink, Globe2, Loader2, Monitor, Pencil, Plus, RefreshCw, Search, ShieldCheck, Trash2, Undo2, X } from 'lucide-react';
import { useEffect, useId, useMemo, useRef, useState, type CSSProperties, type FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import type { AiBrowserKind, AiBrowserOpenMode, AiBrowserProfile } from '../types/aiBrowser';
import { useAiBrowserStore } from '../stores/useAiBrowserStore';
import { AI_BROWSER_COLORS, aiBrowserErrorKey } from '../utils/aiBrowser';
import './AiBrowserPage.css';

const browserName = (kind: AiBrowserKind) => kind === 'chrome' ? 'Google Chrome' : 'Microsoft Edge';

export function AiBrowserPage() {
  const { t, i18n } = useTranslation();
  const state = useAiBrowserStore();
  const [query, setQuery] = useState('');
  const [showArchived, setShowArchived] = useState(false);
  const [editor, setEditor] = useState<{ profile: AiBrowserProfile | null } | null>(null);
  const [actionError, setActionError] = useState<unknown>(null);
  const [notice, setNotice] = useState('');
  const [showBookmarkForm, setShowBookmarkForm] = useState(false);
  const [bookmarkTitle, setBookmarkTitle] = useState('');
  const [bookmarkUrl, setBookmarkUrl] = useState('');
  const [bookmarkError, setBookmarkError] = useState<unknown>(null);
  const bookmarkTitleRef = useRef<HTMLInputElement>(null);
  const bookmarkEpoch = useRef(0);
  const selectedIdRef = useRef<string | null>(null);
  const bookmarkFormId = useId();
  const isWindows = /^win/i.test(navigator.platform);

  useEffect(() => {
    void useAiBrowserStore.getState().refreshProfiles();
    void useAiBrowserStore.getState().detectBrowsers();
  }, []);

  const visibleProfiles = useMemo(() => state.profiles
    .filter((profile) => profile.archived === showArchived && profile.name.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()))
    .sort((a, b) => (b.last_opened_at ?? b.created_at) - (a.last_opened_at ?? a.created_at)), [state.profiles, showArchived, query]);
  const selected = visibleProfiles.find((profile) => profile.id === state.selectedId) ?? visibleProfiles[0] ?? null;
  selectedIdRef.current = selected?.id ?? null;
  const selectedBusy = Boolean(selected && state.busyIds.includes(selected.id));
  const selectedAvailable = Boolean(selected && state.browsers.some((browser) => browser.kind === selected.browser));
  const activeCount = state.profiles.filter((profile) => !profile.archived).length;
  const archivedCount = state.profiles.length - activeCount;

  useEffect(() => {
    bookmarkEpoch.current++;
    setShowBookmarkForm(false);
    setBookmarkTitle('');
    setBookmarkUrl('');
    setBookmarkError(null);
  }, [selected?.id]);

  useEffect(() => { if (showBookmarkForm) bookmarkTitleRef.current?.focus(); }, [showBookmarkForm]);

  function displayTime(value: number | null) {
    if (value === null) return t('aiBrowser.notOpened');
    return new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium', timeStyle: 'short' }).format(value * 1000);
  }

  async function openProfile(profile: AiBrowserProfile, mode: AiBrowserOpenMode = 'app', url: string | null = null) {
    setActionError(null); setNotice('');
    try {
      const result = await state.openProfile(profile.id, url, mode);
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

  return (
    <main className="ai-browser-page">
      <header className="ai-browser-header">
        <div>
          <div className="ai-browser-eyebrow">DNMINH AI WORKSPACE</div>
          <h1>{t('aiBrowser.title')}</h1>
          <p>{t('aiBrowser.subtitle')}</p>
        </div>
        <button type="button" className="btn btn-primary" disabled={state.loading || state.detecting || !state.browsers.length || !isWindows}
          onClick={() => setEditor({ profile: null })}>
          <Plus size={17} />{t('aiBrowser.addProfile')}
        </button>
      </header>

      <section className="ai-browser-explainer" aria-label={t('aiBrowser.howItWorks')}>
        <div className="ai-browser-explainer-icon"><Monitor size={23} /></div>
        <div><strong>{t('aiBrowser.nativeTitle')}</strong><p>{t('aiBrowser.nativeHelp')}</p></div>
        <span className="ai-browser-platform">Windows · Chrome / Edge</span>
      </section>

      {!isWindows && <p className="ai-browser-message" role="status">{t('aiBrowser.errors.unsupported')}</p>}
      {state.loadError != null && <div className="ai-browser-message is-error" role="alert">
        <span>{t(aiBrowserErrorKey(state.loadError))}</span>
        <button type="button" className="btn btn-secondary" disabled={state.loading} onClick={() => void state.refreshProfiles()}>{t('aiBrowser.retry')}</button>
      </div>}
      {actionError != null && <p className="ai-browser-message is-error" role="alert">{t(aiBrowserErrorKey(actionError))}</p>}
      {notice && <p className="ai-browser-message is-success" role="status"><Check size={17} />{notice}</p>}

      <div className="ai-browser-toolbar">
        <div className="ai-browser-filters" role="group" aria-label={t('aiBrowser.profileFilter')}>
          <button type="button" aria-pressed={!showArchived} className={!showArchived ? 'is-active' : ''} onClick={() => setShowArchived(false)}>
            {t('aiBrowser.active')}<span>{activeCount}</span>
          </button>
          <button type="button" aria-pressed={showArchived} className={showArchived ? 'is-active' : ''} onClick={() => setShowArchived(true)}>
            {t('aiBrowser.archived')}<span>{archivedCount}</span>
          </button>
        </div>
        <label className="ai-browser-search"><Search size={16} aria-hidden="true" />
          <input type="search" value={query} onChange={(event) => setQuery(event.target.value)} placeholder={t('aiBrowser.searchProfiles')} aria-label={t('aiBrowser.searchProfiles')} />
        </label>
        <button type="button" className="btn btn-secondary ai-browser-refresh" disabled={state.loading || state.detecting}
          aria-label={t('aiBrowser.refresh')} title={t('aiBrowser.refresh')}
          onClick={() => { void state.refreshProfiles(); void state.detectBrowsers(); }}>
          <RefreshCw size={16} className={state.loading || state.detecting ? 'ai-browser-spin' : ''} />
        </button>
      </div>

      {state.loading && !state.loaded ? <div className="ai-browser-empty" role="status"><Loader2 size={25} className="ai-browser-spin" /><p>{t('aiBrowser.loading')}</p></div>
        : !visibleProfiles.length ? <section className="ai-browser-empty">
          <div className="ai-browser-empty-icon">{showArchived ? <Archive size={32} /> : <Globe2 size={34} />}</div>
          <h2>{t(query.trim() ? 'aiBrowser.noSearchResults' : showArchived ? 'aiBrowser.archiveEmptyTitle' : 'aiBrowser.emptyTitle')}</h2>
          <p>{t(query.trim() ? 'aiBrowser.searchHelp' : showArchived ? 'aiBrowser.archiveEmptyHelp' : 'aiBrowser.emptyHelp')}</p>
          {!query.trim() && !showArchived && <button type="button" className="btn btn-primary" disabled={!isWindows || state.detecting || !state.browsers.length || Boolean(state.loadError)} onClick={() => setEditor({ profile: null })}>
            <Plus size={17} />{t('aiBrowser.addFirstProfile')}
          </button>}
        </section> : <div className="ai-browser-workspace">
          <nav className="ai-browser-profile-list" aria-label={t('aiBrowser.profiles')}>
            {visibleProfiles.map((profile) => <button type="button" key={profile.id}
              className={`ai-browser-profile${selected?.id === profile.id ? ' is-selected' : ''}`}
              aria-current={selected?.id === profile.id ? 'true' : undefined}
              onClick={() => state.selectProfile(profile.id)}>
              <span className="ai-browser-avatar" style={{ '--profile-color': profile.color } as CSSProperties}>{[...profile.name][0]?.toLocaleUpperCase()}</span>
              <span className="ai-browser-profile-copy"><strong>{profile.name}</strong><span>{browserName(profile.browser)}</span></span>
              {state.busyIds.includes(profile.id) ? <Loader2 size={15} className="ai-browser-spin" /> : <ChevronRight size={15} />}
            </button>)}
          </nav>

          {selected && <section className="ai-browser-detail" aria-labelledby="ai-browser-profile-title">
            <header className="ai-browser-profile-heading">
              <div className="ai-browser-avatar is-large" style={{ '--profile-color': selected.color } as CSSProperties}>{[...selected.name][0]?.toLocaleUpperCase()}</div>
              <div className="ai-browser-heading-copy"><span className="ai-browser-eyebrow">{browserName(selected.browser)}</span>
                <h2 id="ai-browser-profile-title">{selected.name}</h2>
                <p>{t('aiBrowser.lastOpened')}: {displayTime(selected.last_opened_at)}</p>
              </div>
              <button type="button" className="btn btn-secondary" disabled={selectedBusy} onClick={() => setEditor({ profile: selected })}
                aria-label={t('aiBrowser.editNamedProfile', { name: selected.name })}><Pencil size={15} /><span>{t('aiBrowser.edit')}</span></button>
            </header>

            {selected.archived ? <div className="ai-browser-archive-panel"><Archive size={22} /><div><strong>{t('aiBrowser.archivedTitle')}</strong><p>{t('aiBrowser.archiveHelp')}</p></div>
              <button type="button" className="btn btn-primary" disabled={selectedBusy} onClick={() => void toggleArchived(selected)}><Undo2 size={16} />{t('aiBrowser.restore')}</button>
            </div> : <>
              <div className="ai-browser-launch">
                <button type="button" className="btn btn-primary ai-browser-open" disabled={selectedBusy || !isWindows || !selectedAvailable}
                  onClick={() => void openProfile(selected)}>
                  {selectedBusy ? <Loader2 size={18} className="ai-browser-spin" /> : <ArrowUpRight size={18} />}{t('aiBrowser.openChatGpt')}
                </button>
                <button type="button" className="btn btn-secondary" disabled={selectedBusy || !isWindows || !selectedAvailable} onClick={() => void openProfile(selected, 'browser')}>
                  <ExternalLink size={16} />{t('aiBrowser.openWithTabs')}
                </button>
              </div>
              <p className="ai-browser-hint">{t('aiBrowser.launchHelp')}</p>
              {!selectedAvailable && !state.detecting && isWindows && <p className="ai-browser-message is-error" role="status">{t('aiBrowser.browserMissing', { browser: browserName(selected.browser) })}</p>}
            </>}

            <div className="ai-browser-section-heading"><h3><Bookmark size={18} />{t('aiBrowser.bookmarks')}<span>{selected.bookmarks.length}</span></h3>
              {!selected.archived && <button type="button" className="btn btn-ghost" disabled={selectedBusy} onClick={() => { setShowBookmarkForm((value) => !value); setBookmarkError(null); }}
                aria-expanded={showBookmarkForm} aria-controls={bookmarkFormId}>
                {showBookmarkForm ? <X size={16} /> : <Plus size={16} />}{t(showBookmarkForm ? 'aiBrowser.cancel' : 'aiBrowser.addBookmark')}
              </button>}
            </div>
            <p className="ai-browser-hint">{t('aiBrowser.bookmarkHelp')}</p>
            {showBookmarkForm && !selected.archived && <form id={bookmarkFormId} className="ai-browser-bookmark-form" onSubmit={(event) => void saveBookmark(event)}>
              <label>{t('aiBrowser.bookmarkTitle')}<input ref={bookmarkTitleRef} type="text" value={bookmarkTitle} maxLength={160} required disabled={selectedBusy} onChange={(event) => setBookmarkTitle(event.target.value)} placeholder={t('aiBrowser.bookmarkTitlePlaceholder')} /></label>
              <label>{t('aiBrowser.bookmarkUrl')}<input type="url" value={bookmarkUrl} maxLength={4096} required disabled={selectedBusy} onChange={(event) => setBookmarkUrl(event.target.value)} placeholder="https://chatgpt.com/c/…" autoComplete="off" spellCheck={false} /></label>
              {bookmarkError != null && <p className="ai-browser-form-error" role="alert">{t(aiBrowserErrorKey(bookmarkError))}</p>}
              <button type="submit" className="btn btn-primary" disabled={selectedBusy}>{selectedBusy && <Loader2 size={15} className="ai-browser-spin" />}{t('aiBrowser.saveBookmark')}</button>
            </form>}
            {selected.bookmarks.length ? <ul className="ai-browser-bookmarks">
              {selected.bookmarks.map((bookmark) => <li key={bookmark.id}>
                <button type="button" className="ai-browser-bookmark-link" disabled={selectedBusy || selected.archived || !isWindows || !selectedAvailable}
                  onClick={() => void openProfile(selected, 'app', bookmark.url)} title={bookmark.url}>
                  <Bookmark size={17} /><span><strong>{bookmark.title}</strong><span>{bookmark.url}</span></span><ArrowUpRight size={16} />
                </button>
                {!selected.archived && <button type="button" className="btn btn-ghost ai-browser-bookmark-remove" disabled={selectedBusy}
                  aria-label={t('aiBrowser.removeBookmark', { title: bookmark.title })} title={t('aiBrowser.removeBookmark', { title: bookmark.title })}
                  onClick={() => void removeBookmark(selected, bookmark.id)}><Trash2 size={15} /></button>}
              </li>)}
            </ul> : <div className="ai-browser-bookmarks-empty"><Bookmark size={21} /><p>{t('aiBrowser.noBookmarks')}</p></div>}

            {!selected.archived && <footer className="ai-browser-profile-footer"><p><ShieldCheck size={16} />{t('aiBrowser.sessionHelp')}</p>
              <button type="button" className="btn btn-ghost" disabled={selectedBusy} onClick={() => void toggleArchived(selected)}><Archive size={15} />{t('aiBrowser.archive')}</button>
            </footer>}
          </section>}
        </div>}

      <footer className="ai-browser-browser-status">
        <div><Globe2 size={16} /><span>{state.detecting ? t('aiBrowser.detecting') : state.browsers.length ? t('aiBrowser.detectedBrowsers', { browsers: state.browsers.map((browser) => browser.name).join(', ') }) : t(isWindows ? 'aiBrowser.noBrowser' : 'aiBrowser.windowsOnly')}</span></div>
        {state.detectionError != null && <p className="ai-browser-form-error" role="alert">{t(aiBrowserErrorKey(state.detectionError))}</p>}
        {!state.detecting && !state.browsers.length && isWindows && <p>{t('aiBrowser.installBrowserHelp')}</p>}
      </footer>

      {editor && <ProfileEditor profile={editor.profile} onClose={() => setEditor(null)} onSaved={(profile) => {
        setShowArchived(profile.archived); setQuery(''); setNotice(t('aiBrowser.profileSaved', { name: profile.name })); setEditor(null);
      }} />}
    </main>
  );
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
          {browsers.map((item) => <option key={item.kind} value={item.kind}>{item.name}</option>)}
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
        <button type="submit" className="btn btn-primary" disabled={busy || (!profile && !browsers.length)}>{busy && <Loader2 size={16} className="ai-browser-spin" />}{t(profile ? 'aiBrowser.save' : 'aiBrowser.createProfile')}</button>
      </footer>
    </form>
  </dialog>;
}
