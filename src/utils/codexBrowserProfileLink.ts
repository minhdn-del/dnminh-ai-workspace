/** Account/profile IDs only. This link never contains or transfers credentials. */
const prefix = 'dnminh.chatgpt-profile-for-codex.';
type Reader = Pick<Storage, 'getItem'>;
type Writer = Pick<Storage, 'getItem' | 'setItem'>;

export function readCodexBrowserProfileLink(accountId: string, storage?: Reader): string | null {
  try {
    const value = (storage ?? globalThis.localStorage).getItem(`${prefix}${accountId}`);
    return value && value.length <= 512 && value.trim() === value && !/[\u0000-\u0020\u007f]/.test(value) ? value : null;
  } catch {
    // A blocked WebView store must not crash every card in the account list.
    return null;
  }
}

export function writeCodexBrowserProfileLink(accountId: string, profileId: string, storage?: Writer): void {
  try {
    const target = storage ?? globalThis.localStorage;
    target.setItem(`${prefix}${accountId}`, profileId);
    if (target.getItem(`${prefix}${accountId}`) !== profileId) throw new Error('Link did not persist');
  } catch {
    throw new Error('AI_BROWSER_LINK_STORAGE');
  }
}
