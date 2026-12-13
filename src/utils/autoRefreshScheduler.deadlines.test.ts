import assert from 'node:assert/strict';
import test, { type TestContext } from 'node:test';
import { settlePromises } from '../../tests/helpers/reactHookHarness';
import { createAutoRefreshScheduler, type AutoRefreshSchedulerTask } from './autoRefreshScheduler';

function clock(context: TestContext) {
  let now = 0;
  let sequence = 0;
  let wakeups = 0;
  const timers = new Map<number, { at: number; repeat: number; callback: () => void }>();
  const cleanups: (() => void)[] = [];
  context.mock.method(Date, 'now', () => now);
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'window');
  const add = (callback: () => void, delay = 0, repeat = 0) => {
    const id = ++sequence;
    timers.set(id, { at: now + Math.max(1, delay), repeat, callback });
    return id;
  };
  Object.defineProperty(globalThis, 'window', {
    configurable: true,
    value: {
      setTimeout: (callback: () => void, delay: number) => add(callback, delay),
      clearTimeout: (id: number) => timers.delete(id),
      setInterval: (callback: () => void, delay: number) => add(callback, delay, delay),
      clearInterval: (id: number) => timers.delete(id),
    },
  });
  context.after(() => {
    cleanups.forEach((cleanup) => cleanup());
    if (previous) Object.defineProperty(globalThis, 'window', previous);
    else Reflect.deleteProperty(globalThis, 'window');
  });
  return {
    timers,
    cleanupWith: (cleanup: () => void) => cleanups.push(cleanup),
    wakeups: () => wakeups,
    async advance(until: number) {
      for (;;) {
        const next = [...timers].filter(([, timer]) => timer.at <= until)
          .sort((left, right) => left[1].at - right[1].at)[0];
        if (!next) break;
        const [id, timer] = next;
        now = timer.at;
        timers.delete(id);
        if (timer.repeat) timers.set(id, { ...timer, at: now + timer.repeat });
        wakeups++;
        if (wakeups > 10_000) throw new Error('Scheduler is spinning');
        timer.callback();
        await settlePromises();
      }
      now = until;
      await settlePromises();
    },
  };
}

const task = (key: string, run: () => Promise<void>, intervalMs = 60_000): AutoRefreshSchedulerTask => ({
  key, label: key, intervalMs, initialDelayMs: 10_000, run,
});

test('no periodic wakeups while the next refresh is an hour away', async (context) => {
  const time = clock(context);
  let calls = 0;
  const scheduler = createAutoRefreshScheduler([{
    ...task('hourly', async () => { calls++; }, 3_600_000), initialDelayMs: 3_600_000,
  }]);
  time.cleanupWith(scheduler.stop);
  scheduler.start();
  await time.advance(3_599_999);
  assert.equal(calls, 0);
  assert.equal(time.wakeups(), 0, 'sleep directly to the due time, not a fixed 5-second polling loop');
  assert.equal(time.timers.size, 1);
  await time.advance(3_600_000);
  assert.equal(calls, 1);
  assert.equal(time.wakeups(), 1);
});

test('bounded concurrency drains due work on completion without polling saturated workers', async (context) => {
  const time = clock(context);
  const calls: string[] = [];
  let finish!: () => void;
  const scheduler = createAutoRefreshScheduler([
    task('a', async () => { calls.push('a'); await new Promise<void>((resolve) => { finish = resolve; }); }),
    task('b', async () => { calls.push('b'); }),
  ], { maxConcurrent: 1 });
  time.cleanupWith(scheduler.stop);
  scheduler.start();
  await time.advance(10_000);
  assert.deepEqual(calls, ['a']);
  await time.advance(25_000);
  assert.equal(time.wakeups(), 1);
  finish();
  await settlePromises();
  assert.deepEqual(calls, ['a', 'b']);
});

test('a failed task releases capacity and has no unhandled rejection', async (context) => {
  const time = clock(context);
  const warnings: unknown[][] = [];
  context.mock.method(console, 'warn', (...args: unknown[]) => warnings.push(args));
  let completed = 0;
  const scheduler = createAutoRefreshScheduler([
    task('a', async () => { throw new Error('fixture failure'); }),
    task('b', async () => { completed++; }),
  ]);
  time.cleanupWith(scheduler.stop);
  scheduler.start();
  await time.advance(10_000);
  assert.equal(completed, 1);
  assert.equal(warnings.length, 1);
  assert.equal(time.timers.size, 1);
});

test('disabled and duplicate tasks do not spin or run twice', async (context) => {
  const time = clock(context);
  let skippedCalls = 0;
  let enabledCalls = 0;
  const enabled = task('enabled', async () => { enabledCalls++; });
  const scheduler = createAutoRefreshScheduler([
    { ...task('skip', async () => { skippedCalls++; }), shouldSkip: () => true },
    enabled, enabled,
    task('invalid', async () => { throw new Error('not runnable'); }, Number.POSITIVE_INFINITY),
  ], { maxConcurrent: 4 });
  time.cleanupWith(scheduler.stop);
  scheduler.start();
  await time.advance(69_999);
  assert.equal(skippedCalls, 0);
  assert.equal(enabledCalls, 1);
  assert.equal(time.wakeups(), 1);
});

test('stop and removal cannot be undone by a pending completion', async (context) => {
  const time = clock(context);
  let finish!: () => void;
  let calls = 0;
  const scheduler = createAutoRefreshScheduler([task('a', async () => {
    calls++;
    await new Promise<void>((resolve) => { finish = resolve; });
  })]);
  scheduler.start();
  await time.advance(10_000);
  scheduler.replaceTasks([]);
  scheduler.stop();
  finish();
  await settlePromises();
  scheduler.start();
  await time.advance(1_000_000);
  assert.equal(calls, 1);
  assert.equal(time.timers.size, 0);
});
