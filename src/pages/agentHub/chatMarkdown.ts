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
