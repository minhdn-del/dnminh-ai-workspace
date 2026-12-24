import {test} from 'node:test';
import assert from 'node:assert/strict';
import {changed,elapsed,limit,progressOf,setStepsView,startProgress,stepsView,watchStepsView} from '../src/pages/agentHub/activity';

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
  // What the AI said is kept whole: it is shown as a message, not as a one-line label.
  assert.equal(rows[3].text.length,1500);
  assert.equal(rows[3].detail,undefined);
  assert.equal(rows[1].tool,'tool');
  // A result for a row that is no longer listed adds nothing.
  feed.event('TK1',{type:'activity',text:'',state:'ended',item:'gone',detail:'ok'});
  assert.equal(feed.snapshot().rows.length,4);
  // A question is waited on as a question, not as a permission.
  feed.event('TK1',{type:'approval',text:'Dùng cơ sở dữ liệu nào?',options:[{label:'SQLite',detail:'Một tệp'}]});
  assert.deepEqual([feed.snapshot().rows[4].text,feed.snapshot().rows[4].detail],['Chờ bạn trả lời','Dùng cơ sở dữ liệu nào?']);
  // The answer is written on the question it belongs to, and the question stays readable.
  feed.event('TK1',{type:'decision',text:'Đã trả lời: SQLite'});
  const answered=feed.snapshot().rows;
  assert.equal(answered.length,5);
  assert.deepEqual([answered[4].kind,answered[4].text,answered[4].detail],['info','Đã trả lời: SQLite','Dùng cơ sở dữ liệu nào?']);
  assert.equal(answered[2].kind,'waiting');
  // A decision with no question before it is still noted.
  feed.event('TK9',{type:'decision',text:'Đã cho phép một lần'});
  assert.deepEqual([feed.snapshot().rows[5].kind,feed.snapshot().rows[5].source],['step','TK9']);
});

test('a running command shows what it has printed so far, and passing states leave no row',()=>{
  const feed=startProgress({});
  feed.event('',{type:'status',text:'Đang suy nghĩ'});
  assert.deepEqual([feed.snapshot().rows.length,feed.snapshot().status],[0,'Đang suy nghĩ']);
  feed.event('',{type:'activity',text:'$ npm test',state:'started',item:'c1',kind:'command',detail:'Tại D:/app'});
  // The next thing that happens replaces the passing state.
  assert.equal(feed.snapshot().status,'');
  feed.event('',{type:'activity',text:'',state:'output',item:'c1',detail:'1 passed'});
  let row=feed.snapshot().rows[0];
  // Still running: the output changed, the state did not.
  assert.deepEqual([row.kind,row.tool,row.item,row.detail,row.end],['step','command','c1','1 passed',undefined]);
  const same=feed.snapshot();
  feed.event('',{type:'activity',text:'',state:'output',item:'gone',detail:'x'});
  feed.event('',{type:'activity',text:'',state:'output',item:'c1',detail:'  '});
  feed.event('',{type:'activity',text:'',state:'output',item:'c1',detail:'1 passed'});
  assert.equal(feed.snapshot(),same);
  feed.event('',{type:'activity',text:'',state:'ended',item:'c1',detail:'2 passed'});
  row=feed.snapshot().rows[0];
  assert.deepEqual([row.kind,row.tool,row.item,row.detail,row.n],['done','command',undefined,'2 passed',0]);
  assert.ok(row.end!>=row.at);
  // An edit is counted from its diff.
  assert.deepEqual(changed('update a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -1 +1,2 @@\n-x\n+y\n+z'),{added:2,removed:1});
  assert.deepEqual(changed(undefined),{added:0,removed:0});
});

test('the plan is one checklist an AI: an update replaces it and brings it down to where the work is',()=>{
  const feed=startProgress({});
  const steps=[{text:'Viết test',status:'doing' as const},{text:'Chạy test',status:'todo' as const}];
  feed.event('',{type:'plan',text:'Kế hoạch · 0/2 bước · Viết test',steps});
  feed.event('',{type:'commentary',text:'Đã viết xong test.'});
  feed.event('TK2',{type:'plan',text:'Kế hoạch · 0/1 bước',steps:[{text:'Rà soát',status:'todo'}]});
  assert.deepEqual(feed.snapshot().rows.map(r=>r.kind+r.source),['plan','note','planTK2']);
  // Nothing changed: the list stays where it is.
  const same=feed.snapshot();
  feed.event('',{type:'plan',text:'Kế hoạch · 0/2 bước · Viết test',steps:steps.map(step=>({...step}))});
  assert.equal(feed.snapshot(),same);
  feed.event('',{type:'plan',text:'Kế hoạch · 1/2 bước · Chạy test',steps:[{text:'Viết test',status:'done'},{text:'Chạy test',status:'doing'}]});
  const rows=feed.snapshot().rows;
  assert.deepEqual(rows.map(r=>r.kind+r.source),['note','planTK2','plan']);
  assert.deepEqual(rows[2].steps?.map(step=>step.status),['done','doing']);
  // The other AI's list was not touched, and every row keeps a number of its own.
  assert.equal(rows[1].steps?.[0].text,'Rà soát');
  assert.equal(new Set(rows.map(r=>r.n)).size,3);
  // A plan with no steps is only a remark.
  feed.event('',{type:'plan',text:'Kế hoạch · 0/0 bước',steps:[]});
  assert.equal(feed.snapshot().rows[3].kind,'step');
});

test('a saved turn comes back as it ended, and the view choice is one for every session',()=>{
  const first=startProgress({});
  first.event('',{type:'activity',text:'$ ls',state:'started',item:'a',kind:'command'});
  first.event('',{type:'commentary',text:'Xong.'});
  const saved=JSON.parse(JSON.stringify(first.snapshot()));
  const prompt={};
  const back=startProgress(prompt,saved);
  // It was cut off while running, so it is shown as stopped and takes no more events.
  assert.equal(back.snapshot().phase,'stopped');
  // It ended when its last step did: its duration does not go on counting after a restart.
  assert.equal(back.snapshot().ended,saved.rows[1].at);
  back.add('','late');
  assert.equal(back.snapshot().rows.length,2);
  assert.equal(progressOf(prompt),back);
  let seen=0;
  const off=watchStepsView(()=>seen++);
  assert.equal(stepsView(),'full');
  setStepsView('brief');setStepsView('brief');
  assert.deepEqual([stepsView(),seen],['brief',1]);
  off();setStepsView('full');
  assert.deepEqual([stepsView(),seen],['full',1]);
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
  assert.equal(limit,500);
  assert.equal(feed.snapshot().rows.length,limit);
  assert.equal(feed.snapshot().rows[0].text,'10');
  assert.equal(feed.snapshot().trimmed,true);
  assert.equal(elapsed(121000),'2 phút 1 giây');
});
