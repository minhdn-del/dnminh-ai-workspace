import type { EmbeddedBounds } from '../types/embeddedBrowser';

/** Convert shell CSS pixels to window logical pixels, accounting for both
 * Windows display scaling and the independent shell WebView zoom setting. */
export function nativeViewportBounds(
  rect: { x: number; y: number; width: number; height: number },
  viewport: { width: number; height: number },
  devicePixelRatio: number,
  windowScaleFactor: number,
): EmbeddedBounds | null {
  if (![rect.x, rect.y, rect.width, rect.height, viewport.width, viewport.height, devicePixelRatio, windowScaleFactor].every(Number.isFinite)
    || devicePixelRatio <= 0 || windowScaleFactor <= 0 || rect.width <= 0 || rect.height <= 0) return null;
  const left = Math.max(0, rect.x);
  const top = Math.max(0, rect.y);
  const right = Math.min(viewport.width, rect.x + rect.width);
  const bottom = Math.min(viewport.height, rect.y + rect.height);
  if (right - left < 40 || bottom - top < 40) return null;
  const zoom = devicePixelRatio / windowScaleFactor;
  return { x: left * zoom, y: top * zoom, width: (right - left) * zoom, height: (bottom - top) * zoom };
}

export function sameEmbeddedBounds(a: EmbeddedBounds | null, b: EmbeddedBounds): boolean {
  return a !== null && (['x', 'y', 'width', 'height'] as const).every((key) => Math.abs(a[key] - b[key]) < 0.25);
}

const ERROR_KEYS: Record<string, string> = {
  AI_BROWSER_EMBEDDED_UNSUPPORTED: 'unsupported',
  AI_BROWSER_EMBEDDED_RUNTIME: 'runtime',
  AI_BROWSER_EMBEDDED_NATIVE: 'runtime',
  AI_BROWSER_EMBEDDED_SECURITY: 'runtime',
  AI_BROWSER_EMBEDDED_POPUP_BLOCKED: 'popup',
  AI_BROWSER_EMBEDDED_TIMEOUT: 'runtime',
  AI_BROWSER_EMBEDDED_CREATE_FAILED: 'runtime',
  AI_BROWSER_EMBEDDED_NOT_FOUND: 'closed',
  AI_BROWSER_EMBEDDED_NOT_OPEN: 'closed',
  AI_BROWSER_EMBEDDED_UNAVAILABLE: 'runtime',
  AI_BROWSER_EMBEDDED_BOUNDS: 'bounds',
  AI_BROWSER_EMBEDDED_INVALID_BOUNDS: 'bounds',
  AI_BROWSER_EMBEDDED_POLICY: 'blocked',
  AI_BROWSER_EMBEDDED_NAVIGATION_BLOCKED: 'blocked',
  AI_BROWSER_EMBEDDED_LIMIT: 'limit',
  AI_BROWSER_UNSUPPORTED: 'unsupported',
  AI_BROWSER_PROFILE_ARCHIVED: 'archived',
  AI_BROWSER_ARCHIVED: 'archived',
  AI_BROWSER_DOWNLOAD_ACTIVE: 'downloadActive',
};

export function embeddedBrowserErrorKey(error: unknown): string {
  const code = String(error instanceof Error ? error.message : error).match(/\bAI_BROWSER_[A-Z_]+\b/)?.[0];
  return `aiBrowser.embedded.errors.${code ? ERROR_KEYS[code] ?? 'unknown' : 'unknown'}`;
}

// Only trusted shell DOM is inspected. The remote ChatGPT webview is a separate
// native surface and none of its content is visible to this code.
export function hasNativeSurfaceOverlay(doc: Document): boolean {
  return [...doc.querySelectorAll<HTMLElement>(
    'dialog[open], .modal-overlay, .qs-overlay, .side-nav-more-popover, [aria-modal="true"], [data-native-surface-overlay]',
  )].some((element) => {
    const style = getComputedStyle(element);
    return !element.hidden && style.display !== 'none' && style.visibility !== 'hidden'
      && element.getClientRects().length > 0;
  });
}
