import { invoke } from '@tauri-apps/api/core'

// Cached UTC offset of the system in minutes. In some webviews Intl falls back to UTC or cannot resolve IANA names,
// which shifts every time shown. Rust reads the real offset with chrono::Local, and the frontend renders
// `UTC + offset`.
let cachedOffsetMinutes: number | null = null

let initPromise: Promise<void> | null = null

// Call once early at startup. If it fails the value stays null
// and getLocalOffsetMinutes uses the webview's own offset.
export function initLocalTimeZone(): Promise<void> {
  if (initPromise) return initPromise
  initPromise = (async () => {
    try {
      cachedOffsetMinutes = await invoke<number>('get_local_timezone')
    } catch {
      cachedOffsetMinutes = null
    }
  })()
  return initPromise
}

// Local UTC offset in minutes, used to shift UTC times to local time.
export function getLocalOffsetMinutes(): number {
  if (cachedOffsetMinutes != null) return cachedOffsetMinutes
  // Fallback: the offset of the webview (0 when local time is UTC).
  return -new Date().getTimezoneOffset()
}
