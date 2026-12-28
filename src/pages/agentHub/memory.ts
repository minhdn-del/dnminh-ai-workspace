import {latest,progressOf,startProgress,type Snapshot} from './activity';
import {nextOf,type Line} from './workspace';

// Conversations as they were shown, with what the AI did in each turn, kept on this computer
// so they are still there after the app restarts. The CLI keeps its own record for the AI;
// this one is for the person reading. Nothing here is ever sent anywhere.
const NAME='dnminh.agentHub.history',STORE='sessions';
const TURNS=40,ROWS=240,DETAIL=6000,TEXT=400_000;
export type Kept={id:string;at:number;log:Line[];turns:[number,Snapshot][]};

/** A turn as it is stored: the latest rows, long outputs cut to their end. */
function slim(feed:Snapshot):Snapshot{
  return {...feed,status:'',rows:latest(feed.rows,ROWS).map(row=>row.detail&&row.detail.length>DETAIL?{...row,detail:row.detail.slice(-DETAIL)}:row)};
}
export function pack(id:string,log:Line[]):Kept{
  const turns:[number,Snapshot][]=[];
  log.forEach((row,index)=>{
    const feed=progressOf(row)?.snapshot();
    if(feed?.rows.length)turns.push([index,slim(feed)]);
  });
  return {id,at:Date.now(),turns:turns.slice(-TURNS),
    log:log.map(({type,text,detail,turn,next})=>({type,text:text.slice(0,TEXT),...(detail?{detail:detail.slice(0,TEXT)}:{}),...(turn?{turn}:{}),...(next?{next}:{})}))};
}
/** The saved conversation as rows the chat can show. Anything that is not a row is left out. */
export function unpack(saved:unknown):Line[]{
  const record=saved as Partial<Kept>|undefined;
  if(!record||!Array.isArray(record.log))return [];
  const kinds=['you','reply','error','note'];
  const log:(Line|undefined)[]=record.log.map(row=>{
    if(!row||!kinds.includes(row.type)||typeof row.text!=='string')return;
    const next=nextOf(row.next);
    return {type:row.type,text:row.text,...(typeof row.detail==='string'?{detail:row.detail}:{}),...(typeof row.turn==='string'?{turn:row.turn}:{}),...(next?{next}:{})};
  });
  for(const turn of Array.isArray(record.turns)?record.turns:[]){
    const [index,feed]=Array.isArray(turn)?turn:[];
    const row=typeof index==='number'?log[index]:undefined;
    if(row&&feed&&Array.isArray(feed.rows)&&feed.rows.every(r=>r&&typeof r.text==='string'&&typeof r.n==='number'))startProgress(row,feed);
  }
  return log.filter((row):row is Line=>!!row);
}

let opening:Promise<IDBDatabase|undefined>|undefined;
function open(){
  return opening??=new Promise(resolve=>{
    try{
      if(typeof indexedDB==='undefined')return resolve(undefined);
      const request=indexedDB.open(NAME,1);
      request.onupgradeneeded=()=>{request.result.createObjectStore(STORE,{keyPath:'id'})};
      request.onsuccess=()=>resolve(request.result);
      request.onerror=request.onblocked=()=>resolve(undefined);
    }catch{resolve(undefined)}
  });
}
async function store<T>(mode:IDBTransactionMode,work:(sessions:IDBObjectStore)=>IDBRequest<T>){
  const db=await open();
  if(!db)return undefined;
  return new Promise<T|undefined>(resolve=>{
    try{
      const request=work(db.transaction(STORE,mode).objectStore(STORE));
      request.onsuccess=()=>resolve(request.result);
      request.onerror=()=>resolve(undefined);
    }catch{resolve(undefined)}
  });
}
/** Saves a conversation. A failure only means it will not be there after a restart. */
export const keep=(id:string,log:Line[])=>log.length?store('readwrite',sessions=>sessions.put(pack(id,log))).then(()=>{}):forget(id);
export const recall=async(id:string)=>unpack(await store('readonly',sessions=>sessions.get(id)));
export const forget=(id:string)=>store('readwrite',sessions=>sessions.delete(id)).then(()=>{});
