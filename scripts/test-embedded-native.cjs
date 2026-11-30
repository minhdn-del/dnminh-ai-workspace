#!/usr/bin/env node
// Real Windows native smoke. The HTTP fixture and profiles are disposable; no
// account, ChatGPT request, browser credentials or remote debugging is involved.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');
const root = path.resolve(__dirname, '..');
const binary = process.env.DNMINH_NATIVE_TEST_EXECUTABLE || path.join(root, 'tests/ai-browser-native/target/debug/dnminh-embedded-native-smoke.exe');
const reportPath = process.env.DNMINH_NATIVE_TEST_REPORT || path.join(root, 'test-results/embedded-native-smoke.json');
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'dnminh-native-fixture-'));
const html = '<!doctype html><meta charset="utf-8"><title>Disposable native fixture</title><style>body{background:#f7f4ee;font-family:system-ui}textarea{width:90%;height:100px}</style><h1>Native fixture — no accounts</h1><textarea id="draft"></textarea><script>window.fixtureBootId = String(Date.now()) + String(Math.random());</script>';
const server = http.createServer((req, res) => {
  assert.equal(req.socket.remoteAddress, '127.0.0.1');
  res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' });
  res.end(html);
});

function runPhase(phase, url) {
  const args = phase === 'dispatcher' ? ['--dispatcher-regression']
    : ['--fixture-url', url, '--profile-root', temp, '--phase', phase];
  return new Promise((resolve, reject) => {
    const child = spawn(binary, args, {
      cwd: root, stdio: ['ignore', 'pipe', 'pipe'], windowsHide: false,
    });
    let stdout = '', stderr = '';
    const timeout = setTimeout(() => { child.kill(); reject(new Error(`Native ${phase} timed out`)); }, 120000);
    child.stdout.on('data', data => { stdout = (stdout + data).slice(-65536); });
    child.stderr.on('data', data => { stderr = (stderr + data).slice(-16384); });
    child.on('error', error => { clearTimeout(timeout); reject(error); });
    child.on('exit', code => {
      clearTimeout(timeout);
      if (code !== 0) return reject(new Error(`Native ${phase} failed (${code})\n${stderr}\n${stdout}`));
      try { resolve(JSON.parse(stdout.trim().split(/\r?\n/).at(-1))); }
      catch (error) { reject(new Error(`Native ${phase} did not return JSON: ${error.message}\n${stdout}`)); }
    });
  });
}

(async () => {
  if (process.platform !== 'win32') throw new Error('Run this test on Windows. It must not silently pass on another platform.');
  if (!fs.existsSync(binary)) throw new Error('Build tests/ai-browser-native/Cargo.toml first.');
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
  const url = `http://127.0.0.1:${server.address().port}/`;
  const dispatcher = await runPhase('dispatcher');
  assert.equal(dispatcher.checks.legacyTaoTaskStarvationReproduced, true);
  assert.equal(dispatcher.checks.taoTaskDeliveredDuringDeferredNativeWait, true);
  assert.equal(dispatcher.checks.cancelledTaskDiscardedAndDispatcherReusable, true);
  const seed = await runPhase('seed', url);
  const restore = await runPhase('restore', url);
  assert.equal(seed.checks.warmDraftAndDocumentPreserved, true);
  assert.equal(restore.checks.appRestartPersistence, true);
  const report = { timestamp: new Date().toISOString(), platform: process.platform, dispatcher, seed, restore };
  fs.mkdirSync(path.dirname(reportPath), { recursive: true });
  fs.writeFileSync(reportPath, JSON.stringify(report, null, 2) + '\n');
  console.log(JSON.stringify(report, null, 2));
})().catch(error => { console.error(error); process.exitCode = 1; }).finally(() => {
  server.close();
  try { fs.rmSync(temp, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); }
  catch { console.warn('Windows is still releasing the disposable fixture profile; OS temp cleanup can remove it.'); }
});
