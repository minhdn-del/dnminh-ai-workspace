import {test} from 'node:test';
import assert from 'node:assert/strict';
import {lookupIntent,ordinaryChat,choose,describe,type Candidate} from '../src/pages/agentHub/discovery';

const point:Candidate={folder:'D:/Code/Hub',name:'Trúc Xanh Workspace',session:'PR kế toán',linked:true,
  provider:'Codex Desktop',at:1700000000000,checkpoint:'D:/Notes/03/CHECKPOINT.md'};
const ask=lookupIntent('Bạn có biết phần đang làm tối ưu app Trúc Xanh Workspace hiện tại k')!;
const resume=lookupIntent('Tiếp tục')!;
test('exact project outranks historical headings and misleading chat titles',()=>{
  const historical={...point,name:'Bàn giao Trúc Xanh Workspace tháng trước',folder:'D:/Archive/Notes',linked:false};
  const wrong={...point,name:'Dự án tính thuế',folder:'D:/Code/Tax',session:'Trúc Xanh Workspace'};
  assert.deepEqual(choose(ask,[wrong,historical,point],wrong.folder),[point]);
  assert.doesNotMatch(describe(point),/kế toán/);
  assert.equal(ask.resume,false);
  assert.equal(resume.resume,true);
  for(const msg of ['Tiếp tục làm từ checkpoint nhé','Mình đổi tk rồi làm tiếp','Tôi muốn tiếp tục việc trước','Sau khi đổi tài khoản tiếp tục']){
    assert.deepEqual(lookupIntent(msg),resume,msg);
  }
  assert.equal(lookupIntent('Bạn checkpoint nhé'),undefined);
});
test('Windows path variants select latest verified checkpoint, not the newest unrelated chat',()=>{
  const older={...point,at:point.at-5,folder:'d:\\code\\hub\\',checkpoint:'D:/Notes/02/CHECKPOINT.md'};
  const other={...point,folder:'D:/Code/Mobile',name:'Điện thoại',at:point.at+42};
  assert.deepEqual(choose(resume,[other,older,point],'',older),[point]);
  assert.deepEqual(choose(resume,[other],'',older),[]);
  const later={...point,at:point.at+1,name:'Bàn giao Trúc Xanh Workspace tháng 12',checkpoint:'D:/Notes/04/CHECKPOINT.md'};
  assert.equal(choose(ask,[point,later],other.folder)[0].checkpoint,later.checkpoint);
  assert.deepEqual(choose(lookupIntent('Tìm checkpoint dự án này')!,[other,point],other.folder),[other]);
});
test('ambiguous names, invalid pointers and unknown projects cannot silently choose a different project',()=>{
  const second={...point,folder:'D:/Code/Other',at:point.at+1};
  assert.equal(choose(ask,[second,point],'').length,2);
  assert.equal(choose(resume,[second,point],'').length,2);
  assert.deepEqual(choose(lookupIntent('Tìm dự án Blueflower')!,[second,point],''),[]);
  const broken={...point,at:point.at+1,invalid:true};
  assert.equal(choose(ask,[point,broken],'')[0]?.invalid,true);
});
test('a running Hub session is visible even if another account saved a newer point',()=>{
  const active={...point,checkpoint:undefined,at:point.at-5,row:'active',busy:true};
  const [row]=choose(resume,[point,active],'',point);
  assert.equal(row.row,'active');assert.equal(row.busy,true);assert.equal(row.checkpoint,point.checkpoint);
  assert.equal(row.savedAt,point.at);
});
test('do not intercept a stop, write, explicit work request or a normal follow-up',()=>{
  for(const text of ['Dừng và checkpoint','Viết checkpoint mới','Không tiếp tục','Đổi tên phiên','Tiếp tục giải thích cho tôi',
    'Tiếp tục sửa lỗi','Tạo phiên con','Tiếp tục công việc từ điểm lưu.\nDữ liệu tham khảo\n{}','Tại sao phải có checkpoint?'])
    assert.equal(lookupIntent(text),undefined,text);
  for(const text of ['Chào bạn','Bạn khỏe không?','2+2','Viết giúp tôi một bài thơ','Vì sao phải tách giao diện?'])
    assert.equal(ordinaryChat(text),true,text);
  for(const text of ['Dùng 3 tài khoản','Đổi tên phiên','Tạo worktree','Chạy kiểm thử','Nhờ Claude soát lại'])assert.equal(ordinaryChat(text),false,text);
});
