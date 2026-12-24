import {test} from 'node:test';
import assert from 'node:assert/strict';
import {commandOf,commands,insertMention,matchCommands,mentionAt,recall,sent,slashQuery} from '../src/pages/agentHub/compose';
import {transcript} from '../src/pages/agentHub/transcript';
import {startProgress} from '../src/pages/agentHub/activity';
import type {Line} from '../src/pages/agentHub/workspace';

test('a message is a command only when the whole message is that command',()=>{
  assert.equal(commandOf(' /New ')?.name,'/new');
  assert.equal(commandOf('/compact')?.where,'session');
  assert.equal(commandOf('/resume')?.where,'window');
  // A prompt that mentions a command, or a command of the CLI itself, goes to the AI as typed.
  for(const text of ['/new rồi làm lại từ đầu','hãy chạy /compact','/review','/','new',''])assert.equal(commandOf(text),undefined,text);
});

test('"/" lists commands while the message is one word, the Workspace\'s own before the CLI\'s',()=>{
  assert.equal(slashQuery('/'),'/');
  assert.equal(slashQuery('/Com'),'/com');
  for(const text of ['','hello','/new now',' /new','a/b','/new\n'])assert.equal(slashQuery(text),null,JSON.stringify(text));
  assert.deepEqual(matchCommands('/').map(c=>c.name),commands.map(c=>c.name));
  assert.deepEqual(matchCommands('/re').map(c=>c.name),['/resume','/rewind']);
  const mixed=matchCommands('/re',['/review','/release-notes','/compact','/resume','bad name','/review']);
  assert.deepEqual(mixed.map(c=>[c.name,c.where]),[['/resume','window'],['/rewind','session'],['/release-notes','cli'],['/review','cli']]);
  assert.deepEqual(matchCommands('/zzz',['/review']),[]);
});

test('"@" finds the word the caret is in and puts the chosen path there',()=>{
  const text='Sửa @src/or trong dự án';
  assert.deepEqual(mentionAt(text,11),{start:4,end:11,query:'src/or'});
  // The caret in the middle of the word still replaces the whole word.
  assert.deepEqual(mentionAt(text,8),{start:4,end:11,query:'src'});
  assert.deepEqual(mentionAt('@',1),{start:0,end:1,query:''});
  // An address, or a word that only contains "@", is not a file.
  for(const [value,caret] of [['a@b.com',7],['gửi mail@x',10],['không có gì',5],['tk1@example.test nhé',16],['@a@b',4]] as const)
    assert.equal(mentionAt(value,caret),null,value);
  assert.equal(mentionAt('@a @',2)?.query,'a');
  const at=mentionAt(text,11)!;
  assert.deepEqual(insertMention(text,at,'src/pages/Orders.tsx','codex'),{text:'Sửa src/pages/Orders.tsx trong dự án',caret:25});
  // Claude Code reads "@path" itself, so the mark stays for it.
  assert.equal(insertMention(text,at,'src/pages/Orders.tsx','claude').text,'Sửa @src/pages/Orders.tsx trong dự án');
  // A folder stays open for the next part; a path with a space is quoted.
  assert.deepEqual(insertMention('@do',mentionAt('@do',3)!,'docs/orders/','codex'),{text:'docs/orders/',caret:12});
  assert.equal(insertMention('xem @b',mentionAt('xem @b',6)!,'tài liệu/bản vẽ.md','codex').text,'xem "tài liệu/bản vẽ.md" ');
});

test('↑ and ↓ walk through sent messages without ever replacing what is being typed',()=>{
  const log:Line[]=[{type:'you',text:'một'},{type:'reply',text:'r1'},{type:'you',text:'hai'},{type:'note',text:'n'},{type:'you',text:'hai'},{type:'you',text:'ba'}];
  assert.deepEqual(sent(log),['một','hai','ba']);
  assert.deepEqual(recall(log,0,1,''),{at:1,text:'ba'});
  assert.deepEqual(recall(log,1,1,'ba'),{at:2,text:'hai'});
  assert.deepEqual(recall(log,3,1,'một'),undefined);
  assert.deepEqual(recall(log,2,-1,'hai'),{at:1,text:'ba'});
  assert.deepEqual(recall(log,1,-1,'ba'),{at:0,text:''});
  // Typed text, or a recalled message that was edited, is left alone.
  assert.equal(recall(log,0,1,'đang gõ'),undefined);
  assert.equal(recall(log,1,1,'ba sửa'),undefined);
  assert.equal(recall(log,0,-1,''),undefined);
  assert.equal(recall([],0,1,''),undefined);
});

test('the saved file has the conversation and, under each message, what the AI did',()=>{
  const prompt:Line={type:'you',text:'Thêm nút xuất CSV'};
  const feed=startProgress(prompt);
  feed.event('',{type:'commentary',text:'Tôi xem trang trước.'});
  feed.event('',{type:'plan',text:'Kế hoạch · 1/2 bước',steps:[{text:'Đọc trang',status:'done'},{text:'Gắn nút',status:'doing'}]});
  feed.event('',{type:'activity',state:'started',kind:'edit',text:'Sửa src/Orders.tsx',item:'e1'});
  feed.event('',{type:'activity',state:'ended',text:'',item:'e1',detail:'@@ -1 +1,2 @@\n-a\n+b\n+c'});
  feed.event('',{type:'activity',state:'started',kind:'command',text:'$ echo `date`',item:'c1'});
  feed.event('',{type:'activity',state:'failed',text:'',item:'c1',detail:Array.from({length:80},(_,i)=>'dòng '+i).join('\n')+'\n```\nlỗi cuối'});
  feed.finish('finished');
  const log:Line[]=[prompt,{type:'reply',text:'Đã thêm.\n\n```ts\nexport {}\n```'},{type:'error',text:'Hết hạn mức'},{type:'note',text:'Đã chuyển tài khoản'}];
  const text=transcript({title:'Xuất CSV',cli:'Codex',folder:'C:/code/shop',model:'gpt-5.5',log},new Date(2026,11,24,9,5));
  assert.ok(text.startsWith('# Xuất CSV\n\nCodex · gpt-5.5 · C:/code/shop · '),text.slice(0,80));
  for(const part of ['## Bạn\n\nThêm nút xuất CSV','<details><summary>4 bước','Tôi xem trang trước.','- [x] Đọc trang','- [ ] Gắn nút *(đang làm)*',
    '- `Sửa src/Orders.tsx`','```diff\n  @@ -1 +1,2 @@\n  -a\n  +b\n  +c\n  ```',"- ✗ `$ echo 'date'`",'… (22 dòng phía trên)','lỗi cuối\n  ````',
    '## Codex\n\nĐã thêm.','## Lỗi\n\nHết hạn mức','## Workspace\n\nĐã chuyển tài khoản'])
    assert.ok(text.includes(part),'missing: '+part+'\n'+text);
  // Output that has a code fence of its own is wrapped in a longer one, so the file stays valid Markdown.
  assert.ok(text.includes('\n  ````\n  … (22 dòng phía trên)\n  dòng 22\n'));
  assert.ok(!transcript({title:'',cli:'Codex',folder:'',log,steps:false}).includes('<details>'));
  assert.ok(transcript({title:'',cli:'Codex',folder:'',log:[]}).startsWith('# Hội thoại\n'));
});
