import { candidates, projectKey, remaining } from './coordination';
import { signature, type Director } from './director';
import type { Identity, Repo, Session } from './hub';

// Only a leading instruction typed in the chat can choose participants.
// Never interpret a tool result, plan, quoted transcript or child prompt as consent.
export type Allocation = { total?: number; exact?: boolean; only?: string; codex?: boolean };
export type Command = Allocation & { start:boolean; standalone:boolean; read:boolean; issue?:string; server?:string };
const words:Record<string,number> = {mot:1,hai:2,ba:3,bon:4,nam:5,sau:6,bay:7,tam:8,chin:9,muoi:10};
const fold=(s:string)=>s.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/đ/g,'d').trim();
const amount=/^(?:(?:chi |hay )?(?:dung|su dung|huy dong|cho|lay|chay|con|goi|mo) )?(?:(toi da|nhieu nhat|khong qua|dung|them) )?(\d+|mot|hai|ba|bon|nam|sau|bay|tam|chin|muoi) *(?:tk|tai khoan)(?: +(?:codex|cli)\b)?\b/;
const only=/^(?:chi )?(?:(?:dung|su dung|cho|giu|con) )?(tk\d[\w-]*)\b/;
const codexOnly=/^chi (?:dung |su dung )?codex\b/;
const sep=/^[\s,.:;–—-]+/;
export function command(input:string):Command {
  const text=fold(input).replace(/[ \t]+/g,' ');
  let rest=text.replace(/^(?:(?:ban|hay|vui long|giup toi|toi muon|minh muon) )+/,'');
  if(/^(?:đừng|không|cấm)\s/iu.test(input.trim()))return {start:false,standalone:false,read:true};
  const ceo=/^(?:\/?ceo\b|tu (?:dieu phoi|phan cong|chia viec|phan viec|bo tri)\b)/.exec(rest);
  if(ceo)rest=rest.slice(ceo[0].length).replace(sep,'');
  const out:Command={start:!!ceo,standalone:false,read:/\b(?:chi doc|khong (?:duoc )?(?:sua|ghi|thay doi)|chi (?:xem|kiem tra|ra soat|phan tich))\b/.test(text)};
  for(let i=0;i<4;i++){
    const num=rest.match(amount), slot=rest.match(only), just=rest.match(codexOnly);
    const m=num||slot||just;
    if(!m)break;
    if(num||slot){
      if(out.total!==undefined)out.issue='Có hai giới hạn khác nhau. Hãy ghi một số tài khoản ở đầu tin.';
      if(num){
        const n=words[num[2]]??Number(num[2]);
        out.total=n+Number(num[1]==='them');
        out.exact=!['toi da','nhieu nhat','khong qua'].includes(num[1]);
        if(!n||!Number.isSafeInteger(n))out.issue='Hãy dùng số tài khoản nguyên dương, tính cả CEO.';
      }else if(slot){
        out.only=slot[1];out.total=1;out.exact=true;
        if(/^[,\s+&]*(?:(?:va|hoac) )?tk\d/.test(rest.slice(m[0].length)))
          out.issue='Để tránh dùng nhầm hồ sơ, hãy nêu một TK cụ thể hoặc tổng số tài khoản.';
      }
    }
    if(just||m[0].includes('codex'))out.codex=true;
    out.start=true;
    rest=rest.slice(m[0].length).replace(sep,'');
  }
  if(/^(?:chi (?:con |dung )?|them )\d+$/.test(rest)){
    out.total=Number(rest.match(/\d+/)![0])+Number(rest.startsWith('them '));out.exact=true;rest='';
    if(!out.total)out.issue='Cần ít nhất một tài khoản cho CEO.';
  }
  out.standalone=/^(?:(?:de )?(?:lam viec|ho tro(?: ceo)?|thoi))?$/.test(rest);
  out.server=text.match(/^(?:[^.!?\n]{0,100}?\b)(?:dung|qua|can|voi) mcp +([a-z0-9_-]+)\b/)?.[1];
  return out;
}
export function budget(cmd:Command,previous?:Allocation):Allocation{
  if(cmd.total!==undefined)return {total:cmd.total,exact:cmd.exact,only:cmd.only,codex:cmd.codex||previous?.codex};
  return {...previous,codex:cmd.codex||previous?.codex};
}
export const emailOf=(a:Identity)=>a.email?.trim().toLowerCase();
// A separately connected Desktop profile, personal accounts without a workspace,
// and other providers require an explicit choice in advanced settings.
export function automatic(lead:Identity,accounts:Identity[],write:boolean):Director{
  const space=lead.space?.trim();
  const cli=accounts.filter(b=>b.kind==='codex'&&b.slot!=='desktop'
    &&b.email&&b.logged&&b.installed&&!b.error&&!b.pending);
  // A Claude login has no Codex workspace. Never silently mix organizations.
  const spaces=new Set(cli.map(b=>b.space?.trim()||''));
  const pool=lead.kind==='claude'
    ? (spaces.size===1?cli.filter(b=>!!b.space?.trim()||emailOf(b)===emailOf(lead)):[])
    : cli.filter(b=>space&&b.space===lead.space&&emailOf(b)!==emailOf(lead));
  return {automatic:true,allowed:[signature(lead),...pool.map(signature)],limit:4,write,verify:write,handoff:true};
}
export function allocate(lead:Identity,accounts:Identity[],rows:Session[],scope:Director,b:Allocation,canUse:(a:Identity)=>boolean){
  if(lead.kind==='claude'&&(b.codex||b.only&&b.only!=='claude'))throw Error('Bạn đang dùng Claude làm CEO. Hãy chọn phiên Codex làm CEO nếu muốn chỉ dùng Codex.');
  if(b.only&&b.only!==(lead.slot||lead.kind).toLowerCase())throw Error('Phiên này dùng '+lead.slot.toUpperCase()+'. Chưa gửi gì. Hãy mở CEO bằng '+b.only.toUpperCase()+' hoặc đổi giới hạn.');
  const allowed=accounts.filter(a=>a.kind==='codex'&&scope.allowed.includes(signature(a))&&(lead.kind!=='codex'||emailOf(a)!==emailOf(lead))
    && (remaining(a)??0)>10&&canUse(a));
  const others=candidates(allowed,rows);
  const ceiling=Math.min(others.length+1,scope.limit+1);
  if(b.exact&&b.total&&b.total>ceiling)throw Error('Cần '+b.total+' tài khoản khác nhau. Hiện dùng được '+ceiling+' tính cả CEO. Chưa chia việc. Bạn có thể nhắn “Dùng '+ceiling+' tài khoản”.');
  const participants=[lead,...others.slice(0,Math.max(0,(b.total??ceiling)-1))];
  return {participants,min:b.exact?(b.total??1)-1:0};
}
export function labelFor(b:Allocation){
  if(b.only)return 'Chỉ '+b.only.toUpperCase();
  return b.total?(b.exact?'Dùng ':'Tối đa ')+b.total+' tài khoản, tính cả CEO':'CEO tự chọn số tài khoản';
}
export function checkRepo(expected:Repo|undefined,actual:Repo|null){
  if(!expected&&!actual)return;
  if(!expected||!actual||!expected.head||expected.head!==actual.head||expected.branch!==actual.branch||
    projectKey(expected.group)!==projectKey(actual.group)||projectKey(expected.root)!==projectKey(actual.root))
    throw Error('Thư mục, nhánh hoặc mốc Git đã đổi. Đã dừng để bảo toàn thay đổi. Hãy kiểm tra lại dự án.');
}
export function hasServer(list:{servers:Record<string,boolean>;missing?:string[]},server:string){
  const key=Object.keys(list.servers).find(k=>k.toLowerCase()===server);
  return !!key&&list.servers[key]===true&&!list.missing?.includes(key);
}

