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

export type EmbeddedBrowserAction = 'back' | 'forward' | 'reload' | 'home' | 'zoom' | 'downloads' | 'downloadfolder';
