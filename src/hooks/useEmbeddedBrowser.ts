import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useCallback, useEffect, useRef, useState, type RefObject } from 'react';
import { embeddedBrowserService as service, nextEmbeddedRequestId } from '../services/embeddedBrowserService';
import type { EmbeddedBounds, EmbeddedBrowserAction, EmbeddedSession } from '../types/embeddedBrowser';
import { hasNativeSurfaceOverlay, nativeViewportBounds, sameEmbeddedBounds } from '../utils/embeddedBrowser';

export interface EmbeddedExternalLink { profile_id: string; request_id: string; origin: string }
type FailedEmbeddedOperation =
  | { profileId: string; kind: 'action'; action: EmbeddedBrowserAction; zoom?: number }
  | { profileId: string; kind: 'lightSession'; enabled: boolean };

/** Owns only the native surface's placement and display intent. Session lifetime
 * belongs to Rust and deliberately survives page unmounts and shell overlays. */
export function useEmbeddedBrowser(profileId: string | null, viewport: RefObject<HTMLDivElement | null>) {
  const [supported, setSupported] = useState<boolean | null>(null);
  const [sessions, setSessions] = useState<EmbeddedSession[]>([]);
  const [openingId, setOpeningId] = useState<string | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [actionBusy, setActionBusy] = useState(false);
  const [releasedId, setReleasedId] = useState<string | null>(null);
  const [externalLink, setExternalLink] = useState<EmbeddedExternalLink | null>(null);
  const mounted = useRef(false);
  const currentProfile = useRef(profileId);
  currentProfile.current = profileId;
  const released = useRef<string | null>(null);
  const manualOverlay = useRef(false);
  const nativeScale = useRef<number | null>(null);
  const frame = useRef<number | null>(null);
  const displayKey = useRef<string | null>(null);
  const lastBounds = useRef<EmbeddedBounds | null>(null);
  const latestRequest = useRef(0);
  const latestStatusRequest = useRef(0);
  const activationFailed = useRef(false);
  const failedOperation = useRef<FailedEmbeddedOperation | null>(null);
  const schedule = useRef<() => void>(() => {});
  const activating = useRef<Promise<void> | null>(null);
  const externalRequest = useRef<string | null>(null);

  const receive = useCallback((session: EmbeddedSession) => {
    if (!mounted.current) return;
    setSessions((previous) => [...previous.filter((item) => item.profile_id !== session.profile_id), session]);
  }, []);

  const measure = useCallback(() => {
    const element = viewport.current;
    if (!element?.isConnected || !element.getClientRects().length || nativeScale.current === null) return null;
    return nativeViewportBounds(element.getBoundingClientRect(), { width: innerWidth, height: innerHeight },
      devicePixelRatio, nativeScale.current);
  }, [viewport]);

  const hide = useCallback(async () => {
    displayKey.current = null;
    latestRequest.current = nextEmbeddedRequestId();
    await service.visible(false, latestRequest.current);
  }, []);

  const activate = useCallback(async (url?: string) => {
    const id = currentProfile.current;
    const bounds = measure();
    if (!id || !bounds || !mounted.current) return;
    const requestId = nextEmbeddedRequestId();
    latestRequest.current = requestId;
    displayKey.current = id;
    lastBounds.current = bounds;
    released.current = null;
    setReleasedId(null);
    setOpeningId(id);
    setError(null);
    activationFailed.current = false;
    const operation = service.activate(id, bounds, requestId, url).then(({ session }) => {
      // A late completion may update that profile's status but cannot focus it,
      // clear another profile's error or undo a more recent visibility request.
      receive(session);
      if (mounted.current && latestRequest.current === requestId && currentProfile.current === id) {
        // Native activation applies the bounds captured at its start. A resize
        // sent while a cold page was being built may have had no active target,
        // or may have been overwritten by activation. Reconcile after dispatch.
        lastBounds.current = bounds;
        schedule.current();
      }
    }).catch((cause: unknown) => {
      if (mounted.current && latestRequest.current === requestId && currentProfile.current === id) {
        activationFailed.current = true;
        setError(cause);
      }
    }).finally(() => {
      if (mounted.current && latestRequest.current === requestId) setOpeningId(null);
      if (activating.current === operation) activating.current = null;
    });
    activating.current = operation;
    await operation;
  }, [measure, receive]);

  const refreshStatus = useCallback(async () => {
    const request = ++latestStatusRequest.current;
    try {
      const status = await service.status();
      if (!mounted.current || request !== latestStatusRequest.current) return;
      setSupported(status.supported);
      setSessions(status.sessions);
      setError(null);
      schedule.current();
    } catch (cause) { if (mounted.current && request === latestStatusRequest.current) setError(cause); }
  }, []);

  useEffect(() => {
    mounted.current = true;
    const unsubscribers: Array<() => void> = [];
    let disposed = false;
    const addListener = (promise: Promise<() => void>) => {
      void promise.then((unlisten) => {
        if (disposed) void Promise.resolve(unlisten()).catch(() => {});
        else unsubscribers.push(unlisten);
      })
        .catch((cause: unknown) => { if (!disposed) setError(cause); });
    };
    addListener(listen<EmbeddedSession>('ai-browser:embedded-status', ({ payload }) => { if (!disposed) receive(payload); }));
    addListener(listen<{ profile_id: string }>('ai-browser:popup-blocked', ({ payload }) => {
      if (!disposed && payload.profile_id === currentProfile.current) setError('AI_BROWSER_EMBEDDED_POPUP_BLOCKED');
    }));
    addListener(listen('ai-browser:command-palette', () => {
      if (disposed) return;
      // Rust already hid the child and invalidated pending activation. A quick
      // palette dismissal may finish before our DOM observer's next frame, so
      // invalidate display intent here rather than relying on sampling it open.
      displayKey.current = null;
      latestRequest.current = nextEmbeddedRequestId();
      setOpeningId(null);
      schedule.current();
    }));
    addListener(listen<EmbeddedExternalLink>('ai-browser:external-link', ({ payload }) => {
      if (disposed) return;
      // The backend supplies a sanitized origin, keeping query strings private.
      if (externalRequest.current) void service.discardExternal(externalRequest.current).catch(() => {});
      externalRequest.current = payload.request_id;
      manualOverlay.current = true;
      void hide().then(() => {
        if (!disposed) setExternalLink(payload);
      }).catch((cause: unknown) => { if (!disposed) setError(cause); });
    }));
    void refreshStatus();
    return () => {
      disposed = true;
      mounted.current = false;
      unsubscribers.forEach((unlisten) => { void Promise.resolve(unlisten()).catch(() => {}); });
      if (externalRequest.current) void service.discardExternal(externalRequest.current).catch(() => {});
      externalRequest.current = null;
      void hide().catch(() => {});
    };
  }, [hide, receive, refreshStatus]);

  useEffect(() => {
    released.current = null;
    setReleasedId(null);
    setOpeningId(null);
    setError(null);
    activationFailed.current = false;
    failedOperation.current = null;
    displayKey.current = null;
    let disposed = false;
    let hidden = false;
    let scaleRevision = 0;
    const sync = () => {
      frame.current = null;
      if (disposed || !mounted.current || supported !== true) return;
      const bounds = measure();
      const blocked = !profileId || released.current === profileId || manualOverlay.current
        || document.visibilityState === 'hidden' || hasNativeSurfaceOverlay(document) || !bounds;
      if (blocked) {
        if (!hidden) {
          hidden = true;
          void hide().catch((cause: unknown) => { if (!disposed) setError(cause); });
        }
        return;
      }
      hidden = false;
      if (displayKey.current !== profileId) {
        void activate();
      } else if (bounds && profileId && !sameEmbeddedBounds(lastBounds.current, bounds)) {
        lastBounds.current = bounds;
        void service.bounds(bounds, profileId).catch((cause: unknown) => { if (!disposed) setError(cause); });
      }
    };
    const requestSync = () => {
      if (disposed || frame.current !== null) return;
      frame.current = requestAnimationFrame(sync);
    };
    schedule.current = requestSync;
    // scaleFactor excludes shell zoom; devicePixelRatio includes it. Read it
    // again after each OS/window resize for monitor and DPI transitions.
    const resize = () => {
      const revision = ++scaleRevision;
      void getCurrentWindow().scaleFactor().then((scale) => {
        if (!disposed && revision === scaleRevision && Number.isFinite(scale) && scale > 0) {
          nativeScale.current = scale;
          requestSync();
        }
      }).catch((cause: unknown) => { if (!disposed) setError(cause); });
    };
    const observer = new ResizeObserver(requestSync);
    if (viewport.current) observer.observe(viewport.current);
    const overlayCandidates = 'dialog, .modal-overlay, .qs-overlay, .side-nav-more-popover, [aria-modal="true"], [data-native-surface-overlay]';
    const containsOverlay = (node: Node) => node instanceof Element
      && (node.matches(overlayCandidates) || node.querySelector(overlayCandidates) !== null);
    const overlays = new MutationObserver((mutations) => {
      // Background AI modules can update frequently. Do not rescan the whole
      // shell for ordinary text, counters or account rows; native ChatGPT is
      // already outside this DOM. Only potential overlay changes need a scan.
      if (mutations.some((mutation) => mutation.type === 'attributes'
        ? containsOverlay(mutation.target)
        : [...mutation.addedNodes, ...mutation.removedNodes].some(containsOverlay))) requestSync();
    });
    overlays.observe(document.body, { childList: true, subtree: true, attributes: true,
      attributeFilter: ['open', 'hidden', 'class', 'aria-hidden', 'aria-modal', 'style', 'data-native-surface-overlay'] });
    window.addEventListener('resize', resize);
    window.addEventListener('scroll', requestSync, true);
    window.addEventListener('config-updated', resize);
    window.visualViewport?.addEventListener('resize', resize);
    document.addEventListener('visibilitychange', requestSync);
    resize();
    return () => {
      disposed = true;
      if (frame.current !== null) cancelAnimationFrame(frame.current);
      frame.current = null;
      observer.disconnect();
      overlays.disconnect();
      window.removeEventListener('resize', resize);
      window.removeEventListener('scroll', requestSync, true);
      window.removeEventListener('config-updated', resize);
      window.visualViewport?.removeEventListener('resize', resize);
      document.removeEventListener('visibilitychange', requestSync);
      schedule.current = () => {};
      void hide().catch(() => {});
    };
  }, [activate, hide, measure, profileId, supported, viewport]);

  async function withHiddenSurface(showOverlay: () => void) {
    manualOverlay.current = true;
    try {
      if (supported) await hide();
      if (mounted.current) showOverlay();
    } catch (cause) { if (mounted.current) setError(cause); }
    finally { manualOverlay.current = false; schedule.current(); }
  }

  async function action(actionName: EmbeddedBrowserAction, zoomFactor?: number) {
    const id = currentProfile.current;
    if (!id || actionBusy) return;
    setActionBusy(true); setError(null); failedOperation.current = null;
    try { await service.action(id, actionName, zoomFactor); }
    catch (cause) {
      if (mounted.current && currentProfile.current === id) {
        failedOperation.current = { profileId: id, kind: 'action', action: actionName, zoom: zoomFactor };
        setError(cause);
      }
    }
    finally { if (mounted.current) setActionBusy(false); }
  }

  async function toggleLightSession(enabled: boolean) {
    const id = currentProfile.current;
    if (!id || actionBusy) return;
    setActionBusy(true); setError(null); failedOperation.current = null;
    try {
      await service.lightSession(id, enabled);
      if (mounted.current) setSessions((previous) => previous.map((session) => session.profile_id === id
        ? { ...session, light_session_enabled: enabled } : session));
    } catch (cause) {
      if (mounted.current && currentProfile.current === id) {
        failedOperation.current = { profileId: id, kind: 'lightSession', enabled };
        setError(cause);
      }
    }
    finally { if (mounted.current) setActionBusy(false); }
  }

  async function retry() {
    if (supported !== true) return refreshStatus();
    // Retrying a toolbar action must retry that operation, not reload an
    // otherwise healthy conversation and discard its draft or active stream.
    const previous = failedOperation.current;
    if (previous?.profileId === currentProfile.current) {
      return previous.kind === 'action'
        ? action(previous.action, previous.zoom)
        : toggleLightSession(previous.enabled);
    }
    // An existing page can still be hidden after its activation failed. Reload
    // does not make it visible, and would needlessly discard the unsent draft.
    if (activationFailed.current || !sessions.some((session) => session.profile_id === currentProfile.current)) {
      return activate();
    }
    // Display, geometry and blocked-popup warnings never authorize reloading
    // a healthy page. Refresh the scale and reactivate the same warm surface.
    try {
      const scale = await getCurrentWindow().scaleFactor();
      if (Number.isFinite(scale) && scale > 0) nativeScale.current = scale;
      return activate();
    } catch (cause) { if (mounted.current) setError(cause); }
  }

  async function release() {
    const id = currentProfile.current;
    if (!id) return false;
    released.current = id;
    setActionBusy(true); setError(null); failedOperation.current = null;
    try {
      await hide();
      await service.close(id);
      if (mounted.current) {
        setSessions((previous) => previous.filter((session) => session.profile_id !== id));
        setReleasedId(id);
        setOpeningId(null);
      }
      return true;
    } catch (cause) {
      released.current = null;
      if (mounted.current) setError(cause);
      schedule.current();
      return false;
    } finally { if (mounted.current) setActionBusy(false); }
  }

  function dismissExternalLink(consumed = false) {
    if (!consumed && externalRequest.current) void service.discardExternal(externalRequest.current).catch(() => {});
    externalRequest.current = null;
    setExternalLink(null);
    manualOverlay.current = false;
    schedule.current();
  }

  return {
    supported, sessions, session: sessions.find((session) => session.profile_id === profileId) ?? null,
    opening: openingId === profileId && profileId !== null, error, actionBusy,
    released: releasedId === profileId && profileId !== null,
    externalLink, dismissExternalLink, refreshStatus, activate, action, retry, toggleLightSession, release, withHiddenSurface,
  };
}
