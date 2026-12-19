import {test} from 'node:test';
import assert from 'node:assert/strict';
import type {Identity} from '../src/pages/agentHub/hub';
import {command} from '../src/pages/agentHub/autopilot';
import {checkMcpRoutes,configuredServer} from '../src/pages/agentHub/mcpRouting';

const account = (slot:string):Identity=>({
  kind:'codex',slot,logged:true,installed:true,email:slot+'@example.com',space:'A',
});
const project={folder:'D:/sample/sub',projectRoot:'D:/sample'};
const request={server:'reports.v2',tool:'listRows'};
const listed={servers:{'Reports.v2':true}};
const live={connected:true,tools:3,hasTool:true};

test('CEO keeps dotted identifiers and exact tool spelling in a direct instruction',()=>{
  const c=command('CEO, dùng 2 tài khoản, dùng MCP reports.v2, công cụ listRows để đọc báo cáo.');
  assert.equal(c.total,2);
  assert.equal(c.server,request.server);
  assert.equal(c.tool,request.tool);
  assert.equal(command('Dùng MCP reports.v2.').server,request.server);
  for (const line of ['Đừng dùng MCP reports','Không dùng MCP reports','Ví dụ: dùng MCP reports',
      '“Dùng MCP reports”','Báo cáo\nDùng MCP reports','Nhật ký: dùng MCP reports'])
    assert.equal(command(line).server,undefined,line);
  assert.ok(command('Dùng MCP reports/v2').issue);
  assert.ok(command('Dùng MCP one và MCP two').issue);
});

test('a disabled, incomplete or ambiguous profile is not a route',()=>{
  assert.equal(configuredServer({servers:{}},'x').issue,'chưa cấu hình');
  assert.equal(configuredServer({servers:{x:false}},'x').issue,'đang tắt');
  assert.equal(configuredServer({servers:{X:true},missing:['X']},'x').issue,'thiếu tệp khởi động');
  assert.equal(configuredServer({servers:{X:true,x:true}},'x').issue,'trùng tên MCP');
});

test('skip failures, stop on the first usable profile, never include a prompt',async()=>{
  const calls:Record<string,unknown>[]=[];
  const result=await checkMcpRoutes(['desktop','tk1','tk2','tk3','tk4','tk5','tk6'].map(account),
    1,request,project,async input=>{
      const req=input as Record<string,unknown>;
      calls.push(req);
      if(req.op==='list')return req.slot==='tk1'?{...listed,missing:['Reports.v2']}:listed;
      if(req.slot==='tk2')return {connected:false,reason:'login'};
      if(req.slot==='tk3')return {...live,tools:0};
      if(req.slot==='tk4')return {...live,hasTool:false};
      return live;
    },()=>true);
  assert.equal(result.server,'Reports.v2');
  assert.deepEqual(result.selected.map(a=>a.slot),['tk5']);
  assert.deepEqual(calls.filter(c=>c.op==='probe').map(c=>c.slot),['tk2','tk3','tk4','tk5']);
  assert.ok(calls.every(c=>c.action==='connections' && (c.op==='list'||c.op==='probe') && !('text' in c)));
  assert.deepEqual(calls.at(-1),{action:'connections',kind:'codex',slot:'tk5',op:'probe',
    key:'Reports.v2',confirm:true,forDispatch:true,email:'tk5@example.com',space:'A',requiredTool:'listRows',...project});
});

test('count each identity once and discard a response if the draft changed',async()=>{
  const a=account('tk2');
  await assert.rejects(checkMcpRoutes([a,{...a,slot:'tk3'}],2,request,project,
    async input=>(input as {op:string}).op==='list'?listed:live,()=>true),/1\/2/);
  let current=true;
  let calls=0;
  await assert.rejects(checkMcpRoutes([a,account('tk4')],1,request,project,async()=>{
    calls++;
    current=false;
    return listed;
  },()=>current),/đã đổi/);
  assert.equal(calls,1);
});
