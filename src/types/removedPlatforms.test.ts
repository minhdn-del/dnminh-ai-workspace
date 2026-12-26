import assert from 'node:assert/strict';
import test from 'node:test';
import { ALL_PLATFORM_IDS } from './platform';
import { isRemovedPlatform, isRemovedPlatformAccount } from './removedPlatforms';

test('removed platform ids are recognized in every spelling older files used', () => {
  for (const id of ['zed', 'github-copilot', 'github_copilot', 'Trae-Solo-CN', 'trae_solo_cn', ' minimaxcode ']) {
    assert.equal(isRemovedPlatform(id), true, id);
  }
  for (const id of ALL_PLATFORM_IDS) assert.equal(isRemovedPlatform(id), false, id);
});

test('account files of removed platforms are not taken for a remaining platform', () => {
  const beforeCodex: Record<string, unknown>[] = [
    { id: 'workbuddy_1', auth_mode: 'oauth' },
    { id: 'codebuddy_cn_1', tokens: {} },
    { zcode_jwt_token: 'fixture' },
    { auth_mode: 'api_key', api_key: 'fixture', provider: 'fixture' },
  ];
  for (const sample of beforeCodex) assert.equal(isRemovedPlatformAccount(sample), true, JSON.stringify(sample));

  const afterCodex: Record<string, unknown>[] = [
    { email: 'a@test.invalid', refresh_token: 'fixture', cursor_auth_raw: {} },
    { email: 'a@test.invalid', refresh_token: 'fixture', kiro_auth_token_raw: {} },
    { token: 'fixture', windsurf_api_key: 'fixture' },
    { token: 'fixture', github_login: 'fixture' },
    { email: 'a@test.invalid', refresh_token: 'fixture', uid: 'fixture', domain: 'fixture' },
  ];
  for (const sample of afterCodex) assert.equal(isRemovedPlatformAccount(sample, true), true, JSON.stringify(sample));

  const codex = { id: 'codex_1', auth_mode: 'apikey', tokens: {}, user_id: 'fixture' };
  const antigravity = { id: 'fixture', email: 'a@test.invalid', token: {}, refresh_token: 'fixture' };
  assert.equal(isRemovedPlatformAccount(codex), false);
  assert.equal(isRemovedPlatformAccount(antigravity), false);
  assert.equal(isRemovedPlatformAccount(antigravity, true), false);
});
