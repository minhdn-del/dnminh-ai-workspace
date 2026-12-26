import assert from 'node:assert/strict';
import test from 'node:test';
import { clampPercent } from './percent.ts';

test('percentages inside the range are kept as they are', () => {
  assert.equal(clampPercent(0), 0);
  assert.equal(clampPercent(62.5), 62.5);
  assert.equal(clampPercent(100), 100);
});

test('missing and out-of-range quota values never leave the bar', () => {
  assert.equal(clampPercent(Number.NaN), 0);
  assert.equal(clampPercent(-5), 0);
  assert.equal(clampPercent(140), 100);
  assert.equal(clampPercent(Number.POSITIVE_INFINITY), 100);
  assert.equal(clampPercent(Number.NEGATIVE_INFINITY), 0);
});
