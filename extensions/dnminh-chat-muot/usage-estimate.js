// Optional, local-only estimate of the text currently loaded in the page.
// This is NOT billed/model/request usage. No text is stored or sent anywhere.
(() => {
  'use strict';
  if (window.top !== window
    || !['https://chatgpt.com', 'https://chat.openai.com'].includes(window.location.origin)
    || Object.prototype.hasOwnProperty.call(window, '__DNMINH_USAGE_ESTIMATE__')) return;

  const MESSAGE = '[data-message-author-role="user"],[data-message-author-role="assistant"]';
  const IGNORE = 'button,nav,svg,script,style,textarea,input,[contenteditable]:not([contenteditable="false"]),[aria-hidden="true"]';
  const messages = new Map();
  const dirty = new Set();
  const subscribers = new Set();
  const waiting = new Set();
  let enabled = false;
  let structureDirty = true;
  let timer;
  let idle;
  let observer;
  let pathname = '';
  let hashPath = '';
  let hashPromise;
  let totals = { inputCharacters: 0, outputCharacters: 0, userMessages: 0, assistantMessages: 0 };

  function addTotal(value, direction) {
    if (value?.role === 'user') { totals.inputCharacters += direction * value.characters; totals.userMessages += direction; }
    else if (value?.role === 'assistant') { totals.outputCharacters += direction * value.characters; totals.assistantMessages += direction; }
  }

  function notify() {
    for (const resolve of waiting) resolve();
    waiting.clear();
    for (const listener of subscribers) listener();
  }

  function countCharacters(root) {
    if (root.closest(IGNORE)) return 0;
    let count = 0;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const node = walker.currentNode;
      if (node.parentElement?.closest(IGNORE)) continue;
      // Count Unicode code points without concatenating or retaining the text.
      const value = node.nodeValue || '';
      for (let i = 0; i < value.length; i++, count++) {
        const code = value.charCodeAt(i);
        if (code >= 0xd800 && code <= 0xdbff && i + 1 < value.length) {
          const next = value.charCodeAt(i + 1);
          if (next >= 0xdc00 && next <= 0xdfff) i++;
        }
      }
    }
    return count;
  }

  function scheduleWork() {
    if (!enabled || idle !== undefined || !dirty.size) return;
    idle = window.requestIdleCallback
      ? window.requestIdleCallback(work, { timeout: 1500 }) : window.setTimeout(() => work(), 16);
  }

  function work(deadline) {
    idle = undefined;
    if (!enabled) return;
    let count = 0;
    while (dirty.size && count < 8 && (count === 0 || !deadline || deadline.timeRemaining() > 2)) {
      const node = dirty.values().next().value;
      dirty.delete(node);
      count++;
      if (!node.isConnected || !messages.has(node)) continue;
      const role = node.getAttribute('data-message-author-role');
      if (role !== 'user' && role !== 'assistant') { structureDirty = true; scheduleScan(); continue; }
      const value = { role, characters: countCharacters(node) };
      addTotal(messages.get(node), -1);
      addTotal(value, 1);
      messages.set(node, value);
    }
    if (dirty.size) scheduleWork();
    else if (!structureDirty) {
      notify();
    }
  }

  function scan() {
    timer = undefined;
    if (!enabled) return;
    if (pathname !== window.location.pathname) {
      pathname = window.location.pathname;
      messages.clear(); dirty.clear(); structureDirty = true;
      totals = { inputCharacters: 0, outputCharacters: 0, userMessages: 0, assistantMessages: 0 };
    }
    if (structureDirty) {
      structureDirty = false;
      const current = new Set([...document.querySelectorAll(`main ${MESSAGE.split(',').join(',main ')}`)]
        .filter((node) => !node.parentElement?.closest(MESSAGE)));
      for (const node of messages.keys()) if (!current.has(node)) { addTotal(messages.get(node), -1); messages.delete(node); dirty.delete(node); }
      for (const node of current) if (!messages.has(node)) { messages.set(node, { role: '', characters: 0 }); dirty.add(node); }
    }
    if (dirty.size) scheduleWork();
    else work();
  }

  function scheduleScan() {
    if (enabled && timer === undefined) timer = window.setTimeout(scan, 1000);
  }

  function stop() {
    if (timer !== undefined) window.clearTimeout(timer);
    if (idle !== undefined) {
      if (window.cancelIdleCallback) window.cancelIdleCallback(idle);
      else window.clearTimeout(idle);
    }
    timer = idle = undefined;
    observer?.disconnect(); observer = undefined;
    messages.clear(); dirty.clear(); structureDirty = true;
    pathname = hashPath = ''; hashPromise = undefined;
    totals = { inputCharacters: 0, outputCharacters: 0, userMessages: 0, assistantMessages: 0 };
    for (const resolve of waiting) resolve();
    waiting.clear();
  }

  function setEnabled(value) {
    const next = value === true;
    if (next === enabled) return;
    enabled = next;
    if (!enabled) { stop(); return; }
    pathname = window.location.pathname;
    observer = new MutationObserver((records) => {
      for (const record of records) {
        const target = record.target.nodeType === 1 ? record.target : record.target.parentElement;
        const message = target?.closest(MESSAGE);
        if (message && messages.has(message)) dirty.add(message);
        else if (record.type === 'attributes' && record.attributeName !== 'data-message-author-role') {
          // An ancestor can make existing messages hidden/editable. Recount just
          // those messages; rebuilding the selector index would miss their text change.
          for (const node of messages.keys()) if (target?.contains(node)) dirty.add(node);
        } else if (record.type !== 'characterData') structureDirty = true;
      }
      if (dirty.size || structureDirty || pathname !== window.location.pathname) scheduleScan();
    });
    observer.observe(document.documentElement, { subtree: true, childList: true, characterData: true,
      attributes: true, attributeFilter: ['data-message-author-role', 'aria-hidden', 'contenteditable'] });
    scheduleScan();
  }

  async function snapshot() {
    if (!enabled) return null;
    // Let already queued MutationObserver records join the same batch.
    await Promise.resolve();
    if (structureDirty || dirty.size || pathname !== window.location.pathname) {
      await new Promise((resolve) => { waiting.add(resolve); scheduleScan(); });
    }
    const path = window.location.pathname;
    if (!enabled || !/^\/(?:g\/[^/]+\/)?c\/[a-zA-Z0-9_-]+\/?$/.test(path)
      || !(totals.userMessages + totals.assistantMessages)) return null;
    const canonical = window.location.origin + path.replace(/\/$/, '');
    if (hashPath !== canonical) {
      hashPath = canonical;
      hashPromise = window.crypto.subtle.digest('SHA-256', new TextEncoder().encode(canonical))
        .then((bytes) => 'sha256:' + [...new Uint8Array(bytes)].map((byte) => byte.toString(16).padStart(2, '0')).join(''));
    }
    const sessionId = await hashPromise;
    if (!enabled || window.location.pathname !== path) return null;
    return { id: 'loaded-content-v1', channel: 'chatgpt-web', sessionId, timestamp: new Date().toISOString(),
      inputTokens: Math.ceil(totals.inputCharacters / 4), outputTokens: Math.ceil(totals.outputCharacters / 4), cachedInputTokens: 0,
      confidence: 'estimated', measurement: 'loaded-content', method: 'chars-div-4-v1', unit: 'tokens', evidence: 'local-dom',
      provenance: 'DNMINH Chat mượt — nội dung đã tải' };
  }

  Object.defineProperty(window, '__DNMINH_USAGE_ESTIMATE__', { configurable: false, enumerable: false, writable: false,
    value: Object.freeze({ setEnabled, snapshot,
      getStatus() { return Object.freeze({ enabled, ...totals, pending: dirty.size }); },
      subscribe(listener) { subscribers.add(listener); return () => subscribers.delete(listener); },
    }) });
})();
