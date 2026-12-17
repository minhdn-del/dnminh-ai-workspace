const assert = require('node:assert/strict');
const test = require('node:test');
const vm = require('node:vm');
const fs = require('node:fs');
const source = fs.readFileSync('src-tauri/resources/lightsession-safe.js', 'utf8');
function fixture(n) {
  let next = 1; const jobs = new Map(); let observer;
  const counters = { full: 0, protected: 0, measurements: 0, subtree: 0 };
  const makeTurn = (id) => {
    const values = new Map();
    const t = { nodeType: 1, isConnected: true, id, editor: false, widget: false,
      matches(s) { return s.startsWith('article') || (s.startsWith('input,textarea') && this.editor); },
      closest(s) { return this.matches(s) ? this : (s.startsWith('input,textarea') && this.ancestorProtected ? {} : null); },
      querySelector(s) { if (s.startsWith('input,textarea')) { counters.protected++; return this.widget ? {} : null; } return null; },
      getAttribute(name) { return name === 'data-testid' ? `conversation-turn-${id}` : null; },
      getBoundingClientRect() { counters.measurements++; return { height: 120, width: 700 }; },
      style: { getPropertyValue: k => values.get(k) || '', getPropertyPriority: () => '', setProperty: (k,v) => values.set(k,v), removeProperty: k => values.delete(k) } };
    return t;
  };
  let turns = Array.from({length:n}, (_,i)=>makeTurn(i+1));
  const document = { readyState:'complete', documentElement:{}, querySelectorAll() { counters.full++; return turns; }, removeEventListener() {} };
  const queue = f => { const id=next++; jobs.set(id,f); return id; };
  const window = {location:{origin:'https://chatgpt.com'}, CSS:{supports:()=>true}, setTimeout:queue, clearTimeout:id=>jobs.delete(id), requestAnimationFrame:queue, cancelAnimationFrame:id=>jobs.delete(id), getComputedStyle:()=>({contentVisibility:'visible'})}; window.top=window;
  class MutationObserver { constructor(fn){this.fn=fn;} observe(){observer=this.fn;} disconnect(){observer=undefined;} }
  vm.runInNewContext(source,{window,document,MutationObserver});
  const flush=()=>{let count=0;while(jobs.size){if(++count>10000)throw new Error('infinite scheduler');const [id,fn]=jobs.entries().next().value;jobs.delete(id);fn();}};
  const api=window.__DNMINH_LIGHTSESSION__;
  const attributes=(t,name)=>{observer([{type:'attributes',target:t,attributeName:name}]);flush();};
  const isOptimized=t=>t.style.getPropertyValue('content-visibility')==='auto';
  return {api,flush,counters,attributes,isOptimized, get turns(){return turns;},
    markdown(){const node={nodeType:1,matches:()=>false,querySelector(){counters.subtree++;return null;}};observer([{type:'childList',target:turns.at(-1),addedNodes:[node],removedNodes:[]}]);flush();},
    ancestor(){turns.forEach(t=>t.ancestorProtected=true);const ancestor={nodeType:1,matches:()=>false,closest:()=>null,querySelector:()=>turns[0],contains:()=>true};observer([{type:'attributes',target:ancestor,attributeName:'contenteditable'}]);flush();},
    append(){const t=makeTurn(turns.length+1);turns.push(t);observer([{type:'childList',target:document.documentElement,addedNodes:[t],removedNodes:[]}]);flush();return t;}, replace(){const old=turns;old.forEach(t=>t.isConnected=false);turns=Array.from({length:30},(_,i)=>makeTurn(i+1));observer([{type:'childList',target:document.documentElement,addedNodes:turns,removedNodes:old}]);flush();return old;}};
}
test('1200 turns: recent streaming attributes never rescan history or protected widgets',()=>{
 const f=fixture(1200);f.api.setEnabled(true);f.flush();assert.equal(f.turns.filter(f.isOptimized).length,1188);
 Object.assign(f.counters,{full:0,protected:0,measurements:0});
 for(let i=0;i<12;i++)f.attributes(f.turns.at(-1),'data-is-streaming');
 console.log('streaming counters',JSON.stringify(f.counters));assert.deepEqual(f.counters,{full:0,protected:0,measurements:0,subtree:0});
});
test('streaming new markdown skips all descendant selector searches in a recent turn',()=>{
 const f=fixture(2000);f.api.setEnabled(true);f.flush();Object.assign(f.counters,{full:0,protected:0,measurements:0,subtree:0});
 for(let i=0;i<100;i++)f.markdown();
 assert.deepEqual(f.counters,{full:0,protected:0,measurements:0,subtree:0});
});
test('an editable ancestor immediately releases all affected older turns',()=>{
 const f=fixture(40);f.api.setEnabled(true);f.flush();assert.equal(f.turns.filter(f.isOptimized).length,28);
 f.ancestor();assert.equal(f.turns.filter(f.isOptimized).length,0);
});
test('status reports only bounded counters and returns to zero after disable',()=>{
 const f=fixture(40);
 assert.equal(f.api.getStatus().enabled,false);
 f.api.setEnabled(true);f.flush();
 assert.deepEqual({...f.api.getStatus()},{version:3,supported:true,enabled:true,turns:40,optimized:28,pending:0});
 f.api.setEnabled(false);
 assert.deepEqual({...f.api.getStatus()},{version:3,supported:true,enabled:false,turns:0,optimized:0,pending:0});
});
test('old editor updates only its own turn, including restoring after editing',()=>{
 const f=fixture(1200);f.api.setEnabled(true);f.flush();Object.assign(f.counters,{full:0,protected:0,measurements:0});
 const t=f.turns[0];t.editor=true;f.attributes(t,'contenteditable');assert.equal(f.isOptimized(t),false);t.editor=false;f.attributes(t,'contenteditable');assert.equal(f.isOptimized(t),true);assert.equal(f.counters.full,0);assert.ok(f.counters.protected<=4);
});
test('append ages out exactly one recent turn; replace and disable release old styles',()=>{
 const f=fixture(1200);f.api.setEnabled(true);f.flush();Object.assign(f.counters,{full:0,protected:0,measurements:0});
 const t=f.append();assert.equal(f.isOptimized(t),false);assert.equal(f.isOptimized(f.turns[1188]),true);assert.ok(f.counters.protected<=3);assert.equal(f.counters.measurements,1);
 const old=f.replace();assert.equal(old.filter(f.isOptimized).length,0);assert.equal(f.turns.filter(f.isOptimized).length,18);f.api.setEnabled(false);f.flush();assert.equal(f.turns.filter(f.isOptimized).length,0);
});
test('dispose cancels pending work and never restarts the engine',()=>{
 const f=fixture(2000);f.api.setEnabled(true);f.api.dispose();f.flush();
 assert.equal(f.turns.filter(f.isOptimized).length,0);
 assert.equal(f.api.setEnabled(true),false);f.flush();
 assert.equal(f.api.getStatus().turns,0);
 assert.equal(f.api.getStatus().pending,0);
});
