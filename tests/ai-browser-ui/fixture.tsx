import '../../src/App.css';
import React, { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { createInstance } from 'i18next';
import { I18nextProvider, initReactI18next } from 'react-i18next';
import { AiBrowserPage } from '../../src/pages/AiBrowserPage';
import { PlatformSearch } from '../../src/components/layout/PlatformSearch';
import { CloseConfirmDialog } from '../../src/components/CloseConfirmDialog';
import type { EmbeddedDownload, EmbeddedSession } from '../../src/types/embeddedBrowser';
import type { AiBrowserProfile, AiBrowserOpenResult } from '../../src/types/aiBrowser';
import en from '../../src/locales/en.json';
import vi from '../../src/locales/vi.json';

// This fixture has no real account data and never starts a browser profile.
// Only native command boundaries are mocked; all page interactions use React.
Object.defineProperty(navigator, 'platform', { value: 'Win32', configurable: true });
const i18n = createInstance();
const profiles: AiBrowserProfile[] = [];
const calls: Array<{ command: string; args: Record<string, unknown> }> = [];
const failures = new Map<string, string>();
const opened = new Set<string>();
let holdOpen = false;
let releaseOpen: (() => void) | null = null;
let holdBookmark = false;
let releaseBookmark: (() => void) | null = null;
const callbacks = new Map<number, (value: unknown) => void>();
const listeners = new Map<number, { event: string; handler: number }>();
let nextCallback = 1;
let nextListener = 1;
let newestRequest = 0;
let activeProfile: string | null = null;
let nativeVisible = false;
let lastBounds = { x: 0, y: 0, width: 0, height: 0 };
let setPageVisible: (value: boolean) => void = () => {};
let setCloseDialogVisible: (value: boolean) => void = () => {};
let overlay: HTMLDialogElement | null = null;
let heldActivation: string | null = null;
let releaseActivation: (() => void) | null = null;
const nativePages = new Map<string, { session: EmbeddedSession; element: HTMLDivElement; draft: HTMLTextAreaElement; navigations: number }>();
const downloads: EmbeddedDownload[] = [];
let downloadRevision = 0;
let downloadDirectory = 'C:\\Users\\Fixture\\Downloads\\DNMINH AI Workspace';
const emit = (event: string, payload: unknown) => {
  for (const [id, listener] of listeners) if (listener.event === event) callbacks.get(listener.handler)?.({ event, id, payload: clone(payload) });
};
const paintNative = () => {
  for (const [id, page] of nativePages) {
    page.session.visible = id === activeProfile && nativeVisible;
    Object.assign(page.element.style, { display: page.session.visible ? 'flex' : 'none', left: `${lastBounds.x}px`, top: `${lastBounds.y}px`, width: `${lastBounds.width}px`, height: `${lastBounds.height}px` });
  }
};
const makeNativePage = (id: string) => {
  const element = document.createElement('div');
  element.className = 'fixture-native-surface';
  element.dataset.profileId = id;
  const label = document.createElement('strong');
  label.textContent = 'VÙNG WEBVIEW NATIVE · KIỂM THỬ GIAO DIỆN';
  const description = document.createElement('p');
  description.textContent = 'Bản kiểm thử mô phỏng biên lệnh Windows. Trang ChatGPT thật sẽ xuất hiện ở đây khi chạy ứng dụng trên Windows.';
  const draft = document.createElement('textarea');
  draft.placeholder = 'Bản nháp kiểm thử: giữ nguyên khi đổi hồ sơ';
  draft.setAttribute('aria-label', 'Bản nháp kiểm thử');
  element.append(label, description, draft);
  document.body.append(element);
  const now = Math.floor(Date.now() / 1000);
  const page = { session: { profile_id: id, status: 'ready', visible: true, light_session_enabled: false, zoom_factor: 1, created_at: now, last_activated_at: now } as EmbeddedSession, element, draft, navigations: 1 };
  nativePages.set(id, page);
  return page;
};
let availableBrowsers = [{ kind: 'chrome', name: 'Google Chrome', path: 'C:/fixture/chrome.exe' }, { kind: 'edge', name: 'Microsoft Edge', path: 'C:/fixture/msedge.exe' }];
let nextId = 1;
const makeId = () => `00000000-0000-4000-8000-${String(nextId++).padStart(12, '0')}`;
const getProfile = (id: unknown) => {
  const profile = profiles.find((item) => item.id === id);
  if (!profile) throw new Error('AI_BROWSER_PROFILE_NOT_FOUND');
  return profile;
};
const clone = <T,>(value: T): T => structuredClone(value);
const downloadSnapshot = () => ({ directory: downloadDirectory, items: clone(downloads), revision: downloadRevision });
const nativeDownload = (changes: Partial<EmbeddedDownload>) => {
  const existing = downloads.find((item) => item.id === changes.id);
  const item: EmbeddedDownload = {
    id: makeId(), profile_id: activeProfile ?? '', file_name: 'report.html',
    path: 'C:\\Users\\Fixture\\Downloads\\DNMINH AI Workspace\\report.html',
    state: 'downloading', received_bytes: 0, total_bytes: null, can_resume: false,
    reason: null, started_at: Math.floor(Date.now() / 1000), ...existing, ...changes,
    revision: ++downloadRevision,
  };
  if (existing) downloads.splice(downloads.indexOf(existing), 1, item);
  else downloads.unshift(item);
  emit('ai-browser:download', item);
  return clone(item);
};

Object.assign(window, {
  isTauri: true,
  __TAURI_EVENT_PLUGIN_INTERNALS__: {
    unregisterListener(_event: string, id: number) { listeners.delete(id); },
  },
  __TAURI_INTERNALS__: {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
    transformCallback: (callback: (value: unknown) => void) => { const id = nextCallback++; callbacks.set(id, callback); return id; },
    unregisterCallback(id: number) { callbacks.delete(id); },
    async invoke(command: string, args: Record<string, unknown> = {}) {
      calls.push({ command, args: clone(args) });
      const failure = failures.get(command);
      if (failure) { failures.delete(command); throw new Error(failure); }
      switch (command) {
        case 'plugin:window|scale_factor': return 1;
        case 'plugin:event|listen': { const id = nextListener++; listeners.set(id, { event: String(args.event), handler: Number(args.handler) }); return id; }
        case 'plugin:event|unlisten': listeners.delete(Number(args.eventId)); return;
        case 'ai_browser_embedded_status': return { supported: true, engine: 'webview2', lightsession_supported: true, active_profile_id: activeProfile, visible: nativeVisible, sessions: [...nativePages.values()].map((page) => clone(page.session)) };
        case 'ai_browser_embedded_downloads': return downloadSnapshot();
        case 'ai_browser_embedded_download_action': {
          if (args.action === 'folder') return downloadSnapshot();
          if (args.action === 'clear') {
            for (let i = downloads.length - 1; i >= 0; i--) if (downloads[i].state !== 'downloading' && !downloads[i].can_resume) downloads.splice(i, 1);
            downloadRevision++;
            return downloadSnapshot();
          }
          const item = downloads.find((entry) => entry.id === args.id);
          if (!item) throw new Error('AI_BROWSER_DOWNLOAD_FINISHED');
          if (args.action === 'reveal') { if (item.state !== 'completed') throw new Error('AI_BROWSER_DOWNLOAD_NOT_COMPLETE'); return downloadSnapshot(); }
          if (args.action === 'cancel') { nativeDownload({ id: item.id, state: 'cancelled', can_resume: false }); return downloadSnapshot(); }
          if (args.action === 'resume') { nativeDownload({ id: item.id, state: 'downloading', can_resume: false }); return downloadSnapshot(); }
          throw new Error('AI_BROWSER_DOWNLOAD_ACTION');
        }
        case 'ai_browser_embedded_activate': {
          const profile = getProfile(args.profileId);
          const requestId = Number(args.requestId);
          newestRequest = Math.max(newestRequest, requestId);
          if (heldActivation === profile.id) await new Promise<void>((resolve) => { releaseActivation = resolve; });
          if (requestId < newestRequest) throw new Error('AI_BROWSER_EMBEDDED_STALE_REQUEST');
          const cold = !nativePages.has(profile.id);
          const page = nativePages.get(profile.id) ?? makeNativePage(profile.id);
          if (args.url && !cold) { page.navigations++; page.draft.value = ''; }
          activeProfile = profile.id;
          nativeVisible = true;
          lastBounds = args.bounds as typeof lastBounds;
          page.session.last_activated_at = Math.floor(Date.now() / 1000);
          paintNative();
          emit('ai-browser:embedded-status', page.session);
          return { session: clone(page.session), cold_start: cold, elapsed_ms: 1 };
        }
        case 'ai_browser_embedded_set_visible': {
          const requestId = Number(args.requestId);
          if (requestId < newestRequest) return;
          newestRequest = requestId;
          nativeVisible = Boolean(args.visible);
          paintNative(); return;
        }
        case 'ai_browser_embedded_set_bounds': lastBounds = args.bounds as typeof lastBounds; paintNative(); return;
        case 'ai_browser_embedded_action': {
          const page = nativePages.get(String(args.profileId));
          if (!page) throw new Error('AI_BROWSER_EMBEDDED_NOT_FOUND');
          if (args.action === 'zoom') page.session.zoom_factor = Number(args.zoomFactor);
          else { page.navigations++; page.draft.value = ''; }
          emit('ai-browser:embedded-status', page.session); return;
        }
        case 'ai_browser_embedded_close': {
          if (downloads.some((item) => item.profile_id === args.profileId && (item.state === 'downloading' || item.can_resume))) throw new Error('AI_BROWSER_DOWNLOAD_ACTIVE');
          const page = nativePages.get(String(args.profileId));
          page?.element.remove(); nativePages.delete(String(args.profileId));
          if (activeProfile === args.profileId) { activeProfile = null; nativeVisible = false; }
          paintNative(); return;
        }
        case 'ai_browser_embedded_set_lightsession': {
          const page = nativePages.get(String(args.profileId));
          if (!page) throw new Error('AI_BROWSER_EMBEDDED_NOT_FOUND');
          page.session.light_session_enabled = Boolean(args.enabled);
          getProfile(args.profileId).light_session_enabled = Boolean(args.enabled);
          emit('ai-browser:embedded-status', page.session); return;
        }
        case 'ai_browser_embedded_open_external': return;
        case 'ai_browser_embedded_discard_external': return;
        case 'ai_browser_list_profiles': return clone(profiles);
        case 'ai_browser_detect_browsers': return clone(availableBrowsers);
        case 'ai_browser_create_profile': {
          const profile: AiBrowserProfile = {
            id: makeId(), name: String(args.name), browser: args.browser as 'chrome' | 'edge',
            color: String(args.color), created_at: Math.floor(Date.now() / 1000),
            last_opened_at: null, archived: false, bookmarks: [],
          };
          profiles.push(profile);
          return clone(profile);
        }
        case 'ai_browser_update_profile': {
          const profile = getProfile(args.profileId);
          Object.assign(profile, { name: args.name, color: args.color, archived: args.archived });
          return clone(profile);
        }
        case 'ai_browser_open_profile': {
          const profile = getProfile(args.profileId);
          if (profile.archived) throw new Error('AI_BROWSER_PROFILE_ARCHIVED');
          if (holdOpen) await new Promise<void>((resolve) => { releaseOpen = resolve; });
          const result: AiBrowserOpenResult = { action: opened.has(profile.id) && !args.url ? 'focused' : 'opened', profile_id: profile.id };
          opened.add(profile.id);
          profile.last_opened_at = Math.floor(Date.now() / 1000);
          return result;
        }
        case 'ai_browser_save_bookmark': {
          const profile = getProfile(args.profileId);
          if (holdBookmark) await new Promise<void>((resolve) => { releaseBookmark = resolve; });
          const old = profile.bookmarks.find((item) => item.url === args.url);
          if (old) old.title = String(args.title);
          else profile.bookmarks.push({ id: makeId(), title: String(args.title), url: String(args.url) });
          return clone(profile);
        }
        case 'ai_browser_remove_bookmark': {
          const profile = getProfile(args.profileId);
          profile.bookmarks = profile.bookmarks.filter((item) => item.id !== args.bookmarkId);
          return clone(profile);
        }
        default: throw new Error(`Unexpected fixture command: ${command}`);
      }
    },
  },
  fixture: {
    nativeDownload,
    delayedDownloadEvent(item: EmbeddedDownload) { emit('ai-browser:download', item); },
    setDownloadDirectory(path: string) { downloadDirectory = path; downloadRevision++; emit('ai-browser:download-directory', null); },
    get downloads() { return clone(downloads); },
    get profiles() { return clone(profiles); },
    setBrowsers(value: typeof availableBrowsers) { availableBrowsers = value; },
    get calls() { return clone(calls); },
    get bookmarkPending() { return Boolean(releaseBookmark); },
    get native() { return { activeProfile, visible: nativeVisible, bounds: clone(lastBounds), sessions: [...nativePages.entries()].map(([id, page]) => ({ id, ...clone(page.session), draft: page.draft.value, navigations: page.navigations })) }; },
    holdActivate(profileId: string) { heldActivation = profileId; },
    get activationPending() { return Boolean(releaseActivation); },
    releaseActivate() { heldActivation = null; releaseActivation?.(); releaseActivation = null; },
    setPageVisible(value: boolean) { setPageVisible(value); },
    showCloseDialog() { setCloseDialogVisible(true); },
    showOverlay() { overlay = document.createElement('dialog'); overlay.className = 'fixture-overlay'; overlay.textContent = 'Shell dialog'; document.body.append(overlay); overlay.showModal(); },
    closeOverlay() { overlay?.close(); overlay?.remove(); overlay = null; },
    externalLink(origin = 'https://example.com') { emit('ai-browser:external-link', { profile_id: activeProfile, request_id: 'external-fixture-1', origin }); },
    commandPalette() { nativeVisible = false; paintNative(); emit('ai-browser:command-palette', {}); },
    failNext(command: string, error: string) { failures.set(command, error); },
    holdOpen() { holdOpen = true; },
    releaseOpen() { holdOpen = false; releaseOpen?.(); releaseOpen = null; },
    holdBookmark() { holdBookmark = true; },
    releaseBookmark() { holdBookmark = false; releaseBookmark?.(); releaseBookmark = null; },
  },
});

function FixtureApp() {
  const [visible, setVisible] = useState(true);
  const [closeVisible, setCloseVisible] = useState(false);
  setPageVisible = setVisible;
  setCloseDialogVisible = setCloseVisible;
  return <div className="fixture-shell"><div className="fixture-search"><PlatformSearch showLabel={false} iconSize={16} onNavigate={() => {}} /></div>{visible && <AiBrowserPage />}{closeVisible && <CloseConfirmDialog trayVisible onClose={() => setCloseVisible(false)} />}<p className="fixture-note">Bản kiểm thử giao diện · Hồ sơ và liên kết minh họa</p></div>;
}

void i18n.use(initReactI18next).init({
  lng: 'vi', fallbackLng: 'en', interpolation: { escapeValue: false },
  resources: { vi: { translation: { aiBrowser: vi.aiBrowser, nav: vi.nav, common: vi.common, closeDialog: vi.closeDialog } }, en: { translation: { aiBrowser: en.aiBrowser, nav: en.nav, common: en.common, closeDialog: en.closeDialog } } },
}).then(() => {
  createRoot(document.getElementById('root')!).render(
    <React.StrictMode><I18nextProvider i18n={i18n}><FixtureApp /></I18nextProvider></React.StrictMode>,
  );
});
