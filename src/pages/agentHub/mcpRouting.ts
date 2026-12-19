import type { Identity } from './hub';

type Inventory = { servers: Record<string, boolean>; missing?: string[] };
type Probe = { connected: boolean; tools?: number; hasTool?: boolean; reason?: string };
type Requirement = { server: string; tool?: string };

// Keep exact identifiers, including periods. Only inspect the owner's first instruction.
export function mcpRequest(input: string): Partial<Requirement> & { issue?: string } {
  const line = input.normalize('NFC').trim().split(/[\r\n"“>\x60]/, 1)[0];
  const plain = line.normalize('NFD').replace(/\p{M}/gu, '').replace(/[đĐ]/g, 'd');
  const prefix = plain.match(/^[^.!?\n]{0,100}?\b(?:dung|qua|can|voi)\s+mcp\s+/i);
  if (!prefix || /\b(?:vi du|nhat ky|tai lieu|giai thich|huong dan|(?:khong|chua|cam) (?:\w+ ){0,3}(?:dung|can|qua|voi) mcp|ngoai tru)\b/i.test(prefix[0])
      || /(?:^|\s)đừng\s/iu.test(line.slice(0,prefix[0].length))) return {};
  const rest = line.slice(prefix[0].length);
  const name = rest.match(/^([a-z0-9][a-z0-9_.-]{0,99}?)(?=\.(?:\s|$)|[\s,;:!?]|$)/i);
  if (!name) return {issue:'Hãy ghi đúng một tên MCP, ví dụ “Dùng MCP kho để tra cứu”.'};
  const suffix = rest.slice(name[0].length);
  if (/\bmcp\s+[a-z0-9]/i.test(suffix))
    return {issue:'Hãy chọn một máy chủ MCP cho mỗi lần tra cứu.'};
  const marker = suffix.match(/^[\s,;:]+(?:công cụ|cong cu|tool)(?:\s*[:=]\s*|\s+|$)/iu);
  if (!marker) return {server:name[1]};
  const tool = suffix.slice(marker[0].length).match(/^([a-z0-9_.-]{1,128}?)(?=\.(?:\s|$)|[\s,;!?]|$)/i);
  if (!tool) return {issue:'Hãy ghi tên công cụ sau tên MCP, ví dụ “Dùng MCP kho, công cụ xem_ton”.'};
  return {server:name[1],tool:tool[1]};
}

export function configuredServer(data: Inventory, server: string): {key?: string; issue?: string} {
  const keys = Object.keys(data.servers).filter(k => k.toLowerCase() === server.toLowerCase());
  if (!keys.length) return {issue:'chưa cấu hình'};
  if (keys.length !== 1) return {issue:'trùng tên MCP'};
  const key = keys[0];
  if (data.servers[key] !== true) return {issue:'đang tắt'};
  if (data.missing?.includes(key)) return {issue:'thiếu tệp khởi động'};
  return {key};
}

function problem(result: Probe, tool?: string) {
  if (result.reason === 'login') return 'cần đăng nhập';
  if (result.reason === 'profileOrProject') return 'kiểm tra hồ sơ và tên MCP trùng trong dự án';
  if (result.reason === 'identity') return 'tài khoản hoặc không gian làm việc đã đổi';
  if (result.connected !== true) return 'chưa xác nhận được kết nối';
  if (!Number.isSafeInteger(result.tools) || !result.tools || result.tools < 1)
    return 'chưa thấy công cụ khả dụng';
  if (tool && result.hasTool !== true) return 'thiếu công cụ '+tool;
}

// Only eligible CLI slots, in preference order. A probe cannot submit a prompt.
export async function checkMcpRoutes(
  profiles: Identity[], needed: number, request: Requirement,
  project: {folder:string; projectRoot:string},
  send: (data:object)=>Promise<unknown>, current: (account:Identity)=>boolean,
) {
  const selected: Identity[] = [];
  const rejected: string[] = [];
  let server = '';
  const guard = (a: Identity) => {
    if (!current(a)) throw Error('Phiên hoặc hồ sơ đã đổi. Chưa gửi yêu cầu.');
  };
  for (const a of profiles) {
    if (a.kind !== 'codex' || a.slot === 'desktop' || !a.logged || !a.installed || a.pending || a.error || !a.email ||
        selected.some(x => x.email?.trim().toLowerCase() === a.email?.trim().toLowerCase())) continue;
    guard(a);
    const base = {action:'connections',kind:a.kind,slot:a.slot};
    let reason: string | undefined;
    let actual: string | undefined;
    try {
      const config = configuredServer(await send({...base,op:'list'}) as Inventory, request.server);
      reason = config.issue;
      actual = config.key;
    } catch { reason = 'chưa đọc được cấu hình'; }
    guard(a);
    if (actual) {
      try {
        const probe = await send({...base,...project,op:'probe',confirm:true,forDispatch:true,
          key:actual,email:a.email,space:a.space,requiredTool:request.tool}) as Probe;
        reason = problem(probe,request.tool);
      } catch { reason = 'chưa xác nhận được kết nối'; }
      guard(a);
      if (!reason) {
        if (!selected.length) server = actual;
        selected.push(a);
        if (selected.length === needed) break;
        continue;
      }
    }
    rejected.push(a.slot.toUpperCase()+' '+(reason||'chưa xác minh được'));
  }
  selected.forEach(guard);
  if (selected.length < needed) {
    const detail = rejected.slice(0,5).join(' · ') || 'Không đủ hồ sơ Codex CLI khả dụng';
    throw Error('MCP '+request.server+' · '+selected.length+'/'+needed+' hồ sơ cần dùng. '+detail+'. Chưa gửi mục tiêu cho AI.');
  }
  return {server,selected};
}
