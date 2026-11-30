import assert from 'node:assert/strict';
import test from 'node:test';
import { getUpdaterReleaseHighlightLines, parseUpdaterReleaseNotes, prependUpdaterReleaseHighlights, resolveUpdaterDownloadUrl } from '../src/utils/updaterReleaseNotes';

test('remote edits and cleared notes are preserved without built-in highlights', () => {
  const original = parseUpdaterReleaseNotes('## 更新日志（中文）\n### 新增\n- 删除此条\n## Changelog (English)\n### Added\n- Remove this');
  assert.match(original.releaseNotesZh, /删除此条/);
  const edited = parseUpdaterReleaseNotes('## 更新日志（中文）\n### 新增\n- 保留此条\n## Changelog (English)\n### Added\n- Keep this');
  assert.doesNotMatch(edited.releaseNotesZh, /删除此条/);
  assert.equal(edited.releaseNotes, '### Added\n- Keep this');
  assert.deepEqual(parseUpdaterReleaseNotes(''), { releaseNotes: '', releaseNotesZh: '' });
});

test('release links stay with Workspace even when inherited metadata points elsewhere', () => {
  const base = 'https://github.com/minhdn-del/dnminh-ai-workspace/releases';
  assert.equal(resolveUpdaterDownloadUrl('v1.0.0'), `${base}/tag/v1.0.0`);
  assert.equal(resolveUpdaterDownloadUrl(''), `${base}/latest`);
  for (const html_url of [
    'https://github.com/jlcodes99/cockpit-tools/releases/latest',
    'https://github.com/minhdn-del/dnminh-ai-desktop/releases/latest',
    'https://github.com/minhdn-del/dnminh-ai-workspace/releases-evil/latest',
    'https://github.com.attacker.example/minhdn-del/dnminh-ai-workspace/releases/latest',
    'javascript:alert(1)',
  ]) assert.equal(resolveUpdaterDownloadUrl('1.0.0', { html_url }), `${base}/tag/v1.0.0`);
  assert.equal(resolveUpdaterDownloadUrl('1.0.0', { html_url: `${base}/tag/v1.0.1` }), `${base}/tag/v1.0.1`);
});

test('a Workspace version never receives upstream product highlights', () => {
  assert.deepEqual(getUpdaterReleaseHighlightLines('1.3.1', 'en'), []);
  assert.equal(prependUpdaterReleaseHighlights('1.3.1', 'Workspace notes', 'en'), 'Workspace notes');
});
