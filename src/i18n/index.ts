import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';
import enResources from '../locales/en.json';
import viResources from '../locales/vi.json';

let workspaceLocale: string | undefined;
let initPromise: Promise<void> | null = null;

i18n.on('languageChanged', (language: string) => {
  if (typeof document !== 'undefined') document.documentElement.lang = language;
});

/** 'en' for any English tag; Vietnamese for everything else, including languages offered by earlier versions. */
export function normalizeLanguage(lang: string): 'vi' | 'en' {
  return /^en(?:[-_]|$)/i.test(lang.trim()) ? 'en' : 'vi';
}

function getSavedLanguage(): string {
  try {
    return normalizeLanguage(localStorage.getItem('app-language') || 'vi');
  } catch {
    return 'vi';
  }
}

export function initI18n(locale?: string): Promise<void> {
  if (locale) workspaceLocale = normalizeLanguage(locale);
  initPromise ??= i18n
    .use(initReactI18next)
    .init({
      resources: {
        en: { translation: enResources },
        vi: { translation: viResources },
      },
      lng: workspaceLocale ?? getSavedLanguage(),
      fallbackLng: workspaceLocale || 'en',
      supportedLngs: ['vi', 'en'],
      load: 'currentOnly',
      initImmediate: false,
      interpolation: {
        escapeValue: false, // React already escapes values.
      },
    })
    .then(() => undefined);
  return initPromise;
}

export async function syncLanguage(lang: string): Promise<string> {
  await initI18n();
  const resolved = workspaceLocale ?? normalizeLanguage(lang);
  if (i18n.language !== resolved) {
    await i18n.changeLanguage(resolved);
  }
  try {
    localStorage.setItem('app-language', resolved);
  } catch {
    // ignore localStorage write failures
  }
  return resolved;
}

export async function changeLanguage(lang: string): Promise<void> {
  await syncLanguage(lang);
}

export function getCurrentLanguage(): string {
  return normalizeLanguage(i18n.language || 'vi');
}

export default i18n;
