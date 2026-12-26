import test from 'node:test';
import assert from 'node:assert/strict';

let calls = 0;
let answer: () => unknown = () => ({ui_scale: 1, n: calls});
Object.assign(globalThis, {window: globalThis, __TAURI_INTERNALS__: {invoke: async (command: string) => {
  assert.equal(command, 'get_general_config');
  calls++;
  return answer();
}}});
const load = () => import('../src/utils/generalConfig');
const later = () => new Promise(resolve => setTimeout(resolve, 2));

test('everyone who hears the same event shares one read of the settings', async () => {
  const {readGeneralConfig} = await load();
  calls = 0;
  const all = await Promise.all([1, 2, 3, 4, 5].map(() => readGeneralConfig<{ui_scale: number}>()));
  assert.equal(calls, 1);
  all[0].ui_scale = 9;
  assert.equal(all[1].ui_scale, 1, 'one reader changing its copy changes nobody else\'s');
});

test('a read asked for later sees the settings as they are then', async () => {
  const {readGeneralConfig} = await load();
  calls = 0;
  let open = () => {};
  answer = () => new Promise(resolve => { const n = calls; open = () => resolve({n}); });
  const first = readGeneralConfig<{n: number}>(), openFirst = open;
  await later();
  const second = readGeneralConfig<{n: number}>(), openSecond = open;
  openSecond(); openFirst();
  assert.deepEqual([(await first).n, (await second).n], [1, 2], 'the settings may have been saved in between');
});

test('a failed read is reported to each reader and is not remembered', async () => {
  const {readGeneralConfig} = await load();
  calls = 0; answer = () => { throw new Error('hỏng'); };
  const both = await Promise.allSettled([readGeneralConfig(), readGeneralConfig()]);
  assert.deepEqual(both.map(r => r.status), ['rejected', 'rejected']);
  await later();
  answer = () => ({ok: true});
  assert.deepEqual(await readGeneralConfig(), {ok: true});
  assert.equal(calls, 2);
});
