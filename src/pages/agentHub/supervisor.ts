import type {Identity,Session,TeamJob,Repo} from './hub';
import {remaining,projectKey} from './coordination';
import {signature} from './director';
import {verdict,activeControls} from './operations';

// All parameters are derived locally. A planner can propose tasks but cannot supply
// a slot, another folder, a provider id, permissions or a service tier.
export function chooseModel(a:Identity,role:TeamJob['role'],task:string,round=0,strategy=activeControls().strategy){
  const defaults={model:'',effort:''};
  if(a.kind!=='codex')return defaults;
  const models=a.models?.filter(m=>!!m.id&&Array.isArray(m.efforts))||[];
  const base=models.find(m=>m.base);
  if(!base)return defaults;
  const hard=role==='write'||role==='review'||round>0||/(?:security|migration|quyền|phân tích|bảo mật|đối soát|kiến trúc|giao dịch|kế toán|dữ liệu|tài chính|bất biến|hồi quy)/iu.test(task);
  const simple=!hard&&role==='read'&&task.length<=420&&/(?:đếm|liệt kê|tìm tệp|danh sách|count|list files)/iu.test(task);
  const light=models.find(m=>/^(?:gpt-|codex-)/.test(m.id)&&/(?:^|-)mini(?:-|$)/.test(m.id)&&!/preview|deprecated/.test(m.id));
  const saving=!hard&&role==='read'&&strategy!=='thorough'&&(simple||strategy==='economy');
  const model=saving&&light?light:base;
  const order=hard||strategy==='thorough'?['high','medium']:saving?['low','medium']:['medium','high'];
  return {model:model.id,effort:order.find(e=>model.efforts.includes(e))||''};
}

export const maxCorrections=3;
export function nextRepair(reports:string[],previous:Set<string>,round:number,limit:number){
  if(!reports.length||reports.some(r=>verdict(r)==='unclear'))return 'unclear';
  const issues=reports.filter(r=>verdict(r)==='repair').map(r=>r.trim().replace(/\s+/g,' ').toLowerCase()).sort();
  if(!issues.length)return 'pass';
  if(round>=limit)return 'limit';
  if(issues.some(issue=>previous.has(issue)))return 'repeated';
  issues.forEach(issue=>previous.add(issue));
  return 'repair';
}

// Reuse a read-only thread only for the identical principal, objective and
// Git snapshot. An expired cache, another review or a new branch starts fresh.
export type ReadMemo={key:string;thread:string;at:number;context?:Session['context']};
export function memoKey(a:Identity,folder:string,repo:Repo|null|undefined,goal:string,task:string,model:string){
  if(!repo?.head||!repo.branch||!repo.stamp||!/^[a-f0-9]{64}$/.test(repo.stamp)||a.kind!=='codex'||!a.email)return '';
  return JSON.stringify([signature(a),projectKey(folder),projectKey(repo.group),repo.branch,repo.head,repo.stamp,goal.trim(),task.trim(),model]);
}
export function takeMemo(cache:Map<string,ReadMemo>,key:string,now=Date.now()){
  const entry=cache.get(key);
  cache.delete(key);
  if(!key||!entry||!entry.thread||now-entry.at>30*60_000||entry.at>now)return;
  const c=entry.context;
  if(c?.limit&&c.used/c.limit>=.75)return;
  return entry;
}

export const idleMs=8*60_000;
export function monitor(onIdle:()=>void,delay=idleMs){
  let timer:ReturnType<typeof setTimeout>|undefined,closed=false,waiting=false;
  let last='';
  function beat(event='start',detail=''){
    if(closed||event==='quota'||event==='context')return;
    if(event==='step'&&detail&&detail===last)return;
    if(event==='step'||event==='delta')last=event==='step'?detail:'';
    if(event==='approval')waiting=true;
    if(event==='decision')waiting=false;
    if(timer!==undefined)clearTimeout(timer);
    if(!waiting)timer=setTimeout(()=>{closed=true;onIdle()},delay);
  }
  beat();
  return {beat,close(){closed=true;clearTimeout(timer)}};
}

// Never send another account a connector, a live approval or an unfinished
// write. Only members of the already allocated pool are considered.
export function successors(accounts:Identity[],allowed:string[],tried:Set<string>,busy:Set<string>,exclude?:string){
  return accounts.filter(a=>a.kind==='codex'&&a.email&&a.logged&&a.installed&&!a.error&&!a.pending&&
    allowed.includes(signature(a))&&!tried.has(a.email.toLowerCase())&&a.email.toLowerCase()!==exclude&&
    (remaining(a)??0)>10).sort((a,b)=>Number(busy.has(a.email!.toLowerCase()))-Number(busy.has(b.email!.toLowerCase()))||
      remaining(b)!-remaining(a)!);
}
export function isolatedRequest(input:string){
  const line=input.trim().split(/\n|["“>]|```/,1)[0];
  if(/không|chưa|đừng|cấm|\?|ví dụ|chỉ đọc|tài liệu|hướng dẫn/iu.test(line))return false;
  return /^(?:ceo[, ]+)?(?:(?:dùng|tối đa|dùng tối đa) \d+ (?:tài khoản|tk)[, .]+)?(?:tạo (?:một )?(?:worktree|nhánh) (?:riêng|mới)|(?:làm|sửa|thực hiện) (?:trên|trong) (?:một )?worktree (?:riêng|mới))(?:\s+để|[,.:])\s+\S/iu.test(line);
}
