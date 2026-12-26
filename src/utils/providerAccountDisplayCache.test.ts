import assert from 'node:assert/strict';
import test from 'node:test';
import { loadHookModule } from '../../tests/helpers/reactHookHarness';
import { toProviderAccountDisplayCache } from './providerAccountDisplayCache';

test('projection drops credentials and opaque auth blobs but keeps display fields', () => {
  const account = {
    id: 'claude-1', email: 'example@test.invalid', access_token: 'fixture-access', refresh_token: 'fixture-refresh',
    id_token: 'fixture-id', api_key: 'fixture-api', api_extra_env: { KEY: 'fixture-env' }, auth_raw: { token: 'fixture-auth' },
    claude_config_raw: { token: 'fixture-config' }, claude_credentials_raw: { token: 'fixture-credentials' },
  };
  const cache = toProviderAccountDisplayCache(account, 'claude_manager');
  assert.equal(cache.id, 'claude-1');
  assert.equal(cache.email, 'example@test.invalid');
  assert.equal(cache.access_token, '');
  assert.doesNotMatch(JSON.stringify(cache), /fixture-/);
  assert.equal(account.access_token, 'fixture-access', 'the native account is left untouched');
});

test('a scheduled legacy cache cleanup cannot overwrite newer state', () => {
  let value = 'old';
  const callbacks: Array<() => void> = [];
  const { exports } = loadHookModule(new URL('./providerAccountDisplayCache.ts', import.meta.url), {}, {
    setTimeout: (callback: () => void) => callbacks.push(callback),
    localStorage: { getItem: () => value, setItem: (_key: string, next: string) => { value = next; } },
  });
  exports.replaceLegacyAccountDisplayCache('accounts', 'old', 'clean');
  value = 'newer';
  callbacks.shift()?.();
  assert.equal(value, 'newer');
  exports.replaceLegacyAccountDisplayCache('accounts', 'newer', 'clean');
  callbacks.shift()?.();
  assert.equal(value, 'clean');
});
