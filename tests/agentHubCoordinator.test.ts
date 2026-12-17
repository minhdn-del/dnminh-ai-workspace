import test from 'node:test';
import assert from 'node:assert/strict';
import {candidates,focusTarget,setProjectLead,readPlan,railOrder,projectKey,remaining,titleFrom} from '../src/pages/agentHub/coordination';
import {splitMessage,diffType} from '../src/pages/agentHub/messageParts';
import {canSend,type Session,type Identity} from '../src/pages/agentHub/hub';
const base:Session={id:'one',folder:'D:\\work\\app',key:'tk1',title:'',auto:false,network:false,mode:'read',model:'',effort:'',running:false,step:'',draft:'Do it',output:'',log:[]};
const acc:Identity={kind:'codex',slot:'tk1',email:'account@example.com',logged:true,installed:true,quota:[{minutes:300,used:40,reset:0},{minutes:10080,used:75,reset:0}]};
test('pinned lead is a choice per project, independent of the last pin and grid position',()=>{
 const rows=[base,{...base,id:'two',folder:'d:/Work/App/'},{...base,id:'three',folder:'D:/other/app'}];
 const a=setProjectLead(setProjectLead(rows,'two',true),'three',true);
 assert.deepEqual(a.filter(r=>r.lead).map(r=>r.id),['two','three']);
 assert.equal(focusTarget(a,base.folder)?.id,'two');
 assert.equal(focusTarget(a,rows[2].folder)?.id,'three');
 assert.deepEqual(a.map(s=>s.id),rows.map(s=>s.id));
 assert.equal(a[1].mode,'read');assert.equal(a[1].auto,false);assert.equal(a[1].network,false);
 assert.equal(projectKey('D:/work/app/'),projectKey(base.folder));
 assert.notEqual(projectKey('/repo/Test'),projectKey('/repo/test'));
});
test('two worktrees share one lead while preserving their paths',()=>{
 const repo={group:'D:/a/.git',root:'D:/a',head:'fa23',dirty:false,branch:'main',name:'a'};
 const a={...base,folder:'D:/a',repo,lead:true};
 const b={...base,id:'two',folder:'D:/b',repo:{...repo,root:'D:/b',branch:'side'}};
 const rows=setProjectLead([a,b],'two',true);
 assert.equal(focusTarget(rows,a.folder)?.id,'two');assert.equal(rows[0].folder,a.folder);
 assert.equal(rows[0].lead,false);assert.equal(rows[1].lead,true);
});
test('status sorting defers while navigating, stable in ties',()=>{
 const rows=[base,{...base,id:'two',ticket:'t',running:true},{...base,id:'three',running:true}];
 assert.deepEqual(railOrder(rows).map(s=>s.id),['two','three','one']);
 assert.deepEqual(railOrder(rows,rows.map(s=>s.id)),rows);
});
test('limit aware suggestions distinguish exhausted, missing, duplicate and busy profiles',()=>{
 const second={...acc,slot:'tk2',email:'b@example.com'};
 assert.equal(remaining(acc),25);
 assert.equal(remaining({...acc,quota:[null]}),null);
 const options=candidates([acc,{...acc,slot:'tk3'},second,{...acc,slot:'tk4',email:'d@example.com',quota:[{used:100,minutes:300,reset:0}]},{...acc,slot:'tk5',email:'e@example.com',logged:false}],[{...base,running:true}]);
 assert.deepEqual(options.map(a=>a.slot),['tk2','tk1']);
});
test('generated tasks can only supply bounded title and task text',()=>{
 const task={title:'Test',task:'Review',mode:'write',auto:true,folder:'C:/other'};
 assert.deepEqual(readPlan(JSON.stringify({tasks:[task]}),2),[{title:'Test',task:'Review'}]);
 assert.throws(()=>readPlan('{"tasks":[]}',2));
 assert.throws(()=>readPlan(JSON.stringify({tasks:[task,task]}),1));
 assert.throws(()=>readPlan('invalid',2));
 assert.equal(canSend({...base,job:{id:'1',owner:'2',role:'review'}},[acc]),false);
 assert.equal(canSend({...base,loading:true},[acc]),false);
 assert.equal(titleFrom('Hãy rà soát mã a@example.org'),'Rà soát mã');
});
test('code blocks preserve exact whitespace and handle incomplete fences as plain text',()=>{
 const value='```diff\r\n- old\r\n+ new\r\n```\r\n';
 assert.deepEqual(splitMessage(value),[{kind:'code',language:'diff',text:'- old\r\n+ new\r\n'}]);
 assert.equal(splitMessage('```ts\nnot closed')[0].kind,'text');
 assert.equal(diffType('+++ path'),'meta');assert.equal(diffType('- old'),'remove');assert.equal(diffType('+ new'),'add');
});
