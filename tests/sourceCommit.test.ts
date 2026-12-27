import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { pickSourceCommit, readSourceCommit, UNKNOWN_SOURCE_COMMIT } from '../scripts/source-commit';

const FULL_SHA = 'B7B303C0123456789ABCDEF0123456789ABCDEF0';

function source(file: string): string {
  return readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');
}

test("CI's GITHUB_SHA wins and is cut to seven lowercase characters", () => {
  assert.equal(pickSourceCommit(FULL_SHA, '1234567'), 'b7b303c');
  assert.equal(pickSourceCommit(`  ${FULL_SHA}\n`, null), 'b7b303c');
});

test('the local checkout names the commit when GITHUB_SHA is missing or unusable', () => {
  for (const githubSha of [undefined, null, '', '   ', 'abc12', 'not-a-commit', 'refs/heads/main']) {
    assert.equal(pickSourceCommit(githubSha, 'a1b2c3d\n'), 'a1b2c3d', String(githubSha));
  }
  // git prints more than seven characters when seven would be ambiguous.
  assert.equal(pickSourceCommit(undefined, 'a1b2c3d4e'), 'a1b2c3d');
});

test('a build with neither source gets the fixed label', () => {
  assert.equal(UNKNOWN_SOURCE_COMMIT, 'khong-ro');
  assert.equal(pickSourceCommit(), UNKNOWN_SOURCE_COMMIT);
  assert.equal(pickSourceCommit('', 'fatal: not a git repository'), UNKNOWN_SOURCE_COMMIT);
});

test('reading the commit never fails where git cannot run', () => {
  const missing = path.join(os.tmpdir(), `dnminh-no-such-checkout-${process.pid}-${Date.now()}`);
  assert.equal(readSourceCommit(missing, {}), UNKNOWN_SOURCE_COMMIT);
  assert.equal(readSourceCommit(missing, { GITHUB_SHA: FULL_SHA }), 'b7b303c');
});

test('the About page and the startup log are stamped from the same rule', () => {
  const build = source('src-tauri/build.rs');
  assert.match(build, /cargo:rerun-if-env-changed=GITHUB_SHA/);
  assert.match(build, /cargo:rustc-env=DNMINH_SOURCE_COMMIT=/);
  assert.match(build, /"khong-ro"/);
  const backend = source('src-tauri/src/lib.rs');
  assert.match(backend, /marker=tray-diagnostics-v1, version=\{\}, commit=\{\}/);
  assert.match(source('src-tauri/src/main.rs'), /env!\("DNMINH_SOURCE_COMMIT"\)/);
  assert.match(source('vite.config.ts'), /__DNMINH_SOURCE_COMMIT__: JSON\.stringify\(sourceCommit\)/);
  assert.match(source('src/vite-env.d.ts'), /declare const __DNMINH_SOURCE_COMMIT__: string;/);
  assert.match(source('src/pages/SettingsPage.tsx'), /__DNMINH_SOURCE_COMMIT__/);
});
