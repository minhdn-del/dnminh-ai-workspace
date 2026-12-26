import { useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';
import { X } from 'lucide-react';
import { create } from 'zustand';
import { Button } from './Button';
import {
  dismissToast as dismiss,
  EMPTY_TOASTS,
  enqueueToast,
  holdToasts,
  MAX_VISIBLE_TOASTS,
  nextDeadline,
  releaseToasts,
  settleToasts,
  type ToastContent,
  type ToastState,
} from './toastQueue';
import { exitDuration } from './useLayer';

const HOLD_CHECK_MS = 250;

const useToastStore = create<ToastState>(() => EMPTY_TOASTS);
let lastId = 0;

/** Show a toast from anywhere. Pass the id of an earlier toast to update it in place. */
export function showToast(content: ToastContent & { id?: string }): string {
  const id = content.id ?? `toast-${++lastId}`;
  useToastStore.setState((state) =>
    enqueueToast(state, { ...content, id }, Date.now(), exitDuration()));
  return id;
}

export function dismissToast(id: string): void {
  useToastStore.setState((state) => dismiss(state, id, Date.now(), exitDuration()));
}

export interface ToasterProps {
  /** Name of the notification area for screen readers. */
  label: string;
  dismissLabel: string;
}

/** Mount once per window. Toasts come from `showToast`. */
export function Toaster({ label, dismissLabel }: ToasterProps) {
  const state = useToastStore();
  const regionRef = useRef<HTMLDivElement>(null);
  const held = state.heldSince !== null;

  useEffect(() => {
    const deadline = nextDeadline(state);
    if (deadline === null) return;
    const timer = window.setTimeout(() => {
      useToastStore.setState((current) => settleToasts(current, Date.now(), exitDuration()));
    }, Math.max(0, deadline - Date.now()));
    return () => window.clearTimeout(timer);
  }, [state]);

  // Browsers send no leave event for a toast removed under the pointer, so ask
  // instead of waiting for one. Runs only while the pointer or focus is on a toast.
  useEffect(() => {
    if (!held) return;
    const timer = window.setInterval(() => {
      if (regionRef.current?.matches(':hover, :focus-within')) return;
      useToastStore.setState((current) => releaseToasts(current, Date.now()));
    }, HOLD_CHECK_MS);
    return () => window.clearInterval(timer);
  }, [held]);

  const hold = () => useToastStore.setState((current) => holdToasts(current, Date.now()));

  return createPortal(
    <div
      ref={regionRef}
      role="region"
      aria-label={label}
      aria-live="polite"
      className="l-toasts"
      onPointerEnter={hold}
      onFocus={hold}
    >
      {state.queue.slice(0, MAX_VISIBLE_TOASTS).map((toast) => (
        <div
          key={toast.id}
          role={toast.tone === 'danger' ? 'alert' : undefined}
          className="l-toast"
          data-closing={toast.leaving || undefined}
          inert={toast.leaving}
        >
          <span className="l-toast__message" data-tone={toast.tone}>{toast.message}</span>
          {toast.action && (
            <Button
              onClick={() => {
                toast.action?.onAction();
                dismissToast(toast.id);
              }}
            >
              {toast.action.label}
            </Button>
          )}
          <Button
            variant="quiet"
            iconOnly
            aria-label={dismissLabel}
            onClick={() => dismissToast(toast.id)}
          >
            <X size={17} aria-hidden="true" />
          </Button>
        </div>
      ))}
    </div>,
    document.body,
  );
}
