export interface AutoRefreshSchedulerTask {
  key: string;
  label: string;
  intervalMs: number;
  run: () => Promise<void>;
  shouldSkip?: () => boolean;
  initialDelayMs?: number;
}

export interface AutoRefreshSchedulerOptions {
  tickMs?: number;
  maxConcurrent?: number;
}

export interface AutoRefreshSchedulerHandle {
  start: () => void;
  stop: () => void;
  replaceTasks: (tasks: AutoRefreshSchedulerTask[]) => void;
}

const DEFAULT_TICK_MS = 5_000;
const DEFAULT_MAX_CONCURRENT = 1;
const INITIAL_DELAY_WINDOW_RATIO = 0.8;
const MIN_INITIAL_DELAY_RATIO = 0.05;

interface RuntimeTask extends AutoRefreshSchedulerTask {
  nextRunAt: number;
}

function clampIntervalMs(intervalMs: number): number {
  return Math.max(intervalMs, DEFAULT_TICK_MS);
}

function stableHash(value: string): number {
  let hash = 0;
  for (let index = 0; index < value.length; index += 1) {
    hash = ((hash << 5) - hash + value.charCodeAt(index)) >>> 0;
  }
  return hash >>> 0;
}

function buildInitialDelayMs(task: AutoRefreshSchedulerTask, tickMs: number): number {
  if (typeof task.initialDelayMs === 'number' && Number.isFinite(task.initialDelayMs)) {
    return Math.max(tickMs, Math.floor(task.initialDelayMs));
  }

  const intervalMs = clampIntervalMs(task.intervalMs);
  const maxSpreadMs = Math.max(Math.floor(intervalMs * INITIAL_DELAY_WINDOW_RATIO), tickMs);
  const minDelayMs = Math.min(
    maxSpreadMs,
    Math.max(Math.floor(intervalMs * MIN_INITIAL_DELAY_RATIO), tickMs),
  );

  if (maxSpreadMs <= minDelayMs) {
    return minDelayMs;
  }

  const spreadRange = maxSpreadMs - minDelayMs + 1;
  return minDelayMs + (stableHash(task.key) % spreadRange);
}

export function createAutoRefreshScheduler(
  tasks: AutoRefreshSchedulerTask[],
  options: AutoRefreshSchedulerOptions = {},
): AutoRefreshSchedulerHandle {
  const tickMs = Math.max(1_000, options.tickMs ?? DEFAULT_TICK_MS);
  const maxConcurrent = Math.max(1, options.maxConcurrent ?? DEFAULT_MAX_CONCURRENT);

  let stopped = false;
  let started = false;
  let timerId: number | null = null;
  let timerDueAt: number | null = null;
  const runningKeys = new Set<string>();
  let runtimeTasks: RuntimeTask[] = [];

  function clearTimer() {
    if (timerId !== null) {
      window.clearTimeout(timerId);
      timerId = null;
      timerDueAt = null;
    }
  }

  function replaceTasks(nextTasks: AutoRefreshSchedulerTask[]) {
    const previousTasks = new Map(runtimeTasks.map((task) => [task.key, task]));
    const now = Date.now();
    runtimeTasks = [...new Map(nextTasks.map((task) => [task.key, task])).values()]
      .filter((task) => Number.isFinite(task.intervalMs) && task.intervalMs > 0)
      .map((task) => {
        const previous = previousTasks.get(task.key);
        return {
          ...task,
          nextRunAt: previous?.intervalMs === task.intervalMs
            ? previous.nextRunAt
            : now + buildInitialDelayMs(task, tickMs),
        };
      });
    if (started) armNextDeadline();
  }

  // One sleeping timer for the nearest deadline. A fixed five-second interval
  // woke the whole shell even with only hourly refreshes or occupied workers.
  function armNextDeadline() {
    if (!started || stopped || runningKeys.size >= maxConcurrent) {
      clearTimer();
      return;
    }
    const pending = runtimeTasks.filter((task) => !runningKeys.has(task.key));
    if (pending.length === 0) {
      clearTimer();
      return;
    }
    const dueAt = Math.min(...pending.map((task) => task.nextRunAt));
    if (timerId !== null && timerDueAt === dueAt) return;
    clearTimer();
    timerDueAt = dueAt;
    // Browsers clamp overflowing timer delays to 1 ms. Never spin for very long
    // user-configured intervals, or for an already overdue replacement task.
    timerId = window.setTimeout(() => {
      timerId = null;
      timerDueAt = null;
      scheduleDueTasks();
    }, Math.max(1, Math.min(2_147_483_647, dueAt - Date.now())));
  }

  function scheduleDueTasks() {
    if (!started || stopped || runningKeys.size >= maxConcurrent) {
      return;
    }

    const now = Date.now();
    const dueTasks = runtimeTasks
      .filter((task) => !runningKeys.has(task.key) && task.nextRunAt <= now)
      .sort((left, right) => {
        if (left.nextRunAt !== right.nextRunAt) {
          return left.nextRunAt - right.nextRunAt;
        }
        return left.key.localeCompare(right.key);
      });

    for (const task of dueTasks) {
      if (stopped || runningKeys.size >= maxConcurrent) {
        break;
      }

      task.nextRunAt = Date.now() + clampIntervalMs(task.intervalMs);
      try {
        if (task.shouldSkip?.()) continue;
      } catch {
        console.warn(`[AutoRefresh] Eligibility check failed: ${task.label}`);
        continue;
      }

      runningKeys.add(task.key);
      task.nextRunAt = Date.now() + clampIntervalMs(task.intervalMs);

      void Promise.resolve()
        .then(() => task.run())
        .catch(() => {
          // Tasks usually report their own errors. Keep one rejection from
          // becoming an unhandled promise or blocking other platforms.
          console.warn(`[AutoRefresh] Refresh failed: ${task.label}`);
        })
        .finally(() => {
          runningKeys.delete(task.key);
          if (!stopped) {
            scheduleDueTasks();
          }
        });
    }
    armNextDeadline();
  }

  replaceTasks(tasks);

  return {
    start() {
      if (stopped || started) {
        return;
      }
      started = true;
      scheduleDueTasks();
    },
    replaceTasks,
    stop() {
      stopped = true;
      started = false;
      clearTimer();
    },
  };
}
