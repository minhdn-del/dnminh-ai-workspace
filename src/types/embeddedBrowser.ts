export interface EmbeddedBounds { x: number; y: number; width: number; height: number }

/** Operational metadata only; no page URL, conversation, account or credentials. */
export interface EmbeddedSession {
  profile_id: string;
  status: 'loading' | 'ready' | 'error';
  visible: boolean;
  light_session_enabled: boolean;
  zoom_factor: number;
  created_at: number;
  last_activated_at: number;
  current_origin?: string | null;
}

export interface EmbeddedBrowserStatus {
  supported: boolean;
  engine: 'webview2' | 'unsupported';
  active_profile_id: string | null;
  visible: boolean;
  sessions: EmbeddedSession[];
  lightsession_supported?: boolean;
}

export interface EmbeddedActivation {
  session: EmbeddedSession;
  cold_start: boolean;
  /** Native dispatch duration, not page load or time until interactive. */
  elapsed_ms: number;
}

export type EmbeddedBrowserAction = 'back' | 'forward' | 'reload' | 'home' | 'zoom';

export type EmbeddedDownloadState = 'downloading' | 'completed' | 'interrupted' | 'cancelled' | 'blocked';
export interface EmbeddedDownload {
  id: string;
  profile_id: string;
  file_name: string;
  /** Native local path, not an HTTP URL. Only delivered to the trusted shell. */
  path: string | null;
  state: EmbeddedDownloadState;
  received_bytes: number;
  total_bytes: number | null;
  can_resume: boolean;
  reason: string | null;
  started_at: number;
  revision: number;
}
export interface EmbeddedDownloads { directory: string | null; items: EmbeddedDownload[]; revision: number }
export type EmbeddedDownloadAction = 'folder' | 'reveal' | 'cancel' | 'resume' | 'clear';
