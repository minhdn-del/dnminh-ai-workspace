// Dependency-free Rust policy tests; also runnable on a Windows build runner.
const { execFileSync } = require('node:child_process');
const { mkdtempSync, writeFileSync, rmSync } = require('node:fs');
const { tmpdir } = require('node:os');
const path = require('node:path');

const root = path.resolve(__dirname, '..');
const dir = mkdtempSync(path.join(tmpdir(), 'dnminh-switch-safety-'));
try {
  const harness = path.join(dir, 'policies.rs');
  const modules = [
    ['switch_safety', 'src-tauri/src/commands/codex_switch_safety.rs'],
    ['desktop_activity', 'src-tauri/src/modules/codex_desktop_activity_state.rs'],
  ];
  writeFileSync(harness, modules.map(([name, file]) =>
    `#[allow(dead_code)]\n#[path = ${JSON.stringify(path.join(root, file))}]\nmod ${name};\n`,
  ).join('\n'));
  const binary = path.join(dir, process.platform === 'win32' ? 'policies.exe' : 'policies');
  execFileSync(process.env.RUSTC || 'rustc', ['--edition=2021', '--test', harness, '-o', binary], { stdio: 'inherit' });
  execFileSync(binary, [], { stdio: 'inherit' });
} finally {
  rmSync(dir, { recursive: true, force: true });
}
