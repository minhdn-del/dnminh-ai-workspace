import {test} from 'node:test';
import assert from 'node:assert/strict';
import {startProgress} from '../src/pages/agentHub/activity';
import {editedFiles,editsIn} from '../src/pages/agentHub/edits';
import {closeSide,fitSide,pickSide,readSide,shows,sideWidth,toggleSide} from '../src/pages/agentHub/side';

const did=(feed:ReturnType<typeof startProgress>,text:string,detail='',state:'ended'|'failed'='ended',kind='edit')=>{
  feed.event('',{type:'activity',state:'started',kind,text,item:text+detail});
  feed.event('',{type:'activity',state,kind,text:'',item:text+detail,detail});
};
const turn=()=>{const row={type:'you',text:'x'} as any;return {row,feed:startProgress(row)}};

test('the files of a session are listed once each, the latest first, with all their lines', ()=>{
  const one=turn(),two=turn();
  did(one.feed,'Sửa src/phi-giao.ts','- a\n+ b\n+ c');
  did(one.feed,'Đọc src/khac.ts','','ended','read');
  did(one.feed,'Ghi src/dat-hoa.tsx','+ 1\n+ 2');
  did(two.feed,'Sửa SRC\\phi-giao.ts','+ d');
  assert.deepEqual(editedFiles([one.row,two.row]),[
    {path:'SRC\\phi-giao.ts',added:3,removed:1},
    {path:'src/dat-hoa.tsx',added:2,removed:0},
  ]);
});

test('an edit of several files counts the lines of each, past the names its label has room for', ()=>{
  const {row,feed}=turn();
  did(feed,'Sửa a.rs, b.rs, c.rs và 1 tệp khác','update a.rs\n@@ -1 +1 @@\n-x\n+y\n unchanged\nadd b.rs\n+z\ndelete c.rs\n-q\nupdate du an/d.rs\n+k');
  assert.deepEqual(editedFiles([row]).sort((x,y)=>x.path.localeCompare(y.path)),[
    {path:'a.rs',added:1,removed:1},{path:'b.rs',added:1,removed:0},{path:'c.rs',added:0,removed:1,gone:true},{path:'du an/d.rs',added:1,removed:0},
  ]);
});

test('a failed edit changed nothing, and a file written again is no longer gone', ()=>{
  const {row,feed}=turn();
  did(feed,'Sửa a.ts','- x\n+ y','failed');
  assert.deepEqual(editedFiles([row]),[]);
  did(feed,'Sửa a.ts','delete a.ts\n-x');
  did(feed,'Sửa a.ts','add a.ts\n+n');
  assert.deepEqual(editedFiles([row]),[{path:'a.ts',added:1,removed:1}]);
  // Counting a long session again for every step would be felt while the AI writes.
  assert.equal(editsIn(feed.snapshot()),editsIn(feed.snapshot()));
  const before=editsIn(feed.snapshot());
  did(feed,'Đọc b.ts','','ended','read');
  assert.ok(editsIn(feed.snapshot()).every((edit,i)=>edit===before[i]),'a later step does not count the earlier edits again');
});

test('the panel comes back as it was left, and damaged settings start afresh', ()=>{
  const fresh={open:true,pinned:true,width:312,folded:[],at:'',tight:false,over:false};
  assert.deepEqual(readSide('{"open":false,"pinned":false,"width":400,"folded":["kids"]}'),{...fresh,open:false,pinned:false,width:400,folded:['kids']});
  assert.deepEqual(readSide(null),fresh);
  assert.deepEqual(readSide('{"width":"wide","folded":3'),fresh);
  assert.deepEqual([sideWidth(10),sideWidth(333.4),sideWidth(9999),sideWidth(NaN)],[270,333,460,312]);
});

test('the button of a session closes the panel only when it shows that session', ()=>{
  const start=readSide(null);
  const one=toggleSide({...start,open:false},'a');
  assert.deepEqual([one.open,one.at],[true,'a']);
  const two=toggleSide(one,'b');
  assert.deepEqual([two.open,two.at],[true,'b']);
  assert.equal(toggleSide(two,'b').open,false);
  // With one session in view the panel is always about that one, whatever was pressed before.
  assert.equal(toggleSide(two,'c',true).open,false);
  assert.equal(pickSide(two,'b'),two,'nothing to draw again');
});

test('touching a pane says which session the panel is about', ()=>{
  const start=readSide(null);
  assert.equal(shows(pickSide(start,'b'),'b',false),true);
  assert.equal(shows(pickSide(start,'b'),'a',false),false);
  assert.equal(shows(start,'a',true),true);
  assert.equal(shows({...start,open:false},'a',true),false);
});

test('a window too small for a pinned panel hides it until its button is pressed, then gives it back', ()=>{
  const wide=fitSide(readSide(null),1000,true);
  assert.deepEqual([wide.tight,shows(wide,'a',true)],[false,true]);
  const small=fitSide(wide,700,true);
  assert.deepEqual([small.tight,shows(small,'a',true)],[true,false],'it must not cover the conversation on its own');
  const asked=toggleSide(small,'a',true);
  assert.deepEqual([shows(asked,'a',true),asked.open],[true,true]);
  assert.equal(shows(closeSide(asked),'a',true),false);
  assert.equal(shows(fitSide(closeSide(asked),1000,true),'a',true),true,'closing it there does not close it in a large window');
  // Several sessions side by side need more room than one.
  assert.equal(fitSide(wide,900,false).tight,true);
  assert.equal(fitSide(wide,0,true),wide,'not measured yet');
  assert.equal(fitSide(wide,1200,true),wide,'nothing to draw again');
  // One that floats by choice covers nothing it was not asked to.
  assert.equal(shows(fitSide({...wide,pinned:false},700,true),'a',true),true);
});
