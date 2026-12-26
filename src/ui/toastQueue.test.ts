import assert from 'node:assert/strict';
import test from 'node:test';
import {
  dismissToast,
  EMPTY_TOASTS,
  enqueueToast,
  holdToasts,
  MAX_VISIBLE_TOASTS,
  nextDeadline,
  releaseToasts,
  settleToasts,
  TOAST_MS,
  TOAST_WITH_ACTION_MS,
  type ToastContent,
  type ToastState,
} from './toastQueue.ts';

const EXIT = 160;
const undo = { label: 'Hoàn tác', onAction: () => {} };

const add = (state: ToastState, id: string, now: number, extra: Partial<ToastContent> = {}) =>
  enqueueToast(state, { id, message: id, ...extra }, now, EXIT);
const ids = (state: ToastState) => state.queue.map((toast) => toast.id);
const running = (state: ToastState) =>
  state.queue.filter((toast) => toast.deadline !== null).map((toast) => toast.id);

test('a toast leaves after its time and is removed after the exit animation', () => {
  let state = add(EMPTY_TOASTS, 'a', 0);
  assert.equal(nextDeadline(state), TOAST_MS);
  state = settleToasts(state, TOAST_MS - 1, EXIT);
  assert.equal(state.queue[0].leaving, false);
  state = settleToasts(state, TOAST_MS, EXIT);
  assert.equal(state.queue[0].leaving, true);
  assert.equal(nextDeadline(state), TOAST_MS + EXIT);
  state = settleToasts(state, TOAST_MS + EXIT, EXIT);
  assert.deepEqual(ids(state), []);
  assert.equal(nextDeadline(state), null);
});

test('without motion an expired toast goes at once', () => {
  const state = enqueueToast(EMPTY_TOASTS, { id: 'a', message: 'a' }, 0, 0);
  assert.deepEqual(ids(settleToasts(state, TOAST_MS, 0)), []);
});

test('a toast with an undo button stays longer, and an explicit time wins', () => {
  assert.ok(TOAST_WITH_ACTION_MS > TOAST_MS);
  assert.equal(nextDeadline(add(EMPTY_TOASTS, 'a', 0, { action: undo })), TOAST_WITH_ACTION_MS);
  assert.equal(nextDeadline(add(EMPTY_TOASTS, 'a', 0, { action: undo, durationMs: 1000 })), 1000);
});

test('at most three show; the next waits and its time starts only when shown', () => {
  let state = EMPTY_TOASTS;
  for (const [index, id] of ['a', 'b', 'c', 'd'].entries()) state = add(state, id, index * 100);
  assert.equal(MAX_VISIBLE_TOASTS, 3);
  assert.deepEqual(running(state), ['a', 'b', 'c']);

  state = settleToasts(state, TOAST_MS, EXIT);
  assert.deepEqual(running(state), ['a', 'b', 'c'], 'the leaving toast still holds its place');
  state = settleToasts(state, TOAST_MS + EXIT, EXIT);
  assert.deepEqual(ids(state), ['b', 'c', 'd']);
  // d got its place only now, so its time runs from here.
  assert.equal(state.queue[2].deadline, TOAST_MS + EXIT + TOAST_MS);
});

test('dismissing plays the exit for a shown toast and drops a waiting one', () => {
  let state = EMPTY_TOASTS;
  for (const id of ['a', 'b', 'c', 'd', 'e']) state = add(state, id, 0);
  state = dismissToast(state, 'd', 10, EXIT);
  assert.deepEqual(ids(state), ['a', 'b', 'c', 'e']);
  state = dismissToast(state, 'b', 20, EXIT);
  assert.equal(state.queue[1].leaving, true);
  assert.equal(nextDeadline(state), 20 + EXIT);
  state = dismissToast(state, 'b', 100, EXIT);
  assert.equal(nextDeadline(state), 20 + EXIT, 'a second click does not restart the exit');
  state = settleToasts(state, 20 + EXIT, EXIT);
  assert.deepEqual(running(state), ['a', 'c', 'e']);
});

test('reusing an id updates in place, restarts the time and cancels leaving', () => {
  let state = add(add(EMPTY_TOASTS, 'save', 0), 'other', 0);
  state = dismissToast(state, 'save', 50, EXIT);
  state = add(state, 'save', 100, { message: 'Vừa sao lưu xong' });
  assert.deepEqual(ids(state), ['save', 'other']);
  assert.equal(state.queue[0].message, 'Vừa sao lưu xong');
  assert.equal(state.queue[0].leaving, false);
  assert.equal(state.queue[0].deadline, 100 + TOAST_MS);
});

test('holding stops the time and releasing gives it back', () => {
  let state = holdToasts(add(EMPTY_TOASTS, 'a', 0), 1000);
  assert.equal(nextDeadline(state), null);
  assert.deepEqual(running(settleToasts(state, 60_000, EXIT)), ['a']);
  state = holdToasts(state, 5000);
  state = releaseToasts(state, 9000);
  assert.equal(nextDeadline(state), TOAST_MS + 8000);
});

test('a toast dismissed while held still leaves, and an empty queue ends the hold', () => {
  let state = holdToasts(add(EMPTY_TOASTS, 'a', 0), 1000);
  state = dismissToast(state, 'a', 2000, EXIT);
  assert.equal(nextDeadline(state), 2000 + EXIT);
  state = settleToasts(state, 2000 + EXIT, EXIT);
  assert.deepEqual(state, EMPTY_TOASTS);
});

test('an endless toast needs no timer and goes only when dismissed', () => {
  let state = add(EMPTY_TOASTS, 'a', 0, { durationMs: Number.POSITIVE_INFINITY });
  assert.equal(nextDeadline(state), null);
  state = settleToasts(state, 1e12, EXIT);
  assert.deepEqual(ids(state), ['a']);
  assert.equal(dismissToast(state, 'a', 1e12, EXIT).queue[0].leaving, true);
});

test('settling always returns a new state, so a timer that fired early is set again', () => {
  const state = add(EMPTY_TOASTS, 'a', 0);
  assert.notEqual(settleToasts(state, 1, EXIT), state);
});
