#!/usr/bin/env node
// Offline DOM fixture. Every page request is intercepted before it reaches the
// network. No ChatGPT account, conversation, cookies or live service is used.
// LIGHTSESSION_TEST_EXECUTABLE optionally selects Chromium/Chrome/Edge.
// LIGHTSESSION_TEST_REPORT optionally writes the JSON fixture report.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const net = require('node:net');
const { spawn } = require('node:child_process');

const source = fs.readFileSync(path.join(__dirname, '../src-tauri/resources/lightsession-safe.js'), 'utf8');
const base = fs.mkdtempSync(path.join(os.tmpdir(), 'dnminh-lightsession-'));
const executable = [process.env.LIGHTSESSION_TEST_EXECUTABLE,
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/chromium', '/usr/bin/chromium-browser', '/usr/bin/google-chrome',
].filter(Boolean).find((candidate) => fs.existsSync(candidate));
const fixturePath = '/__dnminh_lightsession_fixture__';
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const result = { kind: 'offline Chromium DOM fixture; not live ChatGPT', checks: [] };
const pending = new Map();
const errors = [];
const blockedRequests = [];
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
    return `<article data-testid="conversation-turn-${id}"${style}><p>Fixture message ${id}</p>`
      + `<pre><code id="stream-${id}">const fixture = ${id};</code></pre><button>Copy fixture</button>${protectedContent}</article>`;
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
    }, 12000);
    pending.set(id, { resolve, reject, timeout });
    socket.send(JSON.stringify({ id, method, params }));
  });
}

async function evaluate(expression) {
  const response = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (response.exceptionDetails) throw new Error(response.exceptionDetails.exception?.description || response.exceptionDetails.text);
  return response.result.value;
}

async function until(expression, description) {
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await evaluate(expression)) return;
    await wait(30);
  }
  throw new Error(`Condition not reached: ${description}`);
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
  browser = spawn(executable, ['--headless=new', '--window-size=1280,900', '--disable-gpu',
    '--no-first-run', '--no-default-browser-check', '--disable-background-networking', '--disable-dev-shm-usage',
    // Only the disposable offline test browser needs this on Linux containers.
    ...(process.platform === 'linux' ? ['--no-sandbox'] : []),
    '--remote-debugging-address=127.0.0.1', `--remote-debugging-port=${port}`,
    `--user-data-dir=${path.join(base, 'profile')}`, 'about:blank'],
  { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'] });
  browser.stderr.on('data', (chunk) => { log = (log + chunk).slice(-4000); });
  browser.on('error', (error) => { launchError = error; });
  let target;
  for (let attempt = 0; attempt < 60; attempt++) {
    if (launchError) throw launchError;
    try {
      const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      target = pages.find((page) => page.type === 'page');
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
  await send('Fetch.enable', { patterns: [{ urlPattern: '*', requestStage: 'Request' }] });
  await send('Page.addScriptToEvaluateOnNewDocument', { source });
  await send('Page.navigate', { url: `https://chatgpt.com${fixturePath}` });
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
    await send('Page.navigate', { url: origin + fixturePath });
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
