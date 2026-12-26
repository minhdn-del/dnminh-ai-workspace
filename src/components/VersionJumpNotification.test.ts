import assert from 'node:assert/strict';
import test from 'node:test';
import { deferred, loadHookModule, settlePromises } from '../../tests/helpers/reactHookHarness';

function content(node: any): string {
  if (node == null || typeof node === 'boolean') return '';
  if (typeof node === 'string' || typeof node === 'number') return String(node);
  if (Array.isArray(node)) return node.map(content).join(' ');
  return content(node.props?.children);
}

const imports = {
  'react-i18next': { useTranslation: () => ({ t: (key: string) => key, i18n: { language: 'en' } }) },
  '../hooks/useEscClose': { useEscClose() {} },
};

test('post-update dialog opens immediately and ignores late notes for a previous version', async () => {
  const calls: { command: string; version: string; request: ReturnType<typeof deferred<any>> }[] = [];
  const h = loadHookModule(new URL('./VersionJumpNotification.tsx', import.meta.url), {
    ...imports,
    '@tauri-apps/api/core': { invoke(command: string, args: { version: string }) {
      const request = deferred<any>(); calls.push({ command, version: args.version, request }); return request.promise;
    } },
  }, { console: { log() {}, error() {} } });
  let version = '1.3.75';
  let view = h.render(() => h.exports.VersionJumpNotification({ info: { previous_version: '1.3.74', current_version: version }, onClose() {} }));
  assert.match(content(view), /1.3.75/);
  version = '1.3.76'; h.flush();
  assert.deepEqual(calls.map((call) => [call.command, call.version]), [
    ['get_bundled_release_notes', '1.3.75'], ['get_bundled_release_notes', '1.3.76'],
  ]);
  calls[1].request.resolve({ release_notes: '### Added\n- Current local notes', release_notes_zh: '' });
  await settlePromises(); h.flush();
  calls[0].request.resolve({ release_notes: '### Added\n- Old notes', release_notes_zh: '' });
  await settlePromises(); view = h.flush();
  assert.match(content(view), /Current local notes/);
  assert.doesNotMatch(content(view), /Old notes/);
  h.unmount();
});
