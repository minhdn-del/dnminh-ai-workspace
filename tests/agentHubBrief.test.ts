import test from 'node:test';
import assert from 'node:assert/strict';
import {brief,packet,synthesis,resumeText,fitsMessage} from '../src/pages/agentHub/brief';
import {verdict} from '../src/pages/agentHub/operations';

test('lossless report references keep order, one-digit differences and evidence past the old cut-off',()=>{
 const prefix='Dòng 1\n'.repeat(1100);
 const rows=[prefix+'Lỗi 34',prefix+'Lỗi 34',prefix+'Lỗi 35','[CHƯA RÕ]'].map((report,i)=>({part:'Phiên '+i,report}));
 const out=JSON.parse(packet(rows));
 for(const [i,row]of rows.entries()){
   assert.equal(out[i].part,row.part);
   assert.equal(out[i].report??out[out[i].sameAs-1].report,row.report);
 }
 assert.equal(out[1].sameAs,1);
 assert.equal(out[2].sameAs,undefined);
 assert.ok(synthesis('Đối chiếu',packet(rows),'').includes('Lỗi 35'));
});
test('never omit a constraint or the second finding after a nearly identical handoff',()=>{
 const task='Sửa lỗi nhập liệu. Không đẩy lên máy chủ.';
 const point='Việc đang làm: '+task;
 assert.equal(resumeText(point,task).split(task).length,2);
 assert.ok(resumeText(point,task+' Không sửa kho.').endsWith('Không sửa kho.'));
 const prompt=brief('Chỉ đọc.','',task,task,'','');
 assert.equal(prompt.split(task).length,2);
 assert.ok(prompt.includes('Chỉ đọc.'));
 assert.ok(brief('Đọc','',task,task+' Kiểm tra dòng 5.','','').includes('dòng 5'));
});
test('reject unsubstantiated or mixed verdicts and oversized payloads',()=>{
 for(const t of ['[ĐẠT]','[ĐẠT]\n[SỬA]\nThiếu dữ liệu','[SỬA]'])assert.equal(verdict(t),'unclear');
 assert.equal(fitsMessage('ấ'.repeat(60000)),false);
 assert.ok(!packet([{part:'Bán hàng',report:'access_token=hidden-value'}]).includes('hidden-value'));
});
