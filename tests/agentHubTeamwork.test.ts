import {test} from 'node:test';
import assert from 'node:assert/strict';
import {metrics,type Measure} from '../src/pages/agentHub/teamwork';

test('measurements of delegated work are grouped per account, kind and model for the last 90 days',()=>{
  const batch=(who:string,ms:number,n=3):Measure[]=>Array.from({length:n},()=>({who,ms,kind:'Soát',slot:who,model:'same',ok:true,at:100}));
  const rows=[...batch('a',150),...batch('b',100),...batch('c',1,2)];
  rows[4].ok=false;rows[0].tokens=1200;
  const map=metrics(rows,101);
  const of=(who:string)=>map.get(JSON.stringify([who,'Soát','same']))!;
  assert.deepEqual([of('a').n,of('a').ok,of('a').ms,of('a').tokens,of('a').measured],[3,3,450,1200,1]);
  assert.deepEqual([of('b').n,of('b').ok],[3,2]);
  assert.equal(of('c').n,2);
  assert.equal(metrics(rows,100*86400000).size,0);
  assert.equal(metrics([{...rows[0],at:200}],101).size,0);
});
