#!/usr/bin/env node
// Runs Agent Hub's backend against the real Codex CLI without an account.
//
//   node scripts/agent-hub-e2e/run.cjs            Codex, with a scripted stand-in for the model
//   node scripts/agent-hub-e2e/run.cjs --claude   also one short run on the signed-in Claude Code
//
// What it sets up, all inside one throwaway folder (DNMINH_E2E_ROOT, by default
// ~/.cache/dnminh-agent-hub-e2e):
//   home/.codex-soat/tk1   a Codex profile whose model provider is the mock on 127.0.0.1
//   project/               a small Git repo the AI works in
//   bin/codex.exe          a link to the installed CLI, because the backend looks for that name
// The Codex tests run with that folder as HOME and with every proxy pointing
// at a dead local port, so nothing but the mock can be reached.
const {spawn, spawnSync} = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

if (process.platform === 'win32') {
  console.error('Chạy trên Linux hoặc macOS. Trên Windows thư mục hồ sơ không đổi được bằng biến môi trường.');
  process.exit(2);
}
const withClaude = process.argv.includes('--claude');
const repo = path.resolve(__dirname, '..', '..');
const root = process.env.DNMINH_E2E_ROOT || path.join(os.homedir(), '.cache', 'dnminh-agent-hub-e2e');
const find = (name) => {
  const found = spawnSync('which', [name], {encoding: 'utf8'});
  return found.status === 0 ? fs.realpathSync(found.stdout.trim()) : '';
};
const codex = process.env.CODEX_BIN || find('codex');
const claude = withClaude ? process.env.CLAUDE_BIN || find('claude') : '';
if (!codex) { console.error('Không thấy Codex CLI. Cài @openai/codex hoặc đặt CODEX_BIN.'); process.exit(2); }
if (withClaude && !claude) { console.error('Không thấy Claude Code. Đặt CLAUDE_BIN.'); process.exit(2); }

const home = path.join(root, 'home');
const project = path.join(root, 'project');
const bin = path.join(root, 'bin');
fs.rmSync(root, {recursive: true, force: true});
for (const dir of [path.join(home, '.codex-soat', 'tk1'), path.join(home, '.local', 'share'), project, bin]) fs.mkdirSync(dir, {recursive: true});
fs.writeFileSync(path.join(project, 'README.md'), '# Dự án thử\n');
const git = (...args) => spawnSync('git', ['-c', 'user.email=e2e@example.test', '-c', 'user.name=e2e', ...args], {cwd: project, stdio: 'ignore'});
git('init', '-q', '.'); git('add', '-A'); git('commit', '-q', '-m', 'init');
fs.symlinkSync(codex, path.join(bin, 'codex.exe'));
if (claude) fs.symlinkSync(claude, path.join(bin, 'claude.exe'));

const run = (file, args, options) => new Promise((resolve) => {
  spawn(file, args, {stdio: 'inherit', ...options}).on('exit', (code) => resolve(code ?? 1));
});

(async () => {
  const mock = spawn(process.execPath, [path.join(__dirname, 'mock-model.cjs'), '0', path.join(root, 'mock.log')], {stdio: ['ignore', 'pipe', 'inherit']});
  const port = await new Promise((resolve, reject) => {
    mock.stdout.once('data', (data) => { const found = /PORT (\d+)/.exec(String(data)); found ? resolve(found[1]) : reject(Error('Mô hình giả không khởi động.')); });
    mock.once('exit', () => reject(Error('Mô hình giả đã thoát.')));
  });
  let failed = 1;
  try {
    fs.writeFileSync(path.join(home, '.codex-soat', 'tk1', 'config.toml'), [
      'cli_auth_credentials_store = "file"',
      'model = "mock-model"',
      'model_provider = "mock"',
      '',
      '[model_providers.mock]',
      'name = "Mock"',
      'base_url = "http://127.0.0.1:' + port + '/v1"',
      'wire_api = "responses"',
      '',
    ].join('\n'));

    // Build once, then start the test program directly: cargo itself needs the real HOME.
    const built = spawnSync('cargo', ['test', '--locked', '-p', 'cockpit-tools', '--lib', '--no-run', '--message-format=json-render-diagnostics'],
      {cwd: path.join(repo, 'src-tauri'), encoding: 'utf8', maxBuffer: 1 << 30, stdio: ['ignore', 'pipe', 'inherit']});
    if (built.status !== 0) throw Error('Biên dịch thất bại.');
    const program = built.stdout.split('\n').flatMap((line) => {
      try { const row = JSON.parse(line); return row.reason === 'compiler-artifact' && row.profile?.test && row.executable ? [row.executable] : []; } catch { return []; }
    }).pop();
    if (!program) throw Error('Không tìm thấy chương trình kiểm thử.');

    const shared = {DNMINH_E2E_PROJECT: project, PATH: bin + path.delimiter + process.env.PATH};
    const dead = 'http://127.0.0.1:9';
    const local = {...process.env, ...shared, HOME: home, XDG_DATA_HOME: path.join(home, '.local', 'share'), XDG_CONFIG_HOME: path.join(home, '.config'),
      NO_PROXY: '127.0.0.1,localhost', no_proxy: '127.0.0.1,localhost',
      HTTPS_PROXY: dead, https_proxy: dead, HTTP_PROXY: dead, http_proxy: dead, ALL_PROXY: dead, all_proxy: dead};
    const args = ['--ignored', '--test-threads=1'];
    failed = await run(program, [...args, 'commands::agent_hub::live_tests::codex'], {env: local});
    // Claude Code keeps its own sign-in, so it runs in the real HOME and uses a little real quota.
    if (!failed && claude) failed = await run(program, [...args, 'commands::agent_hub::live_tests::claude'], {env: {...process.env, ...shared}});
  } catch (error) {
    console.error(String(error.message || error));
  } finally {
    mock.kill();
  }
  if (!failed && !process.env.DNMINH_E2E_KEEP) fs.rmSync(root, {recursive: true, force: true});
  else if (failed) console.error('Giữ lại ' + root + ' để xem nhật ký (mock.log).');
  process.exit(failed);
})();
