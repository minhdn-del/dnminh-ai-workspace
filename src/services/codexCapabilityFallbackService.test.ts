import assert from 'node:assert/strict';
import test from 'node:test';
import { loadHookModule } from '../../tests/helpers/reactHookHarness';

test('automatic capabilities expose authoritative reads without retired toggle commands', async () => {
  const calls: { command: string; args: any }[] = [];
  const saved = { running: true, collection: { enabled: true } };
  const h = loadHookModule(new URL('./codexLocalAccessService.ts', import.meta.url), {
    '@tauri-apps/api/core': { async invoke(command: string, args: any) { calls.push({ command, args }); return saved; } },
  });
  assert.equal(h.exports.updateCodexLocalAccessCapabilityFallback, undefined);
  assert.equal(h.exports.updateCodexLocalAccessMultiAgent, undefined);
  assert.equal(await h.exports.getCodexLocalAccessState(), saved);
  assert.deepEqual(calls.map((call) => call.command), ['codex_local_access_get_state']);
});
