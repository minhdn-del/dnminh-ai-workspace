#!/usr/bin/env node
// Offline DOM fixture. Every page request is intercepted before it reaches the
// network. No ChatGPT account, conversation, cookies or live service is used.
// LIGHTSESSION_TEST_EXECUTABLE optionally selects Chromium/Chrome/Edge.
// LIGHTSESSION_TEST_ELECTRON=1 runs a cached Electron Chromium as a fallback.
// LIGHTSESSION_TEST_EXTENSION=1 verifies the unpacked MV3 content scripts in Electron.
// LIGHTSESSION_TEST_REPORT optionally writes the JSON fixture report.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const net = require('node:net');
const { spawn } = require('node:child_process');
const { createHash } = require('node:crypto');

const source = fs.readFileSync(path.join(__dirname, '../src-tauri/resources/lightsession-safe.js'), 'utf8');
const base = fs.mkdtempSync(path.join(os.tmpdir(), 'dnminh-lightsession-'));
const executable = [process.env.LIGHTSESSION_TEST_EXECUTABLE,
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/chromium', '/usr/bin/chromium-browser', '/usr/bin/google-chrome',
].filter(Boolean).find((candidate) => fs.existsSync(candidate));
const fixturePath = '/c/dnminh-offline-fixture';
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const result = { kind: 'offline Chromium DOM fixture; not live ChatGPT', checks: [] };
const pending = new Map();
const errors = [];
const blockedRequests = [];
const contexts = new Map();
let browser;
let socket;
let log = '';
let sequence = 0;
let launchError;

function turns(start = 1, count = 48) {
  return Array.from({ length: count }, (_, index) => {
    const id = start + index;
    const protectedContent = id === 2 ? '<div contenteditable="true">Old editable fixture</div>'
      : id === 3 ? '<video></video>' : id === 4 ? '<canvas width="20" height="20"></canvas>' : '';
    const style = id === 1 ? ' style="content-visibility:visible!important;contain-intrinsic-block-size:23.3333px!important"' : '';
    return `<article data-testid="conversation-turn-${id}"${style}><div data-message-author-role="${id % 2 ? 'user' : 'assistant'}"><p>Fixture message ${id}</p>`
      + `<pre><code id="stream-${id}">const fixture = ${id};</code></pre><button>Copy fixture</button></div>${protectedContent}</article>`;
  }).join('');
}

const html = `<!doctype html><html><head><meta charset="utf-8"><title>Offline LightSession fixture</title>
<link rel="icon" href="data:,"><style>body{margin:0;font:16px sans-serif}main{max-width:760px;margin:auto}
article{padding:13.2px;border-bottom:1px solid #ddd;min-height:125.3px}form{padding:20px}
textarea{width:90%;height:80px}</style></head><body><main>${turns()}</main>
<form><textarea id="prompt-textarea">Bản nháp tiếng Việt — giữ nguyên</textarea></form>
<script>window.fixtureFetch = window.fetch;window.fixtureXHR = window.XMLHttpRequest;
window.fixtureSocket = window.WebSocket;window.fixtureStorage = localStorage.length;
window.fixtureOriginalStyles = [...document.querySelectorAll('article')].map(e => e.getAttribute('style'));</script>
</body></html>`;

function send(method, params = {}) {
  return new Promise((resolve, reject) => {
    const id = ++sequence;
    const timeout = setTimeout(() => {
      pending.delete(id);
      reject(new Error(`CDP timeout: ${method}`));
    // Cold cross-site navigation can wait for a renderer process on Windows CI.
    // Do not change the DOM, streaming or input assertions' deadlines.
    }, method === 'Page.navigate' ? 45000 : 12000);
    pending.set(id, { resolve, reject, timeout });
    socket.send(JSON.stringify({ id, method, params }));
  });
}

