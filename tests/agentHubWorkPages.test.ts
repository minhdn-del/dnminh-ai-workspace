import test from 'node:test';
import assert from 'node:assert/strict';
import { standing } from '../src/pages/agentHub/coordination';
import { amount, when } from '../src/pages/agentHub/wording';
import type { Session } from '../src/pages/agentHub/hub';

const base: Session = { id: 'one', folder: 'D:/work/app', key: 'tk1', title: '', auto: false, network: false, access: 'agent', model: '', effort: '', running: false, step: '', draft: '', output: '', log: [] };
const you = { type: 'you', text: 'Làm đi' } as const, reply = { type: 'reply', text: 'Xong' } as const, error = { type: 'error', text: 'Hỏng' } as const;

test('a session stands under what it needs from the person', () => {
  const of = (change: Partial<Session>) => standing({ ...base, ...change });
  assert.deepEqual(of({ ticket: 't', running: true }), { group: 'ask', label: 'chờ bạn cho phép' });
  assert.deepEqual(of({ ticket: 't', running: true, question: { options: [], free: true, secret: false } }), { group: 'ask', label: 'chờ bạn trả lời' });
  assert.equal(of({ running: true, log: [you, error] }).group, 'busy', 'an earlier error does not matter while it works');
  assert.deepEqual(of({ log: [you, error] }), { group: 'ask', label: 'dừng vì lỗi' });
  assert.deepEqual(of({ log: [you, reply] }), { group: 'done', label: 'đã trả lời' });
  assert.deepEqual(of({ log: [you, reply], accepted: true }), { group: 'done', label: 'đã nghiệm thu' });
  assert.deepEqual(of({ log: [you, reply, { type: 'note', text: 'Đã đổi tài khoản' }] }), { group: 'done', label: 'đã trả lời' }, 'a note does not change how the turn ended');
  assert.deepEqual(of({ log: [you] }), { group: 'done', label: 'đã dừng' });
  assert.equal(of({ restored: 'error' }).group, 'ask', 'a conversation that is not loaded yet keeps how it ended');
  assert.deepEqual(of({}), { group: 'idle', label: 'chưa bắt đầu' });
  assert.deepEqual(of({ draft: 'Sửa' }), { group: 'idle', label: 'đang soạn tin' });
});

test('a moment is said the way people say it', () => {
  const now = new Date(2026, 11, 27, 9, 0).getTime();
  assert.equal(when(new Date(2026, 11, 27, 14, 5).getTime(), now), '14:05 hôm nay');
  assert.equal(when(new Date(2026, 11, 28, 0, 0).getTime(), now), '00:00 ngày mai');
  assert.equal(when(new Date(2026, 11, 26, 23, 59).getTime(), now), '23:59 hôm qua');
  assert.equal(when(new Date(2026, 11, 30, 7, 30).getTime(), now), '07:30, 30/12');
  assert.equal(when(new Date(2027, 0, 2, 7, 30).getTime(), now), '07:30, 02/01/2027');
});

test('large numbers are shortened, small ones are exact', () => {
  assert.equal(amount(840), '840');
  assert.equal(amount(48_000), '48 nghìn');
  assert.equal(amount(1_250_000), '1,3 triệu');
});
