export const MAX_VISIBLE_TOASTS = 3;
export const TOAST_MS = 4000;
/** Long enough to read the message, decide and reach the undo button. */
export const TOAST_WITH_ACTION_MS = 8000;

export interface ToastAction {
  label: string;
  onAction: () => void;
}

export interface ToastContent {
  message: string;
  tone?: 'neutral' | 'attention' | 'danger';
  action?: ToastAction;
  /** Overrides the usual time on screen. `Infinity` stays until dismissed. */
  durationMs?: number;
}

export interface QueuedToast extends ToastContent {
  id: string;
  /** Null while the toast waits for a free place; its time starts once it is shown. */
  deadline: number | null;
  /** Shown but playing its exit animation until the deadline. */
  leaving: boolean;
}

export interface ToastState {
  queue: readonly QueuedToast[];
  /** When the pointer or focus entered the toasts, which stops their time. */
  heldSince: number | null;
}

export const EMPTY_TOASTS: ToastState = { queue: [], heldSince: null };

function lifetime(toast: ToastContent): number {
  return toast.durationMs ?? (toast.action ? TOAST_WITH_ACTION_MS : TOAST_MS);
}

/** Expire what is due, then show waiting toasts in the places that became free. */
export function settleToasts(state: ToastState, now: number, exitMs: number): ToastState {
  const held = state.heldSince !== null;
  const kept: QueuedToast[] = [];
  for (const toast of state.queue) {
    const due = toast.deadline !== null && toast.deadline <= now && (toast.leaving || !held);
    if (!due) kept.push(toast);
    else if (!toast.leaving && exitMs > 0) kept.push({ ...toast, leaving: true, deadline: now + exitMs });
  }
  const queue = kept.map((toast, index) =>
    index < MAX_VISIBLE_TOASTS && toast.deadline === null
      ? { ...toast, deadline: now + lifetime(toast) }
      : toast,
  );
  return { queue, heldSince: queue.length > 0 ? state.heldSince : null };
}

/** Add a toast. Reusing an id updates that toast in place and restarts its time. */
export function enqueueToast(
  state: ToastState,
  toast: ToastContent & { id: string },
  now: number,
  exitMs: number,
): ToastState {
  const queued: QueuedToast = { ...toast, deadline: null, leaving: false };
  const position = state.queue.findIndex((other) => other.id === toast.id);
  const queue = position < 0
    ? [...state.queue, queued]
    : state.queue.map((other, index) => (index === position ? queued : other));
  return settleToasts({ ...state, queue }, now, exitMs);
}

export function dismissToast(
  state: ToastState,
  id: string,
  now: number,
  exitMs: number,
): ToastState {
  const queue: QueuedToast[] = [];
  for (const toast of state.queue) {
    if (toast.id !== id || toast.leaving) queue.push(toast);
    else if (toast.deadline !== null && exitMs > 0) {
      queue.push({ ...toast, leaving: true, deadline: now + exitMs });
    }
  }
  return settleToasts({ ...state, queue }, now, exitMs);
}

export function holdToasts(state: ToastState, now: number): ToastState {
  if (state.heldSince !== null || state.queue.length === 0) return state;
  return { ...state, heldSince: now };
}

/** Give back the time that passed while the toasts were held. */
export function releaseToasts(state: ToastState, now: number): ToastState {
  if (state.heldSince === null) return state;
  const paused = now - state.heldSince;
  return {
    heldSince: null,
    queue: state.queue.map((toast) =>
      toast.deadline === null || toast.leaving
        ? toast
        : { ...toast, deadline: toast.deadline + paused },
    ),
  };
}

/** When to settle next, or null when nothing is running out and no timer is needed. */
export function nextDeadline(state: ToastState): number | null {
  let next: number | null = null;
  for (const toast of state.queue) {
    if (toast.deadline === null || !Number.isFinite(toast.deadline)) continue;
    if (state.heldSince !== null && !toast.leaving) continue;
    if (next === null || toast.deadline < next) next = toast.deadline;
  }
  return next;
}
