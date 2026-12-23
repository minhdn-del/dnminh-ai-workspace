import test from 'node:test';
import assert from 'node:assert/strict';
import {clean,ready,dependencies,approvedInputs,accountKey,reserveTurn,room,type Card} from '../src/pages/agentHub/operations';
import type {Identity} from '../src/pages/agentHub/hub';

const raw:Card={id:'b',goal:'work',at:1,folder:'D:/project-1',attempt:0,status:'pending'};
test('all prerequisites must be accepted in the same folder, and their results reach the AI with secrets masked',()=>{
 const parents=Array.from({length:8},(_,i):Card=>({...raw,id:String(i),goal:'G'.repeat(500),result:'source'+i+' password=secretValue '+'y'.repeat(4000),status:'done'}));
 const task={...raw,goal:'z'.repeat(6000),feedback:'f'.repeat(600),after:'0',depends:parents.map(p=>p.id)};
 assert.equal(dependencies(task).length,8);
 assert.equal(ready(task,parents),true);
 const text=approvedInputs(task,parents);
 assert.ok(text.length<=26000&&!text.includes('secretValue'));
 for(let i=0;i<8;i++){
  assert.ok(text.includes('source'+i));
  for(const change of [{status:'review' as const},{folder:'D:/project-2'}]){
   const rows=parents.map((p,j)=>i===j?{...p,...change}:p);
   assert.equal(ready(task,rows),false);assert.throws(()=>approvedInputs(task,rows));
  }
 }
});
test('duplicate slots share a budget, provider accounts remain separate, and no limit exists until the user sets one',()=>{
 const a={kind:'codex',email:'One@company.test',slot:'tk1'} as Identity;
 assert.equal(accountKey(a),accountKey({...a,email:'one@company.test',slot:'tk4'}));
 assert.notEqual(accountKey(a),accountKey({...a,kind:'claude'}));
 assert.equal(room(100000),true);
 assert.equal(reserveTurn(a),'');
});
test('only a completed dependency in the same project can unlock the next task',()=>{
 const task:Card={...raw,after:'a'};
 for(const status of ['blocked','review','running','pending'] as const)
  assert.equal(ready(task,[{...raw,id:'a',status}]),false);
 assert.equal(ready(task,[]),false);
 assert.equal(ready(task,[{...raw,id:'a',status:'done',folder:'D:/other'}]),false);
 assert.equal(ready(task,[{...raw,id:'a',status:'done'}]),true);
});
test('a future task or an interrupted attempt cannot be started early',()=>{
 assert.equal(ready({...raw,due:Date.now()+50000},[]),false);
 assert.equal(ready({...raw,due:Date.now()-1},[]),true);
 assert.equal(ready({...raw,status:'blocked'},[]),false);
 assert.equal(ready({...raw,status:'done'},[]),false);
});
test('mask typical credentials before a report is shared',()=>{
 for(const text of ['password=example-secret','api_key: example-secret','access_token=example-secret','Bearer example-secret','mật khẩu: example-secret'])
  assert.equal(clean(text).includes('example-secret'),false);
});
