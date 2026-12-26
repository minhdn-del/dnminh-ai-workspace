import assert from 'node:assert/strict';
import test from 'node:test';
import { formatElapsedTime, formatTimeAgo } from './elapsedTime.ts';

const now = Date.parse('2026-12-26T10:00:00Z');
const ago = (seconds: number) => now / 1000 - seconds;

test('ages use the largest whole unit in the selected language', () => {
  assert.equal(formatElapsedTime(ago(5), 'vi', now), '1 phút');
  assert.equal(formatElapsedTime(ago(3 * 3600 + 120), 'vi', now), '3 giờ');
  assert.equal(formatElapsedTime(ago(15 * 86400), 'vi', now), '2 tuần');
  assert.equal(formatElapsedTime(ago(2 * 86400), 'en', now), '2d');
});

test('phrases describe recent, past and future timestamps', () => {
  assert.equal(formatTimeAgo(ago(5), 'vi', now), 'bây giờ');
  assert.equal(formatTimeAgo(ago(-30), 'vi', now), 'bây giờ');
  assert.equal(formatTimeAgo(ago(300), 'vi', now), '5 phút trước');
  assert.equal(formatTimeAgo(ago(86400), 'en', now), '1 day ago');
});
