import assert from 'node:assert/strict';
import test from 'node:test';
import { withUsageReadDeadline } from './usageReadDeadline';

test('read deadline preserves success and source errors', async () => {
  assert.equal(await withUsageReadDeadline(Promise.resolve(12), 100), 12);
  const source = new Error('fixture');
  await assert.rejects(withUsageReadDeadline(Promise.reject(source), 100), (error) => error === source);
});

test('a hung native read stops waiting without pretending to cancel the native task', async () => {
  let complete!: (value: number) => void;
  const native = new Promise<number>((resolve) => { complete = resolve; });
  await assert.rejects(withUsageReadDeadline(native, 5), /quá thời gian chờ/);
  complete(42);
  assert.equal(await native, 42);
});
