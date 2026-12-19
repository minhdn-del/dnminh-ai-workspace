import {test} from 'node:test';
import assert from 'node:assert/strict';
import {appendFiles,withoutFile,splitFiles,readPastedImages} from '../src/pages/agentHub/attachments';
import {tableText,tokenize,webLink} from '../src/pages/agentHub/chatMarkdown';

test('a table can stream in after a header, with escaped separators and inline markdown',()=>{
  const h='| Cột 1 | Cột 2 |\n';
  assert.equal(tokenize(h)?.[0].type,'paragraph');
  const t=tokenize(h+'|---|---:|\n| a\\|b | **c** |')?.[0];
  assert.ok(t?.type==='table');
  assert.equal(t.rows[0][0].text,'a|b');
  assert.equal(t.rows[0][1].tokens[0].type,'strong');
  assert.equal(t.align[1],'right');
  assert.equal(tokenize('a'.repeat(160001)),null);
});
test('copy spreadsheet text, retain numeric data, neutralize spreadsheet formulas',()=>{
  assert.equal(tableText([[' A\tB','-1.5'],[' =1+1','@x'],['a\r\nb','+SUM(A1)']]),
    "A B\t-1.5\r\n'=1+1\t'@x\r\na b\t'+SUM(A1)");
});
test('external links are explicitly limited to web destinations',()=>{
  assert.equal(webLink('https://example.org/a'), 'https://example.org/a');
  for(const path of ['file:///C:/a','javascript:alert(1)','data:text/plain,test','//example.org','https://a:b@example.org','https://a\nb'])assert.equal(webLink(path),undefined);
});
test('pasted data never enters the path list, deleted images are released, file limits are joint',()=>{
  const a=appendFiles({},['D:/a.jpg','D:/b.csv','D:/a.jpg'],{'clipboard:one':'data:image/png;base64,AA=='});
  assert.deepEqual(splitFiles(a),{paths:['D:/a.jpg','D:/b.csv'],images:['D:/a.jpg'],pasted:['data:image/png;base64,AA==']});
  assert.deepEqual(withoutFile(a,'clipboard:one').pasted,{});
  assert.throws(()=>appendFiles(a,['1','2','3','4']),/6 tệp/);
  assert.throws(()=>splitFiles({files:['clipboard:missing']}),/dán lại/);
});
test('reject unsupported or oversized clipboard files before decoding',async()=>{
  await assert.rejects(readPastedImages([{type:'image/svg+xml',size:10} as File]),/PNG/);
  await assert.rejects(readPastedImages([{type:'image/png',size:9*1024*1024} as File]),/8 MB/);
});
