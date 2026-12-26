import assert from 'node:assert/strict';
import test from 'node:test';
import { nextIndex } from './listNavigation.ts';

test('arrows move one step and wrap at both ends', () => {
  assert.equal(nextIndex('ArrowDown', 0, 3, 'vertical'), 1);
  assert.equal(nextIndex('ArrowDown', 2, 3, 'vertical'), 0);
  assert.equal(nextIndex('ArrowUp', 1, 3, 'vertical'), 0);
  assert.equal(nextIndex('ArrowUp', 0, 3, 'vertical'), 2);
});

test('only arrows along the axis are taken', () => {
  assert.equal(nextIndex('ArrowRight', 0, 3, 'vertical'), null);
  assert.equal(nextIndex('ArrowDown', 0, 3, 'horizontal'), null);
  assert.equal(nextIndex('ArrowRight', 0, 3, 'both'), 1);
  assert.equal(nextIndex('ArrowDown', 0, 3, 'both'), 1);
  assert.equal(nextIndex('ArrowLeft', 0, 3, 'both'), 2);
});

test('Home and End go to the first and last usable entry', () => {
  const disabled = (index: number) => index === 0 || index === 3;
  assert.equal(nextIndex('Home', 2, 4, 'vertical'), 0);
  assert.equal(nextIndex('End', 0, 4, 'vertical'), 3);
  assert.equal(nextIndex('Home', 2, 4, 'vertical', disabled), 1);
  assert.equal(nextIndex('End', 1, 4, 'vertical', disabled), 2);
});

test('disabled entries are skipped, also when wrapping', () => {
  const disabled = (index: number) => index === 1 || index === 3;
  assert.equal(nextIndex('ArrowDown', 0, 4, 'vertical', disabled), 2);
  assert.equal(nextIndex('ArrowDown', 2, 4, 'vertical', disabled), 0);
  assert.equal(nextIndex('ArrowUp', 0, 4, 'vertical', disabled), 2);
});

test('with nothing selected yet, arrows enter from the matching end', () => {
  assert.equal(nextIndex('ArrowDown', -1, 3, 'vertical'), 0);
  assert.equal(nextIndex('ArrowUp', -1, 3, 'vertical'), 2);
});

test('other keys, empty lists and fully disabled lists keep the default behaviour', () => {
  assert.equal(nextIndex('a', 0, 3, 'both'), null);
  assert.equal(nextIndex('Tab', 0, 3, 'both'), null);
  assert.equal(nextIndex('Home', -1, 0, 'vertical'), null);
  assert.equal(nextIndex('ArrowDown', 0, 2, 'vertical', () => true), null);
});
