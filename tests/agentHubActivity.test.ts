import {test} from 'node:test';
import assert from 'node:assert/strict';
import {elapsed,limit,progressOf,startProgress} from '../src/pages/agentHub/activity';

test('progress belongs to a prompt, is observable and never serialized into it',()=>{
  const prompt={type:'you',text:'đọc'};
  const feed=startProgress(prompt);
  let updates=0;
  const off=feed.subscribe(()=>updates++);
  feed.event('TK2',{type:'commentary',text:'Đang rà soát'});
  feed.event('TK2',{type:'delta',text:'partial'});
  feed.event('TK2',{type:'approval',text:'$ npm install'});
  off();
  feed.event('TK2',{type:'decision',text:'Đã cho phép một lần'});
  assert.equal(updates,2);
  assert.equal(progressOf(prompt),feed);
  assert.equal(progressOf({...prompt}),undefined);
  assert.equal(feed.snapshot().rows[0].kind,'note');
  // The answer itself streams into the chat, not into the progress list.
  assert.doesNotMatch(JSON.stringify(feed.snapshot()),/partial/);
  assert.deepEqual(Object.keys(prompt),['type','text']);
});

test('the list shows what the AI really did: the command, its output, its thinking and what it asked for',()=>{
  const feed=startProgress({});
  feed.event('TK1',{type:'thinking',text:'Xem cấu trúc dự án'});
  feed.event('TK1',{type:'activity',text:'$ npm test',state:'started',item:'c1',detail:'Tại D:/app'});
  feed.event('TK1',{type:'activity',text:'',state:'failed',item:'c1',detail:'Mã thoát 1\n2 failed'});
  feed.event('TK1',{type:'approval',text:'$ npm install\nTại D:/app'});
  feed.event('TK1',{type:'commentary',text:'x'.repeat(1500)});
  const rows=feed.snapshot().rows;
  assert.deepEqual(rows.map(r=>r.kind),['think','error','waiting','note']);
  assert.deepEqual([rows[1].text,rows[1].detail],['$ npm test','Mã thoát 1\n2 failed']);
  assert.deepEqual([rows[2].text,rows[2].detail],['Chờ bạn duyệt','$ npm install\nTại D:/app']);
  assert.equal(rows[3].text.length,1200);
  assert.equal(rows[3].detail?.length,1500);
  // A result for a row that is no longer listed adds nothing.
  feed.event('TK1',{type:'activity',text:'',state:'ended',item:'gone',detail:'ok'});
  assert.equal(feed.snapshot().rows.length,4);
  // A question is waited on as a question, not as a permission.
  feed.event('TK1',{type:'approval',text:'Dùng cơ sở dữ liệu nào?',options:[{label:'SQLite',detail:'Một tệp'}]});
  assert.deepEqual([feed.snapshot().rows[4].text,feed.snapshot().rows[4].detail],['Chờ bạn trả lời','Dùng cơ sở dữ liệu nào?']);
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

test('long runs keep the most recent steps, and the elapsed label freezes at the end',()=>{
  const feed=startProgress({});
  for(let i=0;i<limit+10;i++)feed.add('TK1',String(i));
  feed.finish('finished');
  assert.equal(limit,200);
  assert.equal(feed.snapshot().rows.length,limit);
  assert.equal(feed.snapshot().rows[0].text,'10');
  assert.equal(feed.snapshot().trimmed,true);
  assert.equal(elapsed(121000),'2 phút 1 giây');
});
