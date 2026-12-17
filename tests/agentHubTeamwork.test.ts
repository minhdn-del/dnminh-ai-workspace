import {test} from 'node:test';
import assert from 'node:assert/strict';
import {duplicate,splitFiles,metrics,prefer,relevant,type Measure} from '../src/pages/agentHub/teamwork';
import {monitor} from '../src/pages/agentHub/supervisor';

test('Split requires a trusted grant, two disjoint manifests and a reviewer',()=>{
  const tasks=(path:string)=>[{task:'FILES: src/a.ts\nfirst'},{task:'FILES: '+path+'\nsecond'},{task:'Review'}];
  assert.deepEqual(splitFiles('DN_SPLIT',tasks('b.md|c.md'),true),[['src/a.ts'],['b.md','c.md']]);
  assert.equal(splitFiles('',tasks('b.md'),true),undefined);
  assert.throws(()=>splitFiles('DN_SPLIT',tasks('b.md'),false));
  for(const path of ['SRC/a.ts','src','src/a.ts/b','C:/hi','../a','.git/config','.env','a|a','a\\b','con.txt','a./b','a|b|src/a.ts'])
    assert.throws(()=>splitFiles('DN_SPLIT',tasks(path),true),path);
  assert.throws(()=>splitFiles('DN_SPLIT',tasks('b.md').slice(0,2),true));
  assert.ok(duplicate(['Đọc  tệp  A!','đọc tệp a']));
  assert.ok(!duplicate(['ok','ok'],100));
});
test('Prefer comparable agents only after three observations, success first, then time',()=>{
  const batch=(who:string,ms:number,n=3):Measure[]=>Array.from({length:n},()=>({who,ms,kind:'Soát',slot:who,model:'same',ok:true,at:100}));
  const rows=[...batch('a',150),...batch('b',100),...batch('c',1,2)];
  const sort=()=>prefer(['a','c','b'],metrics(rows,101),x=>JSON.stringify([x,'Soát','same']));
  assert.deepEqual(sort(),['b','c','a']);
  rows[4].ok=false;
  assert.deepEqual(sort(),['a','c','b']);
  assert.equal(metrics(rows,100*86400000).size,0);
});
test('Retain newest approved result and retrieve older goal matches',()=>{
  const rows=['thuế quý','kho','mua','bán'].map((goal,at)=>({goal,at}));
  assert.deepEqual(relevant(rows,'báo cáo thuế').map(r=>r.goal),['bán','thuế quý','mua']);
});
test('Repeated progress labels do not suppress a stall',async()=>{
  let fired=0;
  const watch=monitor(()=>fired++,20);
  watch.beat('step','same');
  const id=setInterval(()=>watch.beat('step','same'),5);
  try{await new Promise(resolve=>setTimeout(resolve,50));assert.equal(fired,1)}
  finally{clearInterval(id);watch.close()}
});
