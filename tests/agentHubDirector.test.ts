import test from 'node:test';
import assert from 'node:assert/strict';
import { decision, eligible, low, signature } from '../src/pages/agentHub/director';
import { checkpointText } from '../src/pages/agentHub/recovery';
import { phase } from '../src/pages/agentHub/coordination';
import type {Session,Identity} from '../src/pages/agentHub/hub';
const s:Session={id:'s',folder:'D:\\work',key:'tk1',title:'',auto:false,network:false,mode:'read',model:'',effort:'',running:false,step:'',draft:'',output:'',log:[]};
const a:Identity={kind:'codex',slot:'tk1',email:'a@example.com',space:'West',logged:true,installed:true,quota:[{minutes:300,used:94,reset:0}]};
const scope={limit:2,write:false,allowed:[signature(a)]};
const tasks=[{title:'Giao diện',task:'Kiểm tra',mode:'write',auto:true},{title:'Soát',task:'Đối chiếu',folder:'test'}];
const plan={action:'research',title:'A',answer:'',tasks,renames:[]};
test('CEO binds permissions to slot, identity, workspace and remaining quota',()=>{
 assert.equal(low(a),false);
 const depleted={...a,quota:[null,{minutes:10080,used:95,reset:0}]};
 assert.equal(low(depleted),true);
 assert.deepEqual(eligible([depleted,{...a,email:'b@example.com'},{...a,slot:'tk2'},{...a,space:'East'}],[s],scope),[]);
 assert.deepEqual(eligible([a],[s],scope),[a]);
});
test('CEO can allocate work but never inject a new folder or grant own write access',()=>{
 assert.deepEqual(decision(JSON.stringify(plan),scope,2,2).tasks,tasks.map(({title,task})=>({title,task})));
 assert.throws(()=>decision(JSON.stringify({...plan,action:'implement'}),scope,2,2));
 assert.throws(()=>decision(JSON.stringify(plan),scope,2,1));
 assert.throws(()=>decision(JSON.stringify({...plan,action:'implement',tasks:tasks.slice(1)}),{...scope,write:true},2,2));
 assert.equal(decision(JSON.stringify({...plan,action:'implement'}),{...scope,write:true},2,2).action,'implement');
});
test('CEO rename resolves only valid distinct indices inside the project',()=>{
 const rename={...plan,action:'rename',tasks:[],renames:[{index:0,title:'Đầu mối'}]};
 assert.equal(decision(JSON.stringify(rename),scope,1,0).renames[0].title,'Đầu mối');
 assert.throws(()=>decision(JSON.stringify(rename),scope,0,0));
 assert.throws(()=>decision(JSON.stringify({...rename,renames:[...rename.renames,...rename.renames]}),scope,2,0));
 assert.throws(()=>decision(JSON.stringify({...rename,action:'reply'}),scope,1,0));
});
test('recovery summary excludes older replies, redacts common secrets and marks partial results',()=>{
 const row={...s,log:['old','new','current'].map(text=>({type:'reply' as const,text}))};
 const text=checkpointText(row,'partial Bearer private-secret','api_key=not-for-transfer',1800000000000);
 assert.doesNotMatch(text,/private-secret|not-for-transfer|old/);
 assert.match(text,/partial/);assert.match(text,/new/);assert.match(text,/current/);
 assert.equal(phase({...s,restored:'reply'}),'reply');assert.equal(phase({...s,paused:1,restored:'reply'}),'paused');
});
