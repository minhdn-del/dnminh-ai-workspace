import assert from 'node:assert/strict';
import test from 'node:test';
import { foldText, rankCommands, type CommandItem } from './commandSearch.ts';

const items: CommandItem[] = [
  { id: 'handover', label: 'Đọc ghi chú bàn giao', kind: 'Phiên' },
  { id: 'accounts', label: 'Tài khoản', kind: 'Mục', keywords: 'Claude Codex Antigravity' },
  { id: 'settings', label: 'Cài đặt', kind: 'Mục' },
  { id: 'theme', label: 'Đổi nền sáng, tối', kind: 'Cài đặt' },
  { id: 'motion', label: 'Giảm chuyển động', kind: 'Cài đặt' },
];

const search = (query: string, limit = 7) => rankCommands(items, query, limit).map((item) => item.id);

test('folding removes Vietnamese marks, including both cases of đ', () => {
  assert.equal(foldText('Cài đặt'), 'cai dat');
  assert.equal(foldText('ĐỔI NỀN'), 'doi nen');
  assert.equal(foldText('Đường ngưỡng'), 'duong nguong');
  assert.equal(foldText('Cài đặt'.normalize('NFD')), 'cai dat');
});

test('typing without marks finds the marked label', () => {
  assert.equal(search('cai dat')[0], 'settings');
  assert.deepEqual(search('doc ghi'), ['handover']);
  assert.deepEqual(search('DOI NEN'), ['theme']);
});

test('typing with marks works for composed and decomposed input', () => {
  assert.equal(search('Cài đặt')[0], 'settings');
  assert.equal(search('Cài đặt'.normalize('NFD'))[0], 'settings');
});

test('every typed word must match, in any order and across punctuation', () => {
  assert.deepEqual(search('toi sang'), ['theme']);
  assert.deepEqual(search('sang toi'), ['theme']);
  assert.deepEqual(search('sang khoan'), []);
});

test('the label wins over the kind and hidden keywords', () => {
  assert.deepEqual(search('cai dat'), ['settings', 'theme', 'motion']);
  assert.deepEqual(search('codex'), ['accounts']);
});

test('a label starting with the query comes before one containing it', () => {
  const found = rankCommands([
    { id: 'inside', label: 'Mở phiên cũ' },
    { id: 'middle', label: 'Siêuphiên' },
    { id: 'start', label: 'Phiên mới' },
  ], 'phien', 7);
  assert.deepEqual(found.map((item) => item.id), ['start', 'inside', 'middle']);
});

test('matching marks break a tie, otherwise the given order stays', () => {
  const pair = [{ id: 'cai', label: 'Cái kho' }, { id: 'cài', label: 'Cài thêm' }];
  assert.deepEqual(rankCommands(pair, 'cài', 7).map((item) => item.id), ['cài', 'cai']);
  assert.deepEqual(rankCommands(pair, 'cai', 7).map((item) => item.id), ['cai', 'cài']);
});

test('an empty query lists the first items and the limit always holds', () => {
  assert.deepEqual(search('', 2), ['handover', 'accounts']);
  assert.deepEqual(search('   ', 2), ['handover', 'accounts']);
  assert.deepEqual(search('cai dat', 1), ['settings']);
});
