import '../../src/App.css';
import React from 'react';
import { createRoot } from 'react-dom/client';
import { createInstance } from 'i18next';
import { I18nextProvider, initReactI18next } from 'react-i18next';
import { AiBrowserPage } from '../../src/pages/AiBrowserPage';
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
let nextId = 1;
const makeId = () => `00000000-0000-4000-8000-${String(nextId++).padStart(12, '0')}`;
const getProfile = (id: unknown) => {
  const profile = profiles.find((item) => item.id === id);
  if (!profile) throw new Error('AI_BROWSER_PROFILE_NOT_FOUND');
  return profile;
};
const clone = <T,>(value: T): T => structuredClone(value);

Object.assign(window, {
  __TAURI_INTERNALS__: {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
    transformCallback: () => 1,
    unregisterCallback() {},
    async invoke(command: string, args: Record<string, unknown> = {}) {
      calls.push({ command, args: clone(args) });
      const failure = failures.get(command);
      if (failure) { failures.delete(command); throw new Error(failure); }
      switch (command) {
        case 'ai_browser_list_profiles': return clone(profiles);
        case 'ai_browser_detect_browsers': return [
          { kind: 'chrome', name: 'Google Chrome', path: 'C:/fixture/chrome.exe' },
          { kind: 'edge', name: 'Microsoft Edge', path: 'C:/fixture/msedge.exe' },
        ];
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
    get profiles() { return clone(profiles); },
    get calls() { return clone(calls); },
    get bookmarkPending() { return Boolean(releaseBookmark); },
    failNext(command: string, error: string) { failures.set(command, error); },
    holdOpen() { holdOpen = true; },
    releaseOpen() { holdOpen = false; releaseOpen?.(); releaseOpen = null; },
    holdBookmark() { holdBookmark = true; },
    releaseBookmark() { holdBookmark = false; releaseBookmark?.(); releaseBookmark = null; },
  },
});

void i18n.use(initReactI18next).init({
  lng: 'vi', fallbackLng: 'en', interpolation: { escapeValue: false },
  resources: { vi: { translation: { aiBrowser: vi.aiBrowser } }, en: { translation: { aiBrowser: en.aiBrowser } } },
}).then(() => {
  createRoot(document.getElementById('root')!).render(
    <React.StrictMode><I18nextProvider i18n={i18n}><div className="fixture-shell"><AiBrowserPage />
      <p className="fixture-note">Bản kiểm thử giao diện · Hồ sơ và liên kết minh họa</p>
    </div></I18nextProvider></React.StrictMode>,
  );
});
