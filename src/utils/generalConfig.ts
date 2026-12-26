import { invoke } from '@tauri-apps/api/core';

let shared: Promise<object> | undefined;
/**
 * The app's settings. Everything that reads them in answer to the same event
 * shares one trip to the backend; a read asked for later makes its own, because
 * the settings may have been saved in between.
 */
export async function readGeneralConfig<T extends object>(): Promise<T> {
  if (!shared) {
    shared = invoke<object>('get_general_config');
    setTimeout(() => { shared = undefined; }, 0);
  }
  return { ...(await shared) } as T;
}
