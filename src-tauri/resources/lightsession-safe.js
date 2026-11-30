/*
 * DNMINH LightSession safe rendering mode, version 1.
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
  const PROTECTED = 'input,textarea,[contenteditable]:not([contenteditable="false"]),'
    + 'video,audio,canvas,iframe,[role="dialog"],[aria-live="assertive"],[data-is-streaming="true"]';
  const RECENT_TURNS = 12;
  const BATCH_SIZE = 16;
  const supported = Boolean(window.CSS?.supports('content-visibility', 'auto')
    && window.CSS.supports('contain-intrinsic-block-size', 'auto 1px'));
  const owned = new Map();
  let enabled = false;
  let disposed = false;
  let observer;
  let timer;
  let frame;
  let epoch = 0;

  function restore(turn) {
    const properties = owned.get(turn);
    if (!properties) return;
    for (const [name, previous, priority, applied] of properties) {
      // React or the user may change a style while this mode is enabled.
      // Only undo values which are still ours, never overwrite a later edit.
      if (turn.style.getPropertyValue(name) !== applied
        || turn.style.getPropertyPriority(name) !== '') continue;
      if (previous) turn.style.setProperty(name, previous, priority);
      else turn.style.removeProperty(name);
    }
    owned.delete(turn);
  }

  function protectedTurn(turn) {
    return turn.matches(PROTECTED) || Boolean(turn.querySelector(PROTECTED));
  }

  function scan() {
    timer = undefined;
    if (!enabled || disposed) return;
    if (frame !== undefined) window.cancelAnimationFrame(frame);
    const thisEpoch = ++epoch;
    const turns = Array.from(document.querySelectorAll(`main ${TURN}`))
      .filter((turn) => /^conversation-turn-\d+$/.test(turn.getAttribute('data-testid') || ''));
    const eligible = new Set(turns.slice(0, Math.max(0, turns.length - RECENT_TURNS))
      .filter((turn) => !protectedTurn(turn)));
    for (const turn of owned.keys()) {
      if (!turn.isConnected || !eligible.has(turn)) restore(turn);
    }
    const queue = Array.from(eligible).filter((turn) => !owned.has(turn));
    let cursor = 0;

    function applyBatch() {
      frame = undefined;
      if (!enabled || disposed || thisEpoch !== epoch) return;
      const measurements = [];
      // Read one small batch before writing styles. No synchronous layout per
      // streamed token, and no one-frame walk of every message's layout.
      for (let count = 0; count < BATCH_SIZE && cursor < queue.length; count++, cursor++) {
        const turn = queue[cursor];
        if (!turn.isConnected || protectedTurn(turn)) continue;
        const rect = turn.getBoundingClientRect();
        if (!(rect.height > 0) || !(rect.width > 0)) continue;
        const style = window.getComputedStyle(turn);
        // Keep any virtualization already supplied by the website in charge.
        if (style.contentVisibility && style.contentVisibility !== 'visible') continue;
        const verticalEdges = ['paddingTop', 'paddingBottom', 'borderTopWidth', 'borderBottomWidth']
          .reduce((total, name) => total + (Number.parseFloat(style[name]) || 0), 0);
        const height = Math.max(1, rect.height - verticalEdges);
        measurements.push([turn, `auto ${height}px`]);
      }
      for (const [turn, intrinsicSize] of measurements) {
        const changes = [
          ['contain-intrinsic-block-size', intrinsicSize],
          ['content-visibility', 'auto'],
        ].map(([name, value]) => [name, turn.style.getPropertyValue(name),
          turn.style.getPropertyPriority(name), value]);
        owned.set(turn, changes);
        for (const change of changes) {
          turn.style.setProperty(change[0], change[3]);
          // CSSOM normalizes fractional pixel values; remember its exact value
          // so disabling also restores non-integer heights correctly.
          change[3] = turn.style.getPropertyValue(change[0]);
        }
      }
      if (cursor < queue.length) frame = window.requestAnimationFrame(applyBatch);
    }
    if (queue.length) frame = window.requestAnimationFrame(applyBatch);
  }

  function scheduleScan() {
    if (enabled && timer === undefined) timer = window.setTimeout(scan, 160);
  }

  function relevantNode(node) {
    return node.nodeType === 1 && (node.matches(TURN) || Boolean(node.querySelector(TURN)));
  }

  function observe() {
    if (!enabled || disposed || !document.documentElement) return;
    observer = new MutationObserver((records) => {
      for (const record of records) {
        if (record.type === 'attributes') {
          if (record.target.closest(TURN) || (record.attributeName === 'data-testid'
            && record.target.matches('article'))) { scheduleScan(); return; }
          continue;
        }
        const changed = [...record.addedNodes, ...record.removedNodes];
        if (changed.some(relevantNode)) { scheduleScan(); return; }
        // An inline editor/media widget added to an older message takes
        // priority. Ordinary streamed text and markdown spans do not rescan.
        if (record.target.nodeType === 1 && record.target.closest(TURN)
          && changed.some((node) => node.nodeType === 1
            && (node.matches(PROTECTED) || node.querySelector(PROTECTED)))) {
          scheduleScan(); return;
        }
      }
    });
    observer.observe(document.documentElement, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['contenteditable', 'data-is-streaming', 'role', 'aria-live', 'data-testid'],
    });
    scan();
  }

  function stop() {
    epoch++;
    if (timer !== undefined) window.clearTimeout(timer);
    if (frame !== undefined) window.cancelAnimationFrame(frame);
    timer = frame = undefined;
    observer?.disconnect();
    observer = undefined;
    document.removeEventListener('DOMContentLoaded', observe);
    for (const turn of owned.keys()) restore(turn);
  }

  function setEnabled(value) {
    const next = value === true && supported && !disposed;
    if (next === enabled) return enabled;
    enabled = next;
    if (!enabled) stop();
    else if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', observe, { once: true });
    } else observe();
    return enabled;
  }

  Object.defineProperty(window, '__DNMINH_LIGHTSESSION__', {
    configurable: false,
    enumerable: false,
    writable: false,
    value: Object.freeze({
      version: 1,
      supported,
      setEnabled,
      dispose() { enabled = false; disposed = true; stop(); },
    }),
  });
})();
