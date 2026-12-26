import { useEffect, useRef, useState, type RefObject } from 'react';
import { registerModal, topModal, unregisterModal } from '../hooks/modalStack';
import { useEscCloseTopmost } from '../hooks/useEscClose';
import { isReducedMotionEnabled } from '../utils/reducedMotion';

/** Matches the closing animations in lua.css. */
export const EXIT_MS = 160;

export function exitDuration(): number {
  const reduced = isReducedMotionEnabled()
    || window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  return reduced ? 0 : EXIT_MS;
}

/** Keep a closed layer mounted until its closing animation has played. */
export function usePresence(open: boolean): { mounted: boolean; closing: boolean } {
  const [lingering, setLingering] = useState(open);

  useEffect(() => {
    if (open) {
      setLingering(true);
      return;
    }
    if (!lingering) return;
    const duration = exitDuration();
    if (duration === 0) {
      setLingering(false);
      return;
    }
    const timer = window.setTimeout(() => setLingering(false), duration);
    return () => window.clearTimeout(timer);
  }, [open, lingering]);

  return { mounted: open || lingering, closing: !open && lingering };
}

const TAB_STOPS = 'a[href], button, input, select, textarea, summary, [contenteditable="true"], [tabindex]';

function tabStops(panel: HTMLElement): HTMLElement[] {
  return [...panel.querySelectorAll<HTMLElement>(TAB_STOPS)].filter((node) =>
    node.tabIndex >= 0
    && !node.matches(':disabled')
    && !node.closest('[inert]')
    && node.getClientRects().length > 0);
}

function focusedElement(): HTMLElement | null {
  const active = document.activeElement;
  return active instanceof HTMLElement && active !== document.body ? active : null;
}

const openers = new WeakMap<Element, HTMLElement>();

/**
 * A menu item or command can open a dialog while its own layer closes. That item is
 * gone when the dialog closes, so walk back to whatever opened the closed layer.
 */
function returnTarget(opener: HTMLElement | null): HTMLElement | null {
  const visited = new Set<Element>();
  let target = opener;
  while (target && (!target.isConnected || target.closest('[inert]'))) {
    const layer: Element | null = target.closest('[data-l-layer]');
    if (!layer || visited.has(layer)) return null;
    visited.add(layer);
    target = openers.get(layer) ?? null;
  }
  return target;
}

interface LayerOptions {
  open: boolean;
  onClose: () => void;
  /** Keep Tab inside. Without it, tabbing past either end closes the layer. */
  modal: boolean;
}

/**
 * Focus and keyboard behaviour shared by every floating layer. The panel needs
 * `tabIndex={-1}` and `data-l-layer`. Layers join the app's modal stack, so Escape
 * and Tab stay correct when old and new dialogs are open together.
 *
 * `useModalFocusTrap` is not reused because it counts buttons with `tabIndex={-1}`
 * as stops, which lets Tab escape a dialog that ends with a `Segmented`.
 */
export function useLayer(
  panelRef: RefObject<HTMLElement | null>,
  { open, onClose, modal }: LayerOptions,
): void {
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  // Read while rendering: an autoFocus child takes the focus before any effect runs.
  const openerRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);
  if (open && !wasOpenRef.current) openerRef.current = focusedElement();
  wasOpenRef.current = open;

  const lastFocusRef = useRef<HTMLElement | null>(null);

  useEscCloseTopmost(open, onClose, panelRef);

  useEffect(() => {
    const panel = panelRef.current;
    if (!open || !panel) return;
    const opener = openerRef.current;
    if (opener) openers.set(panel, opener);
    if (!panel.contains(document.activeElement)) {
      // StrictMode runs this effect twice; the second run must not undo autoFocus.
      const last = lastFocusRef.current;
      (last && panel.contains(last) ? last : panel).focus({ preventScroll: true });
    }
    return () => {
      const focused = focusedElement();
      const inside = focused !== null && panel.contains(focused);
      lastFocusRef.current = inside ? focused : null;
      // The user already moved on to another control: leave the focus there.
      if (focused && !inside) return;
      returnTarget(opener)?.focus({ preventScroll: true });
    };
  }, [open, panelRef]);

  useEffect(() => {
    const panel = panelRef.current;
    if (!open || !panel) return;
    const entry = modal ? registerModal({ node: () => panel, focus: true }) : null;

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Tab' || event.defaultPrevented) return;
      const focused = focusedElement();
      const inside = focused !== null && panel.contains(focused);
      if (modal) {
        if (topModal(window, { focusOnly: true })?.node() !== panel) return;
        // Focus in a popover opened from this dialog is handled by that popover.
        if (focused && !inside) return;
      } else if (!inside) {
        return;
      }

      const stops = tabStops(panel);
      const first = stops[0] ?? panel;
      const last = stops[stops.length - 1] ?? panel;
      const atEdge = !focused
        || stops.length === 0
        || (event.shiftKey ? focused === first || focused === panel : focused === last);
      if (!atEdge) return;
      event.preventDefault();
      if (modal) (event.shiftKey ? last : first).focus();
      else onCloseRef.current();
    };

    document.addEventListener('keydown', onKeyDown, true);
    return () => {
      document.removeEventListener('keydown', onKeyDown, true);
      if (entry) unregisterModal(entry);
    };
  }, [open, modal, panelRef]);
}
