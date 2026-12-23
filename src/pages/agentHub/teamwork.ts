// Local measurements of delegated work. They inform the user, never the routing.
export type Measure={who:string;slot:string;model:string;kind:string;ms:number;tokens?:number;ok:boolean;at:number};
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
