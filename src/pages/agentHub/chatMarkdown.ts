import {marked,type Token} from 'marked';

// Use the lexer only. No HTML from the assistant is inserted into the document.
export function tokenize(text:string):Token[]|null{
  if(text.length>160_000)return null;
  try{return marked.lexer(text,{gfm:true,breaks:true})}
  catch{return null}
}
export function webLink(href:string){
  if(!/^https?:\/\//i.test(href)||/[\u0000-\u0020\\]/.test(href))return;
  try{
    const url=new URL(href);
    if(!url.username&&!url.password)return url.href;
  }catch{/* malformed or still streaming */}
}

export function tableText(rows:string[][]){
  return rows.map(row=>row.map(value=>{
    const clean=value.replace(/[\t\r\n\u0000]+/g,' ').trim();
    // Excel can execute pasted formulas. Keep signed decimal numbers numeric.
    if(/^[=+@\-＝＋＠－]/.test(clean)&&!/^[-+]?\d+([.,]\d+)?$/.test(clean))return "'"+clean;
    return clean;
  }).join('\t')).join('\r\n');
}

/**
 * The words of a Markdown text on one line, without its marks: for a preview.
 * A table or a block of code is named instead of being spelled out.
 */
export function plain(text:string,max=240){
  const squeeze=(value:string)=>value.replace(/\s+/g,' ').trim();
  const cut=(value:string)=>value.length>max?value.slice(0,Math.max(1,max-1)).trimEnd()+'…':value;
  const tokens=tokenize(text.length>24_000?text.slice(0,24_000):text);
  if(!tokens)return cut(squeeze(text));
  type Part=Token&{tokens?:Token[];text?:string;items?:Token[];rows?:unknown[];lang?:string};
  const words=(token:Token):string=>{
    const t=token as Part;
    switch(t.type){
      case 'space':case 'hr':case 'html':case 'def':return '';
      case 'br':return ' ';
      case 'code':return '['+(t.lang?t.lang.trim().split(/\s+/)[0]+' · ':'')+(t.text||'').split('\n').length+' dòng mã]';
      case 'table':return '[bảng '+(t.rows?.length??0)+' dòng]';
      case 'list':return (t.items||[]).map(words).filter(Boolean).join(' · ');
      case 'list_item':case 'blockquote':return (t.tokens||[]).map(words).filter(Boolean).join(' ');
      default:return t.tokens?.length?t.tokens.map(words).join(''):t.text??'';
    }
  };
  return cut(squeeze(tokens.map(words).filter(Boolean).join(' ')));
}
