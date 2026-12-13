import { invoke } from '@tauri-apps/api/core';
import type { EmbeddedActivation, EmbeddedBounds, EmbeddedBrowserAction, EmbeddedBrowserStatus, EmbeddedDownloadAction, EmbeddedDownloads } from '../types/embeddedBrowser';

let lastRequestId = 0;

// Shared across page mounts. A later hide must invalidate an earlier cold open,
// including React strict-mode cleanup and switches to another AI module.
export function nextEmbeddedRequestId(): number {
  lastRequestId = Math.max(Date.now() * 1000, lastRequestId + 1);
  return lastRequestId;
}

export const embeddedBrowserService = {
  status: () => invoke<EmbeddedBrowserStatus>('ai_browser_embedded_status'),
  activate: (profileId: string, bounds: EmbeddedBounds, requestId: number, url?: string) =>
    invoke<EmbeddedActivation>('ai_browser_embedded_activate', { profileId, bounds, requestId, ...(url ? { url } : {}) }),
  bounds: (bounds: EmbeddedBounds, profileId: string, requestId = nextEmbeddedRequestId()) =>
    invoke<void>('ai_browser_embedded_set_bounds', { bounds, profileId, requestId }),
  visible: (visible: boolean, requestId = nextEmbeddedRequestId()) =>
    invoke<void>('ai_browser_embedded_set_visible', { visible, requestId }),
  action: (profileId: string, action: EmbeddedBrowserAction, zoomFactor?: number) =>
    invoke<void>('ai_browser_embedded_action', { profileId, action, ...(zoomFactor === undefined ? {} : { zoomFactor }) }),
  close: (profileId: string) => invoke<void>('ai_browser_embedded_close', { profileId }),
  lightSession: (profileId: string, enabled: boolean) =>
    invoke<void>('ai_browser_embedded_set_lightsession', { profileId, enabled }),
  openExternal: (requestId: string) => invoke<void>('ai_browser_embedded_open_external', { requestId }),
  discardExternal: (requestId: string) => invoke<void>('ai_browser_embedded_discard_external', { requestId }),
  downloads: () => invoke<EmbeddedDownloads>('ai_browser_embedded_downloads'),
  downloadAction: (action: EmbeddedDownloadAction, id?: string) =>
    invoke<EmbeddedDownloads>('ai_browser_embedded_download_action', { action, id: id ?? null }),
};
