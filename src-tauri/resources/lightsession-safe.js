/*
 * DNMINH LightSession safe rendering mode, version 2.
 * Original implementation; not the 11me/light-session browser extension.
 * See docs/LIGHTSESSION.md for scope, source review and limitations.
 * No message text, credentials, network, storage or native bridge is accessed.
 */
(() => {
  'use strict';

  if (window.top !== window
    || !['https://chatgpt.com', 'https://chat.openai.com'].includes(window.location.origin)
    || Object.prototype.hasOwnProperty.call(window, '__DNMINH_LIGHTSESSION__')) return;

  const TURN = 'article[data-testid^="conversation-turn-"]';
  const PROTECTED = 'input,textarea,select,[contenteditable]:not([contenteditable="false"]),'
    + 'video,audio,canvas,iframe,[role="dialog"],[aria-live]:not([aria-live="off"]),'
    + '[aria-busy="true"],[data-is-streaming="true"],[data-streaming="true"]';
  const RECENT_TURNS = 12;
  const BATCH_SIZE = 16;
  const FRAME_BUDGET_MS = 4;
  const supported = Boolean(window.CSS?.supports('content-visibility', 'auto')
    && window.CSS.supports('contain-intrinsic-block-size', 'auto 1px'));
  const owned = new Map();
  const pending = new Set();
  let eligible = new Set();
  let enabled = false;
  let disposed = false;
  let paused = false;
  let observer;
  let timer;
  let frame;

  function restore(turn) {
    const properties = owned.get(turn);
    if (!properties) return;
    for (const [name, previous, priority, applied] of properties) {
      // Never undo a later CSS change made by the website or by the user.
      if (turn.style.getPropertyValue(name) !== applied
        || turn.style.getPropertyPriority(name) !== '') continue;
      if (previous) turn.style.setProperty(name, previous, priority);
      else turn.style.removeProperty(name);
    }
    owned.delete(turn);
  }

  function protectedTurn(turn) {
    return (document.activeElement && turn.contains(document.activeElement))
      || turn.matches(PROTECTED) || Boolean(turn.querySelector(PROTECTED));
  }

  function scheduleWork() {
    if (enabled && !disposed && !paused && !document.hidden && pending.size && frame === undefined) {
      frame = window.requestAnimationFrame(applyBatch);
    }
  }

  function applyBatch() {
    frame = undefined;
    if (!enabled || disposed || paused || document.hidden) return;
    const started = window.performance.now();
    const measurements = [];
    const restorations = [];
    let count = 0;
    // Only newly eligible or explicitly changed turns enter this queue. Read
    // before writing, and yield after 16 turns or a small main-thread budget.
    for (const turn of pending) {
      pending.delete(turn);
      if (!turn.isConnected || !eligible.has(turn) || protectedTurn(turn)) {
        restorations.push(turn);
      } else if (!owned.has(turn)) {
        const rect = turn.getBoundingClientRect();
        if (rect.height > 0 && rect.width > 0) {
          const style = window.getComputedStyle(turn);
          // Preserve virtualization supplied by the website itself.
          if (!style.contentVisibility || style.contentVisibility === 'visible') {
            const verticalEdges = ['paddingTop', 'paddingBottom', 'borderTopWidth', 'borderBottomWidth']
              .reduce((total, name) => total + (Number.parseFloat(style[name]) || 0), 0);
            measurements.push([turn, `auto ${Math.max(1, rect.height - verticalEdges)}px`]);
          }
        }
      }
      if (++count >= BATCH_SIZE || window.performance.now() - started >= FRAME_BUDGET_MS) break;
    }
    for (const turn of restorations) restore(turn);
    for (const [turn, intrinsicSize] of measurements) {
      const changes = [
        ['contain-intrinsic-block-size', intrinsicSize],
        ['content-visibility', 'auto'],
      ].map(([name, value]) => [name, turn.style.getPropertyValue(name),
        turn.style.getPropertyPriority(name), value]);
      owned.set(turn, changes);
      for (const change of changes) {
        turn.style.setProperty(change[0], change[3]);
        // Remember CSSOM normalization for accurate fractional-size restoration.
        change[3] = turn.style.getPropertyValue(change[0]);
      }
    }
    scheduleWork();
  }

  function scan() {
    timer = undefined;
    if (!enabled || disposed || paused) return;
    // A complete lookup is needed only on enable, a changed turn list, or a
    // restored page. Streamed text/attributes never schedule this operation.
    const turns = Array.from(document.querySelectorAll(`main ${TURN}`))
      .filter((turn) => /^conversation-turn-\d+$/.test(turn.getAttribute('data-testid') || ''));
    const next = new Set(turns.slice(0, Math.max(0, turns.length - RECENT_TURNS)));
    for (const turn of owned.keys()) {
      if (!turn.isConnected || !next.has(turn)) restore(turn);
    }
    for (const turn of pending) {
      if (!next.has(turn)) pending.delete(turn);
    }
    for (const turn of next) {
      if (!eligible.has(turn)) pending.add(turn);
    }
    eligible = next;
    scheduleWork();
  }

  function scheduleScan() {
    if (enabled && !paused && timer === undefined) timer = window.setTimeout(scan, 160);
  }

  function relevantNode(node) {
    return node.nodeType === 1 && (node.matches(`main,${TURN}`) || Boolean(node.querySelector(TURN)));
  }

  function protectedNode(node) {
    return node.nodeType === 1 && (node.matches(PROTECTED) || Boolean(node.querySelector(PROTECTED)));
  }

  function queueTurn(turn, protectImmediately) {
    if (!turn || !eligible.has(turn)) return;
    // Restore before the next paint when an editor/live widget becomes active.
    if (protectImmediately) restore(turn);
    pending.add(turn);
    scheduleWork();
  }

  function onMutations(records) {
    for (const record of records) {
      const target = record.target.nodeType === 1 ? record.target : record.target.parentElement;
      if (!target) continue;
      if (record.type === 'attributes') {
        if (record.attributeName === 'data-testid') {
          if (target.matches('article')) scheduleScan();
          continue;
        }
        const turn = target.closest(TURN);
        if (turn && eligible.has(turn)) queueTurn(turn, target.matches(PROTECTED));
        continue;
      }
      const turn = target.closest(TURN);
      if (turn) {
        // Recent turns are never contained: don't walk their streaming spans,
        // markdown or code blocks merely to rediscover that same fact.
        if (!eligible.has(turn)) continue;
        for (const node of record.addedNodes) {
          if (protectedNode(node)) { queueTurn(turn, true); break; }
        }
        for (const node of record.removedNodes) {
          if (protectedNode(node)) { queueTurn(turn, false); break; }
        }
        continue;
      }
      for (const node of record.addedNodes) {
        if (relevantNode(node)) { scheduleScan(); break; }
      }
      for (const node of record.removedNodes) {
        if (relevantNode(node)) { scheduleScan(); break; }
      }
    }
  }

  function observe() {
    if (!enabled || disposed || paused || !document.documentElement) return;
    if (!observer) {
      observer = new MutationObserver(onMutations);
      observer.observe(document.documentElement, {
        childList: true,
        subtree: true,
        attributes: true,
        attributeFilter: ['contenteditable', 'data-is-streaming', 'data-streaming',
          'aria-busy', 'role', 'aria-live', 'data-testid'],
      });
    }
    scan();
  }

  function cancelWork() {
    if (timer !== undefined) window.clearTimeout(timer);
    if (frame !== undefined) window.cancelAnimationFrame(frame);
    timer = frame = undefined;
  }

  function onVisibility() {
    if (document.hidden) {
      if (frame !== undefined) window.cancelAnimationFrame(frame);
      frame = undefined;
    } else scheduleWork();
  }

  function onFocus(event) {
    if (event.target?.nodeType === 1) queueTurn(event.target.closest(TURN), event.type === 'focusin');
  }

  function onPageHide() {
    paused = true;
    cancelWork();
    observer?.disconnect();
    observer = undefined;
  }

  function onPageShow() {
    if (!enabled || !paused) return;
    paused = false;
    // A restored page may have new markup. Revalidate existing owned styles,
    // but never remeasure unaffected turns that remain contained.
    for (const turn of eligible) pending.add(turn);
    observe();
  }

  function stop() {
    cancelWork();
    observer?.disconnect();
    observer = undefined;
    document.removeEventListener('DOMContentLoaded', observe);
    document.removeEventListener('visibilitychange', onVisibility);
    document.removeEventListener('focusin', onFocus);
    document.removeEventListener('focusout', onFocus);
    window.removeEventListener('pagehide', onPageHide);
    window.removeEventListener('pageshow', onPageShow);
    for (const turn of owned.keys()) restore(turn);
    pending.clear();
    eligible.clear();
    paused = false;
  }

  function setEnabled(value) {
    const next = value === true && supported && !disposed;
    if (next === enabled) return enabled;
    enabled = next;
    if (!enabled) stop();
    else {
      document.addEventListener('visibilitychange', onVisibility);
      document.addEventListener('focusin', onFocus);
      document.addEventListener('focusout', onFocus);
      window.addEventListener('pagehide', onPageHide);
      window.addEventListener('pageshow', onPageShow);
      if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', observe, { once: true });
      else observe();
    }
    return enabled;
  }

  Object.defineProperty(window, '__DNMINH_LIGHTSESSION__', {
    configurable: false,
    enumerable: false,
    writable: false,
    value: Object.freeze({
      version: 2,
      supported,
      setEnabled,
      dispose() { enabled = false; disposed = true; stop(); },
    }),
  });
})();
