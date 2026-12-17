import type {Session} from './hub';
import type {Card} from './operations';
import {clean} from './operations';
import {projectKey} from './coordination';

export type Candidate={
  savedAt?:number;
  name:string;folder:string;at:number;home?:string;checkpoint?:string;summary?:string;
  session?:string;provider?:string;sessionAt?:number;ref?:string;linked?:boolean;invalid?:boolean;
  row?:string;busy?:boolean;paused?:boolean;card?:string;
};
export type IndexReply={rows:Candidate[];limited?:boolean;unavailable?:number};
export type Search={resume:boolean;words:string[];here:boolean};
export type Found={rows:Candidate[];resume:boolean;partial:boolean;suggestions?:boolean;query:string;at:number};
export type Recent={folder:string;name:string;checkpoint?:string;at:number;
  task?:{row:string;scope:string;goal:string;at:number}};
const fold=(v:string)=>v.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/đ/g,'d')
  .replace(/[^a-z0-9]+/g,' ').trim();
const generic=new Set(('ban cho minh toi biet co ko khong dung nhe nho giup nay hien tai lam den dau roi nao cua khoi dong lai cu tiep tuc di tu viec dang da xem tim kiem tra tien do cong du an phien ai duoc hay lay gi moi nhat truoc tren may gan day trang thai luu diem check point checkpoint app ung phan uu quan ly ceo mot cac giua cau hoi la vua doi tk khoan vo van voi nghien cuu hoan thien chua nhan chung ta trong no the em anh gui doc mo chinh ra luc sang hom qua neu bay gio chi tiet bao cao xong ntn project session resume current latest').split(' '));
const pathName=(path:string)=>path.replace(/[\\/]+$/,'').split(/[\\/]/).pop()||'';
const words=(s:string)=>[...new Set(fold(s).split(' ').filter(x=>x.length>1&&!generic.has(x)))];
export function lookupIntent(text:string):Search|undefined{
  if(text.length>500||/[\r\n`“”"]/.test(text))return;
  const s=fold(text).replace(/^(?:(?:toi|minh) )?(?:sau khi )?(?:da |vua )?doi (?:tai khoan|tk)(?: moi)?(?: roi)? /,'');
  if(/\b(?:dung lai|dung va|luu lai|luu checkpoint|khong tim|khong tiep tuc|dung tiep tuc|tiep tuc (?:giai thich|viet|ke|dich|tra loi|phan tich|trien khai|kiem tra|sua|chay)|dung \d+ (?:tk|tai khoan))\b/.test(s))return;
  if(!s||/^(?:(?:ceo|ban|hay) )*(?:khong |cam |dung (?:tim|doc|kiem tra|mo)|vi du|giai thich|huong dan|cach |tai sao|vi sao)/.test(s)||
    /\b(?:tao|viet|ghi|xoa|dat ten|doi ten|sua|gui|dung va|cap nhat) (?:lai )?(?:phien|checkpoint|diem luu|tep)\b/.test(s))return;
  const resume=/^(?:(?:ceo|ban|hay|minh muon|toi muon|vui long|giup toi|gio|bay gio) )*(?:tiep tuc|lam tiep|resume|tiep quan|mo lai|noi tiep|quay lai)(?: |$)/.test(s)
    &&!text.includes('?')&&!/\b(?:co the|hay khong|duoc khong|khong tiep tuc)\b/.test(s);
  const signal=/\b(?:tim (?:lai )?(?:phien|du an)|phien (?:nao|cu|dang|truoc|lam viec|gan nhat)|dang lam|dang toi uu|checkpoint|diem luu|lam (?:toi|den) dau|du an (?:cu|dang|gan nhat|truoc)|tien do|huong phat trien|con nho|dang phat trien|dang sua)\b/.test(s);
  if(!resume&&/^(?:ban |hay |ceo )*(?:checkpoint|diem luu)(?: (?:nhe|da|di|giup|cho|toi|minh|lai))*$/.test(s))return;
  if(!resume&&(!signal||!/(?:\b(?:tim|tien do|biet|nho|nao|dau|xem|checkpoint|diem luu|tinh hinh|cho toi|hien tai|phien cu|dang lam gi)\b)/.test(s)))return;
  if(!resume&&/\b(?:tao|viet|sua loi|trien khai|xoa|chay test|lap ke hoach|commit|push|deploy)\b/.test(s))return;
  return {resume,here:/\b(?:thu muc nay|du an nay|trong repo nay)\b/.test(s),
    words:words(s.replace(/\b(?:toi muon|minh muon|vui long|sau khi|thu muc nay|trong repo nay)\b/g,' '))};
}

// Keep one direct Codex turn for ordinary conversation. An explicit team,
// target account, write, connector or local command always wins over this.
export function ordinaryChat(text:string){
  const s=fold(text);
  if(creativeText(text))return true;
  if(/^(?:ban (?:co the|lam duoc|biet|hieu|nghi|dung mo hinh)|minh hoi|noi them|duoc roi|ok|cam on ban|xin loi)\b/.test(s))return true;
  if(/^[\d+\-*/()., =?%×÷]+$/.test(text.trim())&&/\d/.test(text))return true;
  if(!s||/^(?:tiep tuc cong viec tu diem luu|dung |them |chi dung |toi da |chi codex|doi ten |tim phien|chay |mo |cai |kiem tra |ra soat |doc |xem |tong hop |hay |sua |phan cong |tao )/.test(s)
    ||/\b(?:tai khoan|tk\d+|mcp|plugin|worktree|checkpoint|phien con|chia viec|nho claude|antigravity)\b/.test(s))return false;
  return text.trim().endsWith('?')||/^(?:ceo )?(?:chao|xin chao|cam on|hello|hi|ban oi|tai sao|vi sao|giai thich|the nao|cho (?:minh|toi) hoi|viet giup|dich |tom tat |noi ro|noi tiep|so sanh|neu |y (?:toi|minh)|what |why |how |bao nhieu|goi y|cho vi du|ke chuyen|tinh giup)/.test(s);
}
export function creativeText(text:string){
  return /^(?:(?:hay|ban|vui long) )?(?:viet|sang tac|soan|tao)(?: giup (?:minh|toi))?(?: (?:mot|1))? (?:bai tho|bai hat|bai van|doan van|cau chuyen|truyen ngan|loi chuc|bai gioi thieu|thu moi|email mau)\b/.test(fold(text));
}
function partName(s:Session){return clean(s.title||s.branch?.name||pathName(s.folder)).slice(0,90)}
export function localCandidates(rows:Session[],cards:Card[],skip:string):Candidate[]{
  const out:Candidate[]=[];
  for(const r of rows){
    if(!r.folder||r.id===skip||r.branch&&r.job?.role!=='write'||!r.running&&!r.job&&!r.paused&&!r.thread)continue;
    out.push({name:pathName(r.folder),folder:r.folder,session:partName(r),provider:'Agent Hub',row:r.id,
      at:r.updated||r.paused||0,busy:!!(r.running||r.job||r.loading||r.ticket),paused:!!r.paused});
  }
  for(const c of cards){
    if(!c.folder||!c.lead||!c.at)continue;
    out.push({name:pathName(c.folder),folder:c.folder,session:clean(c.goal).slice(0,90),
      card:c.id,provider:'Bảng việc',at:c.at,paused:c.status==='blocked'});
  }
  return out;
}
function score(item:Candidate,terms:string[]){
  const names=fold(item.name+' '+pathName(item.folder)+' '+pathName(item.checkpoint?.replace(/[\\/][^\\/]+$/,'')||'')).split(' ');
  const title=fold(item.session||'').split(' ');
  const projectHits=terms.filter(w=>names.includes(w));
  const hits=terms.filter(w=>names.includes(w)||title.includes(w));
  if(!terms.length)return 1;
  if(!hits.length||terms.length>1&&hits.length<Math.min(2,terms.length)&&!terms.some(w=>w.length>=6&&names.includes(w)))return 0;
  // A project label is stronger than the same words buried in old release notes.
  const exact=[item.name,pathName(item.folder)].some(label=>{
    const tokens=words(label);
    return tokens.length>0&&tokens.length===terms.length&&tokens.every(x=>terms.includes(x));
  });
  return hits.length*10+projectHits.length*2+(exact?3:0);
}
export function choose(search:Search,input:Candidate[],folder:string,recent?:Recent){
  const groups=new Map<string,Candidate[]>();
  for(const row of input){
    if(!row.folder||!row.name||!Number.isFinite(row.at))continue;
    const key=projectKey(row.folder);
    if(search.here&&projectKey(folder)!==key)continue;
    const set=groups.get(key)||[];set.push(row);groups.set(key,set);
  }
  const pool=[...groups.values()].flatMap(list=>{
    const ranked=list.map(item=>({item,n:score(item,search.words)})).sort((a,b)=>b.n-a.n||b.item.at-a.item.at);
    const best=ranked[0];if(!best.n)return [];
    const points=ranked.filter(x=>x.item.checkpoint&&x.n>0);
    const point=points.filter(x=>x.n>=points[0].n-3).sort((a,b)=>b.item.at-a.item.at)[0]?.item;
    const active=list.filter(x=>x.busy).sort((a,b)=>b.at-a.at)[0];
    const latest=list.filter(x=>x.row||x.card).sort((a,b)=>b.at-a.at||Number(!!b.card)-Number(!!a.card))[0];
    const pick=point||best.item;
    const state=active||latest&&(latest.paused||latest.at>pick.at||!point&&latest.at===pick.at)&&latest;
    const item=state?{...pick,savedAt:pick.at,at:Math.max(pick.at,state.at),row:state.row,session:state.session,provider:state.provider,
      sessionAt:state.at,linked:true,busy:state.busy,paused:state.paused,card:state.card,ref:undefined}:pick;
    return [{item,n:best.n}];
  }).sort((a,b)=>b.n-a.n||Number(!!b.item.busy)-Number(!!a.item.busy)||b.item.at-a.item.at);
  if(!search.words.length&&recent&&!search.here){
    const last=pool.find(x=>projectKey(x.item.folder)===projectKey(recent.folder));
    if(last&&(!recent.checkpoint||last.item.checkpoint))return [last.item];
    return [];
  }
  if(!pool.length)return [];
  const best=pool.filter(r=>r.n===pool[0].n);
  if(!search.words.length){
    const specific=best.filter(r=>r.item.busy||r.item.checkpoint||r.item.paused||r.item.card);
    const options=specific.length?specific:best;
    if(options[0]?.item.busy)return options.filter(r=>r.item.busy).map(r=>r.item).slice(0,5);
    const linked=options.filter(r=>r.item.linked&&r.item.checkpoint&&!r.item.invalid);
    if(linked.length===1&&options[0]===linked[0]&&!options.slice(1).some(r=>r.item.paused||r.item.card||
      fold(r.item.name)===fold(linked[0].item.name)))return [linked[0].item];
    if(options.length===1||(!search.resume&&options[0].item.at>options[1].item.at+60000))return [options[0].item];
    return options.map(o=>o.item).slice(0,5);
  }
  return best.map(r=>r.item).slice(0,5);
}
export function describe(row:Candidate){
  const date=(at:number)=>new Date(at).toLocaleString('vi-VN',{dateStyle:'short',timeStyle:'short'});
  const state=row.busy?'Đang hoạt động trong Hub':row.paused?'Đã tạm dừng':
    row.checkpoint?'Đã có điểm lưu':'Chỉ có lịch sử hoạt động';
  const session=row.session||row.ref?(row.provider||'Phiên')+(row.linked?' · ':' · Gần nhất tại đây · ')+(row.session||row.ref)+
    (row.sessionAt?' · '+date(row.sessionAt):''):'';
  return ['Đã tìm thấy '+clean(row.name)+'.',row.summary?clean(row.summary):state,
    row.busy&&row.summary?state:'',row.row?session:row.provider&&row.linked?'Đã xác định phiên '+row.provider+' theo điểm lưu.':'',
    row.checkpoint?'Điểm lưu · '+date(row.savedAt||row.at):'',row.invalid?'Chưa xác minh được nguồn. Chưa chuyển dự án.':''].filter(Boolean).join('\n');
}
