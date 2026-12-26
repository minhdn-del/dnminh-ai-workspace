import assert from 'node:assert/strict';
import test from 'node:test';
import { placePopover } from './popoverPosition.ts';

const viewport = { width: 1000, height: 700 };
const panel = { width: 300, height: 200 };

test('the panel sits beside the anchor on the asked side and edge', () => {
  const anchor = { left: 400, top: 300, width: 100, height: 36 };
  assert.deepEqual(placePopover(anchor, panel, viewport, 'bottom-start'), { left: 400, top: 344, side: 'bottom' });
  assert.deepEqual(placePopover(anchor, panel, viewport, 'bottom-end'), { left: 200, top: 344, side: 'bottom' });
  assert.deepEqual(placePopover(anchor, panel, viewport, 'top-start'), { left: 400, top: 92, side: 'top' });
});

test('it flips when the asked side is too short and the other has more room', () => {
  const low = { left: 400, top: 640, width: 100, height: 36 };
  assert.equal(placePopover(low, panel, viewport, 'bottom-start').side, 'top');
  const high = { left: 400, top: 20, width: 100, height: 36 };
  assert.equal(placePopover(high, panel, viewport, 'top-start').side, 'bottom');
});

test('it keeps the asked side when the other side is even shorter', () => {
  const anchor = { left: 400, top: 300, width: 100, height: 36 };
  const tall = { width: 300, height: 600 };
  assert.equal(placePopover(anchor, tall, viewport, 'bottom-start').side, 'bottom');
});

test('it never leaves the window, and an oversized panel keeps its start visible', () => {
  const right = { left: 950, top: 300, width: 40, height: 36 };
  assert.equal(placePopover(right, panel, viewport, 'bottom-start').left, 692);
  const left = { left: 10, top: 300, width: 40, height: 36 };
  assert.equal(placePopover(left, panel, viewport, 'bottom-end').left, 8);
  const huge = placePopover(left, { width: 2000, height: 2000 }, viewport, 'bottom-start');
  assert.deepEqual([huge.left, huge.top], [8, 8]);
});
