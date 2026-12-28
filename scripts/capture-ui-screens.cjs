#!/usr/bin/env node
// Opens the built interface (dist/) in an installed Chromium browser with sample data and
// saves one picture per screen and theme, for the owner to approve before anything is merged.
// No real account, project or network is touched. Usage: node scripts/capture-ui-screens.cjs <folder>
const fs = require('node:fs');
const http = require('node:http');
const net = require('node:net');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');

const root = path.resolve(__dirname, '..');
const dist = path.join(root, 'dist');
const out = path.resolve(process.argv[2] || path.join(root, 'test-results/ui-screens'));
const mock = fs.readFileSync(path.join(root, 'tests/ui-screens/mock.js'), 'utf8');
// UI_SCREENS_PART=2/4 takes the second quarter of the list, so that several machines can share it.
const [part, parts] = (process.env.UI_SCREENS_PART || '1/1').split('/').map(Number);
// UI_SCREENS_ONLY="^28" takes the screens whose name matches.
const only = new RegExp(process.env.UI_SCREENS_ONLY || '');
const screens = require('../tests/ui-screens/screens.cjs').screens.filter((screen, index) => only.test(screen.name) && index % parts === part - 1);
const size = { width: 1360, height: 860 };
const browserPath = [process.env.UI_SCREENS_BROWSER,
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', 'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe', '/usr/bin/google-chrome', '/usr/bin/chromium',
].filter(Boolean).find((file) => fs.existsSync(file));
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const freePort = () => new Promise((resolve, reject) => {
  const server = net.createServer().on('error', reject);
  server.listen(0, '127.0.0.1', () => { const { port } = server.address(); server.close(() => resolve(port)); });
});
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.woff2': 'font/woff2', '.json': 'application/json' };

/** Text whose contrast with what is really behind it is too low, once per kind of element. */
const lowContrast = `(() => {
  const read = (value) => { const m = value.match(/[\\d.]+/g); if (!m) return null; let c = m.map(Number);
    if (value.startsWith('color(srgb')) c = [c[0] * 255, c[1] * 255, c[2] * 255, c[3] ?? 1]; return [c[0], c[1], c[2], c[3] ?? 1]; };
  const over = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
  const light = (c) => { const [r, g, b] = c.map((v) => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; }); return .2126 * r + .7152 * g + .0722 * b; };
  const page = document.documentElement.dataset.theme === 'light' ? [236, 236, 242, 1] : [27, 29, 35, 1];
  const behind = (el) => { const layers = []; for (let e = el; e; e = e.parentElement) { const s = getComputedStyle(e);
      if (/gradient|url/.test(s.backgroundImage) && e !== document.body && e.id !== 'root') { const stop = s.backgroundImage.match(/rgba?\\([^)]*\\)|color\\(srgb[^)]*\\)/); if (stop) layers.push(read(stop[0])); }
      const c = read(s.backgroundColor); if (c && c[3] > 0) { layers.push(c); if (c[3] === 1) break; } }
    let base = layers.length && layers.at(-1)[3] === 1 ? layers.pop() : page; while (layers.length) base = over(layers.pop(), base); return base; };
  const found = new Map();
  for (const el of document.querySelectorAll('body *')) {
    if (![...el.childNodes].some((n) => n.nodeType === 3 && n.data.trim()) || el.closest('[disabled],[aria-disabled=true],svg,script,style')) continue;
    const box = el.getBoundingClientRect(), s = getComputedStyle(el);
    if (!box.width || !box.height || box.bottom < 0 || box.top > innerHeight || s.visibility !== 'visible' || !el.checkVisibility?.({ opacityProperty: true })) continue;
    if (s.webkitTextFillColor === 'rgba(0, 0, 0, 0)') continue;
    const bg = behind(el), fg = over(read(s.color), bg), a = light(fg), b = light(bg), ratio = (Math.max(a, b) + .05) / (Math.min(a, b) + .05);
    const large = parseFloat(s.fontSize) >= 24 || (parseFloat(s.fontSize) >= 18.66 && Number(s.fontWeight) >= 700);
    if (ratio >= (large ? 3 : 4.5)) continue;
    const key = el.tagName.toLowerCase() + '.' + [...el.classList].join('.') + ' < ' + [...(el.parentElement?.classList || [])].join('.');
    if (!found.has(key)) found.set(key, { ratio: Math.round(ratio * 100) / 100, text: el.textContent.trim().slice(0, 40), color: s.color, behind: bg.slice(0, 3).map(Math.round).join(','), size: s.fontSize });
  }
  return [...found].map(([element, data]) => ({ element, ...data }));
})()`;
// Whether the page, the frame around it, or a conversation can be pushed sideways.
const slides = `document.documentElement.scrollWidth > innerWidth || (() => { const frame = document.querySelector('.app-container'); if (!frame) return false;
  frame.scrollLeft = 99; const moved = frame.scrollLeft > 0; frame.scrollLeft = 0; return moved; })()
  || [...document.querySelectorAll('.dh-chat')].some((el) => el.getClientRects().length && el.scrollWidth > el.clientWidth)`;
