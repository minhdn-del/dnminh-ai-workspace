import type { Identity, Repo } from './hub';
import {projectKey} from './coordination';
import { configuredServer } from './mcpRouting';

export type Capabilities={write:boolean;network:boolean;skill:boolean};
export function capabilities(text:string,readOnly:boolean):Capabilities{
  // Scope comes from the owner's request. A quoted log, continuation point,
  // answer from another agent or text inside a pasted document cannot grant it.
  const phrase=text.normalize('NFD').replace(/\p{M}/gu,'').toLowerCase().replace(/đ/g,'d').trim();
  const request=phrase.split(/\n|```|["“>]|(?:noi dung|tai lieu|nhat ky|du lieu mau|vi du)\s*:/,1)[0];
  const deny=readOnly||/^(?:tiep tuc cong viec tu diem luu|giai thich|vi sao|tai sao|huong dan|cach |len ke hoach|lap ke hoach|de xuat|mo ta|phan tich |cho toi hoi)|\?|(?:^| )chi (?:doc|xem|kiem tra|ra soat|tu van|phan tich|bao cao)|\b(?:khong|dung tu y|chua) (?:duoc |can |tu |thuc hien )?(?:ghi|sua|thay doi|cai|chinh sua|dong vao)/.test(request);
  const skill=/\b(?:cai(?: dat)?|viet|tao|bo sung|them|cap nhat) (?:them )?(?:skill|ky nang)\b/.test(request);
  const edit=/\b(?:sua|fix|khac phuc|cai dat|tao|viet|xay dung|hoan thien|hoan thanh|bo sung|lam tiep|lam luon|lam giup|thuc hien|dieu chinh|chinh sua|cap nhat|thiet ke|toi uu|nang cap|phat trien|lap trinh|refactor|trien khai|chay test|chay kiem thu|kiem thu va sua|build|dong goi|doi ten tep|them chuc nang|them tinh nang|cai goi|implement|update|create|install)\b/.test(request);
  const forbid=/\b(?:khong|cam|chua) (?:duoc |tu y |can )?(?:sua|ghi|cai|chinh sua|thay doi|cap nhat|tac dong)\b/.test(phrase)
    ||/(?:^|\s)đừng\s|(?:^|\s)chỉ (?:hỏi|xem|đọc|tư vấn|phân tích)\b/iu.test(text)
    ||/^(?:ceo[,: ]+)?(?:cai|them|ket noi|xoa|go) (?:dat )?(?:plugin|mcp|tien ich)\b/.test(phrase);
  const write=!deny&&!forbid&&(edit||skill);
  const network=write&&!/\b(?:offline|ngoai tuyen|(?:khong|cam) (?:dung |truy cap |ket noi )?(?:mang|internet|tai ve))\b/.test(phrase)
    &&/\b(?:cai|tai ve|tai tu|truc tuyen|internet|github|npm|pip|cargo|dung mang|install|download|phu thuoc|thu vien|tra cuu tren mang)\b/.test(request);
  return {write,network,skill:write&&skill};
}

// Only a complete human command may mutate the current CLI profile. No free
// shell command, no option extracted from model output and no automatic retry.
type Command={op:'install'|'list'|'probe'|'add'|'remove'|'uninstall';key:string;url?:string;targets?:string[]};
type Inventory={servers:Record<string,boolean>;plugins:Record<string,boolean>;missing?:string[]};
type Request=(data:object)=>Promise<unknown>;
export function helpers(input:string){
  const line=input.trim().toLowerCase().split(/[\n"“`>]/,1)[0];
  // Explicit, one-turn opt-in. An example, a quote or a file name is not consent.
  if(/(?:không|đừng|chưa|chỉ codex|\?|ví dụ|tài liệu|nhật ký)/u.test(line))return {claude:false,advisor:false};
  const clause=/(?:^|[,.]\s*|\s+(?:và|rồi|sau đó)\s+)(?:(?:nhờ|giao|mời|cho|dùng) )?/u;
  const clauses=line.split(/[,.;]|\s+(?:và|rồi|sau đó)\s+/u).map(s=>s.trim().replace(clause,''));
  return {
    claude:clauses.some(x=>/^claude(?: code)? (?:soát|rà soát|kiểm tra|review|phản biện)/u.test(x)),
    advisor:clauses.some(x=>/^antigravity (?:tư vấn|góp ý)/u.test(x)),
  };
}
type Checkout={path:string;branch:string;head:string;locked:boolean;stale:boolean;bare:boolean};
export function requestedTree(input:string){
  return input.trim().match(/^(?:ceo\s*[:,]?\s+)?(?:chọn|dùng|mở|chuyển (?:đến|sang)) worktree +([^\n\r]+)$/iu)?.[1].trim().replace(/^"(.+)"$/,'$1');
}
export async function resolveTree(folder:string,expected:string|undefined,name:string,send:Request):Promise<Repo>{
  const registry=await send({action:'worktrees',folder}) as {group:string;rows:Checkout[]}|null;
  if(!registry||!registry.group||expected&&projectKey(expected)!==projectKey(registry.group))throw Error('Chưa xác minh được kho Git hiện tại.');
  const exact=registry.rows.filter(r=>r.branch===name||projectKey(name)===projectKey(r.path));
  const rows=exact.length?exact:registry.rows.filter(r=>r.path.split(/[\\/]/).pop()?.toLowerCase()===name.toLowerCase());
  if(rows.length!==1)throw Error(rows.length?'Trùng tên. Hãy nhắn “Chọn worktree” kèm nhánh hoặc đường dẫn · '+rows.slice(0,3).map(r=>r.branch+' · '+r.path).join(' / '):'Không tìm thấy thư mục làm việc này trong dự án.');
  const {path,head,branch,locked,bare,stale}=rows[0];
  if(!head||locked||bare||stale)throw Error('Thư mục bị khóa hoặc không còn sử dụng được. Giữ nguyên phiên.');
  const req={action:'selectWorktree',folder,path,branch,head,group:registry.group};
  const read=async()=>{
    const repo=await send(req) as Repo|null;
    if(!repo||repo.group!==registry.group||projectKey(repo.root)!==projectKey(path)||repo.head!==head||repo.branch!==branch)
      throw Error('Thư mục hoặc mốc Git đã thay đổi. Giữ nguyên phiên.');
    return repo;
  };
  const preview=await read(),current=await read();
  if(preview.dirty!==current.dirty||JSON.stringify(preview.connections)!==JSON.stringify(current.connections))
    throw Error('Dữ liệu hoặc kết nối vừa thay đổi. Giữ nguyên phiên.');
  return current;
}
export function appCommand(input:string):Command|undefined{
  const value=input.trim().replace(/^(?:ceo\s*[:,]?\s+)?(?:(?:bạn|hãy|giúp tôi|vui lòng) +)*/iu,'');
  const split=value.match(/^([^\r\n]+?) +(cho|trên|khỏi) +(tk\d[a-z0-9_-]*(?:(?: *, *| +và +)tk\d[a-z0-9_-]*)*)$/iu);
  if(split){
    const targets=split[3].toLowerCase().split(/ *, *| +và +/u);
    if(split[2].toLowerCase()==='khỏi'){
      const drop=split[1].match(/^gỡ +(mcp|plugin|tiện ích) +([a-z0-9][a-z0-9._-]{0,99}(?:@[a-z0-9][a-z0-9._-]{0,99})?)$/iu);
      if(!drop)return;
      const plugin=drop[1].toLowerCase()!=='mcp';
      if(plugin!==drop[2].includes('@'))return;
      return {op:plugin?'uninstall':'remove',key:drop[2],targets};
    }
    const single=singleCommand(split[1]);
    return single?{...single,targets}:undefined;
  }
  return singleCommand(value);
}
function singleCommand(value:string):Command|undefined{
  if(/^(?:liệt kê|xem|kiểm tra) (?:các )?(?:kết nối|plugin|tiện ích|mcp)(?: hiện có)?[.!]?$/iu.test(value))return {op:'list',key:''};
  const plugin=value.match(/^(?:cài|cài đặt|thêm) (?:plugin|tiện ích) ([a-z0-9][a-z0-9._-]{0,99}(?:@[a-z0-9][a-z0-9._-]{0,99})?)$/iu);
  if(plugin)return {op:'install',key:plugin[1]};
  const probe=value.match(/^(?:kiểm tra|thử)(?: kết nối)? mcp ([a-z0-9][a-z0-9._-]{0,99})$/iu);
  if(probe)return {op:'probe',key:probe[1]};
  const add=value.match(/^(?:thêm|kết nối) mcp ([a-z0-9][a-z0-9._-]{0,99}) (https:\/\/[^\s?#@]+)$/iu);
  if(add&&!add[2].includes('\\')){
    try{const u=new URL(add[2]);if(u.protocol==='https:'&&!u.username&&!u.password)return {op:'add',key:add[1],url:add[2]}}catch{return}
  }
}
// Only names and a user-supplied public endpoint cross profiles. Never copy
// a provider configuration, token, trust record or login from another slot.
export async function appBatch(cmd:Command,targets:Identity[],send:Request,current:()=>boolean){
  if(!targets.length||new Set(targets.map(t=>t.slot)).size!==targets.length||
      targets.some(a=>a.kind!=='codex'||a.slot==='desktop'||!a.logged||!a.installed||a.pending||a.error))
    throw Error('Kiểm tra lại danh sách hồ sơ. Chưa thay đổi kết nối.');
  let action=cmd;
  if(cmd.op==='install'&&targets.length>1){
    const keys=new Set<string>();
    for(const a of targets){
      if(!current())throw Error('Hồ sơ đã thay đổi. Chưa cài tiện ích.');
      const names=await send({action:'connections',slot:a.slot,kind:a.kind,op:'catalog'}) as string[];
      const matching=names.filter(k=>k===cmd.key||!cmd.key.includes('@')&&k.split('@')[0]===cmd.key);
      if(matching.length!==1)throw Error('Chưa xác định được nguồn tiện ích trên '+a.slot.toUpperCase()+'. Chưa cài.');
      keys.add(matching[0]);
    }
    if(keys.size!==1)throw Error('Nguồn tiện ích khác nhau giữa các hồ sơ. Chưa cài.');
    action={...cmd,key:[...keys][0]};
  }
  const answers:string[]=[];
  for(const a of targets){
    try{
      const answer=await performApp(action,a,send,current);
      answers.push(targets.length===1?answer:a.slot.toUpperCase()+' · '+answer);
    }catch(e){
      if(!answers.length)throw e;
      answers.push('Dừng tại '+a.slot.toUpperCase()+' · '+(e instanceof Error?e.message:'Chưa xác minh được.'));break;
    }
  }
  return answers.join('\n');
}
export async function performApp(cmd:Command,a:Identity,send:Request,stillCurrent:()=>boolean){
  if(a.kind!=='codex'||a.slot==='desktop')throw Error('Lệnh này chỉ áp dụng cho hồ sơ Codex CLI đang điều phối.');
  const call=async(op:string,key='',url?:string)=>{
    if(!stillCurrent())throw Error('Phiên đã thay đổi. Hãy kiểm tra lại kết nối.');
    return send({action:'connections',op,kind:a.kind,slot:a.slot,key,url,confirm:op!=='list'&&op!=='catalog'});
  };
  const data=await call('list') as Inventory;
  if(cmd.op==='list'){
    const names=(table:Record<string,boolean>)=>Object.keys(table).map(k=>k+(table[k]?'':' (tắt)')).join(', ')||'Chưa có';
    return ['Hồ sơ '+a.slot.toUpperCase(),'MCP · '+names(data.servers),'Tiện ích · '+names(data.plugins),
      data.missing?.length?'Thiếu tệp · '+data.missing.join(', '):''].filter(Boolean).join('\n');
  }
  let key=cmd.key;
  if(cmd.op==='remove'||cmd.op==='uninstall'){
    if(!cmd.targets?.includes(a.slot.toLowerCase()))throw Error('Phải nêu đúng hồ sơ cần gỡ.');
    const field=cmd.op==='remove'?'servers':'plugins';
    const exists=(v:Inventory)=>Object.prototype.hasOwnProperty.call(v[field],key);
    if(!exists(data))return 'Không có '+key+' trong '+a.slot.toUpperCase()+'. Giữ nguyên hồ sơ.';
    try{await call(cmd.op,key)}catch{ /* verify separately, never retry the mutation */ }
    const after=await call('list') as Inventory;
    if(exists(after))throw Error('Chưa xác nhận được việc gỡ '+key+'. Không tự chạy lại.');
    return 'Đã gỡ '+key+' khỏi '+a.slot.toUpperCase()+'.';
  }
  if(cmd.op==='probe'){
    const config=configuredServer(data,key);
    if(!config.key)throw Error('MCP '+key+' '+config.issue+'.');
    key=config.key;
    const result=await call('probe',key) as {connected:boolean;tools?:number};
    if(!result.connected)throw Error('Chưa xác nhận được kết nối với '+key+'.');
    return 'Đã kết nối '+key+(result.tools!==undefined?' · '+result.tools+' công cụ':'')+'.';
  }
  const plugin=cmd.op==='install';
  const lookup=(table:Record<string,boolean>|string[])=> (Array.isArray(table)?table:Object.keys(table))
    .filter(k=>k===key||plugin&&!key.includes('@')&&k.split('@')[0]===key);
  const installed=lookup(plugin?data.plugins:data.servers);
  if(installed.length)return 'Đã có '+installed.join(', ')+' trong hồ sơ. Giữ nguyên cấu hình hiện tại.';
  if(plugin){
    const found=lookup(await call('catalog') as string[]);
    if(found.length!==1)throw Error(found.length?'Có nhiều nguồn. Hãy chọn một tên đầy đủ trong chat · '+found.join(', '):'Chưa tìm thấy tiện ích trong danh mục của tài khoản.');
    key=found[0];
  }
  let failure='';
  try{await call(cmd.op,key,cmd.url)}catch{failure=' Chưa nhận được biên nhận của CLI.'}
  const now=await call('list') as Inventory;
  const table=plugin?now.plugins:now.servers;
  if(!Object.prototype.hasOwnProperty.call(table,key))throw Error('Chưa xác minh được '+key+'.'+failure+' Không tự gửi lại lệnh.');
  return 'Đã ghi nhận '+key+' trong '+a.slot.toUpperCase()+(table[key]?' · Đang bật.':' · Đang tắt.')+
    (plugin?'':' Có thể nhắn “Kiểm tra MCP '+key+'” để xác minh kết nối.');
}
