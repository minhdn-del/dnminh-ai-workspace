import assert from 'node:assert/strict';
import test from 'node:test';
import { aiBrowserErrorKey, findLinkedAiBrowserProfile, normalizeAiBrowserProfile, normalizeChatGptBookmark } from './aiBrowser';
import { matchesAiBrowserSearch } from './platformSearch';
import { isMainWindowNavigablePage } from '../types/navigation';

test('Codex opens only the explicitly linked active browser profile', () => {
  const profiles = [{ id: 'one', archived: false }, { id: 'two', archived: true }];
  assert.equal(findLinkedAiBrowserProfile(profiles, 'one'), profiles[0]);
  for (const id of [null, 'two', 'missing']) {
    assert.equal(findLinkedAiBrowserProfile(profiles, id), undefined);
  }
});

test('bookmark validation keeps ChatGPT links and rejects other origins or browser arguments', () => {
  assert.deepEqual(normalizeChatGptBookmark('  My project  ', ' https://CHATGPT.com/g/g-p-123/project?view=chat#latest '), {
    title: 'My project', url: 'https://chatgpt.com/g/g-p-123/project?view=chat#latest',
  });
  for (const value of [
    'javascript:alert(1)', 'http://chatgpt.com/c/1', 'https://chatgpt.com.example.com/',
    'https://example.com/', 'https://sub.chatgpt.com/', 'https://name@chatgpt.com/',
    'https://chatgpt.com:443/c/1', 'https://chatgpt.com:8443/c/1',
    'https://chatgpt.com/c/hello world', 'https://chatgpt.com\\@example.com/',
    '--user-data-dir=C:/another-profile',
  ]) assert.throws(() => normalizeChatGptBookmark('Chat', value), /AI_BROWSER_INVALID_URL/, value);
});

test('profile and bookmark text validation allows Vietnamese and unicode names', () => {
  assert.deepEqual(normalizeAiBrowserProfile({ name: '  🧑‍💻 Công việc  ', color: '#1F5A43', browser: 'chrome' }), {
    name: '🧑‍💻 Công việc', color: '#1f5a43', browser: 'chrome',
  });
  assert.throws(() => normalizeAiBrowserProfile({ name: ' ', color: '#1f5a43', browser: 'edge' }), /INVALID_NAME/);
  assert.throws(() => normalizeAiBrowserProfile({ name: 'Valid', color: 'red', browser: 'edge' }), /INVALID_COLOR/);
  assert.throws(() => normalizeChatGptBookmark('x'.repeat(161), 'https://chatgpt.com/'), /INVALID_TITLE/);
  assert.equal(normalizeChatGptBookmark('x'.repeat(160), 'https://chatgpt.com/').title.length, 160);
});

test('errors are mapped to safe translation keys without displaying native error details', () => {
  assert.equal(aiBrowserErrorKey('AI_BROWSER_UNAVAILABLE: C:\\private\\path'), 'aiBrowser.errors.unavailable');
  assert.equal(aiBrowserErrorKey(new Error('AI_BROWSER_WINDOW_PENDING')), 'aiBrowser.errors.windowPending');
  assert.equal(aiBrowserErrorKey('unexpected native output'), 'aiBrowser.errors.unknown');
});

test('AI Browser is independently navigable and searchable without adding an account platform', () => {
  assert.ok(isMainWindowNavigablePage('ai-browser'));
  assert.ok(matchesAiBrowserSearch('trinh duyet', 'AI Browser'));
  assert.ok(matchesAiBrowserSearch('ChatGPT', 'AI Browser'));
  assert.equal(matchesAiBrowserSearch('Claude desktop', 'AI Browser'), false);
});
