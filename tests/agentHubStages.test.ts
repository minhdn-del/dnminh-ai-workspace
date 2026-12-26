import {test} from 'node:test';
import assert from 'node:assert/strict';
import {startProgress} from '../src/pages/agentHub/activity';
import {baseName,fileRef,stepFile} from '../src/pages/agentHub/fileRef';
import {ownPlan,stages,summary} from '../src/pages/agentHub/stages';

const done=(feed:ReturnType<typeof startProgress>,source:string,kind:string,text:string,detail='',state:'ended'|'failed'='ended')=>{
  feed.event(source,{type:'activity',state:'started',kind,text,item:text});
  feed.event(source,{type:'activity',state,kind,text:'',item:text,detail});
};

test('a turn is cut where the AI speaks: its sentence, then the work it did', ()=>{
  const feed=startProgress({});
  feed.event('',{type:'thinking',text:'Xem trước'});
  feed.event('',{type:'commentary',text:'Mình đọc trang đặt hoa trước.'});
  done(feed,'','read','Đọc src/trang/dat-hoa.tsx');
  feed.event('',{type:'thinking',text:'Phí ghi cứng'});
  done(feed,'','read','Đọc src/phi-giao.ts');
  // The checklist moves while the work goes on and does not split it.
  feed.event('',{type:'plan',text:'Kế hoạch',steps:[{text:'Đọc',status:'done'},{text:'Sửa',status:'doing'}]});
  done(feed,'','search','Tìm “30000”');
  feed.event('',{type:'commentary',text:'Có hai chỗ dùng chung.'});
  done(feed,'','edit','Sửa src/phi-giao.ts','- a\n+ b\n+ c');
  const cut=stages(feed.snapshot().rows);
  assert.deepEqual(cut.map(s=>s.kind==='work'?summary(s.rows):s.row.kind),
    ['Đã suy nghĩ','note','Đã đọc 2 tệp, tìm 1 lần','plan','note','Đã sửa phi-giao.ts, thêm 2 dòng, bỏ 1 dòng']);
  // Every group keeps the number of its first entry, so it stays the same while it grows.
  assert.equal(new Set(cut.map(s=>s.n)).size,cut.length);
  assert.equal(ownPlan(feed.snapshot().rows)?.steps?.length,2);
});

test('sessions side by side keep a group each', ()=>{
  const feed=startProgress({});
  done(feed,'TK1 · A','command','$ npm test');
  done(feed,'TK2 · B','read','Đọc a.ts');
  done(feed,'TK1 · A','command','$ npm run lint','Mã thoát 1','failed');
  feed.event('TK2 · B',{type:'plan',text:'Kế hoạch',steps:[{text:'x',status:'todo'}]});
  assert.deepEqual(stages(feed.snapshot().rows).map(s=>s.kind==='work'?s.source+': '+summary(s.rows):s.row.kind),
    ['TK1 · A: Đã chạy 2 lệnh, 1 lỗi','TK2 · B: Đã đọc 1 tệp','plan']);
  assert.equal(ownPlan(feed.snapshot().rows),undefined);
});

test('a stretch of work is told in plain words', ()=>{
  const line=(...steps:[string,string,string?,('ended'|'failed')?][])=>{
    const feed=startProgress({});
    for(const [kind,text,detail,state] of steps)done(feed,'',kind,text,detail,state);
    return summary(feed.snapshot().rows);
  };
  assert.equal(line(['edit','Ghi src/bao-cao.tsx','+ a\n+ b']),'Đã viết bao-cao.tsx, thêm 2 dòng');
  assert.equal(line(['edit','Sửa a.rs, b.rs, c.rs và 2 tệp khác','update a.rs\n-x\n+y']),'Đã sửa 5 tệp, thêm 1 dòng, bỏ 1 dòng');
  assert.equal(line(['read','Đọc a.ts'],['read','Đọc a.ts'],['command','$ npm test'],['web','Mở https://example.test']),
    'Đã đọc 1 tệp, chạy 1 lệnh, tra web 1 lần');
  assert.equal(line(['mcp','MCP · github.search'],['agent','Phiên phụ · Rà soát'],['image','Xem ảnh a.png']),'Đã xem 1 ảnh, giao 1 việc phụ, dùng công cụ 1 lần');
  assert.equal(line(['edit','Sửa a.ts','không tìm thấy đoạn cần thay','failed']),'Đã thử 1 việc, 1 lỗi');
});

test('only what names a file becomes a file to open', ()=>{
  const reads:[string,string,number?][]=[
    ['src/pages/Orders.tsx','src/pages/Orders.tsx'],['src/pages/Orders.tsx:12','src/pages/Orders.tsx',12],['hub.ts:12:5','hub.ts',12],
    ['hub.ts#L40-L52','hub.ts',40],['src/main.rs(12,3)','src/main.rs',12],['D:\\app\\a b\\kho.ts:3','D:\\app\\a b\\kho.ts',3],
    ['/d/app/kho.ts','D:/app/kho.ts'],['file:///D:/app/a%20b.md','D:/app/a b.md'],['../chung/kho.ts','../chung/kho.ts'],['package.json','package.json'],
    ['tests/ui.test.ts','tests/ui.test.ts'],['anh/trang.png','anh/trang.png'],
  ];
  for(const [text,path,line] of reads)assert.deepEqual(fileRef(text),{path,...(line?{line}:{})},text);
  for(const text of ['Math.max','console.log','v1.2.3','1.7/1.8','npm test','npm run build -- a.ts','https://example.test/a.ts','example.com','application/json',
    'Node.js','a = b.ts','src/','src/*.ts','\\\\server\\share\\a.ts','//server/a.ts','/api/users.json','localhost:3000/a.js','git@github.com:a/b.git','10:30','','const a = "x.ts"',
    'origin/claude/workspace-2.0'])assert.equal(fileRef(text),undefined,text);
  assert.equal(baseName('D:\\app\\kho.ts'),'kho.ts');
  assert.equal(baseName('src/pages/'),'pages');
  // A step that names exactly one file leads to it.
  assert.deepEqual(stepFile('Đọc D:\\app\\kho.ts'),{verb:'Đọc',file:{path:'D:\\app\\kho.ts'}});
  assert.deepEqual(stepFile('↳ Sửa src/a.ts'),{verb:'↳ Sửa',file:{path:'src/a.ts'}});
  for(const text of ['Sửa a.rs, b.rs','$ cat a.ts','Tìm “a.ts”','Đọc src'])assert.equal(stepFile(text),undefined,text);
});
