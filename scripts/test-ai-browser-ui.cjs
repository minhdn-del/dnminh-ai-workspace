#!/usr/bin/env node
// Run separately: node scripts/test-ai-browser-ui.cjs
// Optional: AI_BROWSER_TEST_EXECUTABLE, AI_BROWSER_TEST_SCREENSHOT, AI_BROWSER_TEST_REPORT,
// AI_BROWSER_TEST_CPU_THROTTLE (Chromium CPU slowdown factor, >= 1).
// Requires an installed Chromium/Chrome/Edge browser. No ChatGPT/network/account access.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const net = require('node:net');
const { spawn } = require('node:child_process');
const { pathToFileURL } = require('node:url');
const root = path.resolve(__dirname, '..');
const base = fs.mkdtempSync(path.join(os.tmpdir(), 'dnminh-browser-ui-'));
const screenshotPath = process.env.AI_BROWSER_TEST_SCREENSHOT || path.join(os.tmpdir(), 'dnminh-ai-browser-preview.png');
const browserPath = [process.env.AI_BROWSER_TEST_EXECUTABLE,
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge',
  '/usr/bin/chromium', '/usr/bin/chromium-browser', '/usr/bin/google-chrome',
].filter(Boolean).find((candidate) => fs.existsSync(candidate));
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const result = {};
let browserProcess;
let socket;
let browserLog = '';
let launchError;
let nextMessage = 0;

