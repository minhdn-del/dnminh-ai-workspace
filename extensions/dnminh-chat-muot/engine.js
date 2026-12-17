/*
 * DNMINH Chat Mượt rendering engine, version 3.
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
  // Keep a structural index; only newly eligible or mutated older turns need
  // protected-widget checks. Streaming changes in the newest turns are free.
  let eligible = new Set();
  let knownTurns = new Set();
  const pending = new Set();
  let structureDirty = true;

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
    return Boolean(turn.closest(PROTECTED)) || Boolean(turn.querySelector(PROTECTED));
  }

  function applyBatch() {
    frame = undefined;
    if (!enabled || disposed) return;
    const measurements = [];
    // Read a bounded batch before writing; no layout read per streamed token.
    for (let count = 0; count < BATCH_SIZE && pending.size; count++) {
      const turn = pending.values().next().value;
      pending.delete(turn);
      if (!turn.isConnected || !eligible.has(turn) || protectedTurn(turn)) {
        restore(turn);
        continue;
      }
      if (owned.has(turn)) continue;
      const rect = turn.getBoundingClientRect();
      if (!(rect.height > 0) || !(rect.width > 0)) continue;
      const style = window.getComputedStyle(turn);
      if (style.contentVisibility && style.contentVisibility !== 'visible') continue;
      const verticalEdges = ['paddingTop', 'paddingBottom', 'borderTopWidth', 'borderBottomWidth']
        .reduce((total, name) => total + (Number.parseFloat(style[name]) || 0), 0);
      measurements.push([turn, `auto ${Math.max(1, rect.height - verticalEdges)}px`]);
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
        change[3] = turn.style.getPropertyValue(change[0]);
      }
    }
    scheduleBatch();
  }

  function scheduleBatch() {
    if (enabled && !disposed && pending.size && frame === undefined) {
      frame = window.requestAnimationFrame(applyBatch);
    }
  }

  function scan() {
    timer = undefined;
    if (!enabled || disposed) return;
    if (structureDirty) {
      structureDirty = false;
      const turns = Array.from(document.querySelectorAll(`main ${TURN}`))
        .filter((turn) => /^conversation-turn-\d+$/.test(turn.getAttribute('data-testid') || '')
          && !turn.parentElement?.closest(TURN));
      knownTurns = new Set(turns);
      const next = new Set(turns.slice(0, Math.max(0, turns.length - RECENT_TURNS)));
      for (const turn of eligible) {
        if (!next.has(turn)) { pending.delete(turn); restore(turn); }
      }
      for (const turn of next) if (!eligible.has(turn)) pending.add(turn);
      eligible = next;
    }
    scheduleBatch();
  }

  function scheduleScan() {
    if (enabled && timer === undefined) timer = window.setTimeout(scan, 160);
  }

  function relevantNode(node) {
    return node.nodeType === 1 && (node.matches(TURN) || Boolean(node.querySelector(TURN)));
  }

  function markTurn(turn) {
    if (turn && eligible.has(turn)) {
      pending.add(turn);
      scheduleScan();
    }
  }

  function markStructure() {
    structureDirty = true;
    // Pause measurements until the latest recent-turn boundary is known.
    if (frame !== undefined) window.cancelAnimationFrame(frame);
    frame = undefined;
    scheduleScan();
  }

  function observe() {
    if (!enabled || disposed || !document.documentElement) return;
    observer = new MutationObserver((records) => {
      for (const record of records) {
        if (record.type === 'attributes') {
          // A renamed article may enter or leave the structural index.
          if (record.attributeName === 'data-testid' && record.target.matches('article')) {
            markStructure();
          } else {
            const turn = record.target.closest(TURN);
            if (turn) markTurn(turn);
            // An ancestor can become an editor/dialog without changing any
            // article. Recheck only its affected turns; this is not streaming.
            else if (record.target.querySelector(TURN)) {
              for (const candidate of eligible) {
                if (record.target.contains(candidate)) markTurn(candidate);
              }
            }
          }
          continue;
        }
        const changed = [...record.addedNodes, ...record.removedNodes];
        const turn = record.target.nodeType === 1 ? record.target.closest(TURN) : null;
        // Markdown widgets can append large subtrees on every token. A known
        // recent article cannot change the outer conversation structure.
        if (turn && knownTurns.has(turn) && !eligible.has(turn)) continue;
        if (!turn || !knownTurns.has(turn)) {
          if (changed.some(relevantNode)) markStructure();
        }
        // Ignore text/markdown streaming and the newest turns. An older
        // message's protected editor or media addition/removal is local work.
        if (turn && eligible.has(turn) && changed.some((node) => node.nodeType === 1
          && (node.matches(PROTECTED) || node.querySelector(PROTECTED)))) markTurn(turn);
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
    if (timer !== undefined) window.clearTimeout(timer);
    if (frame !== undefined) window.cancelAnimationFrame(frame);
    timer = frame = undefined;
    observer?.disconnect();
    observer = undefined;
    document.removeEventListener('DOMContentLoaded', observe);
    for (const turn of owned.keys()) restore(turn);
    pending.clear();
    eligible.clear();
    knownTurns.clear();
    structureDirty = true;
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
      version: 3,
      supported,
      setEnabled,
      getStatus() {
        return Object.freeze({ version: 3, supported, enabled,
          turns: knownTurns.size, optimized: owned.size, pending: pending.size });
      },
      dispose() { enabled = false; disposed = true; stop(); },
    }),
  });
})();