async function evaluate(expression, contextId) {
  const response = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true,
    ...(contextId === undefined ? {} : { contextId }) });
  if (response.exceptionDetails) throw new Error(response.exceptionDetails.exception?.description || response.exceptionDetails.text);
  return response.result.value;
}

async function until(expression, description, attempts = 100, contextId) {
  for (let attempt = 0; attempt < attempts; attempt++) {
    if (await evaluate(expression, contextId)) return;
    await wait(30);
  }
  const diagnostic = await evaluate(`({origin:location.origin,readyState:document.readyState,
    helper:typeof window.__DNMINH_LIGHTSESSION__,articles:document.querySelectorAll('article').length,
    optimized:[...document.querySelectorAll('article')].filter(e=>e.style.contentVisibility==='auto').length})`);
  throw new Error(`Condition not reached: ${description}; ${JSON.stringify(diagnostic)}; ${errors.join('; ')}`);
}

const optimized = `[...document.querySelectorAll('article')].filter(e=>e.style.contentVisibility==='auto')`;
const api = 'window.__DNMINH_LIGHTSESSION__';
const turn = (id) => `document.querySelector('[data-testid="conversation-turn-${id}"]')`;

async function run() {
  if (!executable) throw new Error('Set LIGHTSESSION_TEST_EXECUTABLE to Chromium, Chrome, or Edge.');
  const port = await new Promise((resolve, reject) => {
    const server = net.createServer();
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const port = server.address().port;
      server.close((error) => error ? reject(error) : resolve(port));
    });
  });
  let entry = 'about:blank';
  if (process.env.LIGHTSESSION_TEST_ELECTRON === '1') {
    entry = path.join(base, 'offline-browser.cjs');
    const loadExtension = process.env.LIGHTSESSION_TEST_EXTENSION === '1'
      ? `await session.defaultSession.extensions.loadExtension(${JSON.stringify(path.join(__dirname, '../extensions/dnminh-chat-muot'))});`
      : '';
    fs.writeFileSync(entry, `const {app,BrowserWindow,session}=require('electron');
      app.whenReady().then(async()=>{${loadExtension}const w=new BrowserWindow({width:1280,height:900,show:true,
        webPreferences:{nodeIntegration:false,contextIsolation:true,sandbox:true,backgroundThrottling:false}});w.loadURL('about:blank')});
      app.on('window-all-closed',()=>app.quit());`);
  }
  browser = spawn(executable, [...(process.env.LIGHTSESSION_TEST_ELECTRON === '1' ? [] : ['--headless=new']), '--window-size=1280,900', '--disable-gpu',
    '--no-first-run', '--no-default-browser-check', '--disable-background-networking', '--disable-dev-shm-usage',
    // Only the disposable offline test browser needs this on Linux containers.
    ...(process.platform === 'linux' ? ['--no-sandbox'] : []),
    '--remote-debugging-address=127.0.0.1', `--remote-debugging-port=${port}`,
    `--user-data-dir=${path.join(base, 'profile')}`, entry],
  { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'] });
  browser.stderr.on('data', (chunk) => { log = (log + chunk).slice(-4000); });
  browser.on('error', (error) => { launchError = error; });
  let target;
  for (let attempt = 0; attempt < 60; attempt++) {
    if (launchError) throw launchError;
    try {
      const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      target = pages.find((page) => page.type === 'page' && page.url === 'about:blank');
      if (target) break;
    } catch {}
    await wait(100);
  }
  if (!target) throw new Error(`Chromium test page unavailable. ${log}`);
  socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.method === 'Runtime.executionContextCreated') contexts.set(message.params.context.id, message.params.context);
    if (message.method === 'Runtime.executionContextDestroyed') contexts.delete(message.params.executionContextId);
    if (message.method === 'Runtime.executionContextsCleared') contexts.clear();
    if (message.method === 'Runtime.exceptionThrown') errors.push(message.params.exceptionDetails.text);
    if (message.method === 'Fetch.requestPaused') {
      const request = message.params;
      const url = new URL(request.request.url);
      const allowedFixture = request.resourceType === 'Document' && url.pathname === fixturePath;
      if (!allowedFixture) blockedRequests.push({ type: request.resourceType, scheme: url.protocol });
      const operation = allowedFixture
        ? send('Fetch.fulfillRequest', { requestId: request.requestId, responseCode: 200,
          responseHeaders: [{ name: 'Content-Type', value: 'text/html; charset=utf-8' }],
          body: Buffer.from(html).toString('base64') })
        : send('Fetch.failRequest', { requestId: request.requestId, errorReason: 'BlockedByClient' });
      operation.catch((error) => errors.push(error.message));
    }
    const operation = pending.get(message.id);
    if (!operation) return;
    pending.delete(message.id);
    clearTimeout(operation.timeout);
    message.error ? operation.reject(new Error(message.error.message)) : operation.resolve(message.result);
  });
  await send('Runtime.enable');
  await send('Page.enable');
  await until("location.href === 'about:blank' && document.readyState === 'complete'", 'test page ready');
  await send('Fetch.enable', { patterns: [{ urlPattern: '*', requestStage: 'Request' }] });
  if (process.env.LIGHTSESSION_TEST_EXTENSION !== '1') await send('Page.addScriptToEvaluateOnNewDocument', { source });
  async function navigateFixture(origin) {
    const start = Date.now();
    const url = origin + fixturePath;
    const navigation = await send('Page.navigate', { url });
    assert.ok(!navigation.errorText, `Offline fixture navigation failed: ${navigation.errorText}`);
    await until(`location.href===${JSON.stringify(url)} && document.readyState==='complete' && window.fixtureOriginalStyles?.length===48`,
      'intercepted document with 48 turns ready');
    console.log(`Offline document ready: ${origin} in ${Date.now() - start} ms`);
  }
  await navigateFixture('https://chatgpt.com');
  if (process.env.LIGHTSESSION_TEST_EXTENSION === '1') {
    await until(`${optimized}.length===33`, 'unpacked extension optimizes the offline page');
    assert.equal(await evaluate(`typeof ${api}`), 'undefined', 'extension engine must be isolated from the web page');
    const isolated = [...contexts.values()].find((context) => context.origin?.startsWith('chrome-extension://'));
    assert.ok(isolated, 'an extension execution context must exist');
    assert.equal(await evaluate(`${api}.getStatus().enabled`, isolated.id), true);
    await evaluate(`chrome.storage.local.set({dnminhSmoothChatEnabled:false})`, isolated.id);
    await until(`${optimized}.length===0`, 'extension preference restores the DOM without reload');
    await evaluate(`chrome.storage.local.set({dnminhSmoothChatEnabled:true})`, isolated.id);
    await until(`${optimized}.length===33`, 'extension re-enables from its own settings store');
    assert.equal(await evaluate(`document.querySelectorAll('article').length`), 48);
    assert.equal(await evaluate(`document.querySelector('#prompt-textarea').value`), 'Bản nháp tiếng Việt — giữ nguyên');
    assert.equal(await evaluate(`typeof window.__DNMINH_USAGE_ESTIMATE__`, isolated.id), 'object');
    assert.equal(await evaluate(`window.__DNMINH_USAGE_ESTIMATE__.getStatus().enabled`, isolated.id), false,
      'text estimates are strictly opt-in');
    const usage = 'window.__DNMINH_USAGE_ESTIMATE__';
    assert.equal(await evaluate(`${usage}.snapshot()`, isolated.id), null);
    assert.equal(await evaluate(`${usage}.getStatus().inputCharacters`, isolated.id), 0);
    await evaluate(`chrome.storage.local.set({dnminhUsageEstimateEnabled:true})`, isolated.id);
    await until(`${usage}.getStatus().enabled`, 'optional estimate enabled', 100, isolated.id);
    const snapshot = await evaluate(`${usage}.snapshot()`, isolated.id);
    const characters = Array.from({ length: 48 }, (_, i) => i + 1)
      .reduce((counts, id) => { counts[id % 2 ? 'user' : 'assistant'] += [...`Fixture message ${id}const fixture = ${id};`].length; return counts; }, { user: 0, assistant: 0 });
    assert.deepEqual({ ...snapshot, timestamp: undefined }, {
      id: 'loaded-content-v1', channel: 'chatgpt-web',
      sessionId: 'sha256:' + createHash('sha256').update('https://chatgpt.com' + fixturePath).digest('hex'),
      timestamp: undefined, inputTokens: Math.ceil(characters.user / 4), outputTokens: Math.ceil(characters.assistant / 4),
      cachedInputTokens: 0, confidence: 'estimated', measurement: 'loaded-content', method: 'chars-div-4-v1', unit: 'tokens',
      evidence: 'local-dom', provenance: 'DNMINH Chat mượt — nội dung đã tải',
    });
    assert.ok(Number.isFinite(Date.parse(snapshot.timestamp)));
    await until(`chrome.storage.local.get(null).then(s=>Object.keys(s).some(k=>k.startsWith('dnminhUsageRecord:')))`,
      'optional numeric metadata saved locally', 120, isolated.id);
    assert.equal(await evaluate(`chrome.storage.local.get(null).then(s=>Object.values(s).some(v=>JSON.stringify(v).includes('Fixture message')))`, isolated.id), false);

    await evaluate(`window.estimateOperations={scans:0,walks:0};
      window.originalEstimateQuery=document.querySelectorAll.bind(document);
      window.originalEstimateWalker=document.createTreeWalker.bind(document);
      document.querySelectorAll=(s)=>{if(s.includes('data-message-author-role'))window.estimateOperations.scans++;return window.originalEstimateQuery(s)};
      document.createTreeWalker=(...args)=>{window.estimateOperations.walks++;return window.originalEstimateWalker(...args)};
      for(let i=0;i<200;i++)document.querySelector('#stream-48').firstChild.data+='😀';`, isolated.id);
    const updated = await evaluate(`${usage}.snapshot()`, isolated.id);
    assert.equal(updated.inputTokens, snapshot.inputTokens);
    assert.equal(updated.outputTokens, Math.ceil((characters.assistant + 200) / 4), 'Unicode code points, not UTF-16 units');
    assert.deepEqual(await evaluate(`window.estimateOperations`, isolated.id), { scans: 0, walks: 1 },
      'a streaming burst recounts only its changed message');
    await evaluate(`document.querySelectorAll=window.originalEstimateQuery;document.createTreeWalker=window.originalEstimateWalker;
      document.querySelector('main').setAttribute('aria-hidden','true')`, isolated.id);
    const hidden = await evaluate(`${usage}.snapshot()`, isolated.id);
    assert.equal(hidden.inputTokens + hidden.outputTokens, 0, 'hidden ancestor content is excluded');
    await evaluate(`document.querySelector('main').removeAttribute('aria-hidden');
      document.querySelector('article').remove();`, isolated.id);
    const removed = await evaluate(`${usage}.snapshot()`, isolated.id);
    const firstMessageChars = [...'Fixture message 1const fixture = 1;'].length;
    assert.equal(removed.inputTokens, Math.ceil((characters.user - firstMessageChars) / 4), 'removed messages are not retained');
    await evaluate(`history.pushState({},'', '/');`, isolated.id);
    assert.equal(await evaluate(`${usage}.snapshot()`, isolated.id), null, 'new/home page has no shared conversation id');
    await evaluate(`history.pushState({},'', '${fixturePath}');`, isolated.id);
    const restored = await evaluate(`${usage}.snapshot()`, isolated.id);
    assert.equal(restored.sessionId, snapshot.sessionId);
    assert.equal(restored.inputTokens, removed.inputTokens);
    await evaluate(`chrome.storage.local.set({dnminhUsageEstimateEnabled:false})`, isolated.id);
    await until(`!${usage}.getStatus().enabled`, 'estimate disabled', 100, isolated.id);
    assert.equal(await evaluate(`${usage}.snapshot()`, isolated.id), null);
    assert.equal(await evaluate(`${usage}.getStatus().inputCharacters+${usage}.getStatus().outputCharacters`, isolated.id), 0,
      'disable drops retained element references and counters');
    await navigateFixture('https://example.invalid');
    await until(`location.origin==='https://example.invalid' && document.readyState==='complete'`, 'extension denied-origin fixture');
    assert.equal(await evaluate(`${optimized}.length`), 0);
    assert.deepEqual(errors, []);
    assert.deepEqual(blockedRequests, []);
    const extensionResult = { kind: 'unpacked MV3 content scripts in Electron Chromium; offline fixture',
      browser: (await send('Browser.getVersion')).product, passed: 11, failed: 0,
      checks: ['extension loaded from its manifest', 'page cannot access isolated extension engine',
        'settings changes toggle rendering without reload', 'all message nodes and draft preserved',
        'optional estimates off by default; no retained text', 'user and assistant code-point estimates match schema; controls/draft excluded',
        '200 streaming edits batch into one message recount with zero full-history scans',
        'hidden ancestors, message removal and route changes update estimates', 'disable clears estimate work and references',
        'untrusted origin receives no optimization', 'zero runtime exceptions or unexpected requests'],
      estimatedMetadataExample: { version: 1, records: [snapshot] }, estimateStreamingOperations: { scans: 0, walks: 1 },
      limitation: 'Chrome/Edge toolbar popup and Web Store installation are not validated by Electron' };
    if (process.env.LIGHTSESSION_TEST_REPORT) fs.writeFileSync(process.env.LIGHTSESSION_TEST_REPORT, JSON.stringify(extensionResult, null, 2));
    console.log(JSON.stringify(extensionResult, null, 2));
    return;
  }
  await until(`!!${api} && document.readyState==='complete'`, 'allowed fixture initialized');
  assert.equal(await evaluate(`${optimized}.length`), 0);
  result.checks.push('default off');

  const before = await evaluate(`(() => {
    const input=document.querySelector('#prompt-textarea');input.focus();input.setSelectionRange(4,9);
    window.scrollTo(0,document.documentElement.scrollHeight);
    return {draft:input.value,start:input.selectionStart,end:input.selectionEnd,scroll:window.scrollY};
  })()`);
  await evaluate(`${api}.setEnabled(true)`);
  await until(`${optimized}.length===33`, '33 old unprotected turns optimized in batches');
  assert.equal(await evaluate(`document.querySelectorAll('article').length`), 48);
  for (const id of [2, 3, 4, 37, 48]) {
    assert.notEqual(await evaluate(`${turn(id)}.style.contentVisibility`), 'auto');
  }
  const after = await evaluate(`(() => {
    const input=document.querySelector('#prompt-textarea');
    return {draft:input.value,start:input.selectionStart,end:input.selectionEnd,scroll:window.scrollY};
  })()`);
  assert.deepEqual({ ...after, scroll: 0 }, { ...before, scroll: 0 }, 'draft/caret must survive toggle');
  assert.ok(Math.abs(before.scroll - after.scroll) < 2, `unexpected scroll movement: ${before.scroll} -> ${after.scroll}`);
  result.checks.push('old turns optimized; latest 12, composer and media unchanged', 'draft, caret and scroll preserved');

  await evaluate(`document.querySelector('#stream-48').firstChild.data+=' // streaming';
    document.querySelector('#stream-48').append(document.createTextNode(' next token'));`);
  await wait(200);
  assert.equal(await evaluate(`document.querySelector('#stream-48').textContent.endsWith('next token')`), true);
  assert.equal(await evaluate(`window.fetch===window.fixtureFetch && window.XMLHttpRequest===window.fixtureXHR
    && window.WebSocket===window.fixtureSocket && localStorage.length===window.fixtureStorage`), true);
  result.checks.push('streamed text preserved; network APIs and storage unchanged');

  await evaluate(`${turn(5)}.style.contentVisibility='visible';${api}.setEnabled(false)`);
  assert.equal(await evaluate(`${optimized}.length`), 0);
  assert.equal(await evaluate(`${turn(1)}.style.getPropertyPriority('content-visibility')`), 'important');
  assert.equal(await evaluate(`${turn(1)}.style.getPropertyPriority('contain-intrinsic-block-size')`), 'important');
  assert.equal(await evaluate(`${turn(1)}.style.containIntrinsicBlockSize`), '23.3333px');
  assert.equal(await evaluate(`${turn(5)}.style.contentVisibility`), 'visible', 'later website style must be preserved');
  assert.equal(await evaluate(`${turn(6)}.style.getPropertyValue('contain-intrinsic-block-size')`), '');
  result.checks.push('disable restores styles and priorities; later website edits retained');

  await evaluate(`${api}.setEnabled(true);${api}.setEnabled(false);${api}.setEnabled(true);${api}.setEnabled(false)`);
  await wait(250);
  assert.equal(await evaluate(`${optimized}.length`), 0);
  result.checks.push('rapid toggles cancel scheduled work');

  await evaluate(`${api}.setEnabled(true)`);
  await until(`${optimized}.length===33`, 'reenabled old turns');
  await evaluate(`window.detachedTurns=[...document.querySelectorAll('article')];
    document.querySelector('main').innerHTML=${JSON.stringify(turns(101, 24))}`);
  await until(`${optimized}.length===12`, 'SPA replacement recognized');
  assert.equal(await evaluate(`window.detachedTurns.filter(e=>e.style.contentVisibility==='auto').length`), 0);
  result.checks.push('SPA replacement restores detached nodes and optimizes new conversation');

  await evaluate(`const editor=document.createElement('textarea');editor.id='old-editor';editor.value='Giữ bản sửa';
    ${turn(101)}.append(editor);editor.focus();editor.setSelectionRange(2,5)`);
  await until(`${turn(101)}.style.contentVisibility!=='auto'`, 'older inline editor protected');
  assert.deepEqual(await evaluate(`({value:document.querySelector('#old-editor').value,
    start:document.querySelector('#old-editor').selectionStart,end:document.querySelector('#old-editor').selectionEnd})`),
  { value: 'Giữ bản sửa', start: 2, end: 5 });
  await evaluate(`${turn(102)}.setAttribute('contenteditable','true')`);
  await until(`${turn(102)}.style.contentVisibility!=='auto'`, 'contenteditable attribute protected');
  result.checks.push('inline editing and attribute-only editing preserved');

  // Instrument real DOM methods only in the disposable fixture. After the initial
  // index, a streaming widget's attribute changes must not scan 1,200 turns.
  await evaluate(`${api}.setEnabled(false);document.querySelector('main').innerHTML=${JSON.stringify(turns(1001, 1200))};${api}.setEnabled(true)`);
  await until(`${optimized}.length===1188`, 'long chat fully initialized');
  await evaluate(`window.perfCounts={full:0,protected:0};
    window.originalQSA=document.querySelectorAll;window.originalQS=Element.prototype.querySelector;
    document.querySelectorAll=function(selector){if(selector.startsWith('main article[data-testid'))window.perfCounts.full++;return window.originalQSA.call(this,selector)};
    Element.prototype.querySelector=function(selector){if(this.matches('article[data-testid^="conversation-turn-"]')&&selector.startsWith('input,textarea'))window.perfCounts.protected++;return window.originalQS.call(this,selector)};`);
  for(let i=0;i<12;i++){
    await evaluate(`${turn(2200)}.setAttribute('data-is-streaming',${JSON.stringify(i%2?'false':'true')})`);
    await wait(200);
  }
  const longCounts=await evaluate('window.perfCounts');
  result.longChatStreaming=longCounts;
  assert.equal(longCounts.full,0,`recent streaming must not scan entire history: ${JSON.stringify(longCounts)}`);
  assert.equal(longCounts.protected,0,'recent streaming must not scan protected widgets across history');
  await evaluate(`${turn(1001)}.setAttribute('contenteditable','true')`);
  await until(`${turn(1001)}.style.contentVisibility!=='auto'`,'long chat old editor restored locally');
  assert.equal(await evaluate('window.perfCounts.full'),0,'old editor must not scan history');
  await evaluate(`${turn(1001)}.removeAttribute('contenteditable')`);
  await until(`${turn(1001)}.style.contentVisibility==='auto'`,'old editor re-optimized');
  assert.ok(await evaluate('window.perfCounts.protected')<=6,'old widget checks must be bounded');
  await evaluate(`document.querySelector('main').insertAdjacentHTML('beforeend',${JSON.stringify(turns(2201,1))})`);
  await until(`${turn(2189)}.style.contentVisibility==='auto'`,'new turn ages out previous recent turn');
  assert.notEqual(await evaluate(`${turn(2201)}.style.contentVisibility`),'auto');
  await evaluate('document.querySelectorAll=window.originalQSA;Element.prototype.querySelector=window.originalQS');
  result.checks.push('1,200-turn streaming: zero history scans and widget checks; old edits and new turn handled');

  // Real Chromium DOM stress: measure workload on 2,000 turns with streamed
  // markdown subtrees, not only attribute mutations or synthetic Node objects.
  await evaluate(`${api}.setEnabled(false);document.querySelector('main').innerHTML=${JSON.stringify(turns(3001, 2000))}`);
  await send('Performance.enable');
  const beforeEnable = await evaluate(`document.querySelectorAll('article').length`);
  const started = Date.now();
  await evaluate(`${api}.setEnabled(true)`);
  await until(`${optimized}.length===1988`, '2,000-turn stress initialized in bounded batches', 160);
  result.stress = { turns: 2000, initialOptimizationMs: Date.now() - started,
    liveArticleCountBefore: beforeEnable, liveArticleCountAfter: await evaluate(`document.querySelectorAll('article').length`) };
  await evaluate(`window.perfCounts={full:0,protected:0,subtree:0,measurements:0};
    window.originalQSA=document.querySelectorAll;window.originalQS=Element.prototype.querySelector;
    window.originalRect=Element.prototype.getBoundingClientRect;
    document.querySelectorAll=function(selector){if(selector.startsWith('main article[data-testid'))window.perfCounts.full++;return window.originalQSA.call(this,selector)};
    Element.prototype.querySelector=function(selector){if(selector.startsWith('input,textarea'))window.perfCounts.protected++;if(selector==='article[data-testid^="conversation-turn-"]')window.perfCounts.subtree++;return window.originalQS.call(this,selector)};
    Element.prototype.getBoundingClientRect=function(){window.perfCounts.measurements++;return window.originalRect.call(this)};`);
  const performanceBefore = (await send('Performance.getMetrics')).metrics;
  await evaluate(`(async()=>{const target=${turn(5000)};for(let i=0;i<120;i++){
    target.setAttribute('data-is-streaming',i%2?'false':'true');
    const chunk=document.createElement('span');chunk.append(document.createTextNode(' fixture token'));target.append(chunk);
    await new Promise(requestAnimationFrame);
  }})()`);
  await wait(200);
  const stressCounts = await evaluate('window.perfCounts');
  assert.deepEqual(stressCounts, { full: 0, protected: 0, subtree: 0, measurements: 0 },
    'streaming must never visit history or measure layout');
  result.stress.streamingMutations = 240;
  result.stress.streamingOperations = stressCounts;
  const performanceAfter = (await send('Performance.getMetrics')).metrics;
  result.stress.browserMetrics = Object.fromEntries(['TaskDuration', 'ScriptDuration', 'LayoutDuration', 'RecalcStyleDuration']
    .map((name) => [name, (performanceAfter.find((m) => m.name === name)?.value || 0)
      - (performanceBefore.find((m) => m.name === name)?.value || 0)]));
  await evaluate(`document.querySelectorAll=window.originalQSA;Element.prototype.querySelector=window.originalQS;
    Element.prototype.getBoundingClientRect=window.originalRect`);
  assert.equal(await evaluate(`document.querySelectorAll('article').length`), 2000, 'all messages stay in the DOM');
  assert.equal(await evaluate(`window.find('Fixture message 3001')`), true, 'find-in-page must reach old messages');
  assert.equal(await evaluate(`window.getSelection().toString()`), 'Fixture message 3001', 'selected text remains available for copy');
  await evaluate(`window.getSelection().removeAllRanges();document.querySelector('main').setAttribute('contenteditable','true')`);
  await until(`${optimized}.length===0`, 'editable conversation ancestor restores all turns');
  await evaluate(`document.querySelector('main').removeAttribute('contenteditable')`);
  await until(`${optimized}.length===1988`, 'removing editor boundary restores optimization', 160);
  await evaluate(`document.querySelector('main').prepend(${turn(5000)})`);
  await until(`${turn(5000)}.style.contentVisibility==='auto' && ${turn(4988)}.style.contentVisibility!=='auto'`,
    'reorder recomputes recent boundary');
  result.checks.push('2,000-turn markdown stress: zero history/subtree/layout work while streaming',
    'find-in-page and text selection work without removing history', 'ancestor editing and reordered messages preserve recent boundary');

  await evaluate(`window.savedHelper=${api}`);
  await evaluate(source);
  assert.equal(await evaluate(`${api}===window.savedHelper`), true);
  await evaluate(`const frame=document.createElement('iframe');frame.id='nested-fixture';document.body.append(frame)`);
  await evaluate(`document.querySelector('#nested-fixture').contentWindow.eval(${JSON.stringify(source)})`);
  assert.equal(await evaluate(`document.querySelector('#nested-fixture').contentWindow.__DNMINH_LIGHTSESSION__===undefined`), true);
  result.checks.push('idempotent injection; nested frame rejected');

  await evaluate(`${api}.setEnabled(false);document.querySelector('main').innerHTML='<article><div contenteditable="true">New chat draft</div></article>';
    ${api}.setEnabled(true)`);
  await wait(220);
  assert.equal(await evaluate(`${optimized}.length`), 0);
  result.checks.push('unknown layout/new chat fails safe without changing composer');

  for (const origin of ['https://auth.openai.com', 'https://chatgpt.com.attacker.invalid', 'https://example.invalid']) {
    await navigateFixture(origin);
    await until(`location.origin===${JSON.stringify(origin)} && document.readyState==='complete'`, 'wrong-origin fixture loaded');
    assert.equal(await evaluate(`${api}===undefined`), true);
  }
  result.checks.push('authentication and untrusted origins rejected');
  assert.deepEqual(blockedRequests, [], 'fixture/helper should make no network requests');
  assert.deepEqual(errors, [], 'no JavaScript exceptions');
  result.checks.push('zero unexpected requests and runtime exceptions');
  result.passed = result.checks.length;
  result.failed = 0;
  result.browser = (await send('Browser.getVersion')).product;
  if (process.env.LIGHTSESSION_TEST_REPORT) {
    fs.writeFileSync(process.env.LIGHTSESSION_TEST_REPORT, JSON.stringify(result, null, 2));
  }
  console.log(JSON.stringify(result, null, 2));
}

run().catch((error) => {
  console.error(error.stack || error);
  process.exitCode = 1;
}).finally(async () => {
  for (const operation of pending.values()) clearTimeout(operation.timeout);
  socket?.close();
  browser?.kill();
  await wait(200);
  fs.rmSync(base, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
});
