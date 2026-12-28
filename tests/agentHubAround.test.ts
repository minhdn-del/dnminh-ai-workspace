import {test} from 'node:test';
import assert from 'node:assert/strict';
import {startProgress} from '../src/pages/agentHub/activity';
import {madeFiles} from '../src/pages/agentHub/edits';
import {fileRef} from '../src/pages/agentHub/fileRef';
import {modelChoices} from '../src/pages/agentHub/modelChoices';
import {placeName,placesIn,placesOf} from '../src/pages/agentHub/places';
import {headline,keepQuota,limitsOf,quotaKept} from '../src/pages/agentHub/quota';

const turn=()=>{const row={type:'you',text:'x'} as any;return {row,feed:startProgress(row)}};
const did=(feed:ReturnType<typeof startProgress>,kind:string,text:string,more:{dir?:string;detail?:string}={})=>{
  feed.event('',{type:'activity',state:'started',kind,text,item:text,...more});
  feed.event('',{type:'activity',state:'ended',kind,text:'',item:text,...more});
};

test('the folders the work went through, the latest first, however they are written', ()=>{
  const one=turn(),two=turn();
  did(one.feed,'command','$ npm test',{dir:'D:\\Du An\\chinh'});
  did(one.feed,'edit','Sửa D:\\cay\\viec-a\\src\\a.ts',{detail:'- x\n+ y'});
  did(two.feed,'command','$ cd /d/cay/viec-b && npm test');
  did(two.feed,'command','$ git -C "D:/cay/viec c" status');
  did(two.feed,'command','$ cd /d d:\\CAY\\viec-a\\src & dir');
  assert.deepEqual(placesOf([one.row,two.row]),['d:/CAY/viec-a/src','D:/cay/viec c','D:/cay/viec-b','D:/Du An/chinh']);
});

test('looking at a file, a relative folder or a path inside other words is not going there', ()=>{
  const {row,feed}=turn();
  did(feed,'read','Đọc D:\\cay\\viec-a\\a.ts');
  did(feed,'command','$ cd src && cat D:/cay/viec-b/a.ts && echo "cd D:/cay/x"');
  did(feed,'command','$ git worktree list',{detail:'D:/cay/viec-c  abc [nhanh]'});
  did(feed,'edit','Sửa src/a.ts');
  did(feed,'command','$ cd \\\\may-khac\\chung');
  assert.deepEqual(placesOf([row]),[]);
});

test('a long session is not read again at every step', ()=>{
  const {feed}=turn();
  did(feed,'command','$ cd D:/cay/viec-a');
  assert.equal(placesIn(feed.snapshot()),placesIn(feed.snapshot()));
});

test('a folder is named by its project first, then by itself when that says more', ()=>{
  assert.deepEqual(placeName({name:'dnminh-ai-workspace',root:'D:\\Claude\\worktrees\\ai-workspace-lua'}),['dnminh-ai-workspace','ai-workspace-lua']);
  assert.deepEqual(placeName({name:'cua-hang',root:'D:/code/cua-hang'}),['cua-hang','']);
});

test('files an answer hands over are results too, once each, and source files it only mentions are not', ()=>{
  const {row,feed}=turn();
  did(feed,'edit','Ghi D:/app/bao-cao.html',{detail:'+ 1'});
  const reply={type:'reply',text:'Bản Windows: `MSTrans-1.20.0-win-x64.zip`, Android: [bản cài](D:/app/out/MSTrans-1.13.0-142.apk).\nĐã sửa `src/a.ts:12`, xem `bao-cao.html`.\n- D:\\app\\out\\anh.png'};
  const later={type:'reply',text:'Dựng lại `MSTrans-1.20.0-win-x64.zip` rồi. Xem https://example.test/tai/khac.zip'};
  assert.deepEqual(madeFiles([row,reply,later]).map(f=>f.path),['MSTrans-1.20.0-win-x64.zip','D:/app/out/MSTrans-1.13.0-142.apk','D:\\app\\out\\anh.png','D:/app/bao-cao.html']);
  assert.deepEqual([fileRef('MSTrans-1.13.0-142.apk')?.path,fileRef('cai-dat.exe')?.path],['MSTrans-1.13.0-142.apk','cai-dat.exe']);
});

const now=Date.now()/1000;
test('the line under the box says the hours, and the week only once that is what stops the work', ()=>{
  const account=(hour:number,week:number)=>({kind:'codex' as const,quota:[{used:hour,minutes:300,reset:now+60},{used:week,minutes:10080,reset:now+60}]});
  const say=(hour:number,week:number)=>{const h=headline(limitsOf(account(hour,week)));return h&&[h.minutes,h.left,h.low]};
  assert.deepEqual(say(70,11),[300,30,false]);
  assert.deepEqual(say(85,11),[300,15,true]);
  assert.deepEqual(say(20,85),[300,80,false]);
  assert.deepEqual(say(20,95),[10080,5,true]);
  assert.equal(headline(limitsOf({kind:'codex'})),null);
  // A window whose time has come is full again, whatever was last heard of it.
  assert.equal(limitsOf({kind:'codex',quota:[{used:90,minutes:300,reset:now-5}]})[0].left,100);
});

test('Antigravity counts the quota of the group its model belongs to, and offers its models with their levels', ()=>{
  const a={kind:'agy' as const,
    models:[{id:'gemini-4-neon',label:'Gemini Neon',efforts:['low','high'],tiers:[]},{id:'claude-opus-5-5',label:'Claude Opus 5.5',efforts:['low'],tiers:[]}],
    limits:[{name:'Gemini Models',models:['Gemini Neon'],quota:[{used:5,minutes:300,reset:0}]},{name:'Claude and GPT models',models:['Claude Opus 5.5'],quota:[{used:40,minutes:300,reset:0}]}]};
  assert.deepEqual([limitsOf(a,'')[0].left,limitsOf(a,'gemini-4-neon')[0].left,limitsOf(a,'claude-opus-5-5')[0].left],[95,95,60]);
  const chosen=modelChoices({model:'gemini-4-neon'},a);
  assert.deepEqual([chosen.label,chosen.efforts,chosen.models.length],['Gemini Neon',['low','high'],2]);
});

test('what Claude last said about its quota is still there after the app opens again', ()=>{
  const store=new Map<string,string>();
  Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{getItem:(k:string)=>store.get(k)??null,setItem:(k:string,v:string)=>void store.set(k,v)}});
  const quota=[{used:20,minutes:300,reset:1},null];
  keepQuota('claude_1',quota);
  assert.deepEqual(quotaKept('claude_1'),quota);
  assert.equal(quotaKept('claude_2'),undefined);
  store.set([...store.keys()][0],'{"claude_1":[{"used":"nhiều"}]}');
  assert.equal(quotaKept('claude_1'),undefined);
});
