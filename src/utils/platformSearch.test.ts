import assert from 'node:assert/strict';
import test from 'node:test';
import { MENU_VISIBLE_PLATFORM_IDS, PLATFORM_PAGE_MAP } from '../types/platform';
import { matchesPlatformSearch } from './platformSearch';

test('platform search exposes every navigable platform in the current catalog', () => {
  assert.deepEqual(MENU_VISIBLE_PLATFORM_IDS, [
    'claude_manager', 'codex', 'codex_api_service', 'antigravity', 't3code', 'zed',
  ]);
  for (const id of MENU_VISIBLE_PLATFORM_IDS) {
    assert.ok(PLATFORM_PAGE_MAP[id]);
    assert.ok(matchesPlatformSearch(id, id, ''));
  }
});

test('platform search matches Vietnamese without accents and Claude aliases', () => {
  assert.ok(matchesPlatformSearch('khoa api', 'codex_api_service', 'Dịch vụ khóa API'));
  assert.ok(matchesPlatformSearch('dich vu', 'codex_api_service', 'Dịch vụ khóa API'));
  assert.ok(matchesPlatformSearch('claude desktop', 'claude_manager', 'Claude'));
  assert.ok(matchesPlatformSearch('copilot github', 'github-copilot', 'GitHub Copilot'));
  assert.equal(matchesPlatformSearch('Claude Desktop', 'codex', 'Codex'), false);
});