export function pauseRequest(input:string){
  return /^(?:ceo[, ]+)?(?:tam dung|dung(?: nhom)?(?: va (?:checkpoint|luu(?: tien do)?))?|checkpoint)[.! ]*$/.test(fold(input));
}

// The CLI reports a running total for the thread. Do not charge its entire
// history again, or treat a missing usage event as zero tokens.
export function usageMeter(start=Date.now()){
  let turns=0,observed=0,tokens=0;
  return {
    turn(session:Pick<Session,'thread'|'context'>){
      turns++;
      const base=session.thread?session.context?.total:0;
      let highest=base;
      return (total?:number)=>{
        if(highest===undefined||total===undefined||!Number.isSafeInteger(total)||total<=highest)return;
        if(highest===base)observed++;
        tokens+=total-highest;highest=total;
      };
    },
    label(now=Date.now()){
      return turns+' lượt AI · '+Math.ceil((now-start)/1000)+' giây'+(observed?' · '+tokens.toLocaleString('vi-VN')+
        ' token'+(turns!==observed?' (đo được '+observed+'/'+turns+' lượt)':''):' · Chưa có số token');
    }
  };
}

// A query can only address an ordinal in the current, read-only assignment.
// A peer gets at most one short question, never another session's transcript.
export function question(report:string,from:number,size:number){
  const m=report.trim().match(/^\[HỎI (\d+)\] ([^\n\r]{4,500})$/iu);
  if(!m)return;
  const to=Number(m[1])-1;
  if(to===from||to<0||to>=size)return;
  return {from,to,text:m[2].trim()};
}
export function exchange(group:string,folder:string,source:string,target:string,at:number){
  let open=true;
  return (batch:string,path:string,from:string,to:string,now:number)=>{
    if(!open||batch!==group||folder!==path||source!==to||target!==from||now<at||now-at>120000)return false;
    open=false;return true;
  };
}
