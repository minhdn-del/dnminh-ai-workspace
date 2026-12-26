import type { Identity, Session } from './hub';
import type { Reminder } from './operations';
import { grantOf, type Grant } from './workspace';

export type Strategy = 'balanced' | 'economy' | 'thorough';
export type Controls = {
  workers: number;
  strategy: Strategy;
  blockFull: boolean;
  blockConnections: boolean;
  retries: number;
  /** Whether a new session starts with full access. The user's choice, never the app's. */
  defaultAccess: Grant;
  /** A system notification when a turn ends or the AI needs an answer while the window is not in front. */
  notify: boolean;
  /** The computer does not fall asleep while a turn is running. The screen still may. */
  awake: boolean;
  /** Whether a new session may move to another account when its own runs out. */
  autoSwitch: boolean;
  /** How many times the AI may hand out work for one message before the Workspace asks. 0 means it never asks. */
  rounds: number;
};
export const defaults: Controls = {
  workers: 0, strategy: 'balanced', blockFull: false, blockConnections: false, retries: 1, defaultAccess: 'agent', notify: true, awake: true, autoSwitch: false, rounds: 0,
};
export function controls(input?: Partial<Controls>): Controls {
  return {
    workers: Number.isInteger(input?.workers) && input!.workers! >= 1 && input!.workers! <= 8 ? input!.workers! : 0,
    strategy: input?.strategy === 'economy' || input?.strategy === 'thorough' ? input.strategy : 'balanced',
    blockFull: !!input?.blockFull, blockConnections: !!input?.blockConnections,
    retries: input?.retries === 0 || input?.retries === 2 ? input.retries : 1,
    defaultAccess: grantOf(input?.defaultAccess),
    notify: input?.notify !== false, awake: input?.awake !== false, autoSwitch: input?.autoSwitch === true,
    rounds: [16, 40, 100].includes(input?.rounds as number) ? input!.rounds! : 0,
  };
}

type Action = {action?:string; op?:string; access?:string};
// Only switches the user turned on in Điều phối. Nothing here is on by default.
export function blockedAction(request: Action, policy: Controls) {
  const {action, op, access} = request;
  if (policy.blockConnections && action === 'connections' && !['list','catalog','probe','business'].includes(op || ''))
    return 'Đã khóa thay đổi kết nối trong Điều phối.';
  if (policy.blockFull && action === 'run' && access === 'full') return 'Đã khóa toàn quyền trong Điều phối.';
  return '';
}
/** What a session can use right now, after the user's own switch. */
export function effectiveAccess(wanted: Grant, policy: Controls): Grant {
  return policy.blockFull ? 'agent' : wanted;
}
export function workerLimit(measured:number, policy:Controls) {
  const machine = Math.max(1, Math.min(8, Math.trunc(measured) || 1));
  return Math.min(policy.workers || machine, policy.strategy === 'economy' ? 2 : 8);
}

// Limit simultaneous CLI starts. One provider can take several seconds to initialise.
export async function pooled<T>(list: T[], width: number, visit: (value: T) => Promise<void>) {
  let cursor = 0;
  await Promise.all(Array.from({length: Math.min(list.length, Math.max(1,width))}, async () => {
    while (cursor < list.length) await visit(list[cursor++]);
  }));
}

export function transientRead(error: unknown) {
  const text = String(error);
  return /^Chưa gửi tin · Codex chưa trả lời (?:initialize|account\/read|thread\/start)\.$/.test(text);
}

export const periods = [3600000, 86400000, 604800000];
export function nextDue(due:number, interval:number, now:number) {
  if (!periods.includes(interval) || !Number.isSafeInteger(due) || due <= 0) return;
  return due > now ? due : due + (Math.floor((now - due) / interval) + 1) * interval;
}
export function restoreAlarm(alarm:Reminder, now:number):Reminder {
  // A claimed run is saved as inactive before dispatch. Never send it twice.
  if (alarm.claimed) return {...alarm,active:false,claimed:false};
  if (!alarm.active || !alarm.resume || !alarm.session || !alarm.folder || !alarm.text?.trim())
    return {...alarm, active:false};
  const due = nextDue(alarm.due, alarm.interval, now);
  return due ? {...alarm,due} : {...alarm,active:false};
}
// A schedule follows its session, including the account it has moved to.
export function alarmMismatch(alarm:Reminder, s:Session | undefined, a:Identity | undefined) {
  if (!s || alarm.session!==s.id || !a || !a.logged || !a.installed || a.pending || a.error ||
      (a.slot || a.kind) !== s.key)
    return 'Cần kiểm tra lại tài khoản';
  if (s.folder !== alarm.folder) return 'Thư mục của phiên đã đổi';
  if (alarm.resume && (a.kind !== 'codex' || !periods.includes(alarm.interval)))
    return 'Chỉ tiếp tục lịch Codex định kỳ';
  return '';
}

export function approvalTarget(rows:Session[],worker:Session){
  const job=worker.job;
  return job&&rows.find(s=>s.id===job.owner&&s.job?.id===job.id&&s.job.role==='lead')?.id||worker.id;
}

/** Stands for every project in the folders of a shared note. */
export const everyProject = '*';
export type SharedNote = { id:string; title:string; text:string; folders:string[]; updated:number };
export const searchKey = (s:string) => s.toLowerCase().normalize('NFD').replace(/\p{M}/gu,'').replace(/đ/g,'d');
export function matchingSessions(rows:Session[], query:string) {
  const words=searchKey(query.trim()).split(/\s+/);
  return rows.filter(s=>{
    const labels=searchKey([s.title,s.folder,s.key,s.step,s.goal,s.repo?.branch].join(' '));
    if(words.every(word=>labels.includes(word)))return true;
    const text=searchKey(s.log.map(m=>m.text.slice(0,4000)).join('\n'));
    return words.every(word=>labels.includes(word)||text.includes(word));
  }).sort((a,b)=>Number(!!b.ticket)-Number(!!a.ticket)||(b.updated||0)-(a.updated||0));
}
