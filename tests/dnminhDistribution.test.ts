import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import test from 'node:test';

function source(path: string): string {
  return readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');
}

test('the Windows distribution cannot check for or install Cockpit Tools releases', () => {
  const config = JSON.parse(source('src-tauri/tauri.conf.json'));
  assert.equal(config.bundle.createUpdaterArtifacts, false);
  assert.equal(config.plugins.updater, undefined);
  assert.doesNotMatch(source('src-tauri/src/lib.rs'), /tauri_plugin_updater::|commands::update::install_linux_update/);
  const capability = JSON.parse(source('src-tauri/capabilities/default.json'));
  assert.ok(!capability.permissions.includes('updater:default'));
});

test('installers register only the Workspace protocol and keep an independent identity', () => {
  const config = JSON.parse(source('src-tauri/tauri.conf.json'));
  const dev = JSON.parse(source('src-tauri/tauri.dev.conf.json'));
  assert.equal(config.identifier, 'com.dnminh.ai-workspace');
  assert.equal(dev.identifier, 'com.dnminh.ai-workspace.dev');
  assert.deepEqual(config.plugins['deep-link'].desktop.schemes, ['dnminh-ai-workspace']);
  assert.deepEqual(dev.plugins['deep-link'].desktop.schemes, ['dnminh-ai-workspace-dev']);
});

test('native privileges are scoped to trusted shell webviews rather than every child of a window', () => {
  const capability = JSON.parse(source('src-tauri/capabilities/default.json'));
  assert.equal(capability.windows, undefined);
  assert.equal(capability.remote, undefined);
  assert.deepEqual(capability.webviews, ['main', 'floating-card', 'instance-floating-card-*']);
  const linux = JSON.parse(source('src-tauri/capabilities/linux-main-window.json'));
  assert.equal(linux.windows, undefined);
  assert.deepEqual(linux.webviews, ['main']);
});

test('bundled product history starts with the installed version and preserves the upstream archive', () => {
  const config = JSON.parse(source('src-tauri/tauri.conf.json'));
  const earlier = ['2.0.0', '1.8.1', '1.8.0', '1.7.0', '1.6.0', '1.5.0', '1.4.0', '1.3.2', '1.3.1', '1.3.0', '1.2.0', '1.1.0', '1.0.0'];
  const current = [config.version, ...earlier];
  for (const name of ['CHANGELOG.md', 'CHANGELOG.zh-CN.md']) {
    const versions = [...source(name).matchAll(/^## \[([^\]]+)\]/gm)]
      .map((match) => match[1]).filter((version) => version !== 'Unreleased');
    // The Chinese history stops at 2.0.0: that language is being removed from
    // the app and receives no new entries.
    assert.deepEqual(versions, name === 'CHANGELOG.zh-CN.md' ? earlier : current, name);
    const vietnamese = [...source('CHANGELOG.vi.md').matchAll(/^## \[([^\]]+)\]/gm)]
      .map((match) => match[1]).filter((version) => version !== 'Unreleased');
    assert.deepEqual(vietnamese, current);
    assert.match(source(`docs/upstream/${name}`), /^## \[1\.5\.5\]/m);
  }
});

test('the current release has visible highlights in Vietnamese and English', () => {
  const { version } = JSON.parse(source('src-tauri/tauri.conf.json'));
  // CHANGELOG.zh-CN.md stops at 2.0.0 (see above), so it is not checked here.
  const titles = { 'CHANGELOG.md': 'Highlights', 'CHANGELOG.vi.md': 'Điểm nổi bật' };
  for (const [name, title] of Object.entries(titles)) {
    const notes = source(name).split(/^## /m).find((block) => block.startsWith(`[${version}]`));
    assert.ok(notes, name);
    const lines = notes.split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
    assert.equal(lines[1], '### ' + title, name);
    assert.match(lines[2], /^- \S/, name);
  }
});

test('the inherited macOS publisher stops before any build or publication', () => {
  const script = fileURLToPath(new URL('../scripts/release/publish_github_release_and_cask.cjs', import.meta.url));
  const result = spawnSync(process.execPath, [script, '--dry-run'], { encoding: 'utf8' });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /disabled for DNMINH AI Workspace/);
  assert.doesNotMatch(result.stdout, /Build Universal|Compute SHA256|repo:/);
});

test('startup diagnostics log locally and the app cannot sync sponsor routes', () => {
  const diagnostics = source('src-tauri/src/modules/diagnostics.rs');
  assert.match(diagnostics, /logger::log_error/);
  assert.doesNotMatch(diagnostics, /send_sentry_event|current_dsn|reqwest/);
  assert.doesNotMatch(source('src-tauri/src/lib.rs'), /commands::announcement::announcement_sync_sponsor_routes/);
  assert.doesNotMatch(source('src-tauri/src/modules/codex_account_provider.rs'), /migrate_apikey_fun_base_url/);
});

test('remote announcements and remote OAuth configuration are unavailable', () => {
  const backend = source('src-tauri/src/lib.rs');
  assert.doesNotMatch(backend, /commands::announcement::|commands::remote_config::remote_config_force_refresh/);
  assert.doesNotMatch(source('src-tauri/src/modules/remote_config.rs'), /https?:\/\/|load_cache\(/);
});
