import {test} from 'node:test';
import assert from 'node:assert/strict';
import {progressOf,startProgress} from '../src/pages/agentHub/activity';
import {keep,pack,recall,unpack} from '../src/pages/agentHub/memory';
import type {Line} from '../src/pages/agentHub/workspace';

test('a conversation is stored with what the AI did in each turn, and comes back as it was shown',()=>{
  const prompt:Line={type:'you',text:'Chạy kiểm thử'};
  const log:Line[]=[prompt,{type:'reply',text:'Đã chạy: 2 đạt.'},{type:'note',text:'Đã giao 1 phần việc',detail:'{"delegate":[]}'}];
  const feed=startProgress(prompt);
  feed.event('',{type:'activity',state:'started',kind:'command',text:'$ npm test',item:'c1'});
  feed.event('',{type:'activity',state:'ended',text:'',item:'c1',detail:'x'.repeat(9000)+'2 passed'});
  feed.event('',{type:'commentary',text:'Kiểm thử đạt.'});
  feed.finish('finished');
  const saved=JSON.parse(JSON.stringify(pack('s1',log)));
  assert.deepEqual([saved.id,saved.log.length,saved.turns.length,saved.turns[0][0]],['s1',3,1,0]);
  // Long output is stored by its end, where the result is.
  assert.equal(saved.turns[0][1].rows[0].detail.length,6000);
  assert.ok(saved.turns[0][1].rows[0].detail.endsWith('2 passed'));
  const back=unpack(saved);
  assert.deepEqual(back,log);
  assert.notEqual(back[0],prompt);
  const steps=progressOf(back[0])!.snapshot();
  assert.deepEqual([steps.phase,steps.rows.map(r=>r.kind),steps.rows[0].tool],['finished',['done','note'],'command']);
  assert.equal(progressOf(back[1]),undefined);
});

test('a turn cut off by a restart is shown as stopped, and damaged records are left out',()=>{
  const prompt:Line={type:'you',text:'Làm dở'};
  const feed=startProgress(prompt);
  feed.event('',{type:'activity',state:'started',kind:'command',text:'$ sleep 60',item:'c1'});
  const back=unpack(JSON.parse(JSON.stringify(pack('s2',[prompt]))));
  assert.equal(progressOf(back[0])!.snapshot().phase,'stopped');
  assert.deepEqual(unpack(undefined),[]);
  assert.deepEqual(unpack({log:'no'}),[]);
  assert.deepEqual(unpack({log:[{type:'you',text:'a'},{type:'other',text:'b'},null,{type:'reply',text:3}],turns:[[5,{}],['x'],[0,{rows:[{text:1}]}]]}),[{type:'you',text:'a'}]);
});

test('without a database, as in this test, keeping and recalling do nothing and do not fail',async()=>{
  await keep('s3',[{type:'you',text:'a'}]);
  await keep('s3',[]);
  assert.deepEqual(await recall('s3'),[]);
});

test('the next step left by an answer is kept, and a damaged one is dropped', ()=>{
  const next={summary:'Đã sửa phí giao.',ask:'Chạy thử luôn nhé?',actions:['Chạy thử','Để sau']};
  assert.deepEqual(unpack(JSON.parse(JSON.stringify(pack('s3',[{type:'reply',text:'Xong.',next}])))),[{type:'reply',text:'Xong.',next}]);
  assert.deepEqual(unpack({log:[{type:'reply',text:'a',next:{actions:['x']}},{type:'reply',text:'b',next:'y'}]}),[{type:'reply',text:'a'},{type:'reply',text:'b'}]);
});
