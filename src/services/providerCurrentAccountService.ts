import { invoke } from '@tauri-apps/api/core';

export type ProviderCurrentPlatform =
  | 'claude_desktop_account'
  | 'claude_code_account';

export async function getProviderCurrentAccountId(
  platform: ProviderCurrentPlatform,
): Promise<string | null> {
  return await invoke('get_provider_current_account_id', { platform });
}
