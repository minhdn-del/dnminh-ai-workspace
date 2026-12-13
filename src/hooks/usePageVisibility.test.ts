import assert from 'node:assert/strict';
import test from 'node:test';
import { loadHookModule } from '../../tests/helpers/reactHookHarness';

test('kept pages stop UI reads when inactive or minimized and resume on visibility', () => {
  const listeners = new Set<() => void>();
  const document = {
    visibilityState: 'visible',
    addEventListener(_type: string, callback: () => void) { listeners.add(callback); },
    removeEventListener(_type: string, callback: () => void) { listeners.delete(callback); },
  };
  const module = loadHookModule(new URL('./usePageVisibility.ts', import.meta.url), {}, { document });
  let active = false;
  const render = () => module.render(() => module.exports.usePageVisibility(active));
  assert.equal(render(), false);
  assert.equal(listeners.size, 0);
  active = true;
  assert.equal(render(), true);
  assert.equal(listeners.size, 1);
  document.visibilityState = 'hidden';
  listeners.forEach((callback) => callback());
  assert.equal(module.flush(), false);
  document.visibilityState = 'visible';
  listeners.forEach((callback) => callback());
  assert.equal(module.flush(), true);
  active = false;
  assert.equal(render(), false);
  assert.equal(listeners.size, 0);
  document.visibilityState = 'hidden';
  active = true;
  assert.equal(render(), false);
  module.unmount();
  assert.equal(listeners.size, 0);
});
