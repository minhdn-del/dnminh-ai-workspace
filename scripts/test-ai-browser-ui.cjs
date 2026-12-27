#!/usr/bin/env node
// Run separately: node scripts/test-ai-browser-ui.cjs
// Optional: AI_BROWSER_TEST_EXECUTABLE, AI_BROWSER_TEST_SCREENSHOT, AI_BROWSER_TEST_REPORT,
// AI_BROWSER_TEST_CPU_THROTTLE (Chromium CPU slowdown factor, >= 1),
// AI_BROWSER_TEST_ELECTRON=1 (an installed Electron Chromium for offline fixtures).
// Requires an installed Chromium/Chrome/Edge browser. No ChatGPT/network/account access.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const net = require('node:net');
const { spawn } = require('node:child_process');
const { pathToFileURL, fileURLToPath } = require('node:url');
const root = path.resolve(__dirname, '..');
const base = fs.mkdtempSync(path.join(os.tmpdir(), 'dnminh-browser-ui-'));
const screenshotPath = process.env.AI_BROWSER_TEST_SCREENSHOT || path.join(os.tmpdir(), 'dnminh-ai-browser-preview.png');
const electronFixture = process.env.AI_BROWSER_TEST_ELECTRON === '1';
const browserPath = [process.env.AI_BROWSER_TEST_EXECUTABLE,
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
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
  const fixtureFile = path.resolve(base, 'fixture.html');
  const fixtureUrl = pathToFileURL(fixtureFile).href;
  let entry = 'about:blank';
  if (electronFixture) {
    entry = path.join(base, 'offline-browser.cjs');
    fs.writeFileSync(entry, `const {app,BrowserWindow}=require('electron');
      app.whenReady().then(()=>{const w=new BrowserWindow({width:1280,height:1000,show:true,
        webPreferences:{nodeIntegration:false,contextIsolation:true,sandbox:true,backgroundThrottling:false}});
        w.loadFile(${JSON.stringify(path.join(base, 'fixture.html'))});});
      app.on('window-all-closed',()=>app.quit());`);
  }
  browserProcess = spawn(browserPath, [
    ...(electronFixture ? [] : ['--headless=new']), '--window-size=1280,1000', '--disable-gpu', '--no-first-run',
    '--no-default-browser-check', '--disable-background-networking', '--disable-dev-shm-usage',
    // The disposable offline fixture must also run in Linux CI containers without user namespaces.
    ...(process.platform === 'linux' ? ['--no-sandbox'] : []),
    '--remote-debugging-address=127.0.0.1', `--remote-debugging-port=${port}`,
    `--user-data-dir=${path.join(base, 'chromium-profile')}`, entry,
  ], { windowsHide: true, stdio: ['ignore', 'ignore', 'pipe'] });
  browserProcess.stderr.on('data', (chunk) => { browserLog = (browserLog + chunk).slice(-6000); });
  browserProcess.on('error', (error) => { launchError = error; });
  let target;
  // Start with a blank target in our temporary profile, then navigate via CDP.
  // Electron owns its first navigation so match the exact fixture in that case.
  const deadline = Date.now() + 45000;
  while (Date.now() < deadline) {
    if (launchError) throw launchError;
    try {
      const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
      target = pages.find((page) => {
        if (page.type !== 'page') return false;
        if (!electronFixture) return page.url === 'about:blank';
        if (!page.url?.startsWith('file:')) return false;
        try { return path.relative(fixtureFile, fileURLToPath(page.url)) === ''; }
        catch { return false; }
      });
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
    const timeout = setTimeout(() => { pending.delete(id); reject(new Error(`CDP timed out: ${method}`)); }, method === 'Page.navigate' ? 45000 : 15000);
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
    selectedProfile: document.querySelector('.ai-browser-profile[aria-current] .l-row__title')?.textContent,
    bookmarkFormOpen: !!document.querySelector('.ai-browser-bookmark-form'),
    editorOpen: !!document.querySelector('.ai-browser-editor'),
    ready: document.readyState, protocol: location.protocol, scripts: document.scripts.length,
    nativeVisible: window.fixture?.native?.visible,
    nativeProfile: window.fixture?.native?.activeProfile,
    nativeBounds: window.fixture?.native?.bounds,
    recentCalls: window.fixture?.calls?.slice(-12),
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
      await ev(`(() => { const e = ${expression}; if (!e) throw Error('Missing control'); e.scrollIntoView({block:'center',inline:'center'}); })()`);
      // Native bounds settle on animation frames after an alert or scroll
      // changes the viewport. Use real hit testing before dispatching a click;
      // otherwise the disposable surface can receive a stale-coordinate click.
      await until(`(() => { const e = ${expression}; if (!e || e.disabled) return false; const r = e.getBoundingClientRect(); return e.contains(document.elementFromPoint(r.left+r.width/2,r.top+r.height/2)); })()`, 'control is enabled and uncovered');
      point = await ev(`(() => { const e = ${expression}; const r = e.getBoundingClientRect(); return {x:r.left+r.width/2,y:r.top+r.height/2}; })()`);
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
  const press = async (key, windowsVirtualKeyCode) => {
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code: key, windowsVirtualKeyCode });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code: key, windowsVirtualKeyCode });
  };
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
    document.querySelector('.ai-browser-profile[aria-current] .l-row__title')?.textContent === ${JSON.stringify(name)} &&
    !document.querySelector('.ai-browser-bookmark-form')`, `profile ${name} selected with the pinned pages closed`);
  const selectProfile = async (name) => {
    await clickExpression(`[...document.querySelectorAll('.ai-browser-profile')].find(e => e.querySelector('.l-row__title')?.textContent === ${JSON.stringify(name)})`);
    await profileReady(name);
  };
  // Menus and dialogs fade out: one that is closing no longer counts as open.
  const editor = `document.querySelector('.l-scrim:not([data-closing]) .ai-browser-editor')`;
  const confirm = `document.querySelector('.l-scrim:not([data-closing]) .ai-browser-confirm')`;
  const pins = `document.querySelector('.ai-browser-pins:not([data-closing])')`;
  const more = async (label) => {
    await click('button[aria-label="Việc khác với hồ sơ"]');
    await clickExpression(`[...document.querySelectorAll('.l-popover:not([data-closing]) .l-menu__item')].find((item) => item.textContent.includes(${JSON.stringify(label)}))`);
    await until(`!document.querySelector('.l-menu')`, 'menu closed');
  };
  const openPins = async () => { await click('.ai-browser-pins-button'); await until(`!!${pins}`, 'pinned pages open'); };
  const closePins = async () => { await press('Escape', 27); await until(`!document.querySelector('.ai-browser-pins')`, 'pinned pages closed'); };
  const openOutside = async (browser = 'Chrome', repeat = 1) => {
    await click('.ai-browser-open');
    await until(`!!${confirm}`, 'opening outside asks first');
    await clickExpression(button('Mở bằng ' + browser, confirm), repeat);
  };

  await send('Runtime.enable');
  await send('Page.enable');
  if (process.env.AI_BROWSER_TEST_CPU_THROTTLE) {
    const rate = Number(process.env.AI_BROWSER_TEST_CPU_THROTTLE);
    assert.ok(Number.isFinite(rate) && rate >= 1, 'AI_BROWSER_TEST_CPU_THROTTLE must be a finite number >= 1');
    await send('Emulation.setCPUThrottlingRate', { rate });
  }
  if (!electronFixture) {
    const navigation = await send('Page.navigate', { url: fixtureUrl });
    if (navigation.errorText) throw new Error('Failed to load local fixture: ' + navigation.errorText);
  }
  const readyBy = Date.now() + 45000;
  while (!await ev("document.readyState === 'complete' && !!window.fixture?.native")) {
    if (Date.now() > readyBy || exceptions.length) {
      throw new Error('Browser fixture did not initialize: ' + JSON.stringify({exceptions, state: await uiState()}));
    }
    await wait(100);
  }
  await until(`!!document.querySelector('.ai-browser-empty h2') && !document.querySelector('.ai-browser-add').disabled`, 'initial empty state and browser detection');
  assert.equal(await commandCount('ai_browser_open_profile'), 0, 'mounting must never launch a browser');
  result.emptyState = true;

  await click('.ai-browser-add');
  await until(`!!${editor}`, 'new profile dialog');
  await fill('.ai-browser-editor input[type="text"]', 'Công việc');
  await click('.ai-browser-colors label:nth-of-type(2)');
  await clickText('Tạo hồ sơ');
  await profileReady('Công việc');
  assert.equal(await ev('window.fixture.profiles[0].browser'), 'chrome');
  assert.equal(await ev('window.fixture.profiles[0].color'), '#376bb1');

  await more('Sửa hồ sơ');
  await until(`!!${editor}`, 'edit dialog');
  assert.equal(await ev(`!!document.querySelector('.ai-browser-fixed-browser') && !document.querySelector('.ai-browser-editor [role="radio"]')`), true, 'browser is fixed after creation');
  await fill('.ai-browser-editor input[type="text"]', 'DNMINH · Công việc');
  await clickText('Lưu', editor);
  await profileReady('DNMINH · Công việc');
  result.profileCreateEdit = true;

  await openPins();
  await fill('.ai-browser-bookmark-form input[type="text"]', 'Kế hoạch website');
  await fill('.ai-browser-bookmark-form input[type="url"]', 'https://chatgpt.com/c/fixture-website');
  await clickText('Ghim', pins);
  await until(`document.querySelectorAll('.ai-browser-bookmarks li').length === 1`, 'bookmark created');
  await closePins();
  const workId = await ev('window.fixture.profiles[0].id');
  result.bookmarkCreate = true;

  await ev('window.fixture.holdOpen()');
  await openOutside('Chrome', 2);
  await until(`document.querySelector('.ai-browser-open').disabled`, 'launch busy state');
  assert.equal(await commandCount('ai_browser_open_profile'), 1, 'double click must launch only once');
  assert.deepEqual((await lastOpen()).args, { profileId: workId, url: null, mode: 'app' });
  await ev('window.fixture.releaseOpen()');
  await until(`!document.querySelector('.ai-browser-open').disabled && document.querySelector('.ai-browser-message.is-success')?.textContent.includes('Đang mở')`, 'launch completion');
  await more('Mở cửa sổ trình duyệt đầy đủ');
  await until(`document.querySelector('.ai-browser-message.is-success')?.textContent.includes('Đã chuyển')`, 'existing window focused');
  assert.equal((await lastOpen()).args.mode, 'browser');
  await openPins();
  await click('.ai-browser-bookmark-link');
  await until(`window.fixture.native.visible && window.fixture.native.activeProfile === ${JSON.stringify(workId)}`, 'embedded bookmark open completion');
  assert.equal((await lastActivation()).args.url, 'https://chatgpt.com/c/fixture-website');
  assert.equal((await lastActivation()).args.profileId, workId);
  assert.equal(await commandCount('ai_browser_open_profile'), 2, 'bookmarks must open inside the app, not in Chrome');
  result.launchModesAndDedup = true;

  await ev(`window.fixture.failNext('ai_browser_open_profile', 'AI_BROWSER_WINDOW_PENDING')`);
  await openOutside();
  await until(`document.querySelector('.ai-browser-message.is-error')?.textContent.includes('đang khởi chạy')`, 'native error displayed');
  await openOutside();
  await until(`!document.querySelector('.ai-browser-message.is-error') && !document.querySelector('.ai-browser-open').disabled`, 'launch retry recovered');
  result.launchRetry = true;

  const launchesBeforeArchive = await commandCount('ai_browser_open_profile');
  await more('Cất hồ sơ');
  await until(`document.querySelectorAll('.ai-browser-profile').length === 0`, 'archived profile removed from active list');
  await click('.ai-browser-filters button:nth-of-type(2)');
  await until(`!!document.querySelector('.ai-browser-archive-panel')`, 'archived profile visible');
  assert.equal(await ev('window.fixture.profiles[0].bookmarks.length'), 1);
  await clickText('Khôi phục');
  await until(`window.fixture.profiles[0].archived === false`, 'restore completed');
  await click('.ai-browser-filters button:nth-of-type(1)');
  await profileReady('DNMINH · Công việc');
  await openPins();
  await until(`document.querySelectorAll('.ai-browser-bookmarks li').length === 1`, 'restored bookmark preserved');
  await closePins();
  assert.equal(await commandCount('ai_browser_open_profile'), launchesBeforeArchive, 'archive and restore must not launch or close a browser');
  result.archiveRestore = true;

  await click('.ai-browser-add');
  await until(`!!${editor}`, 'second profile dialog');
  await fill('.ai-browser-editor input[type="text"]', 'Cá nhân');
  await click('.ai-browser-editor [role="radio"]:nth-of-type(2)');
  await clickText('Tạo hồ sơ');
  await profileReady('Cá nhân');
  assert.equal(await ev('window.fixture.profiles[1].browser'), 'edge');
  await openPins();
  await fill('.ai-browser-bookmark-form input[type="text"]', 'Dự án cá nhân');
  await fill('.ai-browser-bookmark-form input[type="url"]', 'https://example.com/');
  const savesBeforeInvalid = await commandCount('ai_browser_save_bookmark');
  await clickText('Ghim', pins);
  await until(`!!document.querySelector('.ai-browser-bookmark-form [role="alert"]')`, 'invalid bookmark rejected in UI');
  assert.equal(await commandCount('ai_browser_save_bookmark'), savesBeforeInvalid);
  await fill('.ai-browser-bookmark-form input[type="url"]', 'https://chatgpt.com/g/fixture-personal/project');
  await clickText('Ghim', pins);
  await until(`document.querySelectorAll('.ai-browser-bookmarks li').length === 1`, 'corrected bookmark saved');
  result.invalidBookmarkRecovery = true;

  await selectProfile('DNMINH · Công việc');
  await openPins();
  await fill('.ai-browser-bookmark-form input[type="text"]', 'Tài liệu sản phẩm');
  await fill('.ai-browser-bookmark-form input[type="url"]', 'https://chatgpt.com/g/fixture-product/project');
  await ev('window.fixture.holdBookmark()');
  await clickText('Ghim', pins);
  await until('window.fixture.bookmarkPending', 'bookmark request held');
  await selectProfile('Cá nhân');
  await openPins();
  await fill('.ai-browser-bookmark-form input[type="text"]', 'Bản nháp riêng');
  await ev('window.fixture.releaseBookmark()');
  await until('window.fixture.profiles[0].bookmarks.length === 2', 'background bookmark saved');
  assert.equal(await ev(`document.querySelector('.ai-browser-bookmark-form input[type="text"]').value`), 'Bản nháp riêng', 'background save must not clear another profile draft');
  await click('.ai-browser-bookmark-remove');
  await until(`document.querySelectorAll('.ai-browser-bookmarks li').length === 0`, 'bookmark removed');
  assert.equal(await ev('window.fixture.profiles[0].bookmarks.length'), 2, 'removal must not affect another profile');
  await closePins();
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

  for (const [action, start] of [['downloads', () => click('.ai-browser-downloads')], ['downloadfolder', () => more('Mở thư mục tải xuống')]]) {
    await start();
    await until(`window.fixture.calls.some(c => c.command === 'ai_browser_embedded_action' && c.args.action === ${JSON.stringify(action)} && c.args.profileId === ${JSON.stringify(workId)})`, `${action} targets the selected profile`);
    await until(`!document.querySelector('.ai-browser-downloads').disabled`, `${action} completed`);
    assert.equal(await ev(`${nativeSession(workId)}.navigations`), navigations, 'opening downloads must not navigate the conversation');
    assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên', 'opening downloads must keep the draft');
  }
  result.downloadControlsPreserveConversation = true;

  // The page comes back a moment after the menu closes, and coming back clears what was reported before.
  await until(`window.fixture.native.visible`, 'the page is back after the menu');
  await ev(`window.fixture.failNext('ai_browser_embedded_action', 'AI_BROWSER_EMBEDDED_DOWNLOADS')`);
  await click('.ai-browser-downloads');
  await until(`!!document.querySelector('.ai-browser-native-error')`, 'download action failure explained');
  await clickText('Thử lại', `document.querySelector('.ai-browser-native-error')`);
  await until(`!document.querySelector('.ai-browser-native-error')`, 'download retry completed');
  assert.equal(await ev(`${nativeSession(workId)}.navigations`), navigations, 'retrying downloads must not reload the chat');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  assert.equal(await ev(`window.fixture.calls.filter(c => c.command === 'ai_browser_embedded_action').at(-1).args.action`), 'downloads');
  result.downloadRetryPreservesConversation = true;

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

  await ev(`window.fixture.failNext('ai_browser_embedded_set_lightsession', 'AI_BROWSER_EMBEDDED_LIGHTSESSION')`);
  await click('[role="switch"]');
  await until(`!!document.querySelector('.ai-browser-native-error')`, 'Chat mượt failure has retry');
  await clickText('Thử lại', `document.querySelector('.ai-browser-native-error')`);
  await until(`!document.querySelector('.ai-browser-native-error')`, 'Chat mượt retry completed');
  assert.equal(await ev(`${nativeSession(workId)}.navigations`), beforeLight, 'retrying Chat mượt must not reload the conversation');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  assert.equal(await ev(`${nativeSession(workId)}.light_session_enabled`), true, 'retry reapplies the requested Chat mượt state');
  await click('[role="switch"]');
  await until(`document.querySelector('[role="switch"]').getAttribute('aria-checked') === 'false'`, 'Chat mượt restored after retry check');
  result.lightSessionRetryPreservesConversation = true;

  await ev('window.fixture.blockedPopup()');
  await until(`!!document.querySelector('.ai-browser-native-error')`, 'blocked popup is explained');
  await clickText('Thử lại', `document.querySelector('.ai-browser-native-error')`);
  await until(`!document.querySelector('.ai-browser-native-error') && window.fixture.native.visible`, 'browser warning retry restores the surface');
  assert.equal(await ev(`${nativeSession(workId)}.navigations`), beforeLight, 'retrying a browser warning must not reload the conversation');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  result.browserWarningRetryPreservesConversation = true;

  await more('Sửa hồ sơ');
  await until(`!!${editor} && !window.fixture.native.visible`, 'editor cannot be covered by native surface');
  await clickText('Thôi', editor);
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
  assert.equal(await ev(`document.getElementById(document.querySelector('.close-dialog').getAttribute('aria-labelledby'))?.textContent`), 'Đóng cửa sổ hay thoát hẳn?');
  await click('.close-dialog .l-sheet__head .l-button');
  await until(`!document.querySelector('.close-dialog') && window.fixture.native.visible`, 'canceling application close restores native ChatGPT');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  result.applicationCloseOverlay = true;

  // Rust hides the native child before forwarding Ctrl+K. Opening and closing
  // the palette in one JavaScript task prevents any animation-frame observer
  // from sampling its open state; the native event must invalidate display intent.
  await ev('window.fixture.commandPalette()');
  await until(`!!document.querySelector('.l-palette__input')`, 'native Ctrl+K opens the search');
  await press('Escape', 27);
  await until(`!document.querySelector('.l-palette') && window.fixture.native.visible`, 'dismissing the search at once restores warm ChatGPT');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  assert.equal(await ev(`${nativeSession(workId)}.navigations`), navigations, 'an immediate dismissal must not reload');
  result.nativeCommandPaletteImmediateDismissal = true;

  await ev('window.fixture.commandPalette()');
  await until(`!!document.querySelector('.l-palette__input') && !window.fixture.native.visible`, 'native Ctrl+K opens shell command palette');
  await fill('.l-palette__input', 'ChatGPT');
  assert.equal(await ev(`[...document.querySelectorAll('.l-palette__label')].filter(e => e.textContent.trim() === 'Trình duyệt AI').length`), 1, 'ChatGPT remains searchable alongside other matching AI modules');
  await ev(`[...document.querySelectorAll('.l-palette__option')].find(e => e.textContent.startsWith('Trình duyệt AI')).click()`);
  await until(`document.body.dataset.navigated === 'ai-browser' && window.fixture.native.visible`, 'search by ChatGPT navigates to the AI browser and restores the native view');
  // Escape in the very moment the palette appears: the observer runs right after it is
  // put on the page, before the browser has drawn it.
  await ev(`new MutationObserver((_, seen) => {
    const field = document.querySelector('.l-palette__input');
    if (!field) return;
    seen.disconnect();
    field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  }).observe(document.body, { childList: true, subtree: true })`);
  await ev('window.fixture.commandPalette()');
  await until(`!document.querySelector('.l-palette') && window.fixture.native.visible`, 'Escape closes the palette in the moment it appears');

  await ev('window.fixture.commandPalette()');
  // Escape goes to whatever has the focus, so the palette must have taken it first.
  await until(`!!document.activeElement?.closest('.l-palette__input') && !window.fixture.native.visible`, 'reopen command palette');
  await press('Escape', 27);
  await until('window.fixture.native.visible', 'closing command palette restores warm ChatGPT');
  assert.equal(await ev(`${nativeSession(workId)}.draft`), 'Bản nháp công việc được giữ nguyên');
  result.nativeCommandPalette = true;

  await click('.ai-browser-release');
  await until(`!!${confirm} && !window.fixture.native.visible`, 'release confirmation hides surface');
  const closeCount = await commandCount('ai_browser_embedded_close');
  await clickText('Thôi', confirm);
  await until('window.fixture.native.visible', 'release cancellation restores surface');
  assert.equal(await commandCount('ai_browser_embedded_close'), closeCount, 'cancel must preserve the page');
  await selectProfile('Cá nhân');
  await until(`window.fixture.native.activeProfile === ${JSON.stringify(personalId)}`, 'select personal to release');
  await click('.ai-browser-release');
  await until(`!!${confirm}`, 'release personal confirmation');
  await ev(`window.fixture.failNext('ai_browser_embedded_close', 'AI_BROWSER_EMBEDDED_NATIVE')`);
  await clickText('Giải phóng', confirm);
  await until(`!!${confirm} && !!document.querySelector('.ai-browser-confirm [role="alert"]')`, 'failed close keeps confirmation open with error');
  assert.ok(await ev(nativeSession(personalId)), 'failed release must not claim session was closed');
  await clickText('Giải phóng', confirm);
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
  await until(`!!${confirm} && !window.fixture.native.visible`, 'external link requires confirmation');
  assert.equal(await commandCount('ai_browser_embedded_open_external'), 0);
  assert.equal(await ev(`document.querySelector('.ai-browser-external-origin')?.textContent`), 'https://example.com');
  await clickText('Thôi', confirm);
  await until('window.fixture.native.visible', 'cancel external restores native surface');
  assert.equal(await commandCount('ai_browser_embedded_discard_external'), 1);
  await ev('window.fixture.externalLink()');
  await until(`!!${confirm}`, 'second external confirmation');
  await clickText('Mở trong trình duyệt');
  await until(`window.fixture.native.visible && !document.querySelector('.ai-browser-confirm')`, 'external approval completed');
  assert.equal(await commandCount('ai_browser_embedded_open_external'), 1);
  result.externalOriginConfirmation = true;

  await ev('window.fixture.setBrowsers([])');
  await click('.ai-browser-refresh');
  await until(`document.querySelector('.ai-browser-open').disabled && !!document.querySelector('.ai-browser-fallback-note')`, 'missing fallback browser is explained');
  assert.equal(await ev(`document.querySelector('.ai-browser-add').disabled`), false, 'embedded profiles do not require Chrome or Edge executable');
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

  // Real account-card UI, fixture profiles only. Re-linking uses stored profile
  // IDs; there is no OAuth/cookie conversion or automatic email matching.
  const linkKey = 'dnminh.chatgpt-profile-for-codex.fixture-codex-account';
  const linkButton = '.fixture-codex-links button[aria-label="Mở ChatGPT của tài khoản này"]';
  const chooseLink = async (name) => {
    await click('.ai-browser-editor [role="combobox"]');
    await clickExpression(`[...document.querySelectorAll('[role="option"]')].find((option) => option.textContent.includes(${JSON.stringify(name)}))`);
  };
  const profileCountBeforeLink = await ev('window.fixture.profiles.length');
  await ev('window.fixture.setLinkPageVisible(true)');
  await until(`!!document.querySelector('.fixture-codex-links') && !window.fixture.native.visible`, 'Codex link card mounted');
  await click(linkButton);
  await until(`!!${editor}`, 'first link chooser');
  await chooseLink('Cá nhân');
  await clickText('Mở ChatGPT của tài khoản này', editor);
  await profileReady('Cá nhân');
  assert.equal(await ev(`localStorage.getItem(${JSON.stringify(linkKey)})`), personalId);
  assert.equal(await ev('window.fixture.profiles.length'), profileCountBeforeLink, 'linking an existing profile must not create a duplicate');
  await ev('window.fixture.setLinkPageVisible(true)');
  await until(`!!document.querySelector('.fixture-codex-links')`, 'Codex card remounted');
  await click(linkButton);
  await profileReady('Cá nhân');
  assert.equal(await ev(`!!${editor}`), false, 'saved link opens directly');
  assert.equal(Object.hasOwn((await lastActivation()).args, 'url'), false, 'linked warm profile preserves its current page');
  result.codexLinkedProfileReuse = true;

  await ev(`localStorage.removeItem(${JSON.stringify(linkKey)}); window.fixture.setLinkPageVisible(true)`);
  await until(`!!document.querySelector('.fixture-codex-links')`, 'Codex card ready for a new profile');
  await click(linkButton);
  await until(`!!${editor}`, 'new link chooser');
  await chooseLink('Tạo hồ sơ ChatGPT mới');
  await ev(`window.fixtureOriginalStorageWrite = Storage.prototype.setItem; Storage.prototype.setItem = function(key, value) { if (key === ${JSON.stringify(linkKey)}) throw new DOMException('Fixture storage full', 'QuotaExceededError'); return window.fixtureOriginalStorageWrite.call(this, key, value); };`);
  await clickText('Mở ChatGPT của tài khoản này', editor);
  await until(`!!document.querySelector('.ai-browser-editor [role="alert"]')`, 'link write failure explained');
  const createdLinkProfile = await ev('window.fixture.profiles.find((profile) => profile.name === "codex-fixture@example.invalid").id');
  assert.match(await ev(`document.querySelector('.ai-browser-editor [role="combobox"]').textContent`), /codex-fixture@example\.invalid/, 'retry must keep the profile already created');
  assert.equal(await ev('window.fixture.profiles.length'), profileCountBeforeLink + 1);
  await ev(`Storage.prototype.setItem = window.fixtureOriginalStorageWrite; delete window.fixtureOriginalStorageWrite;`);
  await clickText('Mở ChatGPT của tài khoản này', editor);
  await profileReady('codex-fixture@example.invalid');
  assert.equal(await ev(`localStorage.getItem(${JSON.stringify(linkKey)})`), createdLinkProfile);
  assert.equal(await ev('window.fixture.profiles.length'), profileCountBeforeLink + 1, 'saving again must not create another profile');
  result.codexLinkStorageRetryNoDuplicates = true;

  await ev('window.showTurnProgress()');
  await until("document.querySelector('.dn-progress ol')?.textContent.includes('main.rs')", 'live activity');
  await ev("window.turnFeed.event('TK3',{type:'commentary',text:'Đã kiểm tra kết nối.'})");
  await until("document.querySelector('.dn-progress ol')?.textContent.includes('Đã kiểm tra kết nối.')", 'worker commentary');
  if (process.env.AI_BROWSER_TEST_REPORT) {
    const shot = await send('Page.captureScreenshot', {format:'png'});
    fs.writeFileSync(path.join(path.dirname(process.env.AI_BROWSER_TEST_REPORT),'turn-progress.png'),Buffer.from(shot.data,'base64'));
  }
  // A running turn shows its steps: the plan as a checklist, the edit as a diff on request, the command with what it prints.
  await ev('window.fillTurn()');
  await until("document.querySelector('.dn-progress .dn-plan li[data-status=doing]')?.textContent==='Chạy kiểm thử'", 'the plan as a checklist');
  assert.equal(await ev("document.querySelectorAll('.dn-progress .dn-line').length"), 0, 'a diff opens on request');
  await ev("document.querySelector('.dn-progress li[data-tool=edit] .dn-peek').click()");
  await until("document.querySelectorAll('.dn-progress .dn-line.add').length===2 && document.querySelectorAll('.dn-progress .dn-line.remove').length===1", 'the edit as a coloured diff');
  assert.equal(await ev("document.querySelector('.dn-progress li[data-tool=edit] .dn-stat')?.textContent"), '+2−1');
  await until("document.querySelector('.dn-progress li[data-running] .dn-out pre')?.textContent.includes('chao.test.ts (2 tests)')", 'output of a command that is still running');
  await ev("document.querySelector('.dn-progress li[data-kind=think] button').click()");
  await until("document.querySelector('.dn-progress li[data-kind=think]')?.textContent.includes('Cần sửa hàm')", 'the reasoning is there to read');
  // Passing states are shown as what is going on now and leave no entry behind.
  assert.equal(await ev("Array.from(document.querySelectorAll('.dn-progress ol>li')).some(li=>li.textContent.includes('Đang suy nghĩ'))"), false);
  // What was read is listed; its contents open on request.
  assert.equal(await ev("!!document.querySelector('.dn-progress li[data-tool=read] .dn-out')"), false);
  await ev("document.querySelector('.dn-progress li[data-tool=read] .dn-peek').click()");
  await until("document.querySelector('.dn-progress li[data-tool=read] .dn-out pre')?.textContent==='$ cat src/main.rs'", 'open what was read');
  if (process.env.AI_BROWSER_TEST_REPORT) {
    const shot = await send('Page.captureScreenshot', {format:'png'});
    fs.writeFileSync(path.join(path.dirname(process.env.AI_BROWSER_TEST_REPORT),'turn-transcript.png'),Buffer.from(shot.data,'base64'));
  }
  // Each session keeps a group of its own: one step of TK2, then the reasoning, the edit and the command of the lead.
  assert.deepEqual(await ev("Array.from(document.querySelectorAll('.dn-steps'),list=>list.children.length)"), [1, 3]);
  await ev("window.turnFeed.finish('finished')");
  // Once it is over the work folds into one line, and a click brings every step back.
  await until("!!document.querySelector('.dn-progress[data-state=finished][data-view=folded]') && !document.querySelector('.dn-progress ol')", 'the turn ends');
  assert.match(await ev("document.querySelector('.dn-progress .dn-turn').textContent"), /^Đã làm 3 bước trong /);
  await ev("document.querySelector('.dn-progress .dn-turn').click()");
  await until("document.querySelectorAll('.dn-steps>li').length===4 && !document.querySelector('.dn-progress li[data-running]')", 'bring the steps back');
  assert.equal(await ev("document.querySelectorAll('.dn-sum')[1].textContent"), 'Đã sửa chao.ts, thêm 2 dòng, bỏ 1 dòng, chạy 1 lệnh');
  result.turnProgress = true;
  await ev("window.showChat()");
  await until("document.querySelectorAll('.dn-table tbody tr').length===1", 'partial table');
  await ev("window.streamMore()");
  await until("document.querySelectorAll('.dn-table tbody tr').length===3", 'streamed table complete');
  await ev("document.querySelector('.dn-table button').click()");
  await until("typeof window.spreadsheetText==='string'", 'copy table');
  assert.equal(await ev("window.spreadsheetText"),'Tính năng\t1.7\t1.8\r\nBảng Markdown\t—\tCó\r\nDán ảnh bằng Ctrl+V\t—\tCó\r\nXem trước ảnh\t—\tCó');
  assert.equal(await ev(`(()=>{
    const clipboardData=new DataTransfer();
    clipboardData.setData('text/plain','bản nháp');
    return document.querySelector('.dn-sample textarea').dispatchEvent(new ClipboardEvent('paste',{clipboardData,bubbles:true,cancelable:true}));
  })()`),true,'preserve normal text paste');
  await ev(`(async()=>{
    const canvas=document.createElement('canvas');
    canvas.width=156;canvas.height=120;
    const ctx=canvas.getContext('2d');
    ctx.fillStyle='#f7f8fe';ctx.fillRect(0,0,156,120);
    [45,90,62,72,38,78].forEach((h,i)=>{ctx.fillStyle=i%2?'#886eda':'#a49cf2';ctx.fillRect(8+i*24,108-h,16,h)});
    const blob=await new Promise(resolve=>canvas.toBlob(resolve));
    const clipboardData=new DataTransfer();
    for(const name of ['one.png','two.png'])clipboardData.items.add(new File([blob],name,{type:'image/png'}));
    const input=document.querySelector('.dn-sample textarea');
    input.value='Xem giúp mình biểu đồ này.';
    input.dispatchEvent(new ClipboardEvent('paste',{clipboardData,bubbles:true,cancelable:true}));
  })()`);
  await until("document.querySelectorAll('.dn-thumb img').length===2",'two images pasted');
  await ev("document.querySelector('.dn-thumb').click()");
  await until("!!document.querySelector('.dn-preview[open] img')",'image dialog');
  await ev("document.querySelector('.dn-preview img').click()");
  await until("!!document.querySelector('.dn-preview img.zoom')",'zoom');
  await ev("document.querySelector('.dn-preview header button:last-child').click()");
  await until("!document.querySelector('.dn-preview')",'dismiss image');
  await ev("document.querySelector('.dn-remove').click()");
  await until("document.querySelectorAll('.dn-thumb').length===1",'remove just one image');
  await ev("window.simulateDrop()");
  await until("document.querySelector('.dn-attachments')?.textContent.includes('tong-hop.pdf')",'native drop');
  assert.equal(await ev("document.querySelector('.dn-sample textarea').value"),'Xem giúp mình biểu đồ này.');
  if(process.env.AI_BROWSER_TEST_REPORT){
    const shot=await send('Page.captureScreenshot',{format:'png'});
    fs.writeFileSync(path.join(path.dirname(process.env.AI_BROWSER_TEST_REPORT),'chat-1.8.png'),Buffer.from(shot.data,'base64'));
  }
  await ev("window.unsafeMessage()");
  await until("!!document.querySelector('.dn-rich .dh-snippet')",'code block');
  assert.equal(await ev("document.querySelectorAll('.dn-rich a').length"),1);
  assert.equal(await ev("document.querySelectorAll('.dn-rich img,.dn-rich script').length"),0);
  assert.equal(await ev("document.querySelectorAll('.dn-rich ol li').length"),2);
  result.chatMarkdownAndImages=true;
  await ev('window.showControl()');
  await until("window.boardReady() && !!document.querySelector('.dh .dh-grid')", 'open Agent Hub');
  await ev("window.dispatchEvent(new KeyboardEvent('keydown',{ctrlKey:true,key:'k',cancelable:true}))");
  await until("!!document.querySelector('.l-palette__input')", 'retain global search shortcut');
  await press('Escape', 27);
  await until("!document.querySelector('.l-palette')", 'close the search');
  await ev("window.dispatchEvent(new KeyboardEvent('keydown',{ctrlKey:true,shiftKey:true,key:'k',cancelable:true}))");
  await until("document.querySelectorAll('#jump-list button').length===2", 'find two loaded Codex profiles');
  await ev("document.querySelector('#jump-list button').click()");
  const hubClick=async(label)=>{
    const expression="Array.from(document.querySelectorAll('button')).find(b=>b.textContent.trim()==="+JSON.stringify(label)+"&&!b.disabled)";
    await until("!!("+expression+")",label);
    await ev(expression+".click()");
  };
  await ev("window.fixtureHub.openPanel('controls')");
  await until("document.querySelector('.wk-dispatch')?.textContent.includes('23%')",'resource telemetry');
  const capturePanel=async file=>{
    if(!process.env.AI_BROWSER_TEST_REPORT)return;
    const shot=await send('Page.captureScreenshot',{format:'png'});
    fs.writeFileSync(path.join(path.dirname(process.env.AI_BROWSER_TEST_REPORT),file),Buffer.from(shot.data,'base64'));
  };
  await capturePanel('control-2.0.png');
  // The only access lock left is the one that refuses full access. Nothing makes a session read-only.
  const lock="document.querySelector('.wk-dispatch [role=switch][aria-label=\"Không cho dùng toàn quyền\"]')";
  await until('!!'+lock,'the lock the user can turn on');
  assert.equal(await ev("/Chỉ (cho )?đọc/.test(document.querySelector('.wk-dispatch').textContent)"),false,'no read-only level or lock is offered to the user');
  await ev(lock+'.click()');
  await until('window.boardReady() && '+lock+"?.getAttribute('aria-checked')==='true'",'policy save');
  await capturePanel('policy-2.0.png');
  await hubClick('Xong');
  await until("!document.querySelector('.wk-dispatch')",'close the panel');
  await ev("window.fixtureHub.changeView('shop')");
  /** Opens a list by its label and takes the first choice that has these words. */
  const chooseHubOption=async(label,words)=>{
    const field="document.querySelector('[role=combobox][aria-label="+JSON.stringify(label)+"]:not(:disabled)')";
    await until('!!'+field,'list '+label);
    await ev(field+'.click()');
    const option="Array.from(document.querySelectorAll('[role=option]')).find(o=>o.textContent.includes("+JSON.stringify(words)+"))";
    await until('!!('+option+')','choice '+words);
    await ev(option+'.click()');
    await until("!document.querySelector('[role=option]')",'close list '+label);
  };
  await hubClick('Đọc quyền và danh mục');
  await chooseHubOption('Loại tra cứu','Tồn kho');
  await hubClick('Tra cứu');
  await until("document.querySelector('.wk-rows')?.textContent.includes('9000')",'MCP read receipt');
  await hubClick('Tìm báo cáo kế toán');
  await chooseHubOption('Loại tra cứu','Báo cáo minh họa');
  await hubClick('Tra cứu');
  await until("document.querySelector('.wk-rows')?.textContent.includes('75000')",'accounting report receipt');
  await hubClick('Chép bảng');
  await until("window.spreadsheetText==='doanhThu\\r\\n75000'",'accounting clipboard content');
  await ev("document.querySelector('.wk-rows').scrollIntoView({block:'end'})");
  await capturePanel('business-2.0.png');
  await hubClick('Về tra cứu');
  assert.equal(await ev('window.verifyRuntime()'),true,'scheduler and connection recovery');
  assert.equal(await ev('window.verifyPause()'),true,'a global pause preserves the receipt and skips the completed occurrence');
  result.schedulePause=true;
  // The AI answers through a scripted provider: delegation to another account,
  // approvals, finding and opening a project, and hand-over on quota.
  await ev('void (window.fixturePause = name => new Promise(resume => { window.fixturePaused = {name, resume}; }))');
  const autonomy = ev('window.verifyAutonomy()');
  autonomy.catch(() => {});
  for (const name of ['access', 'question', 'quota']) {
    await Promise.race([until('window.fixturePaused?.name === ' + JSON.stringify(name), 'pause at ' + name), autonomy.then(() => { throw new Error('The ' + name + ' step was skipped'); })]);
    await capturePanel(name + '-2.0.png');
    await ev('void window.fixturePaused.resume()');
  }
  assert.equal(await autonomy,true,'the AI directs the Workspace and work continues across accounts');
  await until("document.querySelectorAll('.dh-msg.note').length>=1 && !document.querySelector('.dh-approval')", 'conversation shows what the Workspace did');
  await capturePanel('autonomy-2.0.png');
  result.autonomousWorkspace=true;
  // What a terminal session does itself: a message added mid-turn, /compact and /new.
  const commands = ev('window.verifyCommands()');
  commands.catch(() => {});
  for (const name of ['steer', 'send']) {
    await Promise.race([until('window.fixturePaused?.name === ' + JSON.stringify(name), 'pause at ' + name), commands.then(() => { throw new Error('The ' + name + ' step was skipped'); })]);
    await capturePanel(name + '-2.0.png');
    await ev('void window.fixturePaused.resume()');
  }
  assert.equal(await commands,true,'messages join the running turn, and /compact and /new work as in the CLI');
  result.terminalCommands=true;
  // The message box as the CLIs have it: "/" commands, "@" files, earlier messages, saved conversations.
  const composer = ev('window.verifyComposer()');
  composer.catch(() => {});
  for (const name of ['slash', 'files', 'resume']) {
    try {
      await Promise.race([until('window.fixturePaused?.name === ' + JSON.stringify(name), 'pause at ' + name), composer.then(() => { throw new Error('The ' + name + ' step was skipped'); })]);
    } catch (error) {
      // The check in the page knows which step it stopped at: report that rather than the missed pause.
      await Promise.race([composer, wait(8000)]);
      throw error;
    }
    await capturePanel('composer-' + name + '-2.0.png');
    await ev('void window.fixturePaused.resume()');
  }
  assert.equal(await composer,true,'commands, file mentions, recall, export, rewind and resume work from the message box');
  result.composer=true;
  assert.equal(await ev('window.verifySnapshot()'),true,'board backup round trip');
  result.agentHubV2=true;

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
