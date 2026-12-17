import {test} from 'node:test';
import assert from 'node:assert/strict';
import type {Identity,Repo} from '../src/pages/agentHub/hub';
import {signature} from '../src/pages/agentHub/director';
import {chooseModel,isolatedRequest,memoKey,monitor,nextRepair,successors,takeMemo,type ReadMemo} from '../src/pages/agentHub/supervisor';

const account=(slot:string,used=25):Identity=>({slot,kind:'codex',installed:true,logged:true,email:slot+'@example.test',space:'one',quota:[{used,minutes:300,reset:0}]});
const a=account('tk1'),b=account('tk2',61),c=account('tk3',10);
const repo:Repo={group:'/a/.git',root:'/a',head:'12345678',branch:'main',name:'sample',dirty:false,stamp:'c'.repeat(64)};

test('Handoff is bounded by the trusted roster, identities, measured balance and current load',()=>{
 const trusted=[a,b,c,account('low',90)];
 const other={...a,space:'elsewhere'};
 const allowed=trusted.map(signature);
 assert.deepEqual(successors([...trusted,other,account('external',0)],allowed,new Set([a.email!]),new Set([c.email!])),[b,c]);
 assert.deepEqual(successors(trusted,allowed,new Set([a.email!,b.email!]),new Set(),c.email!),[]);
 assert.deepEqual(successors([{...a,quota:undefined},{...b,pending:true},{...c,logged:false}],allowed,new Set(),new Set()),[]);
});
test('Routing uses only models and effort levels reported by this account',()=>{
 const models:Identity['models']=[{id:'gpt-test',label:'base',base:true,efforts:['medium','high']},{id:'gpt-test-mini',label:'small',efforts:['low']}];
 const current={...b,models};
 assert.deepEqual(chooseModel(current,'read','Liệt kê tệp'),{model:'gpt-test-mini',effort:'low'});
 for(const role of ['review','write'] as const)assert.deepEqual(chooseModel(current,role,'Liệt kê tệp'),{model:'gpt-test',effort:'high'});
 assert.equal(chooseModel(current,'read','Liệt kê quyền bảo mật').model,'gpt-test');
 assert.equal(chooseModel({...current,kind:'claude'},'review','').model,'');
 assert.equal(chooseModel(a,'read','list files').model,'');
 assert.equal(chooseModel({...a,models:models.slice(1)},'read','list files').model,'');
});
test('Memo is invalidated by any change of identity, task, branch, files, objective or model',()=>{
 const key=memoKey(a,'/a',repo,'a','b','c');
 assert.ok(key);
 assert.equal(memoKey(a,'/a',{...repo,stamp:undefined},'a','b','c'),'');
 const keys=[memoKey(b,'/a',repo,'a','b','c'),memoKey(a,'/b',repo,'a','b','c'),memoKey(a,'/a',{...repo,branch:'other'},'a','b','c'),memoKey(a,'/a',{...repo,stamp:'d'.repeat(64)},'a','b','c'),memoKey(a,'/a',repo,'a','x','c'),memoKey(a,'/a',repo,'x','b','c'),memoKey(a,'/a',repo,'a','b','x')];
 for(const k of keys)assert.notEqual(k,key);
 const entry={key,at:1000,thread:'test'};
 const cache=new Map<string,ReadMemo>([[key,entry]]);
 assert.equal(takeMemo(cache,key,1200),entry);assert.equal(takeMemo(cache,key,1300),undefined);
 assert.equal(takeMemo(cache.set(key,entry),key,31*60000),undefined);
 assert.equal(takeMemo(cache.set(key,{...entry,context:{used:75,limit:100}}),key,1200),undefined);
});
test('Repeated findings, insufficient evidence and bounds block automatic writes',()=>{
 const seen=new Set<string>();
 assert.equal(nextRepair(['[SỬA]\nA'],seen,0,3),'repair');
 assert.equal(nextRepair(['[SỬA]\nB'],seen,1,3),'repair');
 assert.equal(nextRepair(['[SỬA]\n  a  '],seen,2,3),'repeated');
 assert.equal(nextRepair(['[ĐẠT]'],seen,2,3),'unclear');
 assert.equal(nextRepair(['[SỬA]\nC'],seen,3,3),'limit');
 assert.equal(nextRepair(['[ĐẠT]\nĐủ bằng chứng'],seen,3,3),'pass');
});
test('A quoted example, negative instruction or question cannot trigger creation of worktrees',()=>{
 for(const msg of ['Tạo worktree riêng để sửa tệp','CEO, dùng 2 tk, tạo nhánh mới để sửa lỗi','Làm trong worktree riêng, tối ưu trang chủ'])assert.ok(isolatedRequest(msg),msg);
 for(const msg of ['Đừng tạo worktree mới để sửa lỗi','“Tạo worktree mới để sửa lỗi”','Tạo nhánh mới để làm gì?','Mô tả\nTạo worktree mới để sửa tệp','Xem worktree mới','Tạo worktree mới để sửa lỗi, không ghi tệp'])assert.equal(isolatedRequest(msg),false,msg);
});
test('Idle detection is single-shot, cancels on finish and suspends for approval',async()=>{
 let fired=0;
 const wait=()=>new Promise(resolve=>setTimeout(resolve,35));
 const watch=monitor(()=>fired++,10);
 watch.beat('approval');watch.beat('quota');await wait();assert.equal(fired,0);
 watch.beat('decision');await wait();watch.beat();await wait();assert.equal(fired,1);
 const ended=monitor(()=>fired++,10);ended.close();await wait();assert.equal(fired,1);
});
