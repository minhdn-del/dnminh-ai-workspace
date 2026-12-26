import { invoke } from '@tauri-apps/api/core';

let shared: Promise<object> | undefined;
/**
 * The app's settings. Everything that reads them in answer to the same event
 * shares one trip to the backend; a read asked for later makes its own, because
 * the settings may have been saved in between.
 */
export async function readGeneralConfig<T extends object>(): Promise<T> {
  if (!shared) {
    const mine = shared = invoke<object>('get_general_config');
    const over = () => { if (shared === mine) shared = undefined; };
    setTimeout(over, 0);
    // A hidden window holds timers back for up to a second, so an answer that has arrived ends the sharing too.
    mine.then(over, over);
  }
  return { ...(await shared) } as T;
}
