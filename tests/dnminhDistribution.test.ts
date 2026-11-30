import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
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
