import { invoke } from '@tauri-apps/api/core';
import type { AiBrowserService } from '../types/aiBrowser';

export const aiBrowserService: AiBrowserService = {
  listProfiles: () => invoke('ai_browser_list_profiles'),
  detectBrowsers: () => invoke('ai_browser_detect_browsers'),
  createProfile: ({ name, browser, color }) => invoke('ai_browser_create_profile', { name, browser, color }),
  updateProfile: (profileId, { name, color, archived }) => invoke('ai_browser_update_profile', { profileId, name, color, archived }),
  openProfile: (profileId, url = null, mode = 'app') => invoke('ai_browser_open_profile', { profileId, url, mode }),
  saveBookmark: (profileId, title, url) => invoke('ai_browser_save_bookmark', { profileId, title, url }),
  removeBookmark: (profileId, bookmarkId) => invoke('ai_browser_remove_bookmark', { profileId, bookmarkId }),
};
