import assert from 'node:assert/strict';
import test from 'node:test';
import { nextIndex, typedIndex } from './listNavigation.ts';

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

test('typing a letter steps through the labels that start with it', () => {
  const labels = ['Thấp', 'Vừa', 'Cao', 'Tối đa'];
  assert.equal(typedIndex('t', -1, labels), 0);
  assert.equal(typedIndex('t', 0, labels), 3);
  assert.equal(typedIndex('tt', 3, labels), 0);
  assert.equal(typedIndex('c', 2, labels), 2);
});

test('typing more letters finds the label without needing its marks', () => {
  const labels = ['Thấp', 'Vừa', 'Đóng app', 'Tối đa'];
  assert.equal(typedIndex('to', 0, labels), 3);
  assert.equal(typedIndex('dong', 0, labels), 2);
  assert.equal(typedIndex('tố', 0, labels), 3);
});

test('typing ignores disabled entries and text that matches nothing', () => {
  const labels = ['Opus', 'Sonnet', 'Haiku'];
  assert.equal(typedIndex('o', -1, labels, (index) => index === 0), null);
  assert.equal(typedIndex('x', 0, labels), null);
  assert.equal(typedIndex(' ', 0, labels), null);
  assert.equal(typedIndex('o', -1, []), null);
});
