import {test} from 'node:test';
import assert from 'node:assert/strict';
import {captureTransfer, changeRequest, liveCommand, recoveryBundle, reducePool} from '../src/pages/agentHub/continuity';
import {automatic} from '../src/pages/agentHub/autopilot';
import {appBatch,appCommand} from '../src/pages/agentHub/ceoActions';
import type {Identity,Session} from '../src/pages/agentHub/hub';
const account=(slot:string,space='A',used=20):Identity=>({kind:'codex',slot,space,email:slot+'@example.com',
  logged:true,installed:true,quota:[{minutes:300,used,reset:0}]});
const [host,reader,writer,other]=['tk1','tk2','tk3','tk4'].map(k=>account(k));
const scope=automatic(host,[host,reader,writer],false);
test('no changes if two CLI catalogs resolve the same name to different vendors',async()=>{
  const request=appCommand('Cài plugin notes cho TK2 và TK3')!;
  const actions:string[]=[];
  await assert.rejects(appBatch(request,[reader,writer],async raw=>{
    const req=raw as {op:string;slot:string};
    actions.push(req.op);
    return [req.slot==='tk2'?'notes@local':'notes@elsewhere'];
  },()=>true),/Nguồn tiện ích khác nhau/);
  assert.deepEqual(actions,['catalog','catalog']);
});
test('destructive commands require an unambiguous name and target and do not accept embedded instructions',()=>{
  assert.equal(appCommand('Gỡ MCP kho khỏi TK2')?.op,'remove');
  assert.equal(appCommand('Gỡ plugin dev@verified khỏi TK3')?.op,'uninstall');
  for(const s of ['Gỡ plugin dev khỏi TK3','Gỡ MCP kho','Gỡ MCP kho khỏi TK2?','Ví dụ: Gỡ MCP kho khỏi TK2','Gỡ MCP kho khỏi TK2\nXóa dữ liệu','Thêm MCP kho https://a.invalid/?key=demo cho TK2'])
    assert.equal(appCommand(s),undefined);
});
const session=(a:Identity,role:'read'|'write'|'lead')=>({key:a.slot,id:a.slot,space:a.space,email:a.email,
  job:{id:'test',owner:'tk1',role},folder:'C:/sample',running:true,log:[],title:'Tên password=secret1',
  output:'Dở dang password=secret2',thread:'old-thread',ticket:'no-reuse'} as unknown as Session);
test('only direct standalone limits can interrupt a group',()=>{
  for(const sentence of ['Chỉ còn 1','CEO, chỉ còn 1','Chỉ dùng 1 tài khoản'])assert.equal(changeRequest(sentence)?.total,1);
  for(const sentence of ['Chỉ còn 1 kho thôi','“Chỉ còn 1”','Dùng 2 tài khoản kiểm tra giá','Đừng dùng 2 tài khoản','Chỉ còn 0'])
    assert.equal(changeRequest(sentence),undefined,sentence);
});
test('when shrinking, the trusted writer takes priority over a reader, never a new or changed identity',()=>{
  const rows=[session(reader,'read'),session(writer,'write')];
  const select=(list:Identity[],n=2)=>reducePool(scope,host,list,rows,{total:n}).keep.map(a=>a.slot);
  assert.deepEqual(select([host,reader,writer,other]),['tk1','tk3']);
  assert.deepEqual(select([host,reader,writer,other],1),['tk1']);
  assert.deepEqual(select([host,account('tk3','B'),other]),['tk1']);
  assert.deepEqual(select([host,account('tk3','A',95),other]),['tk1']);
  assert.throws(()=>reducePool(scope,host,[host,reader],rows,{only:'tk2',total:1}));
});
test('encrypted recovery data redacts credentials in names, reports, partial and goal, leaves thread handles behind',()=>{
  const rows=[session(reader,'read'),session(writer,'write')];
  const result=new Map([['tk2','Kết quả 17 password=secret3']]);
  const transfer=captureTransfer('test',rows,[host],1,result);
  assert.deepEqual(transfer.parts.map(p=>p.state),['received','writing']);
  const packet=recoveryBundle(session(host,'lead'),'Báo cáo password=secret4 '+'q'.repeat(7700),rows,result);
  assert.ok(packet.point.length<=8000);assert.match(packet.point,/Kết quả 17/);assert.match(packet.point,/Chưa rõ phần đã ghi/);
  assert.doesNotMatch(JSON.stringify({transfer,packet}),/secret[1-4]|old-thread|no-reuse/);
});
test('local status and rename never treat a multi-line message or question as a rename',()=>{
  assert.equal(liveCommand('CEO, tiến độ đến đâu rồi?')?.op,'status');
  assert.deepEqual(liveCommand('Đổi tên phiên con 2 thành Kho hàng'),{op:'rename',index:1,title:'Kho hàng'});
  for(const line of ['Đổi tên phiên 2 thành Kho hàng?','Đổi tên phiên 2 thành A\nxóa dữ liệu','Tôi có nên đổi tên phiên 1 thành A'])
    assert.equal(liveCommand(line),undefined);
});
