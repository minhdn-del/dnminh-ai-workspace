// The planner may suggest paths, never accounts, permissions or directories.
const normalize=(text:string)=>text.normalize('NFC').toLowerCase().replace(/[^\p{L}\p{N}]+/gu,' ').trim();
export function duplicate(values:string[],min=1){
  const keys=values.map(normalize).filter(v=>v.length>=min);
  return keys.length!==new Set(keys).size;
}
export function splitFiles(answer:string,tasks:{task:string}[],enabled:boolean){
  if(!answer.trim().startsWith('DN_SPLIT'))return;
  const bad='Không thể chia nhóm an toàn. Cần hai danh sách tệp riêng và một phiên soát.';
  if(!enabled||tasks.length!==3||answer.trim()!=='DN_SPLIT')throw Error(bad);
  const seen:string[]=[];
  return tasks.slice(0,2).map(({task})=>{
    const header=/^FILES: ([^\r\n]+)\r?\n\S/.exec(task.trim());
    if(!header)throw Error(bad);
    const files=header[1].split('|').map(f=>f.trim());
    if(files.length>12)throw Error(bad);
    for(const file of files){
      const key=file.toLowerCase();
      if(file.length>190||key.split('/').some(p=>!/^[a-z0-9_-][a-z0-9_. -]*$/.test(p)||/[. ]$/.test(p)||/^(?:con|aux|prn|nul|com\d*|lpt\d*)(?:\.|$)/.test(p))||
        seen.some(s=>s===key||s.startsWith(key+'/')||key.startsWith(s+'/')))throw Error(bad);
      seen.push(key);
    }
    return files;
  });
}

export type Measure={who:string;slot:string;model:string;kind:string;ms:number;tokens?:number;ok:boolean;at:number};
export function category(role:string,task:string){
  if(role==='review')return 'Soát';
  if(role==='write')return /(?:\btest\b|kiểm thử|kiểm tra tự động)/i.test(task)?'Viết kiểm thử':'Sửa tệp';
  return /(?:phân tích|đối chiếu|so sánh)/i.test(task)?'Phân tích':'Tra cứu';
}
export function metrics(samples:Measure[],now=Date.now()){
  const map=new Map<string,{slot:string;model:string;kind:string;n:number;ok:number;ms:number;tokens:number;measured:number}>();
  for(const m of samples){
    if(!(m.ms>=0&&m.at<=now&&now-m.at<90*86400000))continue;
    const key=JSON.stringify([m.who,m.kind,m.model]);
    const v=map.get(key)||{slot:m.slot,kind:m.kind,model:m.model,n:0,ok:0,ms:0,tokens:0,measured:0};
    v.n++;v.ok+=Number(m.ok);v.ms+=m.ms;
    if(m.tokens&&m.tokens>0){v.tokens+=m.tokens;v.measured++}
    map.set(key,v);
  }
  return map;
}
export function prefer<T>(choices:T[],table:ReturnType<typeof metrics>,key:(item:T)=>string){
  // Only compare candidates with enough evidence, and leave all other positions alone.
  const ranked=choices.flatMap(item=>{
    const s=table.get(key(item));
    return s&&s.n>=3?[{item,rate:s.ok/s.n,time:s.ms/s.n}]:[];
  }).sort((a,b)=>b.rate-a.rate||a.time-b.time);
  const known=new Set(ranked.map(r=>r.item));
  let i=0;
  return choices.map(x=>known.has(x)?ranked[i++].item:x);
}
export function relevant<T extends {goal:string;at:number}>(items:T[],query:string){
  const words=new Set(normalize(query).split(' ').filter(w=>w.length>=3));
  const score=(t:T)=>new Set(normalize(t.goal).split(' ').filter(w=>words.has(w))).size;
  const sorted=items.slice().sort((a,b)=>b.at-a.at);
  return sorted.length?[sorted[0],...sorted.slice(1).sort((a,b)=>score(b)-score(a)).slice(0,2)]:[];
}
