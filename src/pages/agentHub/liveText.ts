// The answer that is being written right now.
//
// It changes many times a second, so it lives beside the board and not in it: only the
// conversation that shows it is told. Everything else on screen stays as it is.
import {tokenize} from './chatMarkdown';

const texts=new Map<string,string>();
const watchers=new Map<string,Set<()=>void>>();
export const liveText=(id:string)=>texts.get(id)||'';
export function setLiveText(id:string,text:string){
  if(text===liveText(id))return;
  if(text)texts.set(id,text);else texts.delete(id);
  watchers.get(id)?.forEach(tell=>tell());
}
export function watchLiveText(id:string,tell:()=>void){
  const mine=watchers.get(id)||new Set();
  watchers.set(id,mine.add(tell));
  return ()=>{mine.delete(tell);if(!mine.size&&watchers.get(id)===mine)watchers.delete(id)};
}

/** How long, in milliseconds, what has arrived is spread over. Longer than the gap between two clumps. */
const SPREAD=150;
/** More than this at once is a window that was hidden or a whole answer in one piece: shown as it is. */
const AT_ONCE=1200;
/** How many characters to show, `ms` after `shown` of `target` were on screen. */
export function revealed(shown:number,target:number,ms:number){
  const left=target-shown;
  if(left<=0||left>AT_ONCE)return target;
  return Math.min(target,shown+Math.max(1,Math.round(left*(1-Math.exp(-ms/SPREAD)))));
}
/** A place to cut at or after `at` that leaves an emoji, and a letter with its marks, in one piece. */
export function cutAt(text:string,at:number){
  let n=Math.min(at,text.length);
  while(n<text.length&&/^[\udc00-\udfff\p{M}\u200d]/u.test(text.slice(n,n+2)))n++;
  return n;
}

const divider=/^\s*\|?(\s*:?-+:?\s*\|)+\s*(:?-+:?)?\s*$/;
/**
 * The text as it can be drawn while its end is still missing. Without this the reader sees raw
 * marks turn into something else: two stars into bold, a dash into a heading, pipes into a table.
 */
export function settled(text:string){
  let fence='';
  for(const [,mark,rest] of text.matchAll(/^[ \t]*(`{3,}|~{3,})([^\n]*)$/gm)){
    if(!fence)fence=mark;
    else if(mark[0]===fence[0]&&mark.length>=fence.length&&!rest.trim())fence='';
  }
  if(fence)return text;
  const from=text.lastIndexOf('\n\n')+1;
  const head=text.slice(0,from);
  let last=text.slice(from);
  const lines=last.split('\n'),table=lines.findIndex(line=>/^\s*\|/.test(line));
  if(table>=0&&lines.length<table+3)return (head+lines.slice(0,table).join('\n')).trimEnd();
  if(table>=0&&divider.test(lines[table+1]))return text;
  const start=/(^|\n)[ \t]*(?:[-*+=]|[-=]{2}|\d{1,3}[.)]?|#{1,6}|>|`{1,2}|~{1,2})[ \t]*$/;
  if(start.test(last))return (head+last.replace(start,'')).trimEnd();
  last=last.replace(/!\[[^[\]\n]*(?:\](?:\([^()\s]*)?)?$/,'').replace(/\[([^[\]\n]*)(?:\](?:\([^()\s]*)?)?$/,'$1');
  // Code is looked at first: stars inside it are only stars.
  let bare=last.replace(/`[^`\n]*`/g,code=>'x'.repeat(code.length)),close='';
  const tick=bare.lastIndexOf('`');
  if(tick>=0){
    if(!last.slice(tick+1).trim()){last=last.slice(0,tick).trimEnd();bare=bare.slice(0,last.length)}
    else{close='`';bare=bare.slice(0,tick)+'x'.repeat(bare.length-tick)}
  }
  if(/(^|[^*])\*$/.test(bare)){last=last.slice(0,-1);bare=bare.slice(0,-1)}
  if((bare.match(/\*\*/g)||[]).length%2){
    if(/\*\*\s*$/.test(bare))last=last.trimEnd().slice(0,-2).trimEnd();
    else close+='**';
  }
  return head+(close?last.trimEnd()+close:last);
}

/** An answer cut into the blocks it is drawn in. `at` is where the blocks that can still change begin. */
export type Blocks={raw:string[];text:string;at:number;done:number};
/** The last two blocks may still change: a list goes on after a blank line, a paragraph becomes a table. */
const OPEN=2;
export function splitBlocks(text:string,last?:Blocks):Blocks{
  const same=!!last&&last.at>0&&text.length>=last.at&&text.startsWith(last.text.slice(0,last.at));
  const at=same?last.at:0,raw=same?last.raw.slice(0,last.done):[];
  const kept=raw.length,rest=text.slice(at);
  for(const token of rest&&tokenize(rest)||[]){
    // Blank lines belong to the block above them.
    if(token.type==='space'&&raw.length>kept)raw[raw.length-1]+=token.raw;
    else raw.push(token.raw);
  }
  // Text the reader changes on the way, such as other line endings, is kept in one piece.
  if(raw.slice(kept).join('')!==rest)return {raw:rest?[...raw.slice(0,kept),rest]:raw.slice(0,kept),text,at,done:kept};
  const done=Math.max(kept,raw.length-OPEN);
  return {raw,text,at:at+raw.slice(kept,done).join('').length,done};
}
