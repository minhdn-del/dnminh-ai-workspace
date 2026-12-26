import {test} from 'node:test';
import assert from 'node:assert/strict';
import {cutAt,liveText,revealed,setLiveText,settled,splitBlocks,watchLiveText} from '../src/pages/agentHub/liveText';

test('text arriving in clumps is shown at an even pace and never falls far behind',()=>{
  // Codex sends about twelve characters every 60 ms, four pieces at a time.
  let target=0,shown=0;
  const steps:number[]=[];
  for(let frame=0;frame<240;frame++){
    if(frame%4===0)target+=12;
    const next=revealed(shown,target,16);
    steps.push(next-shown);shown=next;
  }
  const steady=steps.slice(60);
  assert.ok(Math.max(...steady)<=6,'largest step '+Math.max(...steady));
  assert.ok(steady.filter(step=>step===0).length===0,'no frame stands still');
  assert.ok(target-shown<45,'behind by '+(target-shown));
});
test('the pace ends on the last character and a long wait is caught up at once',()=>{
  let shown=0;
  for(let frame=0;frame<200&&shown<30;frame++)shown=revealed(shown,30,16);
  assert.equal(shown,30);
  assert.equal(revealed(10,10,16),10);
  assert.equal(revealed(40,10,16),10);
  // A window that was hidden, or a whole answer arriving in one piece, is not typed out.
  assert.equal(revealed(0,5000,16),5000);
});
test('a cut never splits an emoji or a Vietnamese letter from its marks',()=>{
  const emoji='a👍b',marked='e\u0323\u0302m';
  assert.equal(cutAt(emoji,2),3);
  assert.equal(cutAt(emoji,1),1);
  assert.equal(cutAt(marked,1),3);
  assert.equal(cutAt(marked,99),marked.length);
});
test('marks still being written are not shown as raw signs',()=>{
  assert.equal(settled('Giá **mới'),'Giá **mới**');
  assert.equal(settled('Giá **'),'Giá');
  assert.equal(settled('Sửa `phi-giao'),'Sửa `phi-giao`');
  assert.equal(settled('Xem [trang](https://exa'),'Xem trang');
  assert.equal(settled('Đoạn một\n-'),'Đoạn một');
  assert.equal(settled('Đoạn một\n\n##'),'Đoạn một');
  assert.equal(settled('Đủ **đậm** và `mã`.'),'Đủ **đậm** và `mã`.');
});
test('a table appears once it is a table, and code is left as it is',()=>{
  assert.equal(settled('Bảng giá:\n\n| Quận | Phí |'),'Bảng giá:');
  assert.equal(settled('Bảng giá:\n\n| Quận | Phí |\n|---|-'),'Bảng giá:');
  const table='Bảng giá:\n\n| Quận | Phí |\n|---|---|\n| 1 | 20';
  assert.equal(settled(table),table);
  const code='```ts\nconst a = b ** 2; // `x\n| a';
  assert.equal(settled(code),code);
});
test('finished blocks keep the same text while the last one grows',()=>{
  const answer='# Phí giao\n\nMột đoạn **đậm**.\n\n- một\n- hai\n\n```ts\nconst a = 1;\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nKết.';
  let blocks=splitBlocks('');
  const seen:string[][]=[];
  for(let n=1;n<=answer.length;n++){blocks=splitBlocks(answer.slice(0,n),blocks);seen.push(blocks.raw)}
  assert.equal(seen[seen.length-1].join(''),answer);
  // Once a block has two others after it, it never changes again, so it is never drawn again.
  for(let n=1;n<seen.length;n++)for(let i=0;i<seen[n-1].length-2;i++)assert.equal(seen[n][i],seen[n-1][i]);
  assert.ok(blocks.at>0,'the start is not read again');
  // An answer that starts over is read from the start.
  assert.deepEqual(splitBlocks('Khác hẳn',blocks).raw,['Khác hẳn']);
});
test('only the session whose answer grows is told about it',()=>{
  const told:string[]=[];
  const off=watchLiveText('a',()=>told.push('a'));
  watchLiveText('b',()=>told.push('b'));
  setLiveText('a','Xin');setLiveText('a','Xin');setLiveText('a','Xin chào');
  assert.deepEqual(told,['a','a']);
  assert.equal(liveText('a'),'Xin chào');
  off();setLiveText('a','');
  assert.equal(liveText('a'),'');
  assert.deepEqual(told,['a','a']);
});
