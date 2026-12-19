import {test} from 'node:test';
import assert from 'node:assert/strict';
import {elapsed,progressOf,startProgress} from '../src/pages/agentHub/activity';

test('progress belongs to a prompt, is observable and never serialized into it',()=>{
  const prompt={type:'you',text:'đọc'};
  const feed=startProgress(prompt);
  let updates=0;
  const off=feed.subscribe(()=>updates++);
  feed.event('TK2',{type:'commentary',text:'Đang rà soát'});
  feed.event('TK2',{type:'delta',text:'partial'});
  feed.event('TK2',{type:'approval',text:'private command'});
  off();
  feed.event('TK2',{type:'decision',text:'Đã cho phép một lần'});
  assert.equal(updates,2);
  assert.equal(progressOf(prompt),feed);
  assert.equal(progressOf({...prompt}),undefined);
  assert.equal(feed.snapshot().rows[0].kind,'note');
  assert.doesNotMatch(JSON.stringify(feed.snapshot()),/private|partial/);
  assert.deepEqual(Object.keys(prompt),['type','text']);
});

test('parallel tasks finish independently, late events cannot revive stopped runs',()=>{
  const feed=startProgress({});
  const start={type:'activity',text:'Chạy lệnh',state:'started' as const,item:'abc'};
  feed.event('TK1',start);
  feed.event('TK2',start);
  feed.event('TK2',{...start,state:'failed'});
  feed.event('TK1',{...start,state:'ended'});
  assert.deepEqual(feed.snapshot().rows.map(row=>row.kind),['done','error']);
  feed.finish('stopped');
  const result=feed.snapshot();
  feed.add('TK1','late');
  feed.finish('finished');
  assert.equal(feed.snapshot(),result);
  assert.equal(result.phase,'stopped');
  assert.ok(result.ended);
});

test('long runs keep the most recent 80 steps, and the elapsed label freezes at the end',()=>{
  const feed=startProgress({});
  for(let i=0;i<90;i++)feed.add('CEO',String(i));
  feed.finish('finished');
  assert.equal(feed.snapshot().rows.length,80);
  assert.equal(feed.snapshot().rows[0].text,'10');
  assert.equal(feed.snapshot().trimmed,true);
  assert.equal(elapsed(121000),'2 phút 1 giây');
});
