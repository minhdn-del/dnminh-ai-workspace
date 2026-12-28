import assert from 'node:assert/strict';
import test from 'node:test';
import {helpersOf, limit, progressOf, startProgress, type ActivityEvent} from '../src/pages/agentHub/activity';
import {summary} from '../src/pages/agentHub/stages';

const helper = (item: string, state: ActivityEvent['state'], text = '', detail?: string): ActivityEvent => ({type: 'helper', item, state, text, detail});
function turn() {
  const line = {}, feed = startProgress(line);
  return {line, feed, seen: () => helpersOf([line]).map(h => [h.name, h.state, h.now || h.report || ''].join(' | '))};
}

test('a helper is one entry from its start to its report, with what it is doing', () => {
  const {feed, seen} = turn();
  feed.event('', helper('t1', 'started', 'Soát bảo mật'));
  assert.deepEqual(seen(), ['Soát bảo mật | working | ']);
  feed.event('', helper('t1', 'output', 'Mở https://learn.microsoft.com'));
  assert.deepEqual(seen(), ['Soát bảo mật | working | Mở https://learn.microsoft.com']);
  feed.event('', {type: 'activity', state: 'started', item: 'c1', text: '$ npm test', kind: 'command'});
  feed.event('', helper('t1', 'ended', '', 'Không có lỗi.'));
  assert.deepEqual(seen(), ['Soát bảo mật | done | Không có lỗi.']);
  assert.equal(feed.snapshot().rows.length, 2);
  // Asked for more, it goes on in the same place.
  feed.event('', helper('t1', 'started'));
  assert.deepEqual(seen(), ['Soát bảo mật | working | ']);
  feed.event('', helper('t1', 'failed', '', 'Hết hạn mức'));
  assert.deepEqual(seen(), ['Soát bảo mật | failed | Hết hạn mức']);
});

test('those at work come first, and none is left "working" once the turn is over', () => {
  const {feed, seen} = turn();
  feed.event('', helper('a', 'started', 'Một')); feed.event('', helper('b', 'started', 'Hai')); feed.event('', helper('c', 'started'));
  feed.event('', helper('b', 'ended', '', 'Xong'));
  assert.deepEqual(seen().map(row => row.split(' | ').slice(0, 2).join(' ')), ['Phiên con working', 'Một working', 'Hai done']);
  feed.event('', helper('zz', 'output', 'không ai biết'));
  feed.finish('stopped');
  assert.deepEqual(seen().map(row => row.split(' | ')[1]), ['stopped', 'done', 'stopped']);
});

test('a long turn does not push its helpers out', () => {
  const {line, feed, seen} = turn();
  feed.event('', helper('a', 'started', 'Một'));
  for (let i = 0; i < limit + 40; i++) feed.event('', {type: 'activity', state: 'started', item: 'c' + i, text: '$ lệnh ' + i, kind: 'command'});
  feed.event('', helper('a', 'ended', '', 'Xong'));
  assert.deepEqual(seen(), ['Một | done | Xong']);
  assert.ok(progressOf(line)!.snapshot().rows.length <= limit + 1);
});

test('the line for a stretch of work counts the helpers it opened', () => {
  const {feed} = turn();
  feed.event('', helper('a', 'started', 'Một'));
  feed.event('', {type: 'activity', state: 'started', item: 'c', text: 'Nhắn phiên con', kind: 'agent'});
  assert.equal(summary(feed.snapshot().rows), 'Đã mở 1 phiên con, dùng công cụ 1 lần');
});
