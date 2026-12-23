import {useSyncExternalStore} from 'react';
import {readBoard,writeBoard,saveSnapshot,readSnapshot,snapshotExists} from './recovery';
import {controls, restoreAlarm, type Controls, type SharedNote} from './control';
import type {Identity,Session} from './hub';

export type Stage='pending'|'running'|'blocked'|'review'|'done';
// Kept so cards saved by earlier versions still open with their history.
export type Cutover={batch:string;at:number;total:number;keep:string[];
 parts:{id:string;title:string;from:string;state:'waiting'|'reading'|'writing'|'received';point:string}[]};
export type Receipt={name:string;text:string;key:string};
export type Card={id:string;folder:string;goal:string;after?:string;depends?:string[];status:Stage;result?:string;lead?:string;at:number;attempt:number;due?:number;priority?:boolean;batch?:string;feedback?:string;history?:string[];reports?:Receipt[];usage?:string;transfers?:Cutover[];
 approvalId?:string; recovery?:{identity:string;point:string}};
export type Reminder={claimed?:boolean;resume?:boolean;reason?:string;last?:number;lastReport?:string;id:string;session:string;identity:string;folder:string;due:number;interval:number;visible:boolean;text:string;model:string;effort:string;active:boolean};
type Data={reviewBudget?:boolean;controls?:Controls;shared?:SharedNote[];measures?:import('./teamwork').Measure[];notes:Record<string,string>;items:Card[];limit:number;day:string;counts:Record<string,number>;caps?:Record<string,number>;usage?:Record<string,number>;archive?:Session[];alarms?:Reminder[]};
const today=()=>new Date().toLocaleDateString('sv-SE');
let data:Data={notes:{},items:[],limit:0,day:today(),counts:{}};
let state={...data,snapshotAt:0,ready:false,error:'',armed:'',folder:'',notice:'',saving:false};
const listeners=new Set<()=>void>();
export const ops=()=>state;
export function useOps(){return useSyncExternalStore(fn=>{listeners.add(fn);return ()=>{listeners.delete(fn)}},ops)}
export function signal(change:Partial<Pick<typeof state,'armed'|'folder'|'notice'|'saving'|'error'|'ready'|'snapshotAt'>>){
 state={...state,...data,...change};listeners.forEach(fn=>fn());
}
let saves=Promise.resolve(),rev=0;
export function persist(change:Partial<Data>){
 if(!state.ready||state.error)return false;
 data={...data,...change};
 const version=data,v=++rev;
 signal({saving:true});
 saves=saves.then(async()=>{
  if(state.error)return;
  // Coalesce pending snapshots. A flush still waits for the newest version.
  if(v!==rev)return;
  await writeBoard(JSON.stringify(version));
  try{
    if(version.alarms?.some(a=>a.resume&&a.active))localStorage.setItem('dnminh.agentHub.hasRecurring','1');
    else localStorage.removeItem('dnminh.agentHub.hasRecurring');
  }catch{ /* The encrypted board remains authoritative when Hub opens. */ }
  if(v===rev)signal({saving:false});
 }).catch(()=>signal({error:'Không lưu được bảng việc. Đã dừng tự động. Hãy sao chép kết quả trước khi thoát.',armed:'',saving:false}));
 return true;
}
export async function flushed(){
 let pending;
 do {pending=saves;await pending} while(pending!==saves);
 return state.ready&&!state.error;
}
let boot:Promise<void>|undefined;
// Keep only a one-time receipt until the encrypted transaction finishes.
// No task data in the receipt, no re-arming queued work after startup.
const ackKey=(nonce:string)=>'dnminh.agentHub.accepted.'+nonce;
function forgetAck(nonce:string){
 try{localStorage.removeItem(ackKey(nonce))}catch{ /* fresh nonce on each review */ }
}
export async function approve(t:Card){
 if(!state.ready||state.error||t.status!=='review'||!data.items.includes(t))return false;
 const nonce=t.approvalId;
 if(nonce)try{localStorage.setItem(ackKey(nonce),'1')}catch{ /* wait for the board */ }
 if(!editCard(t.id,{status:'done'})||!await flushed())return false;
 if(nonce)forgetAck(nonce);
 return true;
}
function parseData(raw:string):Data {
 const value=JSON.parse(raw);
 if(!value||!Array.isArray(value.items)||!value.notes||!value.counts||
   (value.alarms!==undefined&&!Array.isArray(value.alarms))||
   (value.shared!==undefined&&!Array.isArray(value.shared))) throw Error('Bảng việc không hợp lệ.');
 return value;
}
export function activeControls(){return controls(data.controls)}
export async function backupOps(){
 if(!await flushed())return false;
 try{
   signal({snapshotAt:await saveSnapshot(JSON.stringify(data))});
   return true;
 }catch{return false}
}
// Restore content only. Never restore live approvals, grants, active schedules,
// account budgets or the status of a process from the backup.
export async function recoverOps(){
 if(state.armed||state.saving||state.ready&&!state.error&&data.items.some(x=>x.status==='running'))return false;
 const revision=rev;
 try{
   const source=parseData((await readSnapshot()).value);
   const restored:Data={
     notes:source.notes,shared:source.shared,archive:source.archive,measures:source.measures,
     alarms:source.alarms?.map(x=>({...x,active:false,claimed:false})),
     items:source.items.map(x=>x.status==='running'||x.status==='pending'
        ?{...x,status:'blocked',approvalId:undefined,result:'Đã khôi phục từ bản sao. Kiểm tra trước khi giao lại.'}
        :{...x,approvalId:x.status==='review'?crypto.randomUUID():undefined}),
     ...(state.ready?{caps:data.caps,controls:data.controls,counts:data.counts,usage:data.usage,day:data.day,limit:data.limit,reviewBudget:data.reviewBudget}
       :{controls:controls(source.controls),counts:{},day:today(),limit:0,reviewBudget:false})};
   if(revision!==rev||state.armed||state.saving)return false;
   signal({ready:false});
   await writeBoard(JSON.stringify(restored));
   return true;
 }catch{signal({error:'Không thể khôi phục. Giữ lại bản sao để kiểm tra.'});return false}
}
export function initOps(){
 return boot??=(async()=>{
  try{
   if(await snapshotExists()){
     const previous=await readSnapshot().catch(()=>undefined);
     if(previous)signal({snapshotAt:previous.at});
   }
   const raw=await readBoard();
   const accepted:string[]=[];
   if(raw){
    const saved=parseData(raw);
    if(!await snapshotExists())signal({snapshotAt:await saveSnapshot(raw)});
    for(const card of saved.items){
     if(card.status!=='review'||!card.approvalId)continue;
     try{
      if(localStorage.getItem(ackKey(card.approvalId))==='1'){
       accepted.push(card.approvalId);card.status='done';card.approvalId=undefined;
      }
     }catch{ /* Without a receipt the result remains pending review. */ }
    }
    data={...saved,controls:controls(saved.controls),alarms:saved.alarms?.map(a=>restoreAlarm(a,Date.now())),items:saved.items.map(t=>t.status==='running'?{...t,status:'blocked',result:'Bị ngắt khi đang làm. Kiểm tra tệp đã thay đổi trước khi chạy lại.'}:t)};
   }
   signal({ready:true});
   if(raw&&persist({})&&accepted.length&&await flushed())accepted.forEach(forgetAck);
  } catch{signal({error:'Không mở được dữ liệu đã lưu. Hãy mở lại Workspace. Đã khóa chạy tự động để bảo vệ bản gốc.'})}
 })();
}
export function allowance(){return data.day===today()?Object.values(data.counts).reduce((a,b)=>a+b,0):0}
export function room(turns:number){return !data.limit||allowance()+turns<=data.limit}
// A second slot for the same subscription must not reset its daily limit.
export function accountKey(a:Identity){
 return JSON.stringify([a.kind,a.email?.trim().toLowerCase()||a.slot||a.kind]);
}
export function usedBy(a:Identity){
 return data.day===today()?data.usage?.[accountKey(a)]||0:0;
}
export function reserveTurn(a:Identity){
 // Counting is bookkeeping. Only a limit the user typed in can hold a turn back.
 if(!state.ready||state.error)return '';
 if(!room(1))return 'Đã đủ số lượt AI trong ngày. Xem Bảng việc để điều chỉnh.';
 const key=accountKey(a),cap=data.caps?.[key];
 if(cap&&usedBy(a)+1>cap)return 'Tài khoản này đã đủ lượt hôm nay. Xem giới hạn ở Bảng việc.';
 const day=today(),counts=day===data.day?{...data.counts}:{};
 const usage=day===data.day?{...data.usage}:{};
 usage[key]=usedBy(a)+1;
 const slot=a.slot||a.kind;
 counts[slot]=(counts[slot]||0)+1;
 persist({counts,usage,day});return '';
}
export function clean(text:string){return text.replace(/(?:Bearer\s+\S+|sk-[A-Za-z0-9_-]{12,}|gh[pousr]_[a-zA-Z0-9_]{12,}|(?:api[_-]?key|password|access_token|refresh_token|mật khẩu)\s*[:=]\s*["']?[^\s"']+)/gi,'[đã ẩn]')}
/** Notes the user saved for a project, offered to the AI as context. */
export function projectNotes(folder:string){
 if(!folder)return '';
 const own=data.notes[folder]?.trim();
 const shared=(data.shared||[]).filter(n=>n.folders.includes(folder)).sort((a,b)=>b.updated-a.updated).slice(0,5)
   .map(n=>'- '+n.title.slice(0,80)+': '+n.text.slice(0,1000));
 return clean([own,...shared].filter(Boolean).join('\n')).slice(0,6000);
}
export function dependencies(t:Card){
 return [...new Set([...(t.after?[t.after]:[]),...t.depends||[]])];
}
export function ready(t:Card,items:Card[]){
 return t.status==='pending'&&(!t.due||t.due<=Date.now())&&dependencies(t).every(id=>items.some(a=>a.id===id&&a.folder===t.folder&&a.status==='done'));
}
export function approvedInputs(t:Card,items:Card[]){
 const ids=dependencies(t);
 if(!ids.length)return '';
 const inputs=ids.map(id=>items.find(p=>p.id===id&&p.folder===t.folder&&p.status==='done'));
 if(inputs.some(p=>!p))throw Error('Chưa đủ kết quả được duyệt.');
 const length=Math.max(1500,Math.floor(24000/ids.length));
 return 'Kết quả các việc trước đã được người dùng duyệt:\n'+inputs.map((p,i)=>'['+(i+1)+'] '+clean(p!.goal).slice(0,120)+'\n'+clean(p!.result||'').slice(0,length)).join('\n\n');
}
export function enqueue(folder:string,goal:string,after?:string,due?:number,priority=false,depends:string[]=[]){
 if(!folder||!goal.trim()||goal.length>60000||due!==undefined&&!Number.isFinite(due))return false;
 const card:Card={id:crypto.randomUUID(),folder,goal:goal.trim(),after,depends,status:'pending',at:Date.now(),attempt:0,due,priority};
 // Only older tasks in this exact working folder can be selected. No cycles.
 if(dependencies(card).length>8||dependencies(card).some(id=>!data.items.some(t=>t.folder===folder&&t.id===id)))return false;
 return persist({items:[...data.items,card]});
}
export function editCard(id:string,changes:Partial<Omit<Card,'id'|'folder'|'after'|'depends'>>){
 const review=changes.status?{approvalId:changes.status==='review'?crypto.randomUUID():undefined}:{};
 return persist({items:data.items.map(t=>t.id===id?{...t,...changes,...review,at:Date.now()}:t)});
}
export function removeCard(id:string){
 if(data.items.some(t=>dependencies(t).includes(id)||t.id===id&&t.status==='running'))return false;
 return persist({items:data.items.filter(t=>t.id!==id)});
}
