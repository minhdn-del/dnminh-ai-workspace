const path = require('node:path');
const { runDevCommand } = require('./dev-process-session.cjs');

const env = {
  ...process.env,
  COCKPIT_TOOLS_PROFILE: process.env.COCKPIT_TOOLS_PROFILE || 'dev',
  COCKPIT_TOOLS_API_PORT: process.env.COCKPIT_TOOLS_API_PORT || '1456',
  VITE_COCKPIT_TOOLS_PROFILE: process.env.VITE_COCKPIT_TOOLS_PROFILE || 'dev',
};
const extraArgs = process.argv.slice(2);

async function main() {
  const cwd = path.resolve(__dirname, '..');
  const synced = await runDevCommand(process.execPath, [path.join(__dirname, 'sync-version.js')], { cwd, env });
  if (synced !== 0) return synced;
  return runDevCommand(process.execPath, [require.resolve('@tauri-apps/cli/tauri.js'),
    'dev', '--config', 'src-tauri/tauri.dev.conf.json', ...extraArgs], { cwd, env });
}

main().then(code => { process.exitCode = code; }).catch(error => {
  console.error(`[tauri-dev] ${error.message}`);
  process.exitCode = 1;
});
