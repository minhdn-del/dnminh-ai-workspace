import { create } from 'zustand';
import type { AiBrowserOpenMode, AiBrowserOpenResult, AiBrowserProfile, AiBrowserProfileInput, AiBrowserProfileUpdate, AiBrowserService, DetectedAiBrowser } from '../types/aiBrowser';
import { normalizeAiBrowserProfile, normalizeChatGptBookmark } from '../utils/aiBrowser';

export interface AiBrowserState {
  profiles: AiBrowserProfile[];
  browsers: DetectedAiBrowser[];
  loaded: boolean;
  loading: boolean;
  detecting: boolean;
  creating: boolean;
  busyIds: string[];
  loadError: unknown;
  detectionError: unknown;
  selectedId: string | null;
  selectProfile(id: string): void;
  refreshProfiles(): Promise<void>;
  detectBrowsers(): Promise<void>;
  createProfile(input: AiBrowserProfileInput): Promise<AiBrowserProfile>;
  updateProfile(id: string, input: AiBrowserProfileUpdate): Promise<AiBrowserProfile>;
  openProfile(id: string, url?: string | null, mode?: AiBrowserOpenMode): Promise<AiBrowserOpenResult>;
  saveBookmark(id: string, title: string, url: string): Promise<AiBrowserProfile>;
  removeBookmark(id: string, bookmarkId: string): Promise<AiBrowserProfile>;
}

/** Native profiles outlive page mounts; this store holds only display metadata. */
export function createAiBrowserStore(service: AiBrowserService) {
  let listFlight: Promise<void> | null = null;
  let detectFlight: Promise<void> | null = null;
  const openFlights = new Map<string, { key: string; promise: Promise<AiBrowserOpenResult> }>();
  let revision = 0;
  const profileRevisions = new Map<string, number>();

  return create<AiBrowserState>((set, get) => {
    const receive = (profile: AiBrowserProfile) => {
      profileRevisions.set(profile.id, ++revision);
      set((state) => ({ profiles: state.profiles.some((item) => item.id === profile.id)
        ? state.profiles.map((item) => item.id === profile.id ? profile : item)
        : [...state.profiles, profile] }));
      return profile;
    };
    const begin = (id: string) => {
      if (get().busyIds.includes(id)) throw new Error('AI_BROWSER_PROFILE_BUSY');
      set((state) => ({ busyIds: [...state.busyIds, id] }));
    };
    const finish = (id: string) => set((state) => ({ busyIds: state.busyIds.filter((item) => item !== id) }));
    const mutate = async (id: string, action: () => Promise<AiBrowserProfile>) => {
      begin(id);
      try { return receive(await action()); } finally { finish(id); }
    };

    return {
      profiles: [], browsers: [], loaded: false, loading: false, detecting: false,
      creating: false, busyIds: [], loadError: null, detectionError: null, selectedId: null,
      selectProfile: (selectedId) => set({ selectedId }),
      refreshProfiles() {
        if (listFlight) return listFlight;
        const startedAt = revision;
        set({ loading: true, loadError: null });
        listFlight = Promise.resolve().then(() => service.listProfiles()).then((profiles) => {
          // An older snapshot must not overwrite an edit completed while it was loading.
          const merged = new Map(profiles.map((profile) => [profile.id, profile]));
          for (const current of get().profiles) {
            if ((profileRevisions.get(current.id) ?? 0) > startedAt) merged.set(current.id, current);
          }
          set({ profiles: [...merged.values()], loaded: true });
        }).catch((loadError: unknown) => { set({ loadError }); })
          .finally(() => { listFlight = null; set({ loading: false }); });
        return listFlight;
      },
      detectBrowsers() {
        if (detectFlight) return detectFlight;
        set({ detecting: true, detectionError: null });
        detectFlight = Promise.resolve().then(() => service.detectBrowsers())
          .then((browsers) => { set({ browsers }); })
          .catch((detectionError: unknown) => { set({ detectionError }); })
          .finally(() => { detectFlight = null; set({ detecting: false }); });
        return detectFlight;
      },
      async createProfile(input) {
        if (get().creating) throw new Error('AI_BROWSER_PROFILE_BUSY');
        const normalized = normalizeAiBrowserProfile(input);
        set({ creating: true });
        try {
          const profile = receive(await service.createProfile(normalized));
          set({ selectedId: profile.id });
          return profile;
        } finally { set({ creating: false }); }
      },
      updateProfile(id, input) {
        return mutate(id, () => service.updateProfile(id, normalizeAiBrowserProfile(input)));
      },
      openProfile(id, url = null, mode = 'app') {
        const key = JSON.stringify([url, mode]);
        const existing = openFlights.get(id);
        if (existing?.key === key) return existing.promise;
        if (existing) return Promise.reject(new Error('AI_BROWSER_PROFILE_BUSY'));
        try { begin(id); } catch (error) { return Promise.reject(error); }
        const promise = Promise.resolve().then(() => service.openProfile(id, url, mode)).then((result) => {
          const current = get().profiles.find((profile) => profile.id === id);
          if (current) receive({ ...current, last_opened_at: Math.floor(Date.now() / 1000) });
          return result;
        }).finally(() => { openFlights.delete(id); finish(id); });
        openFlights.set(id, { key, promise });
        return promise;
      },
      saveBookmark(id, title, url) {
        return mutate(id, () => {
          const bookmark = normalizeChatGptBookmark(title, url);
          return service.saveBookmark(id, bookmark.title, bookmark.url);
        });
      },
      removeBookmark(id, bookmarkId) {
        return mutate(id, () => service.removeBookmark(id, bookmarkId));
      },
    };
  });
}
