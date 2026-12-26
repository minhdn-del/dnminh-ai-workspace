import assert from 'node:assert/strict';
import test from 'node:test';
import type { EngineInstallStatus } from '../services/codexProxyEngineService';
import { proxyEngineReadiness } from './codexProxySetup';

const missing: EngineInstallStatus = {
  supported: true, version: '1.19.31', installedVersion: null, assetName: 'archive.gz', archiveBytes: 100,
  jobId: null, phase: 'idle', receivedBytes: 0, totalBytes: null, error: null,
};
const installed = { ...missing, installedVersion: '1.19.31', phase: 'completed' as const };

test('first-use guidance never confuses unknown status or an unreadable catalog with empty configuration', () => {
  assert.equal(proxyEngineReadiness(null, false), 'loading');
  assert.equal(proxyEngineReadiness(null, true), 'unknown');
  assert.equal(proxyEngineReadiness(installed, true), 'unknown');
});

test('proxy configuration can exist before installation and does not imply engine readiness', () => {
  assert.equal(proxyEngineReadiness(missing, false), 'missing');
  assert.equal(proxyEngineReadiness({ ...installed, installedVersion: 'old-version' }, false), 'missing');
});

test('active jobs and failed repairs keep progress or errors visible even with a previous installation', () => {
  for (const phase of ['downloading', 'importing', 'verifying', 'extracting', 'checking', 'installing'] as const) {
    assert.equal(proxyEngineReadiness({ ...installed, phase }, false), 'installing');
  }
  assert.equal(proxyEngineReadiness({ ...installed, phase: 'failed', error: 'ENGINE_INSTALL_VERIFY' }, false), 'failed');
  assert.equal(proxyEngineReadiness({ ...missing, phase: 'cancelled' }, false), 'missing');
});

test('only a supported, completed setup is ready', () => {
  assert.equal(proxyEngineReadiness({ ...installed, supported: false }, false), 'unsupported');
  assert.equal(proxyEngineReadiness(installed, false), 'ready');
});
