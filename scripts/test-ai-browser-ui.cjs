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
let captureFailureEvidence;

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
    nativeVisible: window.fixture.native.visible,
    nativeProfile: window.fixture.native.activeProfile,
    nativeBounds: window.fixture.native.bounds,
    viewport: document.querySelector('.ai-browser-native-viewport')?.getBoundingClientRect().toJSON(),
    openDialogs: [...document.querySelectorAll('dialog[open], [aria-modal="true"]')].map(e => e.className),
    buttons: [...document.querySelectorAll('button')].map(e => ({text:e.textContent.trim(), disabled:e.disabled})),
    alerts: [...document.querySelectorAll('[role="alert"]')].map(e => e.textContent.trim())
  })`);
  captureFailureEvidence = async () => {
    // This page contains only fixture data. Preserve its shell/native intent
    // on failure too; previously Windows CI uploaded no evidence after a race.
    try { result.failureState = await uiState(); } catch {}
    try {
      const screenshot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true });
      fs.writeFileSync(screenshotPath, Buffer.from(screenshot.data, 'base64'));
      result.screenshot = screenshotPath;
    } catch {}
  };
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
  const lastActivation = () => ev(`window.fixture.calls.filter((call) => call.command === 'ai_browser_embedded_activate').at(-1)`);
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
  await until(`window.fixture.native.visible && window.fixture.native.activeProfile === ${JSON.stringify(workId)}`, 'embedded bookmark open completion');
  assert.equal((await lastActivation()).args.url, 'https://chatgpt.com/c/fixture-website');
  assert.equal((await lastActivation()).args.profileId, workId);
  assert.equal(await commandCount('ai_browser_open_profile'), 2, 'bookmarks must open inside the app, not in Chrome');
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

  // Native operations are modeled at the IPC boundary. These assertions verify
  // shell lifecycle intent, not real ChatGPT authentication or Windows rendering.
  await selectProfile('DNMINH · Công việc');
  await until(`window.fixture.native.visible && window.fixture.native.activeProfile === ${JSON.stringify(workId)}`, 'work native surface ready');
  const personalId = await ev('window.fixture.profiles[1].id');
  const nativeDraft = (id) => `.fixture-native-surface[data-profile-id="${id}"] textarea`;
  const nativeSession = (id) => `window.fixture.native.sessions.find(s => s.id === ${JSON.stringify(id)})`;
  await fill(nativeDraft(workId), 'Bản nháp công việc được giữ nguyên');
  const navigations = await ev(`${nativeSession(workId)}.navigations`);
  await selectProfile('Cá nhân');
  await until(`window.fixture.native.visible && window.fixture.native.activeProfile === ${JSON.stringify(personalId)}`, 'personal native surface ready');
  await fill(nativeDraft(personalId), 'Bản nháp cá nhân');
  await selectProfile('DNMINH · Công việc');
  await until(`window.fixture.native.visible && window.fixture.native.activeProfile === ${JSON.stringify(workId)}`, 'warm switch to work');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  assert.equal(await ev(`${nativeSession(personalId)}.draft`), 'Bản nháp cá nhân');
  assert.equal(await ev(`${nativeSession(workId)}.navigations`), navigations, 'warm activation must never navigate');
  assert.equal(Object.hasOwn((await lastActivation()).args, 'url'), false, 'warm switch must omit URL');
  result.embeddedWarmSwitchAndDraft = true;

  // A failed warm activation must be retried as a display operation. Reloading
  // the cached page alone leaves it hidden and would discard its unsent draft.
  await ev(`window.fixture.failNext('ai_browser_embedded_activate', 'AI_BROWSER_EMBEDDED_NATIVE')`);
  await selectProfile('Cá nhân');
  await until(`!!document.querySelector('.ai-browser-native-error') && !window.fixture.native.visible`, 'failed warm activation is visible and retryable');
  const personalNavigations = await ev(`${nativeSession(personalId)}.navigations`);
  await clickText('Thử lại', `document.querySelector('.ai-browser-native-error')`);
  await until(`window.fixture.native.visible && window.fixture.native.activeProfile === ${JSON.stringify(personalId)} && !document.querySelector('.ai-browser-native-error')`, 'retry restores the existing native surface');
  assert.equal(await ev(`${nativeSession(personalId)}.draft`), 'Bản nháp cá nhân', 'activation retry preserves the unsent draft');
  assert.equal(await ev(`${nativeSession(personalId)}.navigations`), personalNavigations, 'activation retry must not reload a healthy cached page');
  result.warmActivationRetry = true;

  // A native activation uses the bounds captured when it starts. Geometry can
  // change while its asynchronous dispatch is outstanding; completion must
  // reconcile the final viewport, even when an earlier resize was already sent.
  await ev(`window.fixture.holdActivate(${JSON.stringify(workId)})`);
  await selectProfile('DNMINH · Công việc');
  await until('window.fixture.activationPending', 'activation held during a sidebar resize');
  const startingBounds = (await lastActivation()).args.bounds;
  await click('button[aria-label="Thu gọn danh sách hồ sơ"]');
  await until(`document.querySelector('.ai-browser-native-viewport').getBoundingClientRect().width > ${startingBounds.width + 80}`, 'viewport expanded before activation completes');
  await until(`window.fixture.calls.some(c => c.command === 'ai_browser_embedded_set_bounds' && c.args.bounds.width > ${startingBounds.width + 80})`, 'new viewport bounds sent while activation is pending');
  await ev('window.fixture.releaseActivate()');
  await until(`window.fixture.native.visible && window.fixture.native.activeProfile === ${JSON.stringify(workId)} && Math.abs(window.fixture.native.bounds.width - document.querySelector('.ai-browser-native-viewport').getBoundingClientRect().width) < 1`, 'activation completion reconciles changed viewport bounds');
  await click('button[aria-label="Mở rộng danh sách hồ sơ"]');
  await until(`Math.abs(window.fixture.native.bounds.width - document.querySelector('.ai-browser-native-viewport').getBoundingClientRect().width) < 1`, 'sidebar geometry restored after pending-activation regression');
  result.resizeDuringActivation = true;

  const beforeLight = await ev(`${nativeSession(workId)}.navigations`);
  await click('[role="switch"]');
  await until(`document.querySelector('[role="switch"]').getAttribute('aria-checked') === 'true'`, 'LightSession enabled');
  assert.equal(await ev(`${nativeSession(workId)}.light_session_enabled`), true);
  assert.equal(await ev(`${nativeSession(personalId)}.light_session_enabled`), false, 'LightSession is per profile');
  await click('[role="switch"]');
  await until(`document.querySelector('[role="switch"]').getAttribute('aria-checked') === 'false'`, 'LightSession disabled');
  assert.equal(await ev(`${nativeSession(workId)}.navigations`), beforeLight, 'toggle must not reload');
  result.lightSessionToggle = true;

  // Download events come from the native boundary. Verify paths, progress,
  // failures and commands without pretending this fixture transferred a file.
  await click('.ai-browser-download-button');
  await until(`document.querySelector('.ai-browser-confirm')?.open && !window.fixture.native.visible`, 'downloads dialog hides surface without closing it');
  assert((await ev(`document.querySelector('.ai-browser-download-destination code').textContent`)).endsWith('Downloads\\DNMINH AI Workspace'));
  await ev(`window.fixture.setDownloadDirectory('D:\\Actual Downloads')`);
  await until(`document.querySelector('.ai-browser-download-destination code').textContent.startsWith('D:')`, 'first profile folder configuration refreshes an already-open downloads dialog');
  await clickText('Mở thư mục', `document.querySelector('.ai-browser-download-destination')`);
  await until(`window.fixture.calls.some(c => c.command === 'ai_browser_embedded_download_action' && c.args.action === 'folder')`, 'download folder command');
  await clickText('Đóng', `document.querySelector('.ai-browser-confirm footer')`);
  await until('window.fixture.native.visible', 'downloads close restores native surface');
  const downloadId = await ev(`window.fixture.nativeDownload({file_name:'báo cáo (1).html', total_bytes:1024, received_bytes:512}).id`);
  await until(`document.querySelector('.ai-browser-download-button').textContent.includes('Đang tải')`, 'native download progress visible in toolbar');
  await click('.ai-browser-download-button');
  await until(`!!document.querySelector('.ai-browser-download-list progress')`, 'active download displayed');
  assert.equal(await ev(`document.querySelector('.ai-browser-download-list progress').value`), 50);
  assert.equal(await ev(`document.querySelector('.ai-browser-download-actions').textContent.includes('Hiện trong thư mục')`), false, 'no reveal before native completion');
  await ev(`window.fixture.nativeDownload({id:${JSON.stringify(downloadId)},state:'completed',received_bytes:1024,path:'D:\\Chosen\\báo cáo (1).html'})`);
  await until(`document.querySelector('.ai-browser-download-path')?.textContent.startsWith('D:') && !!(${button('Hiện trong thư mục')})`, 'actual native Save As path replaces initial target');
  await clickText('Hiện trong thư mục');
  await until(`window.fixture.calls.some(c => c.command === 'ai_browser_embedded_download_action' && c.args.action === 'reveal' && c.args.id === ${JSON.stringify(downloadId)})`, 'reveal uses native download id, never a renderer-supplied path');
  const secondDownload = await ev(`window.fixture.nativeDownload({file_name:'large.zip', total_bytes:null}).id`);
  await until(`!!document.querySelector('.ai-browser-download-list progress:not([value])')`, 'unknown-length download stays indeterminate');
  await clickText('Hủy tải');
  await until(`window.fixture.downloads.find(d => d.id === ${JSON.stringify(secondDownload)}).state === 'cancelled'`, 'download cancellation command');
  const pausedDownload = await ev(`window.fixture.nativeDownload({file_name:'resume.zip',state:'interrupted',can_resume:true,received_bytes:500,total_bytes:1000}).id`);
  await until(`!!(${button('Tiếp tục')})`, 'resumable interrupted download offers resume');
  await clickText('Tiếp tục');
  await until(`window.fixture.downloads.find(d => d.id === ${JSON.stringify(pausedDownload)}).state === 'downloading'`, 'resume is handled by the native operation');
  await clickText('Đóng', `document.querySelector('.ai-browser-confirm footer')`);
  await until('window.fixture.native.visible', 'native surface restored while a download continues');
  await click('.ai-browser-release');
  await until(`document.querySelector('.ai-browser-confirm')?.open`, 'release dialog while downloading');
  await clickText('Đóng trang, giữ đăng nhập');
  await until(`document.querySelector('.ai-browser-confirm [role="alert"]')?.textContent.includes('tệp đang tải')`, 'active downloads block an accidental release');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  await clickText('Hủy', `document.querySelector('.ai-browser-confirm footer')`);
  await until('window.fixture.native.visible', 'cancel release restores the active page');
  await click('.ai-browser-download-button');
  await until(`!!(${button('Hủy tải')})`, 'active download remains available after rejected release');
  await clickText('Hủy tải');
  await until(`window.fixture.downloads.find(d => d.id === ${JSON.stringify(pausedDownload)}).state === 'cancelled'`, 'resumed operation can be cancelled');
  const staleDownload = await ev(`window.fixture.downloads.find(d => d.id === ${JSON.stringify(downloadId)})`);
  await clickText('Xóa danh sách đã xong');
  await until(`!!document.querySelector('.ai-browser-download-empty')`, 'finished history cleared without deleting files');
  await ev(`window.fixture.delayedDownloadEvent(${JSON.stringify(staleDownload)})`);
  await wait(100);
  assert.equal(await ev(`!!document.querySelector('.ai-browser-download-empty')`), true, 'late pre-clear native event cannot resurrect cleared items');
  await clickText('Đóng', `document.querySelector('.ai-browser-confirm footer')`);
  await until('window.fixture.native.visible', 'native surface restored after download operations');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên', 'download controls preserve the current draft');
  assert.equal(await ev(`${nativeSession(workId)}.navigations`), beforeLight, 'download controls never reload the conversation');
  result.downloadDestinationProgressRevealCancel = true;

  await click('.ai-browser-profile-heading button');
  await until(`document.querySelector('.ai-browser-editor')?.open && !window.fixture.native.visible`, 'editor cannot be covered by native surface');
  await clickText('Hủy', `document.querySelector('.ai-browser-editor footer')`);
  await until('window.fixture.native.visible', 'native surface resumes after editor');
  await ev('window.fixture.showOverlay()');
  await until('!window.fixture.native.visible', 'global shell dialog hides native surface');
  await ev('window.fixture.closeOverlay()');
  await until('window.fixture.native.visible', 'native resumes after global dialog');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  result.nativeOverlayVisibility = true;

  // Use the actual application close dialog: its custom overlay class must
  // still hide the native child, which otherwise sits above every CSS z-index.
  await ev('window.fixture.showCloseDialog()');
  await until(`!!document.querySelector('.close-dialog') && !window.fixture.native.visible`, 'application close dialog hides the native surface');
  assert.equal(await ev(`document.querySelector('.close-dialog').getAttribute('role')`), 'dialog');
  assert.equal(await ev(`document.querySelector('.close-dialog').getAttribute('aria-modal')`), 'true');
  assert.equal(await ev(`document.getElementById(document.querySelector('.close-dialog').getAttribute('aria-labelledby'))?.textContent`), 'Đóng cửa sổ');
  await click('.close-dialog-x');
  await until(`!document.querySelector('.close-dialog') && window.fixture.native.visible`, 'canceling application close restores native ChatGPT');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  result.applicationCloseOverlay = true;

  // Rust hides the native child before forwarding Ctrl+K. Opening and closing
  // the palette in one JavaScript task prevents any animation-frame observer
  // from sampling its open state; the native event must invalidate display intent.
  await ev(`window.fixture.commandPalette(); document.querySelector('.platform-search-dialog').close()`);
  await until(`!document.querySelector('.platform-search-dialog').open && window.fixture.native.visible`, 'same-frame command palette dismissal restores warm ChatGPT');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  assert.equal(await ev(`${nativeSession(workId)}.navigations`), navigations, 'same-frame palette dismissal must not reload');
  result.nativeCommandPaletteImmediateDismissal = true;

  await ev('window.fixture.commandPalette()');
  await until(`document.querySelector('.platform-search-dialog')?.open && !window.fixture.native.visible`, 'native Ctrl+K opens shell command palette');
  await fill('.platform-search-field input', 'ChatGPT');
  assert.equal(await ev(`[...document.querySelectorAll('.platform-search-result')].filter(e => e.textContent.trim() === 'ChatGPT').length`), 1, 'ChatGPT remains searchable alongside other matching AI modules');
  await click('.platform-search-heading button');
  await until('window.fixture.native.visible', 'closing command palette restores warm ChatGPT');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  result.nativeCommandPalette = true;

  await click('.ai-browser-release');
  await until(`document.querySelector('.ai-browser-confirm')?.open && !window.fixture.native.visible`, 'release confirmation hides surface');
  const closeCount = await commandCount('ai_browser_embedded_close');
  await clickText('Hủy', `document.querySelector('.ai-browser-confirm footer')`);
  await until('window.fixture.native.visible', 'release cancellation restores surface');
  assert.equal(await commandCount('ai_browser_embedded_close'), closeCount, 'cancel must preserve the page');
  await selectProfile('Cá nhân');
  await until(`window.fixture.native.activeProfile === ${JSON.stringify(personalId)}`, 'select personal to release');
  await click('.ai-browser-release');
  await until(`document.querySelector('.ai-browser-confirm')?.open`, 'release personal confirmation');
  await ev(`window.fixture.failNext('ai_browser_embedded_close', 'AI_BROWSER_EMBEDDED_NATIVE')`);
  await clickText('Đóng trang, giữ đăng nhập');
  await until(`document.querySelector('.ai-browser-confirm')?.open && !!document.querySelector('.ai-browser-confirm [role="alert"]')`, 'failed close keeps confirmation open with error');
  assert.ok(await ev(nativeSession(personalId)), 'failed release must not claim session was closed');
  await clickText('Đóng trang, giữ đăng nhập');
  await until(`!${nativeSession(personalId)} && !document.querySelector('.ai-browser-confirm')`, 'explicit close removes only personal native page');
  assert.ok(await ev(nativeSession(workId)), 'releasing one profile preserves another');
  await clickText('Mở lại ChatGPT');
  await until(`window.fixture.native.visible && window.fixture.native.activeProfile === ${JSON.stringify(personalId)}`, 'reopen released profile');
  result.explicitRelease = true;

  await ev(`window.fixture.holdActivate(${JSON.stringify(workId)})`);
  await selectProfile('DNMINH · Công việc');
  await until('window.fixture.activationPending', 'activation held');
  await selectProfile('Cá nhân');
  await until(`window.fixture.native.activeProfile === ${JSON.stringify(personalId)} && window.fixture.native.visible`, 'newer activation takes precedence');
  await ev('window.fixture.releaseActivate()');
  await wait(100);
  assert.equal(await ev('window.fixture.native.activeProfile'), personalId, 'stale activation must not steal focus');
  assert.equal(await ev(`document.querySelector('.ai-browser-native-error') === null`), true, 'obsolete activation is not a visible error');
  result.rapidProfileSwitch = true;

  await ev(`window.fixture.holdActivate(${JSON.stringify(workId)})`);
  await selectProfile('DNMINH · Công việc');
  await until('window.fixture.activationPending', 'activation before leaving module held');
  await ev('window.fixture.setPageVisible(false)');
  await until(`!document.querySelector('.ai-browser-page') && !window.fixture.native.visible`, 'leaving AI Browser hides native surface');
  await ev('window.fixture.releaseActivate()');
  await wait(100);
  assert.equal(await ev('window.fixture.native.visible'), false, 'late creation cannot appear over a different module');
  await ev('window.fixture.setPageVisible(true)');
  await profileReady('DNMINH · Công việc');
  await until('window.fixture.native.visible', 'returning to AI Browser restores warm surface');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  assert.equal(await ev(`${nativeSession(workId)}.navigations`), navigations);
  result.moduleUnmountAndStaleOpen = true;

  await ev('window.fixture.externalLink()');
  await until(`document.querySelector('.ai-browser-confirm')?.open && !window.fixture.native.visible`, 'external link requires confirmation');
  assert.equal(await commandCount('ai_browser_embedded_open_external'), 0);
  assert.equal(await ev(`document.querySelector('.ai-browser-external-origin')?.textContent`), 'https://example.com');
  await clickText('Hủy', `document.querySelector('.ai-browser-confirm footer')`);
  await until('window.fixture.native.visible', 'cancel external restores native surface');
  assert.equal(await commandCount('ai_browser_embedded_discard_external'), 1);
  await ev('window.fixture.externalLink()');
  await until(`document.querySelector('.ai-browser-confirm')?.open`, 'second external confirmation');
  await clickText('Mở trong trình duyệt');
  await until(`window.fixture.native.visible && !document.querySelector('.ai-browser-confirm')`, 'external approval completed');
  assert.equal(await commandCount('ai_browser_embedded_open_external'), 1);
  result.externalOriginConfirmation = true;

  await ev('window.fixture.setBrowsers([])');
  await click('.ai-browser-refresh');
  await until(`document.querySelector('.ai-browser-open').disabled && !!document.querySelector('.ai-browser-fallback-note')`, 'missing fallback browser is explained');
  assert.equal(await ev(`document.querySelector('.ai-browser-header button').disabled`), false, 'embedded profiles do not require Chrome or Edge executable');
  assert.equal(await ev('window.fixture.native.visible'), true, 'native session stays usable without external browser');
  await ev(`window.fixture.setBrowsers([{kind:'chrome',name:'Google Chrome',path:'C:/fixture/chrome.exe'},{kind:'edge',name:'Microsoft Edge',path:'C:/fixture/msedge.exe'}])`);
  await click('.ai-browser-refresh');
  await until(`!document.querySelector('.ai-browser-open').disabled`, 'external browser detection restored');
  result.embeddedWithoutExternalBrowser = true;

  const collapse = 'button[aria-label="Thu gọn danh sách hồ sơ"]';
  const boundsBeforeCollapse = await ev('window.fixture.native.bounds');
  await click(collapse);
  await until(`window.fixture.native.bounds.width > ${boundsBeforeCollapse.width + 80}`, 'collapsing sidebar expands native content');
  await click('button[aria-label="Mở rộng danh sách hồ sơ"]');
  await until(`Math.abs(window.fixture.native.bounds.width - ${boundsBeforeCollapse.width}) < 1`, 'expanding sidebar resizes native content');
  result.sidebarResize = true;

  await selectProfile('DNMINH · Công việc');
  await send('Emulation.setDeviceMetricsOverride', { width: 900, height: 600, deviceScaleFactor: 1, mobile: false });
  await ev(`document.querySelector('.fixture-shell').style.paddingLeft = '242px'`);
  await until(`Math.abs(window.fixture.native.bounds.width - document.querySelector('.ai-browser-native-viewport').getBoundingClientRect().width) < 1`, 'native geometry follows 900x600 resize');
  assert.equal(await ev(`document.documentElement.scrollWidth <= innerWidth`), true, 'page must not overflow at 900px');
  assert.equal(await ev(`document.querySelector('.ai-browser-native-viewport').getBoundingClientRect().height >= 170`), true, 'chat remains usable at 600px height');
  assert.equal(await ev(`[...document.querySelectorAll('.ai-browser-chat-toolbar, .ai-browser-session-toolbar')].every(e => e.scrollWidth <= e.clientWidth)`), true, 'controls fit at 900px with the real app navigation gutter');
  await ev(`document.querySelector('.fixture-shell').style.paddingLeft = ''`);
  await send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false });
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

run().catch(async (error) => {
  console.error(error);
  process.exitCode = 1;
  result.status = 'failed';
  result.failure = error.message;
  await captureFailureEvidence?.();
  if (process.env.AI_BROWSER_TEST_REPORT) {
    try { fs.writeFileSync(process.env.AI_BROWSER_TEST_REPORT, JSON.stringify(result, null, 2)); }
    catch (reportError) { console.warn('Fixture failure report:', reportError.message); }
  }
}).finally(async () => {
  if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: ++nextMessage, method: 'Browser.close' }));
  socket?.close();
  await wait(250);
  browserProcess?.kill();
  if (path.dirname(path.resolve(base)) === path.resolve(os.tmpdir()) && path.basename(base).startsWith('dnminh-browser-ui-')) {
    try { fs.rmSync(base, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); }
    catch (error) { console.warn('Fixture cleanup:', error.message); }
  }
});
