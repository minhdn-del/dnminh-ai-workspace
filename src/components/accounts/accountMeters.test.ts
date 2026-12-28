import assert from 'node:assert/strict';
import test, { before } from 'node:test';
import i18n from 'i18next';
import { antigravityMeters, metersFromMetrics, quotaLeft, quotaUsed, refillClock } from './accountMeters';
import { quotaUsedText } from '../../utils/locale';

// A Monday at 14:00, local time like the text itself.
const now = new Date(2026, 11, 28, 14, 0).getTime();
const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();

before(async () => {
  await i18n.init({ lng: 'vi', resources: {} });
});

test('a refill time is only as long as it needs to be', () => {
  assert.equal(refillClock(at(28, 18, 55), now), '18:55');
  assert.equal(refillClock(at(29, 16, 55), now), 'thứ Ba');
  assert.equal(refillClock(at(31, 9, 5), now), 'thứ Năm');
  assert.equal(refillClock(new Date(2027, 0, 5, 9, 0).getTime(), now), '05/01');
});

test('a refill time reads seconds, milliseconds and ISO texts, and skips what it does not know', () => {
  assert.equal(refillClock(at(28, 18, 55) / 1000, now), '18:55');
  assert.equal(refillClock(new Date(at(28, 18, 55)).toISOString(), now), '18:55');
  for (const value of [null, undefined, '', 'soon', at(28, 13, 59)]) assert.equal(refillClock(value, now), '');
});

test('Codex windows keep their value, and one without a scale shows its text', () => {
  const [window, credits] = metersFromMetrics([
    { key: 'primary', label: '5h', percentage: 82, quotaClass: 'high', valueText: '82%', resetText: '4 giờ 55 phút', resetAt: at(28, 18, 55) / 1000 },
    { key: 'monthly_credits', label: 'Tín dụng', percentage: 0, quotaClass: 'neutral', valueText: 'Tín dụng: 12', showProgress: false, resetText: 'Đã đặt lại' },
  ], now);
  assert.deepEqual([window.label, window.percent, window.refill, window.text], ['5 giờ', 82, '18:55', undefined]);
  assert.deepEqual([credits.percent, credits.text, credits.note], [null, 'Tín dụng: 12', 'Đã đặt lại']);
});

test('Antigravity lists Gemini first and says when the week is used up', () => {
  const texts = { weeklyLimit: 'Đã hết hạn mức tuần', resetTitle: () => '' };
  const meters = antigravityMeters([
    { key: 'claude:5h', label: 'Claude (5h)', percentage: 40, resetTime: '', blockedByWeekly: true },
    { key: 'carbon:weekly', label: 'Gemini 4 Carbon (Weekly)', percentage: 70, resetTime: '' },
    { key: 'gemini:5h', label: 'Gemini (5h)', percentage: 92, resetTime: new Date(at(28, 18, 55)).toISOString() },
  ], texts, now);
  assert.deepEqual(meters.map((meter) => meter.label), ['Gemini 5 giờ', 'Claude 5 giờ', 'Gemini 4 Carbon 7 ngày']);
  assert.deepEqual([meters[0].refill, meters[1].percent, meters[1].note], ['18:55', 0, 'Đã hết hạn mức tuần']);
});

test('what is left is the same whichever way a meter counts', () => {
  assert.equal(quotaLeft({ percent: 30 }), 30);
  assert.equal(quotaLeft({ percent: 30, counts: 'used' }), 70);
  assert.equal(quotaLeft({ percent: null }), null);
});

test('a quota is shown as what has been used, whichever way a meter counts', () => {
  assert.equal(quotaUsed({ percent: 30 }), 70);
  assert.equal(quotaUsed({ percent: 30, counts: 'used' }), 30);
  assert.equal(quotaUsed({ percent: null }), null);
  assert.equal(quotaUsedText(82), 'đã dùng 18%');
});