async function run() {
  if (!browserPath) throw new Error('Set AI_BROWSER_TEST_EXECUTABLE to an installed Chromium, Chrome, or Edge executable.');
  require('esbuild').buildSync({
    entryPoints: [path.join(root, 'tests/ai-browser-ui/fixture.tsx')],
    bundle: true, outfile: path.join(base, 'fixture.js'), format: 'iife',
    define: { 'import.meta.env': '{}' },
    loader: { '.css': 'css', '.png': 'dataurl', '.jpg': 'dataurl', '.svg': 'dataurl', '.woff2': 'dataurl' },
  });
  fs.copyFileSync(path.join(root, 'tests/ai-browser-ui/fixture.html'), path.join(base, 'fixture.html'));
  const port = await new Promise((resolve, reject) => {
    const server = net.createServer();
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const port = server.address().port;
      server.close((error) => error ? reject(error) : resolve(port));
    });
  });
  browserProcess = spawn(browserPath, [
    '--headless=new', '--window-size=1280,1000', '--disable-gpu', '--no-first-run',
    '--no-default-browser-check', '--disable-background-networking', '--disable-dev-shm-usage',
    // The disposable offline fixture must also run in Linux CI containers without user namespaces.
    ...(process.platform === 'linux' ? ['--no-sandbox'] : []),
    '--remote-debugging-address=127.0.0.1', `--remote-debugging-port=${port}`,
    `--user-data-dir=${path.join(base, 'chromium-profile')}`, pathToFileURL(path.join(base, 'fixture.html')).href,
  ], { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'] });
  browserProcess.stderr.on('data', (chunk) => { browserLog = (browserLog + chunk).slice(-6000); });
  browserProcess.on('error', (error) => { launchError = error; });
  let target;
  for (let attempt = 0; attempt < 60; attempt++) {
    if (launchError) throw launchError;
    try {
      const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      target = pages.find((page) => page.type === 'page');
      if (target) break;
    } catch {}
    await wait(150);
  }
  if (!target) throw new Error(`Chromium did not expose a test page. ${browserLog}`);
  socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });
  const pending = new Map();
  const exceptions = [];
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.method === 'Runtime.exceptionThrown') exceptions.push(message.params.exceptionDetails.text);
    const request = pending.get(message.id);
    if (!request) return;
    pending.delete(message.id);
    clearTimeout(request.timeout);
    message.error ? request.reject(new Error(message.error.message)) : request.resolve(message.result);
  });
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++nextMessage;
    const timeout = setTimeout(() => { pending.delete(id); reject(new Error(`CDP timed out: ${method}`)); }, 15000);
    pending.set(id, { resolve, reject, timeout });
    socket.send(JSON.stringify({ id, method, params }));
  });
  const ev = async (expression) => {
    const response = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (response.exceptionDetails) throw new Error(response.exceptionDetails.exception?.description || response.exceptionDetails.text);
    return response.result.value;
  };
  const uiState = () => ev(`({
    selectedTitle: document.querySelector('#ai-browser-profile-title')?.textContent,
    selectedProfile: document.querySelector('.ai-browser-profile.is-selected strong')?.textContent,
    bookmarkFormOpen: !!document.querySelector('.ai-browser-bookmark-form'),
    editorOpen: !!document.querySelector('.ai-browser-editor')?.open,
    buttons: [...document.querySelectorAll('button')].map(e => ({text:e.textContent.trim(), disabled:e.disabled})),
    alerts: [...document.querySelectorAll('[role="alert"]')].map(e => e.textContent.trim())
  })`);
  const until = async (expression, description) => {
    for (let attempt = 0; attempt < 80; attempt++) {
      if (await ev(expression)) return;
      await wait(50);
    }
    throw new Error(`UI condition failed: ${description}\nExpression: ${expression}\nState: ${JSON.stringify(await uiState())}`);
  };
  const element = (selector) => `document.querySelector(${JSON.stringify(selector)})`;
  const button = (text, scope = 'document') => `[...${scope}.querySelectorAll('button')].find((item) => item.textContent.trim() === ${JSON.stringify(text)})`;
  const clickExpression = async (expression, repeat = 1) => {
    let point;
    try {
      point = await ev(`(() => { const e = ${expression}; if (!e) throw Error('Missing control'); if (e.disabled) throw Error('Disabled control'); e.scrollIntoView({block:'center',inline:'center'}); const r = e.getBoundingClientRect(); return {x:r.left+r.width/2,y:r.top+r.height/2}; })()`);
    } catch (error) {
      throw new Error(`UI click failed: ${expression}\n${error.message}\nState: ${JSON.stringify(await uiState())}`);
    }
    for (let i = 0; i < repeat; i++) {
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', ...point, button: 'left', clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', ...point, button: 'left', clickCount: 1 });
    }
  };
  const click = (selector, repeat) => clickExpression(element(selector), repeat);
  const clickText = (text, scope) => clickExpression(button(text, scope));
  const fill = async (selector, text) => {
    await click(selector);
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'a', code: 'KeyA', windowsVirtualKeyCode: 65, modifiers: 2 });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'a', code: 'KeyA', windowsVirtualKeyCode: 65, modifiers: 2 });
    await send('Input.insertText', { text });
  };
  const commandCount = (command) => ev(`window.fixture.calls.filter((call) => call.command === ${JSON.stringify(command)}).length`);
  const lastOpen = () => ev(`window.fixture.calls.filter((call) => call.command === 'ai_browser_open_profile').at(-1)`);
  // Profile selection renders before its effect clears the previous bookmark form.
  // Wait for both the selected title and the user-visible collapsed form before acting.
  const profileReady = (name) => until(`
    document.querySelector('#ai-browser-profile-title')?.textContent === ${JSON.stringify(name)} &&
    document.querySelector('.ai-browser-profile.is-selected strong')?.textContent === ${JSON.stringify(name)} &&
    !document.querySelector('.ai-browser-bookmark-form') &&
    !!(${button('Ghim liên kết')})`, `profile ${name} selected with bookmark form collapsed`);
  const selectProfile = async (name) => {
    await clickExpression(`[...document.querySelectorAll('.ai-browser-profile')].find(e => e.querySelector('strong')?.textContent === ${JSON.stringify(name)})`);
    await profileReady(name);
  };

  await send('Runtime.enable');
  await send('Page.enable');
  if (process.env.AI_BROWSER_TEST_CPU_THROTTLE) {
    const rate = Number(process.env.AI_BROWSER_TEST_CPU_THROTTLE);
    assert.ok(Number.isFinite(rate) && rate >= 1, 'AI_BROWSER_TEST_CPU_THROTTLE must be a finite number >= 1');
    await send('Emulation.setCPUThrottlingRate', { rate });
  }
  await until(`!!document.querySelector('.ai-browser-empty h2') && !document.querySelector('.ai-browser-header button').disabled`, 'initial empty state and browser detection');
  assert.equal(await commandCount('ai_browser_open_profile'), 0, 'mounting must never launch a browser');
  result.emptyState = true;

  await clickText('Thêm hồ sơ');
  await until(`document.querySelector('.ai-browser-editor')?.open`, 'new profile dialog');
  await fill('.ai-browser-editor input[type="text"]', 'Công việc');
  await click('.ai-browser-colors label:nth-of-type(2)');
  await clickText('Tạo hồ sơ');
  await profileReady('Công việc');
  assert.equal(await ev('window.fixture.profiles[0].browser'), 'chrome');
  assert.equal(await ev('window.fixture.profiles[0].color'), '#376bb1');

  await click('.ai-browser-profile-heading button');
  await until(`document.querySelector('.ai-browser-editor')?.open`, 'edit dialog');
  assert.equal(await ev(`document.querySelector('.ai-browser-editor select') === null`), true, 'browser is fixed after creation');
  await fill('.ai-browser-editor input[type="text"]', 'DNMINH · Công việc');
  await clickText('Lưu thay đổi');
  await profileReady('DNMINH · Công việc');
  result.profileCreateEdit = true;

  await clickText('Ghim liên kết');
  await fill('.ai-browser-bookmark-form input[type="text"]', 'Kế hoạch website');
  await fill('.ai-browser-bookmark-form input[type="url"]', 'https://chatgpt.com/c/fixture-website');
  await clickText('Lưu liên kết');
  await until(`document.querySelectorAll('.ai-browser-bookmarks li').length === 1`, 'bookmark created');
  const workId = await ev('window.fixture.profiles[0].id');
  result.bookmarkCreate = true;

  await ev('window.fixture.holdOpen()');
  await click('.ai-browser-open', 2);
  await until(`document.querySelector('.ai-browser-open').disabled`, 'launch busy state');
  assert.equal(await commandCount('ai_browser_open_profile'), 1, 'double click must launch only once');
  assert.deepEqual((await lastOpen()).args, { profileId: workId, url: null, mode: 'app' });
  await ev('window.fixture.releaseOpen()');
  await until(`!document.querySelector('.ai-browser-open').disabled && document.querySelector('.ai-browser-message.is-success')?.textContent.includes('Đang mở')`, 'launch completion');
  await clickText('Mở với tab trình duyệt');
  await until(`document.querySelector('.ai-browser-message.is-success')?.textContent.includes('Đã chuyển')`, 'existing window focused');
  assert.equal((await lastOpen()).args.mode, 'browser');
  await click('.ai-browser-bookmark-link');
  await until(`!document.querySelector('.ai-browser-open').disabled`, 'bookmark open completion');
  assert.deepEqual((await lastOpen()).args, { profileId: workId, url: 'https://chatgpt.com/c/fixture-website', mode: 'app' });
  result.launchModesAndDedup = true;

  await ev(`window.fixture.failNext('ai_browser_open_profile', 'AI_BROWSER_WINDOW_PENDING')`);
  await click('.ai-browser-open');
  await until(`document.querySelector('.ai-browser-message.is-error')?.textContent.includes('đang khởi chạy')`, 'native error displayed');
  await click('.ai-browser-open');
  await until(`!document.querySelector('.ai-browser-message.is-error') && !document.querySelector('.ai-browser-open').disabled`, 'launch retry recovered');
  result.launchRetry = true;

  const launchesBeforeArchive = await commandCount('ai_browser_open_profile');
  await clickText('Lưu trữ', `document.querySelector('.ai-browser-profile-footer')`);
  await until(`document.querySelectorAll('.ai-browser-profile').length === 0`, 'archived profile removed from active list');
  await click('.ai-browser-filters button:nth-child(2)');
  await until(`!!document.querySelector('.ai-browser-archive-panel')`, 'archived profile visible');
  assert.equal(await ev('window.fixture.profiles[0].bookmarks.length'), 1);
  await clickText('Khôi phục hồ sơ');
  await until(`window.fixture.profiles[0].archived === false`, 'restore completed');
  await click('.ai-browser-filters button:nth-child(1)');
  await profileReady('DNMINH · Công việc');
  await until(`document.querySelectorAll('.ai-browser-bookmarks li').length === 1`, 'restored bookmark preserved');
  assert.equal(await commandCount('ai_browser_open_profile'), launchesBeforeArchive, 'archive and restore must not launch or close a browser');
  result.archiveRestore = true;

  await clickText('Thêm hồ sơ');
  await until(`document.querySelector('.ai-browser-editor')?.open`, 'second profile dialog');
  await fill('.ai-browser-editor input[type="text"]', 'Cá nhân');
  await click('.ai-browser-editor select');
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowDown', code: 'ArrowDown', windowsVirtualKeyCode: 40 });
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13 });
  await clickText('Tạo hồ sơ');
  await profileReady('Cá nhân');
  assert.equal(await ev('window.fixture.profiles[1].browser'), 'edge');
  await clickText('Ghim liên kết');
  await fill('.ai-browser-bookmark-form input[type="text"]', 'Dự án cá nhân');
  await fill('.ai-browser-bookmark-form input[type="url"]', 'https://example.com/');
  const savesBeforeInvalid = await commandCount('ai_browser_save_bookmark');
  await clickText('Lưu liên kết');
  await until(`!!document.querySelector('.ai-browser-bookmark-form [role="alert"]')`, 'invalid bookmark rejected in UI');
  assert.equal(await commandCount('ai_browser_save_bookmark'), savesBeforeInvalid);
  await fill('.ai-browser-bookmark-form input[type="url"]', 'https://chatgpt.com/g/fixture-personal/project');
  await clickText('Lưu liên kết');
  await until(`document.querySelectorAll('.ai-browser-bookmarks li').length === 1`, 'corrected bookmark saved');
  result.invalidBookmarkRecovery = true;

  await selectProfile('DNMINH · Công việc');
  await clickText('Ghim liên kết');
  await fill('.ai-browser-bookmark-form input[type="text"]', 'Tài liệu sản phẩm');
  await fill('.ai-browser-bookmark-form input[type="url"]', 'https://chatgpt.com/g/fixture-product/project');
  await ev('window.fixture.holdBookmark()');
  await clickText('Lưu liên kết');
  await until('window.fixture.bookmarkPending', 'bookmark request held');
  await selectProfile('Cá nhân');
  await clickText('Ghim liên kết');
  await fill('.ai-browser-bookmark-form input[type="text"]', 'Bản nháp riêng');
  await ev('window.fixture.releaseBookmark()');
  await until('window.fixture.profiles[0].bookmarks.length === 2', 'background bookmark saved');
  assert.equal(await ev(`document.querySelector('.ai-browser-bookmark-form input[type="text"]').value`), 'Bản nháp riêng', 'background save must not clear another profile draft');
  await clickText('Hủy', `document.querySelector('.ai-browser-section-heading')`);
  await click('.ai-browser-bookmark-remove');
  await until(`document.querySelectorAll('.ai-browser-bookmarks li').length === 0`, 'bookmark removed');
  assert.equal(await ev('window.fixture.profiles[0].bookmarks.length'), 2, 'removal must not affect another profile');
  result.profileIsolationAndDraftRace = true;

  await ev(`window.fixture.failNext('ai_browser_list_profiles', 'AI_BROWSER_STORAGE')`);
  await click('.ai-browser-refresh');
  await until(`!!document.querySelector('.ai-browser-message.is-error button')`, 'load error has retry');
  assert.equal(await ev(`document.querySelectorAll('.ai-browser-profile').length`), 2, 'load failure must preserve visible profiles');
  await clickText('Thử lại');
  await until(`!document.querySelector('.ai-browser-message.is-error')`, 'list retry recovered');
  result.loadRetry = true;

  await selectProfile('DNMINH · Công việc');
  await send('Emulation.setDeviceMetricsOverride', { width: 900, height: 900, deviceScaleFactor: 1, mobile: false });
  assert.equal(await ev(`document.documentElement.scrollWidth <= innerWidth`), true, 'page must not overflow at 900px');
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1000, deviceScaleFactor: 1, mobile: false });
  await ev(`document.documentElement.scrollTop = 0; document.body.scrollTop = 0; document.activeElement?.blur(); document.fonts.ready`);
  const screenshot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true });
  fs.writeFileSync(screenshotPath, Buffer.from(screenshot.data, 'base64'));
  result.responsive = true;
  result.screenshot = screenshotPath;
  assert.deepEqual(exceptions, [], 'browser must not emit uncaught runtime errors');
  result.runtimeErrors = 0;
  if (process.env.AI_BROWSER_TEST_REPORT) fs.writeFileSync(process.env.AI_BROWSER_TEST_REPORT, JSON.stringify(result, null, 2));
  console.log(JSON.stringify(result, null, 2));
}

run().catch((error) => { console.error(error); process.exitCode = 1; }).finally(async () => {
  if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: ++nextMessage, method: 'Browser.close' }));
  socket?.close();
  await wait(250);
  browserProcess?.kill();
  if (path.dirname(path.resolve(base)) === path.resolve(os.tmpdir()) && path.basename(base).startsWith('dnminh-browser-ui-')) {
    try { fs.rmSync(base, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); }
    catch (error) { console.warn('Fixture cleanup:', error.message); }
  }
});
