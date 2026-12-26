import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { spawnSync } from 'node:child_process';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const { collectRequiredTranslationReferences, collectBackendTranslationReferences, findMissingTranslationReferences } = require('../scripts/locale_references.cjs');
const root = new URL('../', import.meta.url);
const vi = JSON.parse(readFileSync(new URL('src/locales/vi.json', root), 'utf8'));
const en = JSON.parse(readFileSync(new URL('src/locales/en.json', root), 'utf8'));

function strings(value: unknown, prefix = ''): Array<[string, string]> {
  if (typeof value === 'string') return [[prefix, value]];
  if (!value || typeof value !== 'object') return [];
  return Object.entries(value).flatMap(([key, child]) => strings(child, prefix ? `${prefix}.${key}` : key));
}

test('Vietnamese UI does not ship placeholder translations or Chinese text', () => {
  const invalid = strings(vi).filter(([, value]) => /\[vi\]|[\u3400-\u9fff]/u.test(value));
  assert.deepEqual(invalid, []);
});

test('Vietnamese and the English fallback define the same labels', () => {
  const keys = (locale: unknown) => strings(locale).map(([key]) => key).sort();
  assert.deepEqual(keys(vi), keys(en));
});

// These fixtures are covered by a checksum, and vendor/ is third-party code.
const chineseTextAllowed = /^(vendor\/|src-tauri\/src\/modules\/codex_native_api\/fixtures\/go_handoff_v1\.jsonl?$)/;

test('source files, comments and docs contain no Chinese text', () => {
  const listed = spawnSync('git', ['ls-files', '-z'], { cwd: root, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
  assert.equal(listed.status, 0, listed.stderr);
  const files = listed.stdout.split('\0').filter((file) =>
    /\.(rs|tsx?|[cm]?js|css|html|jsonl?|toml|md|ya?ml|ps1|sh|py|go|txt)$/.test(file) && !chineseTextAllowed.test(file));
  assert.ok(files.length > 500);
  const found = files.filter((file) => /[\u3400-\u9fff]/u.test(readFileSync(new URL(file, root), 'utf8')));
  assert.deepEqual(found, []);
});

test('every statically referenced application label has a Vietnamese translation', () => {
  const refs = [...collectRequiredTranslationReferences(fileURLToPath(new URL('src', root)), true),
    ...collectBackendTranslationReferences(fileURLToPath(root))];
  const missing = findMissingTranslationReferences(refs, new Map([['vi', vi]]));
  assert.deepEqual([...new Set(missing.map((item: { key: string }) => item.key))], []);
});

test('first startup is Vietnamese and explicit language preferences still load correctly', () => {
  for (const [saved, expected] of [[null, 'vi'], ['en', 'en'], ['vi-VN', 'vi'], ['en-US', 'en'], ['zh-CN', 'vi'], ['fr', 'vi']]) {
    const result = spawnSync(process.execPath, ['--import', 'tsx', '--input-type=module', '-e', `
      globalThis.localStorage = { getItem: () => ${JSON.stringify(saved)}, setItem() {} };
      const { default: i18n, initI18n } = await import('./src/i18n/index.ts');
      const ready = initI18n();
      console.log(JSON.stringify({ immediate: i18n.language }));
      await ready;
      console.log(JSON.stringify({ language: i18n.language, loading: i18n.t('common.loading') }));
    `], { cwd: root, encoding: 'utf8' });
    assert.equal(result.status, 0, result.stderr);
    const output = result.stdout.trim().split('\n').map((line) => JSON.parse(line));
    assert.equal(output[0].immediate, expected);
    assert.equal(output[1].language, expected);
  }
});