const smallText = `[...new Set([...document.querySelectorAll('body *')].filter((el) => [...el.childNodes].some((n) => n.nodeType === 3 && n.data.trim()) && el.getClientRects().length && parseFloat(getComputedStyle(el).fontSize) < 12).map((el) => el.tagName.toLowerCase() + '.' + [...el.classList].join('.') + ' ' + getComputedStyle(el).fontSize))].slice(0, 40)`;

async function main() {
  if (!browserPath) throw new Error('Set UI_SCREENS_BROWSER to an installed Edge or Chrome.');
  fs.mkdirSync(out, { recursive: true });
  const server = http.createServer((request, response) => {
    const name = decodeURIComponent(new URL(request.url, 'http://x').pathname);
    // An empty page of the same origin, where the sample board is stored before the app opens it.
    if (name === '/sample') { response.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html><title>sample</title>'); return; }
    const file = path.join(dist, name === '/' ? 'index.html' : name);
    if (!file.startsWith(dist) || !fs.existsSync(file)) { response.writeHead(404).end(); return; }
    response.writeHead(200, { 'content-type': types[path.extname(file)] || 'application/octet-stream' });
    fs.createReadStream(file).pipe(response);
  });
  const site = await freePort();
  await new Promise((resolve) => server.listen(site, '127.0.0.1', resolve));

  const report = [];
  /** Each screen gets a tab of its own, so one that hangs costs only its own time. */
  const photograph = async (port, { name, page, steps = [] }, entries) => {
    const target = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' })).json();
    const socket = new WebSocket(target.webSocketDebuggerUrl);
    let stacks = async () => [];
    try {
      await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
      const pending = new Map();
      const exceptions = [];
      let id = 0;
      let paused;
      const scripts = [];
      socket.onmessage = ({ data }) => {
        const message = JSON.parse(data);
        if (message.method === 'Runtime.exceptionThrown') exceptions.push(String(message.params.exceptionDetails.exception?.description || message.params.exceptionDetails.text).slice(0, 400));
        if (message.method === 'Debugger.scriptParsed') scripts.push(message.params);
        if (message.method === 'Debugger.paused') paused?.(message.params);
        const waiting = pending.get(message.id);
        if (waiting) { pending.delete(message.id); message.error ? waiting.reject(new Error(message.error.message)) : waiting.resolve(message.result); }
      };
      const send = (method, params = {}) => new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error(method + ' took too long')), 12000);
        pending.set(++id, { resolve: (value) => { clearTimeout(timer); resolve(value); }, reject: (error) => { clearTimeout(timer); reject(error); } });
        socket.send(JSON.stringify({ id, method, params }));
      });
      const run = async (expression) => {
        const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
        if (exceptionDetails) throw new Error(exceptionDetails.exception?.description || exceptionDetails.text);
        return result.value;
      };
      const working = async () => (await send('Performance.getMetrics')).metrics.find((metric) => metric.name === 'TaskDuration').value;
      // For a page that never comes to rest: the functions it is busy in, taken three times.
      stacks = async () => {
        const found = [];
        for (let n = 0; n < 3; n++) {
          const frames = new Promise((resolve) => { paused = resolve; });
          send('Debugger.pause').catch(() => {});
          const taken = await Promise.race([frames, wait(3000)]);
          if (!taken) break;
          found.push(taken.callFrames.slice(0, 25).map((frame) => `${frame.functionName || '(anonymous)'} ${frame.url.split('/').pop()}:${frame.location.lineNumber + 1}`));
          send('Debugger.resume').catch(() => {});
          await wait(150);
        }
        return found;
      };
      // Who asks React to draw again: the callers of its state setters, for the first few requests.
      const askers = async () => {
        for (const script of scripts.filter(({ url }) => url.includes('react-vendor'))) {
          const lines = (await send('Debugger.getScriptSource', { scriptId: script.scriptId })).scriptSource.split('\n');
          for (const [index, line] of lines.entries()) if (/^\s*function (dispatchSetState|dispatchReducerAction|forceStoreRerender)\(/.test(line)) {
            await send('Debugger.setBreakpoint', { location: { scriptId: script.scriptId, lineNumber: index + 1 } });
          }
        }
        const seen = new Map();
        for (let n = 0; n < 40; n++) {
          const taken = await Promise.race([new Promise((resolve) => { paused = resolve; }), wait(1500)]);
          if (!taken) break;
          const frames = [taken, taken.asyncStackTrace, taken.asyncStackTrace?.parent].flatMap((stack) => stack?.callFrames || [])
            .map((frame) => `${frame.functionName || '(anonymous)'} ${(frame.url || '').split('/').pop().split('-')[0]}:${(frame.location?.lineNumber ?? frame.lineNumber) + 1}`)
            .filter((frame) => !/ react:/.test(frame)).slice(0, 7).join(' < ');
          seen.set(frames, (seen.get(frames) || 0) + 1);
          send('Debugger.resume').catch(() => {});
        }
        return [...seen].sort((a, b) => b[1] - a[1]).map(([frames, times]) => `${times}x ${frames}`);
      };
      await send('Page.enable'); await send('Runtime.enable'); await send('Debugger.enable'); await send('Debugger.setAsyncCallStackDepth', { maxDepth: 4 }); await send('Performance.enable');
      await send('Page.addScriptToEvaluateOnNewDocument', { source: mock });
      await send('Emulation.setDeviceMetricsOverride', { ...size, deviceScaleFactor: 1, mobile: false });
      await send('Page.navigate', { url: `http://127.0.0.1:${site}/sample` });
      for (let n = 0; n < 40 && !(await run(`location.pathname === '/sample' && !!window.uiScreens`)); n++) await wait(50);
      await run('uiScreens.saveBoard()');
      await send('Page.navigate', { url: `http://127.0.0.1:${site}/?theme=dark&page=${page}` });
      for (let n = 0; n < 60 && !(await run(`!!document.querySelector('.main-wrapper') && !document.querySelector('.loading-state') && !document.getElementById('app-boot-splash')`)); n++) await wait(100);
      await wait(900);
      for (const step of steps) {
        if (step.write) {
          await run(`(() => { const box = document.querySelector('.dh-composer textarea');
            Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(box, ${JSON.stringify(step.write)}); box.dispatchEvent(new Event('input', { bubbles: true })); })()`);
          await wait(200);
          continue;
        }
        // One of several alike, such as a session in the list: { in: '.ws-session', named: 'Its title' }.
        if (step.in) {
          const found = await run(`(() => { const hit = [...document.querySelectorAll(${JSON.stringify(step.in)})].find((e) => e.textContent.includes(${JSON.stringify(step.named)})); hit?.click(); return !!hit; })()`);
          if (!found) for (const entry of entries) entry.missing.push(step.named);
          await wait(450);
          continue;
        }
        // A step is a CSS selector, or the visible name of a button. "a|b" takes the first that exists.
        const clicked = await run(`(() => { for (const want of ${JSON.stringify(step.split('|'))}) {
          const all = [...document.querySelectorAll('button,[role=tab],[role=button],a,summary')].filter((e) => e.getClientRects().length);
          const hit = /^[.#\\[]/.test(want) ? [...document.querySelectorAll(want)].find((e) => e.getClientRects().length)
            : all.find((e) => e.textContent.trim() === want || e.getAttribute('aria-label') === want || e.title === want) || all.find((e) => e.textContent.trim().startsWith(want));
          if (hit) { hit.click(); return true; } } return false; })()`);
        if (!clicked) for (const entry of entries) entry.missing.push(step);
        await wait(450);
      }
      // The palette is only CSS, so the second theme needs no second load.
      for (const entry of entries) {
        await run(`document.documentElement.setAttribute('data-theme', '${entry.theme}')`);
        await wait(350);
        const file = `${name}-${entry.theme}.png`;
        const picture = await send('Page.captureScreenshot', { format: 'png' });
        fs.writeFileSync(path.join(out, file), Buffer.from(picture.data, 'base64'));
        Object.assign(entry, {
          file, contrast: await run(lowContrast), small: await run(smallText), overflow: await run(slides),
          ...(await run('({ unknown: uiScreens.unknown, errors: uiScreens.errors.slice(0, 8) })')), exceptions: exceptions.slice(0, 5),
        });
      }
      // A page that is open and untouched should rest. One that keeps working drains the computer.
      const calls = await run('({ ...uiScreens.calls })');
      const before = await working();
      await wait(1000);
      const busy = Math.round((await working() - before) * 100);
      for (const entry of entries) entry.busy = busy;
      if (busy > 30) {
        const later = await run('({ ...uiScreens.calls })');
        console.log(`${name} BUSY ${busy}%, commands in that second: ${Object.keys(later).filter((key) => later[key] !== calls[key]).map((key) => `${key} ${later[key] - (calls[key] || 0)}`).join(', ') || 'none'}`);
        for (const line of await askers()) console.log(`${name} BUSY asks: ${line}`);
      }
    } catch (error) {
      for (const stack of await stacks().catch(() => [])) console.log(`${name} BUSY ${stack.join(' < ')}`);
      throw error;
    } finally {
      socket.close();
      await fetch(`http://127.0.0.1:${port}/json/close/${target.id}`).catch(() => {});
    }
  };

  /** Two browsers share the list. */
  const capture = async (half) => {
    const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'ui-screens-'));
    const open = async () => {
      const port = await freePort();
      const browser = spawn(browserPath, ['--headless=new', '--no-first-run', '--no-default-browser-check', '--disable-gpu',
        ...(process.platform === 'linux' ? ['--no-sandbox'] : []), `--window-size=${size.width},${size.height}`,
        `--remote-debugging-port=${port}`, `--user-data-dir=${path.join(profile, String(port))}`, 'about:blank'], { stdio: 'ignore', windowsHide: true });
      for (let n = 0; n < 200; n++) {
        try { await fetch(`http://127.0.0.1:${port}/json/version`); break; } catch { await wait(150); }
      }
      return { browser, port };
    };
    let { browser, port } = await open();
    try {
      for (const screen of screens.filter((_, index) => index % 2 === half)) {
        const entries = ['dark', 'light'].map((theme) => ({ name: screen.name, theme, missing: [] }));
        report.push(...entries);
        const started = Date.now();
        const limit = wait(35000).then(() => { throw new Error('This screen took too long'); });
        try { await Promise.race([photograph(port, screen, entries), limit]); } catch (error) {
          for (const entry of entries) if (!entry.file) entry.failed = String(error.message || error);
          // A stuck page keeps a processor to itself, so the rest of the list gets a new browser.
          browser.kill();
          ({ browser, port } = await open());
        }
        console.log(`${screen.name} ${Date.now() - started} ms${entries.some((entry) => entry.failed) ? ' FAILED ' + entries.find((entry) => entry.failed).failed : ''}`);
      }
    } finally {
      browser.kill();
      await wait(500);
      try { fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch { /* a temporary folder of this run */ }
    }
  };
  const results = await Promise.allSettled([0, 1].map(capture));
  server.close();
  report.sort((a, b) => a.name.localeCompare(b.name) || a.theme.localeCompare(b.theme));
  fs.writeFileSync(path.join(out, `report-${part}.json`), JSON.stringify(report, null, 1));
  for (const entry of report) console.log(`${entry.name} ${entry.theme}: ${entry.file ? 'ok' : 'FAILED'}, low contrast ${entry.contrast?.length ?? '?'}, errors ${(entry.errors?.length || 0) + (entry.exceptions?.length || 0)}${entry.missing.length ? ', missing ' + entry.missing.join(' / ') : ''}`);
  const failed = results.find((result) => result.status === 'rejected');
  if (failed) throw failed.reason;
}
main().then(() => process.exit(0), (error) => { console.error(error); process.exit(1); });
