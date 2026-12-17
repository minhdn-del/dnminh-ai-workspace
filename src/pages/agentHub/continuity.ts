import {command, emailOf, type Allocation} from './autopilot';
import {signature, type Director} from './director';
import {remaining} from './coordination';
import type {Identity, Session} from './hub';
import {checkpointText} from './recovery';
import {clean,type Receipt} from './operations';

export const bindingFor=(s:Session)=>JSON.stringify([s.key,s.email,s.space||'']);
// Store the full, redacted report separately. The recovery prompt is short
// enough for the CEO input and never grants a new write on restart.
export function recoveryBundle(owner:Session,goal:string,workers:Session[],results:Map<string,string>,at=Date.now()){
  const reports:Receipt[]=[];
  const parts=workers.map(s=>{
    const result=results.get(s.id);
    const name=clean(s.title);
    if(result)reports.push({name,key:s.key,text:clean(result)});
    const status=result?'Đã nhận':s.job?.role==='write'?'Chưa rõ phần đã ghi, phải kiểm tra tệp, không chạy lại':'Chưa nhận kết quả';
    const location=s.folder&&s.folder!==owner.folder?s.folder+' · '+(s.repo?.branch||''):'';
    const detail=result?clean(result).slice(-360):clean([s.step,s.goal?.slice(0,150),s.output?.slice(-220)].filter(Boolean).join(' · '));
    return [name.slice(0,80),location,status,detail].filter(Boolean).join(' · ');
  });
  const hint='Chỉ đối chiếu tiến độ đã lưu. Không lặp thao tác. Xem toàn bộ kết quả đã nhận trên Bảng việc.';
  const subject=clean(goal);
  const task=subject.length<=2600?subject:subject.slice(0,1800)+'\n[…Xem mục tiêu đầy đủ trên Bảng việc…]\n'+subject.slice(-700);
  const point=checkpointText({...owner,log:[],goal:''},[...parts,owner.output?'CEO · '+clean(owner.output).slice(-360):''].join('\n'),hint+'\n'+task,at);
  return {identity:bindingFor(owner),point,reports};
}

export type LimitChange={
  total:number;
  only?:string;
  codex?:boolean;
};
export function liveCommand(input:string){
  const raw=input.trim().replace(/^(?:CEO\s*[,.:]?\s+)?(?:(?:hãy|bạn|giúp tôi|vui lòng) +)*/iu,'');
  const simple=raw.toLowerCase().normalize('NFD').replace(/\p{M}/gu,'').replace(/đ/g,'d');
  if(/^(?:(?:xem|cho (?:toi|minh) xem|kiem tra|bao cao|cap nhat) )?(?:tien do(?: nhom| hien tai| den dau(?: roi)?| the nao(?: roi)?)?|(?:da )?lam den dau(?: roi)?|phien nao dang chay|ai dang lam gi|danh sach phien con)[?!. ]*$/.test(simple))
    return {op:'status'} as const;
  const match=raw.match(/^đổi tên (?:phiên|phần)(?: con)?(?: số)?\s+([1-9]\d?)\s+(?:thành|là|sang)\s+([^\n\r]{1,50})$/iu);
  if(match&&!/[\u0000-\u001f\u202a-\u202e\u2066-\u2069?]/.test(match[2]))
    return {op:'rename',index:Number(match[1])-1,title:clean(match[2].trim())} as const;
}
export function liveOverview(workers:Session[]){
  if(!workers.length)return 'CEO đang phân tích mục tiêu. Chưa mở phiên con.';
  const rows=workers.map((w,i)=>{
    const state=w.ticket?'Chờ xác nhận':w.paused?'Đã tạm dừng':w.running?'Đang làm':w.step||'Chờ giao việc';
    return (i+1)+'. '+clean(w.title)+' · '+w.key.toUpperCase()+' · '+state;
  });
  return ['Đã nhận '+workers.filter(w=>w.step==='Đã trả lời').length+'/'+workers.length+' kết quả',...rows].join('\n');
}
export type Cutover={
  at:number;
  batch:string;
  total:number;
  keep:string[];
  parts:{id:string;from:string;title:string;state:'writing'|'reading'|'received'|'waiting';point:string}[];
};

export function changeRequest(input:string):LimitChange|undefined{
  const c=command(input);
  if(!c.standalone||c.issue||!c.total||!Number.isSafeInteger(c.total)||c.total<1)return;
  return {total:c.total,only:c.only,codex:c.codex};
}

export function reducePool(scope:Director,host:Identity,accounts:Identity[],workers:Session[],change:LimitChange){
  if(change.codex&&host.kind==='claude'||change.only&&change.only!==(host.slot||host.kind).toLowerCase())throw Error('Tài khoản được chỉ định khác CEO hiện tại. Hãy dừng và lưu trước khi đổi CEO.');
  if(!scope.allowed.includes(signature(host)))throw Error('Danh tính CEO đã thay đổi. Cần kiểm tra lại phiên.');
  const enabled=accounts.filter(a=>a.kind==='codex'&&a.installed&&a.logged&&a.email&&!a.pending&&!a.error&&
    (remaining(a)??0)>5&&scope.allowed.includes(signature(a)));
  const rank=(a:Identity)=>{
    const w=workers.filter(s=>s.key===a.slot&&s.email===a.email&&s.space===a.space);
    if(w.some(s=>s.running&&s.job?.role==='write'))return 0;
    if(w.some(s=>s.running))return 1;
    if(w.some(s=>s.job?.role==='write'))return 2;
    if(w.length)return 3;
    return 4;
  };
  const keep=[host];
  for(const a of enabled.sort((a,b)=>rank(a)-rank(b)||(remaining(b)??0)-(remaining(a)??0))){
    if(keep.length>=change.total)break;
    if(!keep.some(x=>x.kind===a.kind&&emailOf(x)===emailOf(a)))keep.push(a);
  }
  const budget:Allocation={total:change.total,exact:false,only:change.only,codex:change.codex||scope.budget?.codex};
  const allowed=keep.map(signature);
  return {keep,budget,allowed};
}

export function matchesAccount(s:Session,a:Identity){
  return s.key===(a.slot||a.kind)&&s.email===a.email&&(s.space||'')===(a.space||'');
}

// Only a scoped snapshot is copied into the encrypted board. No credentials,
// CLI thread handles or raw approval tickets travel to another account.
export function captureTransfer(batch:string,workers:Session[],keep:Identity[],total:number,completed:Map<string,string>,at=Date.now()):Cutover{
  return {batch,at,total,keep:keep.map(a=>a.slot),parts:workers.map(s=>{
    const answer=completed.get(s.id);
    const writing=s.job?.role==='write'&&s.running;
    const point=checkpointText(s,answer||s.output,s.goal||s.title,at);
    return {id:s.id,title:clean(s.title),from:s.key,state:answer?'received':writing?'writing':s.running?'reading':'waiting',point};
  })};
}
