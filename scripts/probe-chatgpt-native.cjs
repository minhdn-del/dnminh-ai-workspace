#!/usr/bin/env node
'use strict';

// Passive observation of the anonymous public site in real Windows WebView2.
// No Playwright, page script, account, credentials, network replay or DOM reads.
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawn, spawnSync } = require('node:child_process');

const root = path.resolve(__dirname, '..');
const output = path.join(root, 'test-results', 'chatgpt-public-probe');
const reportPath = path.join(output, 'report.json');
const imagePath = path.join(output, 'chatgpt-native-public.png');
const binary = path.join(root, 'tests', 'ai-browser-native', 'target', 'debug', 'public_probe.exe');
const baseCommit = '52785ca2a1c5412f2a5b9466a19275c5f39b2542';
const acceptance = {
  authenticatedChatVerified: false,
  loginVerified: false,
  sessionPersistenceVerified: false,
  performanceBenchmark: false,
};

function sourceCommit() {
  if (/^[a-f0-9]{40}$/i.test(process.env.GITHUB_SHA || '')) return process.env.GITHUB_SHA;
  const result = spawnSync('git', ['rev-parse', 'HEAD'], {
    cwd: root, encoding: 'utf8', timeout: 5000, windowsHide: true,
  });
  const value = (result.stdout || '').trim();
  return /^[a-f0-9]{40}$/i.test(value) ? value : null;
}

async function runNative(profile) {
  return new Promise((resolve) => {
    let settled = false;
    let timedOut = false;
    let timer;
    const child = spawn(binary, [
      '--profile-root', profile, '--report-path', reportPath, '--image-path', imagePath,
    ], { cwd: root, stdio: ['ignore', 'pipe', 'pipe'] });
    // Raw engine output may contain URLs. Drain and discard it; only the native
    // allowlisted JSON metadata and anonymous screenshot are retained/uploaded.
    child.stdout.resume();
    child.stderr.resume();
    const finish = (exitCode, launchFailed = false) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve({ exitCode, timedOut, launchFailed });
    };
    child.on('error', () => finish(null, true));
    child.on('close', (code) => finish(code));
    timer = setTimeout(() => {
      timedOut = true;
      // Kill only this disposable probe and its descendants, never other browsers.
      if (Number.isSafeInteger(child.pid) && child.pid > 0) {
        spawnSync('taskkill.exe', ['/PID', String(child.pid), '/T', '/F'], {
          stdio: 'ignore', timeout: 10000, windowsHide: true,
        });
      }
      child.kill();
      finish(null);
    }, 150000);
  });
}

async function main() {
  fs.mkdirSync(output, { recursive: true });
  for (const file of [reportPath, imagePath]) fs.rmSync(file, { force: true });
  let report = {
    probe: 'passive public ChatGPT in native WebView2',
    sourceBaseCommit: baseCommit,
    requestedOrigin: 'https://chatgpt.com',
    probeCompleted: false,
    capture: { captured: false },
    visualClassification: 'pending_human_review',
    acceptance,
  };
  const launcher = {
    sourceCommit: sourceCommit(), observedAt: new Date().toISOString(), platform: process.platform,
    temporaryProfileDeleted: false, timeoutMs: 150000,
  };
  let profile;
  let result;
  try {
    if (process.platform !== 'win32') {
      report.failureStage = 'requires_windows_webview2';
    } else if (!fs.existsSync(binary)) {
      report.failureStage = 'probe_binary_missing';
    } else {
      profile = fs.mkdtempSync(path.join(os.tmpdir(), 'dnminh-public-chatgpt-'));
      result = await runNative(profile);
      Object.assign(launcher, result);
      try {
        report = JSON.parse(fs.readFileSync(reportPath, 'utf8'));
      } catch {
        report.failureStage = 'native_report_missing_or_invalid';
        report.nativeReportMissing = true;
      }
      if (result.timedOut || result.launchFailed || result.exitCode !== 0) {
        report.probeCompleted = false;
      }
    }
  } catch {
    report.probeCompleted = false;
    report.failureStage = 'launcher_failed';
  } finally {
    if (profile) {
      try {
        // Retry normal deletion while the child browser processes release files.
        // Profiles are never copied into the artifact directory.
        await fs.promises.rm(profile, { recursive: true, force: true, maxRetries: 8, retryDelay: 250 });
        launcher.temporaryProfileDeleted = true;
      } catch {
        launcher.temporaryProfileDeleted = false;
      }
    }
    report.launcher = launcher;
    // Observation, even with HTTP 200, cannot establish authentication or chat.
    report.acceptance = acceptance;
    report.visualClassification = 'pending_human_review';
    const image = fs.existsSync(imagePath) ? fs.readFileSync(imagePath) : null;
    const pngValid = !!image && image.length > 8 && image.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]));
    report.artifactImageValid = pngValid;
    if (!pngValid || !report.capture?.captured || !report.freshEmptyProfileVerified) {
      report.probeCompleted = false;
    }
    fs.writeFileSync(reportPath, `${JSON.stringify(report, null, 2)}\n`);
    console.log(JSON.stringify({
      probeCompleted: report.probeCompleted,
      origin: report.navigation?.currentOrigin || null,
      navigationCompletedSuccess: report.navigation?.lastCompletedSuccess ?? null,
      captured: pngValid,
      visualClassification: report.visualClassification,
      authenticatedChatVerified: false,
      failureStage: report.failureStage || null,
    }, null, 2));
    process.exitCode = report.probeCompleted ? 0 : 1;
  }
}

main().catch(() => { console.error('public_probe_launcher_unhandled_failure'); process.exitCode = 1; });
