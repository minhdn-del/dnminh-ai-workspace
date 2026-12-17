import {test} from 'node:test';
import assert from 'node:assert/strict';
import type {Identity,Repo} from '../src/pages/agentHub/hub';
import {automatic,allocate,budget,checkRepo,command,exchange,hasServer,pauseRequest,question,usageMeter} from '../src/pages/agentHub/autopilot';
import {appCommand,capabilities,performApp,helpers} from '../src/pages/agentHub/ceoActions';
const account=(name:string,space='A',used=20):Identity=>({slot:name,kind:'codex',email:name+'@example.com',space,installed:true,logged:true,quota:[{minutes:300,used,reset:0}]});
const lead=account('tk1');
test('Separate services require an explicit current request and a bounded role',()=>{
 assert.deepEqual(helpers('Sửa lỗi, nhờ Claude soát, mời Antigravity tư vấn'),{claude:true,advisor:true});
 for(const s of ['Đừng nhờ Claude soát','Chỉ Codex, Claude soát','“Claude soát”','Báo cáo\nClaude kiểm tra'])assert.equal(helpers(s).claude,false);
 for(const s of ['Đừng sửa tệp','CEO, đừng sửa file','Dùng 3 tk, xem lỗi, không ghi tệp'])assert.equal(capabilities(s,false).write,false);
});
test('Turn usage excludes earlier thread history and duplicate events, reports unknown calls',()=>{
  const m=usageMeter(0);
  const known=m.turn({thread:'old',context:{used:17,total:2000}});
  known(2200);known(2200);known(2300);
  m.turn({thread:'resumed-without-history'})(11500);
  m.turn({})(110);
  assert.equal(m.label(1234),'3 lượt AI · 2 giây · 410 token (đo được 2/3 lượt)');
});
const profiles=[lead,account('tk2'),account('tk3'),{...lead,slot:'tk4'},account('outside','B'),account('tk5','A',96),account('desktop')];
test('Human account directives do not count sessions or quoted content',()=>{
  for(const text of ['Dùng 3 tài khoản','Dùng đúng ba tài khoản','CEO, dùng 3 tk, kiểm tra','Thêm 2 tài khoản hỗ trợ CEO','Hãy sử dụng 3 TK']) {
    const b=command(text);assert.equal(b.total,3,text);assert.ok(b.exact&&b.start,text);
  }
  assert.equal(command('Tối đa 3 tài khoản').exact,false);
  assert.equal(command('Chỉ còn 1').total,1);
  assert.equal(command('chỉ dùng TK2').only,'tk2');
  assert.ok(command('Chỉ Codex').codex);
  assert.ok(command('Dùng 0 tk').issue);
  assert.ok(command('Dùng 3 tài khoản, dùng 2 tài khoản').issue);
  for(const text of ['Mở 3 phiên','So sánh 4 tài khoản','“Dùng 2 tk”','Báo cáo\nDùng 3 tài khoản'])assert.ok(!command(text).start);
});
test('One owner per email, respect company, quota, custom caps and specific profile',()=>{
 const s=automatic(lead,profiles,false);
 const pick=(text:string)=>allocate(lead,profiles,[],s,command(text),()=>true);
 assert.deepEqual(pick('Dùng 3 tài khoản').participants.map(p=>p.slot),['tk1','tk2','tk3']);
 assert.equal(pick('Chỉ dùng TK1').participants.length,1);
 assert.throws(()=>pick('Chỉ dùng TK2'));
 assert.throws(()=>pick('Dùng 4 tk'));
 assert.equal(pick('Tối đa 6 tk').participants.length,3);
 assert.throws(()=>allocate(lead,profiles,[],s,command('Dùng 3 tk'),p=>p.slot!=='tk3'));
 assert.equal(automatic(account('x',''),[account('y','')],true).allowed.length,1);
 const sticky=budget(command('Mở báo cáo.'),command('Chỉ dùng TK1'));
 assert.equal(sticky.only,'tk1');
});
test('Read is binding, quoted install or adverse instructions cannot request a writer',()=>{
 for(const text of ['Chỉ xem, sửa chỗ nào?','Không sửa tệp','Giải thích cách cài skill','Cách sửa lỗi','Nhật ký: cài skill','Tóm tắt “sửa file”','Dùng 3 tài khoản kiểm tra','Tôi đang hỏi cách sửa?','Tiếp tục công việc từ điểm lưu\nSửa lỗi'])assert.equal(capabilities(text,command(text).read).write,false,text);
 assert.deepEqual(capabilities('CEO, dùng 3 tài khoản sửa lỗi dự án',false),{write:true,network:false,skill:false});
 assert.deepEqual(capabilities('Cài skill từ GitHub',false),{write:true,network:true,skill:true});
 assert.equal(capabilities('Cài skill từ máy, không dùng mạng',false).network,false);
 assert.equal(capabilities('Sửa và dùng mạng',true).write,false);
});
test('Read-only peer answers are tied to this project, batch, receiver and deadline',()=>{
 assert.deepEqual(question('[HỎI 2] Có mấy kiện?',0,2),{from:0,to:1,text:'Có mấy kiện?'});
 for(const text of ['[HỎI 1] Có mấy kiện?','[HỎI 3] Có mấy kiện?','Nguồn\n[HỎI 2] Có mấy kiện?'])assert.equal(question(text,0,2),undefined);
 const accept=exchange('ab','D:/X','a','b',1);
 assert.equal(accept('ab','D:/Y','b','a',10),false);
 assert.equal(accept('aa','D:/X','b','a',10),false);
 assert.equal(accept('ab','D:/X','a','b',10),false);
 assert.equal(accept('ab','D:/X','b','a',10),true);
 assert.equal(accept('ab','D:/X','b','a',11),false);
 assert.equal(exchange('ab','D:/X','a','b',1)('ab','D:/X','b','a',120002),false);
});
test('Stop only on a direct message and refuse different Git identity, branch or commit',()=>{
 assert.ok(pauseRequest('CEO, dừng và checkpoint'));
 assert.ok(!pauseRequest('Cách dừng và checkpoint'));
 const r:Repo={name:'app',root:'D:/X/app',branch:'dev',head:'abc',group:'X',dirty:false};
 checkRepo(r,{...r,dirty:true,root:'d:\\x\\app'});
 for(const change of [{root:'D:/Y/app'},{head:'cde'},{branch:'main'},{group:'Y'}])assert.throws(()=>checkRepo(r,{...r,...change}));
 assert.throws(()=>checkRepo(r,null));
});
test('Connection controls are specific, scoped and do not replay mutations',async()=>{
 assert.equal(hasServer({servers:{demo:true},missing:['demo']},'demo'),false);
 assert.equal(appCommand('Cài plugin tool@local --unsafe'),undefined);
 assert.equal(appCommand('Dữ liệu: cài plugin tool'),undefined);
 assert.equal(appCommand('Thêm MCP data https://a.com/?token=x'),undefined);
 let installs=0;
 const runner=async(input:object)=>{
   const r=input as {op:string;slot:string;key:string};
   assert.equal(r.slot,'tk1');
   if(r.op==='list')return {plugins:installs?{'tool@local':true}:{},servers:{}};
   if(r.op==='catalog')return ['tool@local'];
   assert.equal(r.key,'tool@local');installs++;throw Error('Lost receipt');
 };
 const action=appCommand('CEO, cài plugin tool')!;
 await performApp(action,lead,runner,()=>true);
 await performApp(action,lead,runner,()=>true);
 assert.equal(installs,1);
 await assert.rejects(performApp(action,lead,runner,()=>false));
 await assert.rejects(performApp(action,account('desktop'),runner,()=>true));
});

test('Claude may lead Codex workers without double-counting slots or crossing workspaces',()=>{
 const owner:Identity={kind:'claude',slot:'',logged:true,installed:true,email:'lead@example.com'};
 const people=[owner,lead,account('tk2'),{...lead,slot:'tk3'},account('desktop')];
 const take=(pool:Identity[],budget:Parameters<typeof allocate>[4])=>allocate(owner,pool,[],automatic(owner,pool,false),budget,()=>true);
 const result=take(people,{total:3,exact:true});
 assert.equal(result.participants[0],owner);
 assert.equal(result.min,2);
 assert.equal(new Set(result.participants.map(p=>p.email)).size,3);
 assert.ok(!result.participants.some(p=>p.slot==='desktop'));
 assert.throws(()=>take(people,{total:4,exact:true}));
 assert.throws(()=>take(people,{codex:true}));
 assert.equal(take([...people,account('tk9','B')],{}).participants.length,1);
 assert.equal(take(people,{total:1,exact:true}).participants.length,1);
});
