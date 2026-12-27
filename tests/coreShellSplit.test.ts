import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

const root = path.resolve(import.meta.dirname, '..');
const read = (file: string) => fs.readFileSync(path.join(root, file), 'utf8');
const rust = (dir: string): string[] => fs.readdirSync(path.join(root, dir), { withFileTypes: true }).flatMap((entry) => {
  const file = dir + '/' + entry.name;
  return entry.isDirectory() ? rust(file) : entry.name.endsWith('.rs') ? [file] : [];
});
/** Every source the core crate compiles: all of src-tauri/src but the program entry. */
const core = rust('src-tauri/src').filter((file) => file !== 'src-tauri/src/main.rs');

// The core is half a million lines and takes minutes to compile. Anything below that
// reaches it makes a one-line change to a button, a commit or a new version number
// compile all of it again.
test('the interface is embedded by the program, never by the core', () => {
  assert.deepEqual(core.filter((file) => /generate_context!/.test(read(file))), []);
  assert.match(read('src-tauri/src/main.rs'), /generate_context!/);
});

test('the core learns the version, the commit and the wording when the program starts', () => {
  const daily = /env!\("(CARGO_PKG_VERSION|DNMINH_SOURCE_COMMIT)"\)|include_str!\("[./]*(CHANGELOG|src\/locales)/;
  // build_info.rs reads the wording files for unit tests only.
  assert.deepEqual(core.filter((file) => daily.test(read(file))), ['src-tauri/src/build_info.rs']);
  const [program, forTests] = read('src-tauri/src/build_info.rs').split('/// Unit tests have no program around them');
  assert.doesNotMatch(program, /include_str!|env!/);
  assert.match(forTests, /^[^\n]*\n#\[cfg\(test\)\]/);
  const main = read('src-tauri/src/main.rs');
  for (const name of ['CARGO_PKG_VERSION', 'DNMINH_SOURCE_COMMIT', 'CHANGELOG.md', 'CHANGELOG.vi.md', 'locales/en.json', 'locales/vi.json']) assert.ok(main.includes(name), name);
});

test('the core build script watches neither the interface nor the checkout', () => {
  const build = read('core/build.rs');
  assert.match(build, /cargo:rerun-if-changed=build\.rs/, 'without a list Cargo watches every file of the package');
  assert.doesNotMatch(build, /tauri_build|GITHUB_SHA|rev-parse|dist/);
  const manifest = read('core/Cargo.toml');
  assert.match(manifest, /^version = "0\.0\.0"$/m, 'the app version belongs to src-tauri/Cargo.toml');
  assert.match(manifest, /^path = "\.\.\/src-tauri\/src\/lib\.rs"$/m);
});

test('the program lists every Tauri plugin of the core, or its permissions vanish', () => {
  const plugins = (file: string) => [...new Set(read(file).match(/^tauri-plugin-[a-z-]+/gm))].sort();
  assert.ok(plugins('core/Cargo.toml').length > 5);
  assert.deepEqual(plugins('src-tauri/Cargo.toml'), plugins('core/Cargo.toml'));
});

test('the core is told that it is a desktop program, as tauri-build tells the shell', () => {
  // Without it #[cfg(desktop)] code is left out in silence, and the app stops as it opens.
  assert.match(read('core/build.rs'), /cargo:rustc-cfg=desktop/);
  assert.match(read('src-tauri/src/lib.rs'), /#!\[deny\(unexpected_cfgs\)\]/);
});
