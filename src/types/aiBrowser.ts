export type AiBrowserKind = 'chrome' | 'edge';
export type AiBrowserOpenMode = 'app' | 'browser';

export interface AiBrowserBookmark {
  id: string;
  title: string;
  url: string;
}

/** Display metadata only. Browser credentials remain in its native profile. */
export interface AiBrowserProfile {
  id: string;
  name: string;
  browser: AiBrowserKind;
  color: string;
  created_at: number;
  last_opened_at: number | null;
  archived: boolean;
  bookmarks: AiBrowserBookmark[];
  light_session_enabled?: boolean;
}

export interface DetectedAiBrowser {
  kind: AiBrowserKind;
  name: string;
  path: string;
}

export interface AiBrowserOpenResult {
  action: 'opened' | 'focused';
  profile_id: string;
}

export interface AiBrowserProfileInput {
  name: string;
  browser: AiBrowserKind;
  color: string;
}

export interface AiBrowserProfileUpdate {
  name: string;
  color: string;
  archived: boolean;
}

export interface AiBrowserService {
  listProfiles(): Promise<AiBrowserProfile[]>;
  detectBrowsers(): Promise<DetectedAiBrowser[]>;
  createProfile(input: AiBrowserProfileInput): Promise<AiBrowserProfile>;
  updateProfile(profileId: string, input: AiBrowserProfileUpdate): Promise<AiBrowserProfile>;
  openProfile(profileId: string, url?: string | null, mode?: AiBrowserOpenMode): Promise<AiBrowserOpenResult>;
  saveBookmark(profileId: string, title: string, url: string): Promise<AiBrowserProfile>;
  removeBookmark(profileId: string, bookmarkId: string): Promise<AiBrowserProfile>;
}
