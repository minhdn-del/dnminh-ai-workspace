import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isValidProviderApiKeyUrl } from '../src/utils/codexProviderApiKeyUrl';
import { applyExplicitApiBaseUrlToExternalImportItems as apply } from '../src/utils/externalImportRouting';
test('management links reject credentials and non-HTTP protocols', () => {
  for (const input of ['', 'https://example.invalid/keys', 'http://localhost/keys']) assert.ok(isValidProviderApiKeyUrl(input));
  for (const input of ['sk-synthetic', 'file:///tmp/key', 'https://user:password@example.invalid/keys']) assert.equal(isValidProviderApiKeyUrl(input), false);
});
test('external imports never derive an endpoint or overwrite an explicit provider', () => {
  const item = { auth_mode: 'apikey', OPENAI_API_KEY: 'synthetic' };
  assert.deepEqual(apply([item], { importUrl: 'https://download.invalid/api/cockpit-tools/import/fixture' }), [item]);
  const explicit = { ...item, base_url: 'https://provider.invalid/v1' };
  assert.deepEqual(apply([explicit], { apiBaseUrl: 'https://different.invalid/v1' }), [explicit]);
  assert.equal((apply([item], { apiBaseUrl: 'https://provider.invalid/v1/' })[0] as any).base_url, 'https://provider.invalid/v1');
  assert.throws(() => apply([item], { apiBaseUrl: 'https://user:password@example.invalid' }));
});
