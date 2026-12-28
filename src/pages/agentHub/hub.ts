// Agent Hub state and the conversation engine.
//
// The engine has one job: pass the user's words to the AI unchanged, show what
// the AI does, and carry out what the AI asks the Workspace for (sessions on
// other accounts, another folder, a repo lookup). It never reads the prompt to
// decide on the AI's behalf; the one thing it looks for is the user asking, in
// so many words, for work to move between accounts. The only limits left are
// switches and numbers the user set.
import {alarmMismatch,blockedAction,effectiveAccess,nextDue,periods,pooled,transientRead,workerLimit} from './control';
// Straight from its file: the index brings the style sheet, which the unit tests cannot load.
import {confirmAction} from '../../ui/Confirm';
import {keepQuota,quotaKept} from './quota';
import {goOn,goalName,moveRequest,moveSaid,resolveMove,type Goal,type Moving,type Wish} from './moving';
import {appendFiles,shownAs,splitFiles as mediaForTurn,together,wordsOf,type DraftFiles,type Message,type Pasted} from './attachments';
import {progressOf,startProgress,type Timeline,type ActivityEvent,type Option} from './activity';
import {forget,keep,recall} from './memory';
import {commandOf} from './compose';
import {editedFiles,lastPlan} from './edits';
import {transcript} from './transcript';
import {liveText,setLiveText} from './liveText';
import {Channel,invoke} from '@tauri-apps/api/core';
import {open} from '@tauri-apps/plugin-dialog';
import {useSyncExternalStore} from 'react';
import {groupOf,projectKey,setProjectLead,titleFrom} from './coordination';
import {modelChoices,speedOf} from './modelChoices';
import {packDrafts,unpackDrafts,type Drafts} from './drafts';
import {readDrafts,writeDrafts} from './recovery';
import {accountStatus,answerMessage,callName,capAccess,contextBlock,contextKey,describeTasks,emailOf,fingerprint,forAntigravity,goOnAfter,grantOf,handoffText,handOverRequest,leaving,nextReset,normalizeAccess,parseDirectives,
  pickAccounts,pool,questionMessage,quotaError,resultsMessage,reviewer,reviewNote,reviewTask,signature,silent,successor,switchRequest,visibleText,
  wholeConversation,workerBrief,workOrder,wrapUp,
  type Access,type Assignment,type Grant,type Line,type Next,type Parsed,type Report} from './workspace';
import {activeControls,approve,approvedInputs,clean,editCard,flushed,initOps,ops,persist,projectNotes,ready,reserveTurn,signal,
  type Card,type Reminder} from './operations';

export type Kind = 'codex' | 'claude' | 'agy';
export type Identity = {
  kind: Kind;
  slot: string;
  installed: boolean;
  pending?: boolean;
  logged?: boolean;
  error?: string;
  email?: string;
  plan?: string;
  space?: string;
  usage?: string;
  /** A Claude account the app's own account page marks as the one in use. */
  current?: boolean;
  models?: { id: string; label: string; efforts: string[];base?:boolean;defaultEffort?:string;tiers?:string[];resolved?:string }[];
  quota?: ({ used: number; minutes: number; reset: number } | null)[];
  /** Antigravity counts its quota for each group of models. */
  limits?: { name: string; models: string[]; quota: ({ used: number; minutes: number; reset: number } | null)[] }[];
};
type HubMessage = ActivityEvent & {
  type: 'activity' | 'commentary' | 'thinking' | 'delta' | 'step' | 'status' | 'plan' | 'approval' | 'decision' | 'thread' | 'turn' | 'commands' | 'context' | 'quota' | 'clear' | 'steered' | 'compacted' | 'helper';
  /** With `commands`: what "/" offers in the CLI itself. */
  items?: string[];
  used?: number;
  limit?: number;
  total?: number;
  input?:number;cached?:number;output?:number;
  quota?: Identity['quota'];
  text: string;
  ticket?: string;
  tool?: string;
  /** With a question: the user may type an answer of their own. */
  free?: boolean;
  secret?: boolean;
};
export type RecordLine = Line;
export type Repo = {group:string; name:string; branch:string; head:string; dirty:boolean; root:string;connections?:{codex:string[]|null;claude:string[]|null}|null};
/** A session the AI opened: who asked for it, in which round, and the name that round is listed under. */
export type Branch = {owner:string; batch:string; name:string};
export type TeamJob = {id:string; owner:string; role:'lead'|'worker'};
export type Decision = 'deny' | 'once' | 'always';
/** A conversation this session left behind in its CLI: whose it is, where, and how far the session had come. */
export type Origin = {key: string; thread: string; folder: string; model: string; effort: string; mark: string};
export type Session = {
  id: string;
  key: string;
  title: string;
  folder: string;
  /** Whether the AI asks before going beyond the project. The user's choice, kept until they change it. */
  access: Grant;
  /** The access the lead AI chose for the work it handed to this session. */
  assigned?: Access;
  network: boolean;
  auto: boolean;
  /** Whether work may move to another account by itself. Off unless the user turns it on for this session. */
  autoSwitch?: boolean;
  /** Claude tools the user allowed for the rest of this session. */
  allowed?: string[];
  /** Fingerprint of the Workspace context the current thread already has. */
  briefed?: string;
  thread?: string;
  /** The last conversation each vendor has of this session, to go on in when the session comes back to it. */
  origins?: {codex?: Origin; claude?: Origin};
  model: string;
  effort: string;
  speed?: string;
  email?: string;
  space?: string;
  draft: string;
  log: RecordLine[];
  running: boolean;
  step: string;
  ticket?: string;
  request?: string;
  tool?: string;
  /** The AI is waiting for an answer instead of a permission. */
  question?: {options: Option[]; free: boolean; secret: boolean};
  files?: string[];
  pasted?: Pasted;
  addingImages?: boolean;
  lastFiles?: {prompt:object; media:DraftFiles};
  queuedMessages?: Message[];
  /** Sent to the running turn, waiting for the CLI to confirm it took them in. */
  steering?: Message[];
  /** Goes to another AI once the one at work has finished its step. */
  moving?: Moving;
  /** What a message typed during a run does. Unset: it joins the running turn, as in the CLI. */
  sendMode?: 'wait' | 'interrupt';
  hideSend?: boolean;
  /** Messages that waited for a turn to end go out one after another instead of as one. */
  sendEach?: boolean;
  /** Something ended here while the person was looking elsewhere. */
  unread?: boolean;
  context?: {used:number;limit?:number;total?:number;input?:number;cached?:number;output?:number};
  repo?: Repo;
  job?: TeamJob;
  branch?: Branch;
  restored?: 'reply' | 'error';
  goal?: string;
  updated?: number;
  accepted?: boolean;
  loading?: boolean;
  lead?: boolean;
  distribution?: string;
  dispatchError?: string;
  /** Every account ran out of quota: when the first one is back, and which. */
  quotaBack?: {at: number; key: string};
  routedModel?: string;
  routedEffort?: string;
};
export type View = 'agents' | 'activity' | 'board' | 'review' | 'plans' | 'memory' | 'shop' | 'usage' | 'connections';
/** What can be opened over any page of the hub. */
export type Panel = 'controls' | 'newCard' | 'open' | 'jump' | 'batch' | 'accounts';
let targetConnection='';
let targetFolder='';
export function connections(key?:string,path=''){
  targetFolder=path;
  // Every Claude login shares one set of MCP servers and plugins.
  if(key)targetConnection=kindOfKey(key)==='claude'?'claude':key;
  changeView('connections');
}
export const connectionTarget=()=>targetConnection;
export const connectionFolder=()=>targetFolder;
type Board = {
  view: View;
  sessions: Session[];
  accounts: Identity[];
  removed: string[];
  checking: string[];
  refreshing: boolean;
  folder: string;
  notice: string;
  focus: string;
  focusProject?: string;
  parallel: number;
  control?: string;
  panel?: Panel;
  /** Commands each CLI offers on its own, as it last reported them. Not saved. */
  commands?: Record<string, string[]>;
};
/** Open sessions. Finished sessions the AI opened are put away first when this fills up. */
export const maxSessions = 24;
const logLimit = 200;
export const nameOf = (k: Kind) =>
  k === 'codex' ? 'Codex' : k === 'claude' ? 'Claude Code' : 'Antigravity';
export const keyOf = (a: Identity) => a.slot || a.kind;
/**
 * A Claude account kept on the app's own account page. Its slot, and so its key, is that
 * page's account id. The login already on this computer has an empty slot and the key 'claude'.
 */
const stored = (key: string) => key.startsWith('claude_');
export const kindOfKey = (key: string): Kind => key === 'claude' || stored(key) ? 'claude' : key === 'agy' ? 'agy' : 'codex';
/** Emails of the stored Claude accounts, as last listed. Kept beside the board so an account taken off the Hub can still be named. */
let claudeEmails: Record<string, string> = {};
/** How a session's account is named on screen. A stored Claude account goes by the name in its email, never by its id. */
export function labelOf(key: string) {
  if (kindOfKey(key) !== 'claude') return key.toUpperCase();
  const a = board.accounts.find(x => keyOf(x) === key);
  return a ? callName(a, board.accounts) : claudeEmails[key] ? 'Claude ' + claudeEmails[key].split('@')[0] : 'Claude Code';
}
/** An account by the name a message can call it. */
export const called = (a: Identity) => callName(a, board.accounts);
/** Which login of its provider an account is, where the provider's name is printed before it. A stored Claude account is told apart by its email instead. */
export const slotLabel = (a: Identity) => a.kind === 'claude' ? (!a.slot && a.logged ? 'trên máy' : '') : a.slot.toUpperCase();
/** One account of the app's Claude account page, as the Hub is told about it. Never a token. */
export type ClaudeRow = {id: string; email: string; plan?: string | null; current: boolean};
/**
 * The Claude logins a session can run on: the accounts of the app's account page in the order
 * it gives them (its current account first, then OAuth logins), then the login already on this computer.
 */
export function claudeIdentities(rows: ClaudeRow[], installed: boolean): Identity[] {
  return [
    ...rows.filter(r => r && typeof r.id === 'string' && stored(r.id)).map(r => (
      {kind: 'claude' as const, slot: r.id, installed, email: r.email || undefined, plan: r.plan || undefined, current: r.current === true})),
    {kind: 'claude' as const, slot: '', installed},
  ];
}
/** The login a Claude session falls back on: the first of the app's accounts that is ready, else the computer's own login. */
export const claudeDefault = (accounts: Identity[]) => accounts.find(a => a.kind === 'claude' && available(a));
/**
 * The rows of the account list. The computer's own Claude login is listed only while it is
 * signed in, or when the app has no Claude account to offer and the row is where one is added.
 */
export const listed = (accounts: Identity[]) =>
  accounts.filter(a => a.kind !== 'claude' || !!a.slot || !!a.logged || !accounts.some(b => b.kind === 'claude' && !!b.slot));
/** Claude Code signs in on the app's own account page: the one place for it. */
export const openClaudeAccounts = () => {
  tell('Đăng nhập xong ở trang tài khoản Claude thì quay lại Agent Hub, mở Tài khoản và chọn Làm mới.');
  window.dispatchEvent(new CustomEvent('dn-hub-account-page', {detail: 'claude-cli'}));
};
export const short = (s: string) => s.split(/[\\/]/).filter(Boolean).pop() || s;
export const same = (a: Identity, b: Identity) =>
  !!a.email && a.email.toLowerCase() === b.email?.toLowerCase() && a.kind === b.kind;
export function available(a?: Identity) {
  return !!(a?.installed && a.logged && !a.pending && !a.error);
}
const reason = (e: unknown) => (e instanceof Error ? e.message : String(e)) || 'CLI không có phản hồi.';
export function hub<T>(req: object, receive?: (msg: HubMessage) => void) {
  const issue=blockedAction(req,activeControls());
  if(issue)return Promise.reject(new Error(issue));
  const events = new Channel<HubMessage>();
  events.onmessage = (msg) => receive?.(msg);
  return invoke<T>('agent_hub', { req, events });
}
function fresh(key: string, folder: string, access: Grant = activeControls().defaultAccess): Session {
  return {
    id: crypto.randomUUID(),
    key,
    title: '',
    folder,
    access,
    auto: false,
    autoSwitch: activeControls().autoSwitch || undefined,
    network: true,
    model: '',
    effort: '',
    draft: '',
    log: [],
    step: '',
    running: false,
  };
}
const storageKey = 'dnminh.agentHub.layout.v1';
/** The conversations a saved session left behind. Anything that is not one is dropped. */
function originsOf(value: unknown): Session['origins'] {
  const all = value && typeof value === 'object' ? value as Record<string, unknown> : {}, out: NonNullable<Session['origins']> = {};
  for (const kind of ['codex', 'claude'] as const) {
    const was = all[kind] as Origin | undefined;
    if (was && (['key', 'thread', 'folder', 'model', 'effort', 'mark'] as const).every(name => typeof was[name] === 'string') && was.thread && kindOfKey(was.key) === kind)
      out[kind] = {key: was.key, thread: was.thread, folder: was.folder, model: was.model, effort: was.effort, mark: was.mark};
  }
  return out.codex || out.claude ? out : undefined;
}
function restore(): Board {
  const empty: Board = {
    view: 'agents',
    sessions: [],
    accounts: [],
    removed: [],
    checking: [],
    folder: '',
    focus: '',
    parallel: 2,
    notice: '',
    refreshing: false,
  };
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey) || '{}');
    if (typeof saved.folder === 'string' && Array.isArray(saved.sessions)) {
      empty.folder = saved.folder;
      empty.control = typeof saved.control === 'string' ? saved.control : undefined;
      if(Array.isArray(saved.removed)) empty.removed=saved.removed.filter((k:unknown)=>typeof k==='string');
      const pinned = new Set<string>();
      const text = (value: unknown) => typeof value === 'string' ? value : '';
      empty.sessions = saved.sessions
        .filter((x: Partial<Session>) => x && typeof x.id === 'string' && typeof x.key === 'string')
        .slice(0, maxSessions)
        .map((x: Partial<Session> & {id:string; key:string}): Session => {
          const path = text(x.folder);
          const key = projectKey(path);
          const lead = Boolean(key && x.lead === true && !pinned.has(key));
          if (lead) pinned.add(key);
          const branch = x.branch && typeof x.branch.owner==='string' && typeof x.branch.batch==='string' && typeof x.branch.name==='string' ? x.branch : undefined;
          return {
            // A layout saved while sessions could still be read-only opens at the normal level.
            ...fresh(x.key, path, grantOf(x.access)),
            assigned: branch && x.assigned ? normalizeAccess(x.assigned) : undefined,
            id: x.id,
            lead,
            title: text(x.title),
            network: x.network !== false,
            auto: x.auto === true,
            autoSwitch: x.autoSwitch === true || undefined,
            allowed: Array.isArray(x.allowed) ? x.allowed.filter(t => typeof t === 'string').slice(-40) : undefined,
            briefed: text(x.briefed) || undefined,
            updated:typeof x.updated==='number'?x.updated:undefined,
            restored:x.restored==='reply'||x.restored==='error'?x.restored:undefined,
            branch,
            thread: text(x.thread) || undefined,
            origins: originsOf(x.origins),
            model: text(x.model),
            effort: text(x.effort),
            hideSend:!!x.hideSend,
            sendEach:x.sendEach===true||undefined,
            unread:x.unread===true||undefined,
            sendMode:x.sendMode==='interrupt'?'interrupt':x.sendMode==='wait'?'wait':undefined,
            email: text(x.email) || undefined,
            space: text(x.space) || undefined,
          };
        });
    }
  } catch {
    /* A damaged layout starts empty. Conversations stay in each CLI's own history. */
  }
  return empty;
}
let board = restore();
const listeners = new Set<() => void>();
let booted=false;
/** What was last written for each session, and the timer of the next write. */
const kept=new Map<string,{log:RecordLine[];active:boolean}>();
let keeping=0;
function update(change: Partial<Board>, save = false) {
  const previous=board;
  board = { ...board, ...change };
  if(change.sessions){keepSoon();draftsSoon()}
  if (save)
    try {
      const sessions = board.sessions.map(
        ({ id, key, title, folder, thread, origins, email, space, model, effort, lead, branch, log, restored, hideSend, sendMode, sendEach, unread, updated, access, assigned, network, auto, autoSwitch, allowed, briefed }) => ({
          id,
          updated,
          hideSend,sendMode,sendEach,unread,
          restored:log.length?(log[log.length-1]?.type==='error'?'error':'reply'):restored,
          branch,
          lead,
          key,
          title,
          folder,
          thread,
          origins,
          email,
          space,
          model,
          effort,
          access, assigned, network, auto, autoSwitch, allowed, briefed,
        }),
      );
      localStorage.setItem(storageKey, JSON.stringify({ sessions, folder: board.folder, removed: board.removed, control: board.control }));
    } catch {
      if(change.removed) board={...previous};
      board.notice = 'Không lưu được thay đổi. Hãy thử lại.';
    }
  listeners.forEach((fn) => fn());
}
const subscribe = (fn: () => void) => {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
};
export function useBoard() {
  return useSyncExternalStore(subscribe, () => board);
}
export function useChecking(key: string) {
  return useSyncExternalStore(subscribe, () => board.refreshing || board.checking.includes(key));
}
export function pinLead(id: string, enabled: boolean) {
  const sessions = setProjectLead(board.sessions, id, enabled);
  if (sessions !== board.sessions) update({ sessions }, true);
}
export function setControl(id: string) {
  if (id && !session(id)) return;
  update({control: id || undefined},true);
}
export const tell = (notice: string) => update({ notice });
/** Takes a notice back once it no longer holds, unless something else has been said since. */
export const untell = (notice: string) => { if (board.notice === notice) update({ notice: '' }); };
export const changeView = (view: View) => { update({ view }); seen(); };
export const openPanel = (panel?: Panel) => update({ panel });
export function zoom(focus: string) {
  const target = session(focus);
  if (focus && !target) return;
  update({ focus, view: 'agents', focusProject: target?.folder ?? board.focusProject });
  seen();
}
/** Whether the person has this session in front of them right now. */
const looking = (id: string) => typeof document === 'undefined' ||
  document.hasFocus() && board.view === 'agents' && (!board.focus || board.focus === id);
/** What is on the screen is no longer news. */
export function seen() {
  if (board.sessions.some(s => s.unread && looking(s.id)))
    update({sessions: board.sessions.map(s => s.unread && looking(s.id) ? {...s, unread: undefined} : s)}, true);
}
export const session = (id: string) => board.sessions.find((s) => s.id === id);
const accountOf = (s?: Pick<Session,'key'>) => s ? board.accounts.find(a => keyOf(a) === s.key) : undefined;
const busyKeys = (except?: string) => [...new Set(board.sessions.filter(s => s.running && s.id !== except).map(s => s.key))];
export function patch(id: string, change: Partial<Session>, save = false) {
  const now = session(id);
  // Said again, not changed: nobody has to draw anything.
  if (!save && now && (Object.keys(change) as (keyof Session)[]).every(k => Object.is(now[k], change[k]))) return;
  update({ sessions: board.sessions.map(s => {
    if (s.id !== id) return s;
    const next = { ...s, ...change };
    if (s.key !== next.key) {
      // Another account knows nothing of the old thread. The engine brings the
      // conversation there, or hands it over, on the next turn.
      const left = kindOfKey(s.key);
      if (s.thread && left !== 'agy') next.origins = {...s.origins, [left]: {key: s.key, thread: s.thread, folder: s.folder, model: s.model, effort: s.effort, mark: reach(talk(s.log))}};
      const kept = left === kindOfKey(next.key);
      next.thread = undefined; next.briefed = undefined; next.context = undefined; next.speed = undefined;
      if (!('email' in change)) { next.email = undefined; next.space = undefined; }
      if (!kept) { next.allowed = undefined; if (!('model' in change)) { next.model = ''; next.effort = ''; } }
      briefs.delete(id);
    }
    if (s.folder !== next.folder) {
      next.lead = false;
      next.briefed = undefined;
      if (!('repo' in change)) next.repo = undefined;
      // Claude Code keeps conversations per project folder.
      if (kindOfKey(next.key) !== 'codex') next.thread = undefined;
      briefs.delete(id);
    }
    if(s.model!==next.model)next.speed=undefined;
    return next;
  }) }, save);
}
/** The session whose switch counts: the one this is a sub-session of, while it is open, otherwise itself. */
function switchHolder(s?: Session) {
  return (s?.branch && session(s.branch.owner)) || s;
}
/** Whether work may move to another account. */
export function allowsSwitch(s?: Session) {
  return !!switchHolder(s)?.autoSwitch;
}
/** The same answer for every open session and for those opened later. */
export function setSwitchEverywhere(on: boolean) {
  if (!persist({controls: {...activeControls(), autoSwitch: on}})) return;
  for (const s of board.sessions) if (switchHolder(s) === s) setAutoSwitch(s.id, on);
}
export function setAutoSwitch(id: string, on: boolean) {
  const holder = switchHolder(session(id));
  if (!holder) return;
  // The whole team changes together, so each keeps the choice if the main session is closed.
  // A wait for "the first account back" was worked out for the old choice.
  for (const row of board.sessions.filter(x => x.id === holder.id || x.branch?.owner === holder.id))
    patch(row.id, {autoSwitch: on || undefined, quotaBack: undefined}, true);
}
/** The user may also turn the switch on or off in words. Only their own words are passed in here. */
function heed(id: string, words: string) {
  const wanted = switchRequest(words), s = session(id);
  if (wanted === undefined || !s || wanted === allowsSwitch(s)) return;
  setAutoSwitch(id, wanted);
  // Not `say`: an answer may be on its way, and this remark must not take it off the screen.
  patch(id, {log: [...session(id)!.log, {type: 'note' as const, text: wanted
    ? 'Đã bật tự đổi tài khoản theo tin nhắn của bạn. Nếu không muốn, tắt trong nút “+” ở ô soạn tin.'
    : 'Đã tắt tự đổi tài khoản theo tin nhắn của bạn.'}].slice(-logLimit)}, true);
}
/** One confirmation when a session is given full access, not one per message. */
export async function setAccess(id: string, access: Grant) {
  const s = session(id);
  if (!s || s.access === access) return;
  if (access === 'full' && !await confirmAction({title: 'Bật toàn quyền cho phiên này?', text: 'AI sẽ chạy lệnh, sửa tệp ở mọi nơi trên máy và dùng mạng mà không hỏi lại, cho đến khi bạn tắt.', action: 'Bật toàn quyền', danger: true})) return;
  patch(id, {access}, true);
}
export function create(keys: string[],path=board.folder,repo?:Repo) {
  const added = keys.map((k) => ({...fresh(k,path),repo}));
  if (board.sessions.length + added.length > maxSessions) {
    tell('Đang mở đủ '+maxSessions+' phiên. Hãy đóng hoặc lưu bớt phiên đã xong.');
    return;
  }
  update({ sessions: [...board.sessions, ...added], focus: '', focusProject: path, view: 'agents', notice: '' }, true);
  if (path) void inspect(path);
  return added.map(s => s.id);
}
export function hasWork(s:Session){
  return !!(s.loading||s.running||s.job||s.thread||s.log.length||
    s.queuedMessages?.length||s.files?.length||s.ticket||s.branch||ops().alarms?.some(x=>x.session===s.id));
}
const busy = (s?: Session) => !s || s.running || !!s.job || !!s.loading;
export function selectTree(repo:Repo,id?:string){
  const target=id?session(id):undefined;
  if(id&&busy(target))throw Error('Phiên đang chạy. Hãy đợi xong rồi đổi thư mục.');
  if(target){
    patch(target.id,{folder:repo.root,repo},true);
    update({focusProject:repo.root,notice:'Đã chọn '+(repo.branch||repo.head.slice(0,8))});
  }else{
    update({folder:repo.root,focusProject:repo.root,notice:'Phiên mới dùng '+repo.root,
      sessions:board.sessions.map(s=>s.folder||hasWork(s)?s:{...s,folder:repo.root,repo})},true);
  }
  return true;
}
export function drop(id: string) {
  const s = session(id);
  if (!s || busy(s)) return;
  if(ops().alarms?.some(x=>x.session===id))return tell('Hãy xóa lịch của phiên trước khi đóng.');
  briefs.delete(id);
  cool(id);
  kept.delete(id);void forget(id);
  update(
    {
      sessions: board.sessions.filter((s) => s.id !== id).map(s=>s.branch?.owner===id?{...s,branch:undefined}:s),
      focus: board.focus === id ? '' : board.focus,
      control: board.control === id ? undefined : board.control,
    },
    true,
  );
}
export function removeAccount(a:Identity) {
  const key=keyOf(a);
  const linked=board.sessions.filter(s=>s.key===key);
  if(board.refreshing || board.checking.includes(key) || !board.accounts.includes(a)) return tell('Hãy kiểm tra lại tài khoản.');
  if(linked.some(s=>busy(s) || s.draft || s.ticket || s.log.length || s.thread ||s.files?.length||s.queuedMessages?.length||ops().alarms?.some(x=>x.session===s.id)))
    return tell('Hãy lưu nội dung và đóng các phiên của tài khoản trước khi xóa.');
  update({
    accounts:board.accounts.filter(x=>keyOf(x)!==key),
    removed:[...board.removed,key],
    sessions:board.sessions.filter(s=>s.key!==key),
    focus:linked.some(s=>s.id===board.focus)?'':board.focus,
    control:linked.some(s=>s.id===board.control)?undefined:board.control,
    notice:'Đã xóa khỏi Agent Hub.'
  },true);
}
export async function reconnect(key:string){
  if(board.refreshing || board.checking.length || !board.removed.includes(key))return;
  update({removed:board.removed.filter(k=>k!==key)},true);
  if(!board.removed.includes(key))await refresh();
}
export async function checkUsage(a:Identity) {
  const k=keyOf(a);
  if(board.refreshing||board.checking.includes(k)||!board.accounts.includes(a))return;
  update({checking:[...board.checking,k]});
  try{
    const data=await hub<Partial<Identity>>({action:'profile',kind:a.kind,slot:a.slot});
    update({accounts:board.accounts.map(b=>b===a?{...data,kind:a.kind,slot:a.slot,installed:a.installed}:b)});
  }catch{
    update({accounts:board.accounts.map(b=>b===a?{...b,quota:undefined,usage:undefined}:b),notice:'Không cập nhật được hạn mức. Hãy thử lại.'});
  }finally{
    update({checking:board.checking.filter(x=>x!==k)});
  }
}
export function bootAgentHub(){
  if(booted)return;
  booted=true;
  // What was said and done before the app closed comes back as it was shown.
  for(const s of board.sessions)if(!s.log.length)void recall(s.id).then(log=>{
    const now=session(s.id);
    if(!log.length||!now||now.log.length||busy(now))return;
    kept.set(s.id,{log,active:false});
    patch(s.id,{log});
  });
  void readDrafts().then(text=>restoreDrafts(unpackDrafts(text)),()=>{ /* nothing readable was kept */ }).then(()=>{draftsRead=true});
  window.addEventListener('focus',seen);
  void refresh();
}
// The words in the message box, the messages still waiting and the goals, written a moment after they change.
let draftsRead=false,draftTimer=0,draftsKept='';
function draftsSoon(){
  if(!draftsRead||draftTimer)return;
  draftTimer=window.setTimeout(()=>{
    draftTimer=0;
    const text=packDrafts(board.sessions);
    if(text===draftsKept)return;
    draftsKept=text;
    writeDrafts(text).catch(()=>{draftsKept=''});
  },500);
}
/** Puts back what was typed, what was waiting and the goals. Nothing is sent, and nothing typed since is replaced. */
export function restoreDrafts(rows:Drafts){
  for(const s of board.sessions){
    const row=rows[s.id];
    if(!row||busy(s))continue;
    patch(s.id,{...(row.goal&&!s.goal?{goal:row.goal}:{}),...(row.draft&&!s.draft?{draft:row.draft}:{}),...(row.queue.length&&!s.queuedMessages?.length?{queuedMessages:row.queue.map(text=>({text}))}:{})});
  }
}
// Conversations are kept on this computer. A session is written again when its rows change
// and when a turn ends; while a turn runs it is written now and then, so a crash loses little.
function keepSoon(wait=1200){
  if(!booted)return;
  if(keeping){
    // The periodic write of a running turn must not hold back a turn that has just ended.
    const ended=board.sessions.some(s=>kept.get(s.id)?.active&&!(s.running||s.job));
    if(!ended)return;
    window.clearTimeout(keeping);keeping=0;wait=300;
  }
  keeping=window.setTimeout(()=>{
    keeping=0;
    let running=false;
    for(const s of board.sessions){
      const last=kept.get(s.id),active=!!(s.running||s.job);
      running||=active;
      if(!active&&last?.log===s.log&&!last.active)continue;
      if(!s.log.length&&!last)continue;
      kept.set(s.id,{log:s.log,active});
      void keep(s.id,s.log);
    }
    if(running)keepSoon(12000);
  },wait);
}
export async function refresh() {
  const storage = initOps().catch(() => { /* The board reports its own storage error. */ });
  if (board.refreshing || board.checking.length) return;
  update({ refreshing: true, notice: '' });
  try {
    const found = await hub<Record<Kind, boolean> & { slots: string[]; parallel?:number; claudeAccounts?: ClaudeRow[] }>({ action: 'list' });
    for (const path of new Set(board.sessions.map(s=>s.folder).filter(Boolean))) void inspect(path);
    if((board.sessions.some(s=>s.key==='desktop')||board.accounts.some(a=>a.slot==='desktop'))&&!found.slots.includes('desktop'))found.slots.push('desktop');
    // Claude Code runs on the accounts signed in on the app's own account page.
    const claude = claudeIdentities(Array.isArray(found.claudeAccounts) ? found.claudeAccounts : [], found.claude);
    claudeEmails = Object.fromEntries(claude.filter(a => a.slot && a.email).map(a => [a.slot, a.email || ''] as const));
    const discovered: Identity[] = [
      ...found.slots.map((slot) => ({ slot, kind: 'codex' as const, installed: found.codex })),
      ...claude,
      { slot: '', kind: 'agy', installed: found.agy },
    ];
    const accounts = discovered.filter(a=>!board.removed.includes(keyOf(a)));
    update({ parallel: found.parallel || 2, accounts: accounts.map((a) => ({ ...a, pending: a.installed })) });
    await pooled(accounts.filter((a) => a.installed),Math.min(3,workerLimit(board.parallel,activeControls())),async (a) => {
          let data: Partial<Identity>;
          try {
            data = await hub<Identity>({ action: 'profile', kind: a.kind, slot: a.slot });
          } catch (e) {
            data = { error: String(e) };
          }
          update({
            accounts: board.accounts.map((b) =>
              keyOf(a) === keyOf(b) ? { ...b, ...(a.kind === 'claude' ? { quota: quotaKept(keyOf(a)) } : {}), ...data, pending: false } : b,
            ),
          });
    });
    adoptClaudeDefault();
    if (!board.sessions.length && !localStorage.getItem(storageKey)) {
      const first = pool(board.accounts).filter(a => a.kind !== 'agy');
      if (first.length) create(first.slice(0, 2).map(keyOf));
    }
  } catch (e) {
    tell(String(e));
  } finally {
    update({ refreshing: false });
    await storage;
    schedule();
  }
}
/**
 * A Claude session still set to the computer's own login, when that login is not signed in,
 * moves to the default: the app's current account, else its first OAuth account. A session
 * the user put on one of the app's accounts stays there. The move is the same as choosing
 * the account by hand in the session's settings.
 */
function adoptClaudeDefault() {
  const next = claudeDefault(board.accounts);
  const own = board.accounts.find(a => a.kind === 'claude' && !a.slot);
  if (!next || !next.slot || own?.pending || available(own)) return;
  for (const row of board.sessions.filter(x => x.key === 'claude' && !busy(x))) patch(row.id, {key: keyOf(next)}, true);
}
export async function login(a?: Identity) {
  // Claude Code has one place to sign in: the app's own account page.
  if (a?.kind === 'claude') return openClaudeAccounts();
  try {
    const result = await hub<{ slot: string }>({
      action: 'login',
      kind: a?.kind || 'codex',
      slot: a?.slot || '',
    });
    tell(
      'Hoàn tất đăng nhập ' + (result.slot || nameOf(a!.kind)) + ' trong cửa sổ mới rồi chọn Làm mới.',
    );
  } catch (e) {
    tell(String(e));
  }
}
export async function connectDefault(){
  if(board.refreshing||board.checking.length)return tell('Chờ cập nhật tài khoản xong trước khi mở.');
  const current=board.accounts.find(a=>a.slot==='desktop');
  if(available(current)){create(['desktop']);return true}
  try{
    const data=await hub<Identity>({action:'profile',slot:'desktop',kind:'codex'});
    if(!data.logged){tell('Chưa có đăng nhập ở hồ sơ Codex mặc định.');return false}
    if(!board.accounts.some(a=>a.slot==='desktop')){
      update({accounts:[...board.accounts,{...data,kind:'codex',slot:'desktop',installed:true}],removed:board.removed.filter(x=>x!=='desktop')},true);
    }
    create(['desktop']);return true;
  }catch{tell('Không kết nối được hồ sơ Codex mặc định.');return false}
}
export async function folder(id?: string, pickOnly = false) {
  try {
    const path = await open({
      directory: true,
      multiple: false,
      title: 'Chọn thư mục dự án hoặc worktree',
    });
    if (!path) return;
    if (pickOnly) return path;
    if (id) {
      if(busy(session(id)))return tell('Phiên đang chạy. Hãy đợi xong rồi đổi thư mục.');
      patch(id, { folder: path }, true);
      update({focusProject:path});
    } else {
      update(
        {
          folder: path,
          focusProject: path,
          sessions: board.sessions.map((s) => s.folder || hasWork(s) ? s : { ...s, folder: path }),
        },
        true,
      );
    }
    void inspect(path);
    return path;
  } catch (e) {
    tell(String(e));
  }
}
/** The slot now signs in as someone else. The conversation simply continues there. */
export function accountChanged(s: Session, a: Identity) {
  return !!s.thread && !!s.email && !!a.logged && ((s.email || '') !== (a.email || '') || (s.space || '') !== (a.space || ''));
}
export function canSend(s: Session, accounts: Identity[]) {
  return !s.loading && !s.addingImages && (!!s.draft.trim() || !!s.files?.length) &&
    available(accounts.find((x) => keyOf(x) === s.key));
}
export const canCompose = (s: Session, a: Identity) => canSend(s, [a]);

// ---------------------------------------------------------------------------
// Conversation engine
type Live = {stopped: boolean; interrupt: boolean; feed: Timeline; group?: string; goal: string;
  /** Run by `run`, so the session can go to another AI between two calls. */
  moves?: boolean;
  /** The call at work is being ended to move the session. The work itself goes on. */
  hurry?: boolean;
  /** The AI at work was told to end with a hand-over. */
  wrapped?: boolean};
const live = new Map<string, Live>();
const groups = new Map<string, string>();
const briefs = new Map<string, {key: string; text: string}>();
/** Sessions with a turn open in their CLI right now. */
const calling = new Set<string>();
const halted = (id: string) => !!live.get(id)?.stopped;
/** Nothing is waiting on the user any more. */
const settled = {ticket: undefined, request: undefined, tool: undefined, question: undefined};

export async function stop(s: Session, decision?: Decision | boolean) {
  const now = session(s.id);
  if (!now) return;
  if (decision !== undefined) {
    const choice: Decision = decision === true ? 'once' : decision === false ? 'deny' : decision;
    if (!now.ticket || (s.ticket && s.ticket !== now.ticket)) return;
    if (choice === 'always' && now.tool && kindOfKey(now.key) === 'claude')
      patch(now.id, {allowed: [...new Set([...(now.allowed || []), now.tool])].slice(-40)}, true);
    try {
      await hub({action: 'decision', id: now.id, ticket: now.ticket, approve: choice !== 'deny', always: choice === 'always'});
    } catch (e) { tell(reason(e)); }
    return;
  }
  const state = live.get(now.id);
  if (state) state.stopped = true;
  const members = state?.group ? board.sessions.filter(r => r.job?.id === state.group && r.id !== now.id) : [];
  for (const row of members) { const mine = live.get(row.id); if (mine) mine.stopped = true; }
  if (now.running) patch(now.id, {step: 'Đang dừng…'});
  await Promise.allSettled([now, ...members].filter(r => r.running).map(r => hub({action: 'stop', id: r.id})));
}
/** Answer a question the AI asked. An empty answer skips it and the AI carries on by its own judgement. */
export async function answer(s: Session, text: string) {
  const now = session(s.id);
  if (!now?.ticket || !now.question || (s.ticket && s.ticket !== now.ticket)) return;
  const value = text.trim();
  try {
    await hub({action: 'decision', id: now.id, ticket: now.ticket, approve: !!value, always: false, ...(value ? {answer: value} : {})});
  } catch (e) { tell(reason(e)); }
}
export function canAttach(s:Session){
  return s.key!=='agy'&&!s.loading&&!s.addingImages;
}
export function addToDraft(s:Session,paths:string[],clips:Pasted={}){
  const now=session(s.id);
  if(!now||!canAttach(now))return tell('Phiên đang tải. Hãy đính kèm lại sau.');
  try{patch(now.id,{...appendFiles(now,paths,clips),dispatchError:undefined})}
  catch(error){tell(reason(error))}
}
export async function attach(id:string){
  const s=session(id);
  if(!s||!canAttach(s))return;
  try{
    const picked=await open({multiple:true,directory:false,title:'Chọn tệp đính kèm'});
    if(picked)addToDraft(s,picked);
  }catch{tell('Không chọn được tệp.')}
}
/** Said for the person when they send files and no words. */
const onlyFiles='Hãy xem và mô tả nội dung đính kèm.';
const emptyBox={draft:'',files:[],pasted:undefined};
/** Puts a waiting message back in the box, in front of what is being typed. */
export function takeBack(id:string,at:number){
  const s=session(id),waiting=s?.queuedMessages||[],message=waiting[at];
  if(!s||!message)return;
  const {all,taken}=together([{text:s.draft,files:s.files,pasted:s.pasted}],message);
  if(!taken)return tell('Tin này và ô nhắn có hơn 6 tệp. Hãy bỏ bớt tệp trong ô nhắn trước.');
  patch(id,{draft:all.text,files:all.files||[],pasted:all.pasted,queuedMessages:waiting.filter((_,i)=>i!==at)},true);
}
export function sendChat(s:Session,_a?:Identity){
  const now=session(s.id);
  if(!now||now.addingImages||now.loading||(!now.draft.trim()&&!now.files?.length))return;
  if(!now.running&&!now.job){if(!command(now,true))void run(now.id);return}
  if(command(now,false))return;
  const wish=moveRequest(now.draft,board.accounts);
  if(wish){moveWhileWorking(now,wish);return}
  const {files,pasted}=now,message:Message={text:now.draft.trim()||onlyFiles,...(files?.length?{files,pasted}:{})};
  heed(now.id,now.draft.trim());
  if(!now.sendMode&&calling.has(now.id)&&!asking.has(now.id)&&!now.ticket&&kindOfKey(now.key)!=='agy'){
    // Like typing while the CLI works: the running turn takes the message in at its next step.
    let media:Media;
    try{media=mediaForTurn(message)}catch(e){return tell(reason(e))}
    patch(now.id,{...emptyBox,steering:[...(now.steering||[]),message]});
    hub({action:'steer',id:now.id,text:wordsOf(message),images:media.images,pasted:media.pasted}).catch(()=>requeue(now.id,message));
    return;
  }
  const pending=now.queuedMessages||[];
  if(pending.length>=20)return tell('Đã có 20 tin chờ gửi.');
  patch(now.id,{queuedMessages:[...pending,message],...emptyBox});
  if(now.sendMode==='interrupt'){
    const state=live.get(now.id);
    if(state)state.interrupt=true;
    void stop(now);
  }
}
// ---------------------------------------------------------------------------
// Changing the AI of a session. The one at work finishes its step and leaves a
// note, then the new one is given the conversation and carries on.
const goalOf=(s:Session):Goal=>({key:s.key,model:s.model,effort:s.effort});
export const goalLabel=(to:Goal)=>goalName(to,board.accounts.find(a=>keyOf(a)===to.key),board.accounts);
/** Where a wish leads from here. A wish that leads nowhere is said and gives nothing. */
function destination(s:Session,wish:Wish){
  const to=resolveMove(wish,goalOf(s),board.accounts,busyKeys(s.id));
  if('error' in to){tell(to.error);return}
  return to;
}
const sameGoal=(a:Goal,b:Goal)=>a.key===b.key&&a.model===b.model&&a.effort===b.effort;
function moveWhileWorking(s:Session,wish:Wish){
  const to=destination(s,wish);
  if(!to)return;
  if(!live.get(s.id)?.moves)return tell('Phiên con này đang làm phần việc được giao. Đợi xong rồi đổi AI.');
  const words=s.draft.trim(),files=s.files?.length?{files:s.files,pasted:s.pasted}:{};
  // The same account with another model: it counts from the next message, as from the menu.
  const only=to.key===s.key&&!wish.more&&!wish.now;
  // Not `say`: an answer may be on its way, and these rows must not take it off the screen.
  patch(s.id,{...emptyBox,...(only?{model:to.model,effort:to.effort}:{}),log:[...s.log,{type:'you' as const,text:shownAs({text:words,...files})},
    ...(only?[{type:'note' as const,text:'Từ lượt kế tiếp dùng '+goalLabel(to)+'.'}]:[])].slice(-logLimit)},true);
  if(only)return;
  begin(s.id,{...to,words,...files},wish.now);
}
function begin(id:string,to:Moving,now:boolean){
  patch(id,{moving:to});
  if(now)return hurryMove(id);
  const s=session(id)!;
  // An AI that is waiting for the person, or takes nothing in while it works, is simply left to finish.
  if(s.sendMode==='wait'||!calling.has(id)||asking.has(id)||s.ticket||kindOfKey(s.key)==='agy')return;
  hub({action:'steer',id,text:wrapUp(goalLabel(to),to.words),images:[],pasted:[]}).then(()=>{const state=live.get(id);if(state)state.wrapped=true}).catch(()=>{ /* it moves when the turn ends */ });
}
/** The account picked from the menu while the AI works. */
export function askMove(id:string,key:string){
  const s=session(id);
  if(!s?.running||key===s.key)return dropMove(id);
  if(!live.get(id)?.moves)return tell('Phiên con này đang làm phần việc được giao. Đợi xong rồi đổi AI.');
  begin(id,{key,model:'',effort:'',words:''},false);
}
/** Picks the account of a session. What was said is read first when it is not on screen: only the old account can give it. */
export async function chooseAccount(id:string,key:string){
  if(session(id)?.running)return askMove(id,key);
  await loadHistory(id);
  if(session(id)?.running)return askMove(id,key);
  patch(id,{key},true);
}
export const dropMove=(id:string)=>patch(id,{moving:undefined});
/** Ends the call at work, and any it is waiting for, without ending the work. */
export function hurryMove(id:string){
  const s=session(id),state=live.get(id);
  if(!s?.moving||!state?.moves)return;
  state.hurry=true;
  const members=state.group?board.sessions.filter(r=>r.job?.id===state.group&&r.id!==id):[];
  for(const row of members){const mine=live.get(row.id);if(mine)mine.stopped=true}
  patch(id,{step:'Đang chuyển…'});
  void Promise.allSettled([s,...members].filter(r=>r.running).map(r=>hub({action:'stop',id:r.id})));
}
/** The session is now on the other AI. What it says about it is the caller's. */
function arrive(id:string){
  const s=session(id)!,{key,model,effort}=s.moving!,from=labelOf(s.key),to=board.accounts.find(a=>keyOf(a)===key);
  const text=key===s.key?'Đổi sang '+goalLabel(s.moving!):'Chuyển từ '+from+' sang '+goalLabel(s.moving!);
  const state=live.get(id),noted=!!(state?.wrapped||state?.hurry);
  if(state)state.hurry=state.wrapped=false;
  patch(id,{moving:undefined,key,model,effort,...(key===s.key?{}:{email:to?.email,space:to?.space})},true);
  return {text,moved:key===s.key?undefined:{from:aiName(s.key),reason:'theo yêu cầu của người dùng',noted}};
}
/** The running turn could not take the message: it waits and goes out as the next one. */
function requeue(id:string,message:Message){
  const row=session(id),waiting=row?.steering||[];
  if(!row||!waiting.includes(message))return;
  patch(id,{steering:waiting.filter(m=>m!==message),queuedMessages:[...(row.queuedMessages||[]),message]});
  if(!busy(session(id)))window.setTimeout(()=>void drainMessages(id),0);
}
/**
 * Commands a terminal session handles itself rather than sending to the AI.
 * Only a message that is exactly the command counts, so no prompt is ever read for intent.
 */
function command(s:Session,idle:boolean){
  const word=commandOf(s.draft);
  if(s.files?.length||word?.where!=='session')return false;
  if(word.name==='/export'){patch(s.id,{draft:''});void exportChat(s.id);return true}
  if(!idle){tell('Đợi lượt này xong rồi dùng '+word.name+'.');return true}
  patch(s.id,{draft:''});
  if(word.name==='/compact')void compact(s.id);
  else if(word.name==='/rewind')void rewind(s.id);
  else newConversation(s.id);
  return true;
}
/** Tells the person outside the window. The backend stays silent while the window is in front. */
function notify(title:string,body:string){
  if(!activeControls().notify)return;
  const line=body.replace(/```[\s\S]*?```/g,' ').replace(/[*_`#>|]/g,'').replace(/\s+/g,' ').trim();
  invoke('agent_hub',{req:{action:'notify',title:title.slice(0,80),body:line.slice(0,200)},events:new Channel()}).catch(()=>{ /* a notification is never worth an error */ });
}
/** Saves the conversation, with what the AI did in each turn, as a Markdown file the person chooses. */
export async function exportChat(id:string){
  const s=session(id),a=accountOf(s);
  if(!s?.log.length)return tell('Chưa có hội thoại để xuất.');
  try{
    const path=await invoke<string>('agent_hub',{req:{action:'export',name:s.title||short(s.folder)||'hoi-thoai',
      text:transcript({title:s.title,cli:a?nameOf(a.kind):'AI',folder:s.folder,model:s.model,log:s.log})},events:new Channel()});
    if(path)tell('Đã xuất hội thoại ra tệp .md: '+path);
  }catch(e){tell(reason(e))}
}
export type Saved={id:string;text:string;at:number;model?:string};
const place=async(s:Session)=>s.folder||await hub<string>({action:'chatFolder'});
/** Conversations this CLI has saved for the session's folder, newest first: what `codex resume` and `claude --resume` list. */
export async function savedThreads(id:string){
  const s=session(id),a=accountOf(s);
  if(!s||!a||!available(a)||a.kind==='agy')return [];
  const rows=await hub<Saved[]>({action:'threads',kind:a.kind,slot:a.slot,email:a.email,space:a.space,folder:await place(s)});
  return Array.isArray(rows)?rows.filter(r=>r&&typeof r.id==='string'&&typeof r.text==='string'):[];
}
/** Continues a saved conversation in this session. */
export async function resumeThread(id:string,saved:Saved){
  const s=session(id);
  if(!s||busy(s)||live.has(id))return tell('Đợi lượt này xong rồi mở hội thoại cũ.');
  if(s.thread===saved.id&&s.log.length)return;
  briefs.delete(id);
  patch(id,{thread:saved.id,origins:undefined,briefed:undefined,log:[],context:undefined,goal:undefined,title:saved.text.slice(0,60),restored:undefined,step:'',accepted:false,
    quotaBack:undefined,assigned:undefined,lastFiles:undefined,dispatchError:undefined,distribution:undefined},true);
  await loadHistory(id);
}
/**
 * Takes the conversation back to before a message, as Esc Esc does in the CLIs: that turn and
 * every later one leave the AI's memory, and the message returns to the box to be changed.
 * Files the turns changed stay as they are.
 */
export async function rewind(id:string,row?:RecordLine){
  const s=session(id),a=accountOf(s);
  if(!s||busy(s)||live.has(id))return tell('Đợi lượt này xong rồi bỏ lượt.');
  if(!a||!available(a)||!s.thread)return tell('Chưa có lượt nào để bỏ.');
  if(a.kind!=='codex')return tell(nameOf(a.kind)+' chưa cho bỏ lượt từ Workspace. Dùng /new để bắt đầu lại, hoặc nhắn AI sửa tiếp.');
  const target=row??[...s.log].reverse().find(r=>r.type==='you'&&r.turn);
  if(!target?.turn||!s.log.includes(target))return tell('Không xác định được lượt cần bỏ. Chỉ bỏ được các lượt chạy trong hội thoại hiện tại.');
  patch(id,{loading:true});
  warmed.delete(id);
  try{
    await hub({action:'rewind',kind:a.kind,slot:a.slot,email:a.email,space:a.space,folder:await place(s),thread:s.thread,turn:target.turn});
    const now=session(id),at=now?.log.indexOf(target)??-1;
    if(!now||at<0)return;
    const rest=now.log.slice(0,at);
    patch(id,{log:rest,step:'',context:undefined,lastFiles:undefined,
      // With nothing left, the next message opens the conversation and carries the context again.
      ...(rest.some(r=>r.type==='you')?{}:{briefed:undefined}),
      ...(target.type==='you'&&!now.draft?{draft:target.text}:{})},true);
    tell('Đã đưa hội thoại về trước tin đó. Tệp đã sửa trong các lượt bị bỏ vẫn giữ nguyên.');
  }catch(e){tell(reason(e))}
  finally{patch(id,{loading:false})}
}
/** The CLI's /new: the same session, account, folder and settings with an empty conversation. */
export function newConversation(id:string){
  const s=session(id);
  if(!s||busy(s)||live.has(id))return tell('Đợi lượt này xong rồi mở hội thoại mới.');
  briefs.delete(id);
  cool(id);
  patch(id,{thread:undefined,origins:undefined,briefed:undefined,log:[],context:undefined,goal:undefined,title:'',restored:undefined,step:'',accepted:false,
    quotaBack:undefined,assigned:undefined,lastFiles:undefined,dispatchError:undefined,distribution:undefined},true);
  tell('Đã mở hội thoại mới trong phiên này. Hội thoại cũ vẫn nằm trong lịch sử của CLI.');
}
/** The CLI's /compact: the conversation is summarised so the context has room again. */
export async function compact(id:string){
  const s=session(id),a=accountOf(s);
  if(!s||busy(s)||live.has(id))return tell('Đợi lượt này xong rồi nén hội thoại.');
  if(!a||!available(a)||a.kind==='agy')return tell('Phiên này chưa nén được hội thoại.');
  if(!s.thread)return tell('Chưa có hội thoại để nén.');
  await run(id,{text:'/compact',compact:true});
}
async function drainMessages(id:string){
  const s=session(id);
  if(!s?.queuedMessages?.length||busy(s))return;
  if(!board.accounts.some(a=>a.kind!=='agy'&&available(a))&&!available(accountOf(s))){
    tell('Tin đang chờ. Hãy kiểm tra tài khoản.');return;
  }
  const {all:{text,files,pasted},taken}=together(s.sendEach?s.queuedMessages.slice(0,1):s.queuedMessages);
  patch(id,{queuedMessages:s.queuedMessages.slice(taken)});
  await run(id,{text,with:{files,pasted}});
}
/** Sends what is still waiting, as when the app was closed before the turn ended. */
export const sendQueued=(id:string)=>drainMessages(id);
function say(id: string, rows: RecordLine[], change: Partial<Session> = {}, save = false) {
  const s = session(id);
  if (!s) return;
  patch(id, {...change, log: [...s.log, ...rows].slice(-logLimit)}, save);
  // The written answer is now a row of the conversation. Both changes are drawn together.
  setLiveText(id, '');
}
function knownProjects() {
  const seen = new Set<string>();
  return [...board.sessions.map(s => s.folder), ...ops().items.slice(-40).reverse().map(c => c.folder),
    ...Object.keys(ops().notes || {}), ...(ops().archive || []).slice(-20).map(r => r.folder)]
    .filter(path => path && !seen.has(projectKey(path)) && !!seen.add(projectKey(path))).slice(0, 12);
}
const preferences = {balanced: '', economy: 'tiết kiệm lượt và hạn mức, chỉ chia việc khi thật sự có lợi',
  thorough: 'kỹ lưỡng, nên có kiểm chứng độc lập cho thay đổi quan trọng'};

type Media = {images: string[]; pasted: string[]};
type Options = {
  feed: Timeline;
  parent?: Timeline;
  /** Set for sessions the AI opened: the label other feeds show them under. */
  label?: string;
  media?: Media;
  brief?: (a: Identity, s: Session, access: Access) => string;
  /** The access the lead AI chose for this piece of work. Never above the session's own. */
  access?: Access;
  /** A scheduled run that leaves the conversation untouched. */
  ephemeral?: boolean;
  /** The reply may carry requests for the Workspace. */
  directives?: boolean;
  speed?: string;
  /** The log row this message belongs to. */
  anchor?: RecordLine;
  /** First message of a new session: there is nothing to hand over. */
  fresh?: boolean;
  /** The CLI's own /compact instead of a message. */
  compact?: boolean;
  /** The session has just come from this account at the person's request. */
  moved?: Moved;
};
/** Where the session comes from and why. `noted`: no hand-over is to be asked for, it was just written or there is no time for it. */
type Moved = {from: string; reason: string; noted?: boolean};
type Outcome = {ok: true; text: string} | {ok: false; error: string; partial: string; stopped: boolean;
  /** The CLI had taken the message in and was doing something about it. */
  worked?: boolean; quotaBack?: {at: number; key: string}};

/** What the Workspace tells the AI about where it is. Unchanged facts give the very same text. */
function surroundings(s: Session, a: Identity, access: Access) {
  const policy = activeControls(), moving = allowsSwitch(s);
  const around = {
    account: a, folder: s.folder, repo: s.repo, access, title: s.title, accounts: moving ? board.accounts : [a], busy: busyKeys(s.id),
    projects: knownProjects(), notes: projectNotes(s.folder), preference: preferences[policy.strategy],
    free: Math.max(0, maxSessions - board.sessions.length + archiveRows().length), moves: moving,
  };
  const key = fingerprint(contextKey(around));
  // The same text is reused while nothing material changed, so the
  // provider's prompt cache keeps working across turns.
  const cached = briefs.get(s.id);
  const text = cached?.key === key ? cached.text : contextBlock(around);
  briefs.set(s.id, {key, text});
  return {key, text};
}
/** What a CLI is opened with. The same words for opening it ahead of a message and for the message itself. */
const opening = async (s: Session, a: Identity, access: Access, context?: string, speed = speedOf(s, a)) => ({
  id: s.id, kind: a.kind, slot: a.slot, folder: s.folder || await hub<string>({action: 'chatFolder'}),
  access, network: s.network, auto: s.auto, thread: s.thread, model: s.model, effort: s.effort, speed, context, allowed: s.allowed,
});
/** Sessions whose CLI was asked to open ahead, with what, and when. */
const warmed = new Map<string, {at: number; key: string}>();
/**
 * Opens the CLI and the conversation while the person is still typing, so the
 * message does not wait for them. Nothing the person typed is sent.
 */
export function warm(id: string) {
  const s = session(id), a = accountOf(s);
  if (!s || busy(s) || live.has(id) || !a || a.kind === 'agy' || !available(a)) return;
  // The conversation has yet to be brought to this account.
  if (!s.thread && s.origins?.[a.kind]) return;
  const access = effectiveAccess(s.access, activeControls());
  // Claude Code is told where it is as it starts; Codex hears it with the message.
  const around = a.kind === 'claude' ? surroundings(s, a, access) : undefined;
  const key = JSON.stringify([keyOf(a), s.folder, access, s.network, s.auto, s.thread, s.model, s.effort, speedOf(s, a), s.allowed, around?.key]), last = warmed.get(id);
  if (last?.key === key && Date.now() - last.at < 60_000) return;
  warmed.set(id, {at: Date.now(), key});
  void opening(s, a, access, around?.text).then(what => hub({...what, action: 'warm'})).catch(() => { /* the message opens it itself */ });
}
/** The conversation of this session is over: what was left open for it closes. */
function cool(id: string) {
  warmed.delete(id);
  void hub({action: 'cool', id}).catch(() => { /* it closes by itself after a few minutes */ });
}

/** One call to the provider's own CLI. */
async function call(id: string, a: Identity, text: string, o: Options): Promise<Outcome> {
  const s = session(id)!;
  const policy = activeControls();
  const access = capAccess(o.access, effectiveAccess(s.access, policy));
  const refused = reserveTurn(a);
  if (refused) return {ok: false, error: refused, partial: '', stopped: false};
  const source = o.label ? labelOf(s.key) + ' · ' + o.label : '';
  let context = '', key = '';
  if (o.brief || a.kind === 'agy') { context = o.brief ? o.brief(a, s, access) : projectNotes(s.folder); key = fingerprint(context); }
  else ({key, text: context} = surroundings(s, a, access));
  const words = a.kind === 'agy' && (!s.thread || s.briefed !== key) ? forAntigravity(text, context) : text;
  const briefing = a.kind === 'claude' || a.kind === 'codex' && (!s.thread || s.briefed !== key || !!o.ephemeral);
  let worked = false, receivedQuota = false, buf = '', frame = 0, done = false, opened = false, compacted = false, settling = 0;
  const wipe = () => { window.clearTimeout(settling); settling = 0; setLiveText(id, ''); };
  const onEvent = (msg: HubMessage) => {
    if (done) return;
    if (msg.type !== 'quota') opened = true;
    if (['delta','activity','commentary','thinking','helper','approval'].includes(msg.type)) worked = true;
    // What was being written has turned out to be a note on the way. It leaves the end of the
    // conversation in the same breath as it joins the steps, so nothing jumps up and down.
    const seen = msg.type === 'commentary' && settling > 0 && !!liveText(id);
    if (settling && msg.type !== 'context' && msg.type !== 'quota' && msg.type !== 'helper') wipe();
    if (['step','status','plan','activity','commentary','thinking','approval','decision','helper'].includes(msg.type)) {
      const event = {...msg, seen, text: clean(msg.text || ''), detail: msg.detail ? clean(msg.detail) : undefined,
        steps: msg.steps?.map(step => ({...step, text: clean(step.text || '')}))};
      o.feed.event(source, event);
      // The session that handed out the work sees what its sub-session does, not each thing it is about to do.
      if (msg.type !== 'status') o.parent?.event(source, event);
      if (msg.type === 'helper' && msg.state === 'started' && event.text) patch(id, {step: 'Phiên con · ' + event.text});
      if (msg.type === 'activity' && msg.state === 'started') patch(id, {step: event.text.split('\n')[0].slice(0, 160)});
    }
    if (msg.type === 'thread' && !o.ephemeral) {
      // Turn ids belong to one conversation: marks from an earlier one would point nowhere.
      const before = session(id);
      if (before?.thread && before.thread !== msg.text) for (const row of before.log) delete row.turn;
      patch(id, {thread: msg.text}, true);
    }
    if (msg.type === 'turn' && o.anchor && !o.ephemeral && msg.text) o.anchor.turn = msg.text;
    if (msg.type === 'commands' && Array.isArray(msg.items)) {
      const names = msg.items.filter(name => typeof name === 'string').slice(0, 200);
      if (names.join() !== board.commands?.[a.kind]?.join()) update({commands: {...board.commands, [a.kind]: names}});
    }
    // A summary may have replaced the block the Workspace sent, so the next turn sends it again.
    if (msg.type === 'compacted') compacted = true;
    if (msg.type === 'steered') {
      const row = session(id), waiting = row?.steering || [], at = waiting.findIndex(m => wordsOf(m) === msg.text);
      if (row && at >= 0) {
        // The CLI confirmed it: from here on the message is part of the conversation.
        const {files, pasted} = waiting[at], said: RecordLine = {type: 'you', text: shownAs(waiting[at])};
        patch(id, {steering: waiting.filter((_, i) => i !== at), log: [...row.log, said].slice(-logLimit),
          ...(files?.length ? {lastFiles: {prompt: said, media: {files, pasted}}} : {})});
        o.feed.add(source, 'Đã đưa tin mới của bạn vào lượt đang chạy', 'info');
      }
    }
    if (msg.type === 'clear') {
      buf = '';
      if (liveText(id)) settling = window.setTimeout(wipe, 120);
    }
    if (msg.type === 'context' && typeof msg.used === 'number')
      patch(id, {context: {used: msg.used, limit: msg.limit, total: msg.total, input: msg.input, cached: msg.cached, output: msg.output}});
    if (msg.type === 'quota' && msg.quota?.length) {
      receivedQuota = true;
      if (a.kind === 'claude') keepQuota(keyOf(a), msg.quota);
      update({accounts: board.accounts.map(b => signature(b) === signature(a) ? {...b, quota: msg.quota} : b)});
    }
    if (msg.type === 'delta') {
      buf += msg.text || '';
      if (!frame)
        frame = requestAnimationFrame(() => {
          frame = 0;
          if (!done && buf) setLiveText(id, o.directives ? visibleText(buf) : buf);
        });
    }
    if (msg.type === 'step' || msg.type === 'status' || msg.type === 'plan' || msg.type === 'decision') patch(id, {step: msg.text, ...settled});
    if (msg.type === 'approval') {
      patch(id, {step: msg.options ? 'Chờ bạn trả lời' : 'Chờ bạn duyệt', ticket: msg.ticket, request: msg.text, tool: msg.tool,
        question: msg.options ? {options: msg.options, free: !!msg.free || !msg.options.length, secret: !!msg.secret} : undefined});
      notify((msg.options ? 'AI đang hỏi bạn' : 'Cần bạn duyệt') + ' · ' + (session(id)?.title || nameOf(a.kind)), msg.secret ? '' : clean(msg.text || ''));
    }
  };
  try {
    const request = async () => hub<{thread: string; text: string}>({
      ...await opening(s, a, access, briefing ? context : undefined, o.speed ?? speedOf(s, a)),
      action: 'run',
      ...(o.ephemeral ? {thread: undefined} : {}),
      ephemeral: !!o.ephemeral,
      // The person's own session stays open for the next message, as in a terminal. Handed-out work ends with its answer.
      keep: !o.ephemeral && !o.label,
      email: a.email,
      space: a.space,
      title: s.title,
      compact: !!o.compact,
      images: o.media?.images || [],
      pasted: o.media?.pasted || [],
      awake: policy.awake,
      text: words,
    }, onEvent);
    // Only a call the CLI never accepted is sent again. An accepted turn is
    // never submitted twice.
    const attempts = !s.thread && !o.media?.images.length && !o.media?.pasted.length ? policy.retries : 0;
    let result: {thread: string; text: string};
    calling.add(id);
    warmed.delete(id);
    for (let n = 0; ; n++) {
      try { result = await request(); break; }
      catch (e) {
        const row = session(id);
        const untouched = !opened && !buf && !!row?.running && !row.ticket && !row.thread && !halted(id);
        if (n >= attempts || !transientRead(e) || !untouched || live.get(id)?.hurry) throw e;
        const note = 'Kết nối lại · ' + (n + 1) + '/' + attempts;
        o.feed.add(source, note); patch(id, {step: note});
        await new Promise(resolve => window.setTimeout(resolve, 1500 * (n + 1)));
        if (halted(id) || !session(id)) throw Error('Đã dừng kết nối lại.');
        patch(id, {step: 'Đang kết nối…'});
      }
    }
    patch(id, o.ephemeral ? {updated: Date.now()} :
      {thread: result.thread || session(id)?.thread, briefed: a.kind === 'agy' || a.kind === 'codex' && !compacted ? key : undefined, updated: Date.now(), email: a.email, space: a.space}, true);
    return {ok: true, text: result.text};
  } catch (e) {
    return {ok: false, error: reason(e), partial: buf, stopped: halted(id), worked};
  } finally {
    done = true;
    calling.delete(id);
    cancelAnimationFrame(frame);
    window.clearTimeout(settling);
    // Added too late for the CLI to take in: these go out as the next message instead.
    const late = session(id)?.steering;
    if (late?.length) patch(id, {steering: undefined, queuedMessages: [...late, ...(session(id)?.queuedMessages || [])]});
    const current = board.accounts.find(x => signature(x) === signature(a));
    if (!receivedQuota && current && current.kind !== 'claude') void checkUsage(current);
    patch(id, settled);
  }
}

function transfer(id: string, next: Identity, why: string, o: Options) {
  const s = session(id)!;
  const from = aiName(s.key), to = labelOf(keyOf(next));
  const note = 'Chuyển từ ' + labelOf(s.key) + ' sang ' + to + ' · ' + why;
  patch(id, {key: keyOf(next), email: next.email, space: next.space}, true);
  say(id, [{type: 'note', text: note}]);
  o.feed.add(o.label ? to + ' · ' + o.label : '', note, 'info');
  o.parent?.add(o.label ? to + ' · ' + o.label : '', note, 'info');
  return {from, reason: why};
}
/** The conversation as a file the next AI can open. Without it the message still carries the recent turns. */
const keepWhole = (id: string, log: RecordLine[], partial: string) =>
  hub<string | null>({action: 'handoff', id, text: wholeConversation(log, partial).slice(-4_000_000)}).then(path => path || undefined, () => undefined);
/** An account as an AI is told of it: never an email. */
const aiName = (key: string) => nameOf(kindOfKey(key)) + (kindOfKey(key) === 'codex' ? ' ' + key.toUpperCase() : '');
const talk = (log: RecordLine[]) => log.filter(l => l.type === 'you' || l.type === 'reply');
/** How far a conversation had come, told by the last things said in it. */
const reach = (rows: RecordLine[]) => fingerprint(rows.slice(-3).map(l => l.type + l.text).join('\n'));
/** What was said in the session after a conversation was left, or nothing when the record no longer reaches back that far. */
function saidSince(s: Session, was: Origin, prior: RecordLine[]) {
  const rows = talk(s.log);
  for (let n = rows.length; n >= 0; n--) if (reach(rows.slice(0, n)) === was.mark) return rows.slice(n).filter(l => {
    const wish = l.type === 'you' ? moveRequest(l.text, board.accounts) : undefined;
    return prior.includes(l) && !(wish && !wish.more);
  });
}
/**
 * Goes on in the conversation this vendor already has of the session. Claude's logins share theirs;
 * a Codex one is copied from the account that has it, without what only that account can read.
 */
async function adopt(id: string, a: Identity, prior: RecordLine[]) {
  const s = session(id)!, was = a.kind === 'agy' ? undefined : s.origins?.[a.kind], since = was && saidSince(s, was, prior);
  if (!was || !since || a.kind === 'claude' && was.folder !== s.folder) return;
  let {thread} = was, whole = true;
  if (a.kind === 'codex' && was.key !== s.key) {
    try { ({thread, whole} = await hub<{thread: string; whole: boolean}>({action: 'carry', id, kind: 'codex', from: was.key, slot: a.slot, thread})); }
    catch { return; }
    if (!thread) return;
  }
  if (!session(id)) return;
  patch(id, {thread}, true);
  return {whole, since};
}
/** How long an AI may take to write its hand-over before the work goes on without it. */
export const handOverLimit = {ms: 90_000};
/** Nothing more happened than what is retold anyway. */
const allTold = (prior: RecordLine[]) => talk(prior).length <= 8 && prior.every(l => l.text.length <= 2400 && !progressOf(l)?.snapshot().rows.some(row => row.tool));
/** Has the AI that did the work write down what the next one must know. It has read everything; the record here only has the words. */
async function handOver(id: string, prior: RecordLine[], o: Options, tried: Set<string>) {
  const s = session(id)!;
  const was = Object.values(s.origins || {}).find(w => w && saidSince(s, w, prior)?.every(l => l.type === 'you'));
  const a = was && board.accounts.find(x => keyOf(x) === was.key);
  // An account this turn already had to leave is not asked: its quota may still read as if there were some left.
  if (!was || !a || tried.has(signature(a)) || !available(a) || leaving(a) || allTold(prior) || reserveTurn(a)) return;
  const name = labelOf(was.key), end = () => void hub({action: 'stop', id}).catch(() => { /* it has ended */ });
  patch(id, {step: name + ' đang viết bàn giao…'});
  o.feed.status(name + ' đang viết bàn giao');
  const late = window.setTimeout(end, handOverLimit.ms);
  try {
    const there = {...s, key: was.key, thread: was.thread, folder: was.folder, model: was.model, speed: undefined};
    const effort = modelChoices(there, a).efforts.includes('medium') ? 'medium' : was.effort;
    const {text} = await hub<{text: string}>({...await opening({...there, effort}, a, 'read'), action: 'run', keep: false, email: a.email, space: a.space, title: s.title,
      images: [], pasted: [], awake: activeControls().awake, text: handOverRequest}, msg => { if (msg.type === 'approval') end(); });
    const note = clean(visibleText(text)).trim().slice(0, 24_000);
    if (note) o.feed.event(name, {type: 'commentary', text: note});
    return note;
  } catch { return; }
  finally { window.clearTimeout(late); if (session(id)?.running) patch(id, {step: 'Đang kết nối…'}); }
}
/**
 * One message to the AI, on the session's account. When the user has let work
 * move, an account that is running out hands the conversation to the next one
 * and it carries on, so a long run does not stop while nobody is watching.
 */
async function turn(id: string, text: string, o: Options): Promise<Outcome> {
  const tried = new Set<string>();
  let moved = o.moved, partial = '';
  // The last call was cut off after its message went out, or could not open the conversation it was given.
  let cut = false, refused = false;
  for (;;) {
    const s = session(id);
    if (!s) return {ok: false, error: 'Phiên đã đóng.', partial, stopped: true};
    const a = accountOf(s);
    const others = () => a ? successor(a, board.accounts, tried, busyKeys(id))
      : pool(board.accounts).find(x => x.kind !== 'agy' && !tried.has(signature(x)));
    // Work only moves when the user let it: a tick on the session, or asking for it in words.
    const moving = allowsSwitch(s);
    const trouble = !a || !available(a) ? 'tài khoản chưa sẵn sàng' : moving ? leaving(a) : '';
    if (trouble) {
      const next = moving ? others() : undefined;
      if (next) { moved = transfer(id, next, trouble, o); continue; }
      if (!a || !available(a))
        return {ok: false, error: kindOfKey(s.key) === 'claude'
          ? 'Tài khoản Claude của phiên này chưa đăng nhập được. Hãy mở trang tài khoản Claude để đăng nhập lại hoặc chọn tài khoản khác cho phiên.'
          : 'Tài khoản ' + s.key.toUpperCase() + ' chưa sẵn sàng. Hãy đăng nhập lại hoặc chọn tài khoản khác.', partial, stopped: false};
    }
    tried.add(signature(a!));
    const at = o.anchor ? s.log.indexOf(o.anchor) : -1;
    const prior = at >= 0 ? s.log.slice(0, at) : s.log;
    const carry = !s.thread && !o.ephemeral && (moved ? true : !o.fresh && prior.some(l => l.type === 'reply'));
    const own = carry && !refused ? await adopt(id, a!, prior) : undefined;
    let message = text;
    if (own?.whole && !own.since.length) message = cut ? goOnAfter(moved?.reason || 'mất kết nối', text) : text;
    else if (carry) {
      const note = moved?.noted ? undefined : await handOver(id, prior, o, tried), log = own?.whole ? own.since : prior;
      if (halted(id)) return {ok: false, error: 'Đã dừng.', partial, stopped: true};
      message = handoffText({from: moved?.from || 'phiên trước', reason: moved?.reason || 'đổi tài khoản hoặc thư mục', has: own && (own.whole ? 'before' : 'part'), note,
        goal: s.goal, log, partial, text, file: await keepWhole(id, prior, partial), files: editedFiles(s.log), plan: lastPlan(s.log)});
    }
    if (halted(id) || !session(id)) return {ok: false, error: 'Đã dừng.', partial, stopped: true};
    const out = await call(id, a!, message, o);
    if (out.ok || out.stopped) return out;
    if (own && !out.worked && !quotaError(out.error)) {
      // This account does not open the conversation after all: it is told everything instead.
      refused = true;
      patch(id, {thread: undefined});
      continue;
    }
    cut = true;
    partial = out.partial || partial;
    if (quotaError(out.error)) {
      const now = board.accounts.find(x => signature(x) === signature(a!));
      if (now?.kind === 'codex') await checkUsage(now);
      // Asked again: the user may have turned the switch on while the turn was running.
      const may = allowsSwitch(session(id));
      const next = may ? others() : undefined;
      if (next && !halted(id) && session(id)) { moved = transfer(id, next, 'hết hạn mức', o); continue; }
      // Nobody is left, or the work may not move. Say when it can be picked up again.
      return {...out, partial, quotaBack: nextReset(may ? board.accounts : board.accounts.filter(x => keyOf(x) === keyOf(a!)))};
    }
    return {...out, partial};
  }
}

export type RunOptions = {
  /** Send this instead of the draft. */
  text?: string;
  /** The files that go with `text`. */
  with?: DraftFiles;
  card?: Card;
  alarm?: Reminder;
  /** Run the CLI's /compact on this session's conversation. */
  compact?: boolean;
  /** Another AI looks over the last answer first, and this session's AI reads what it found. */
  review?: {by: Identity; task: string};
  /** What was said before has been asked for, whether or not it came. */
  loaded?: boolean;
};
/**
 * A user message and everything that follows from it: the AI's answer, any
 * work the AI asks the Workspace to hand out, and the AI's use of the results.
 */
export async function run(id: string, opts: RunOptions = {}): Promise<string | undefined> {
  const s = session(id);
  if (!s || busy(s) || live.has(id)) return;
  const typed = opts.text === undefined;
  const {files = [], pasted} = typed ? s : opts.with || {};
  const body = (opts.text ?? s.draft).trim() || (files.length ? onlyFiles : '');
  if (!body) return;
  let media: Media | undefined;
  try { media = mediaForTurn({files, pasted}); } catch (e) { tell(reason(e)); return; }
  const wish = opts.card || opts.alarm || opts.review || opts.compact ? undefined : moveRequest(body, board.accounts);
  if (wish && !opts.loaded && s.thread && !s.log.length) { await loadHistory(id); return run(id, {...opts, loaded: true}); }
  if (wish) {
    const to = destination(s, wish);
    if (!to) return;
    const same = sameGoal(to, goalOf(s));
    if (!same) patch(id, {moving: {...to, words: body}});
    if (!wish.more) {
      // Nothing to work on yet, so no turn is spent. The next message carries the conversation over.
      const text = same ? '' : arrive(id).text;
      patch(id, {...(typed ? emptyBox : {}), updated: Date.now(), log: [...s.log, {type: 'you' as const, text: shownAs({text: body, files})},
        {type: 'note' as const, text: same ? 'Phiên đang chạy bằng ' + goalLabel(to) + ' rồi.' : text + '. Nhắn tiếp là làm tiếp từ chỗ đang dở.'}].slice(-logLimit)}, true);
      return;
    }
  }
  const prompt: RecordLine = {type: 'you', text: shownAs({text: body, files})};
  const state: Live = {stopped: false, interrupt: false, feed: startProgress(prompt), goal: body, moves: true, hurry: wish?.now};
  live.set(id, state);
  patch(id, {
    running: true,
    title: s.title || titleFrom(body),
    goal: s.goal || body.slice(0, 300),
    updated: Date.now(),
    accepted: false,
    log: [...s.log, prompt].slice(-logLimit),
    ...(typed ? emptyBox : {}),
    ...(files.length ? {lastFiles: {prompt, media: {files, pasted}}} : {}),
    step: 'Đang kết nối…',
    dispatchError: undefined,
    distribution: undefined,
    quotaBack: undefined,
    // The user's own message runs with the session's access, not with what an earlier task was given.
    assigned: undefined,
  });
  // A card carries earlier AI results along with the goal, so only the person's own parts are read.
  heed(id, opts.card ? [opts.card.goal, opts.card.feedback].filter(Boolean).join('\n') : opts.alarm ? opts.alarm.text : typed ? body : '');
  state.feed.status('Đang kết nối');
  const directs = () => kindOfKey(session(id)?.key || '') !== 'agy';
  let final: string | undefined, replied = false;
  let anchor = prompt, message = wordsOf({text: body, files});
  if (session(id)?.moving) message = goOn(message, session(id)!.moving!.key === s.key);
  let moved: Options['moved'];
  try {
    if (opts.review) {
      const plan: Assignment[] = [{task: {title: 'Kiểm lại', task: opts.review.task, access: 'read'}, account: opts.review.by}];
      const row = handOut(id, state, ['Nhờ kiểm lại, chỉ đọc: ' + describeTasks(plan)]);
      const {reports, notes} = await delegate(id, plan, state);
      if (state.stopped) return;
      if (!reports.some(r => r.ok)) throw Error('Chưa kiểm lại được. ' + (reports[0]?.text || ''));
      message = resultsMessage({reports, notes: [reviewNote, ...notes]});
      row.detail = message; anchor = row;
    }
    for (let round = 0; !state.stopped; round++) {
      if (session(id)?.moving && !opts.compact) {
        const done = arrive(id);
        moved = done.moved;
        say(id, [{type: 'note', text: done.text}]);
      }
      // Compacting belongs to this conversation, so it never moves to another account.
      const owner = opts.compact ? accountOf(session(id)) : undefined;
      const out = owner ? await call(id, owner, message, {feed: state.feed, anchor, compact: true}) : await turn(id, message, {
        feed: state.feed, anchor, media, moved,
        ephemeral: !!opts.alarm?.resume, directives: directs(), speed: opts.alarm ? 'default' : undefined,
      });
      moved = undefined;
      /** The work goes on with the AI the session is waiting for. */
      const toNewAI = () => {
        const to = session(id)?.moving;
        if (!to || state.stopped) return false;
        const done = arrive(id);
        moved = done.moved;
        anchor = handOut(id, state, [done.text]);
        message = goOn(wordsOf({text: to.words, files: to.files}), !done.moved);
        media = to.files?.length ? mediaForTurn(to) : undefined;
        return true;
      };
      if (!out.ok) {
        const shown = out.partial ? visibleText(out.partial) : '';
        const now = session(id);
        if (now?.moving && !state.stopped && !opts.compact) {
          // Whatever ended the call, the new AI takes over with what there is.
          say(id, [...(shown ? [{type: 'reply' as const, text: shown}] : []), ...(state.hurry ? [] : [{type: 'error' as const, text: out.error}])]);
          if (toNewAI()) continue;
        }
        say(id, [...(shown ? [{type: 'reply' as const, text: shown}] : []), {type: 'error', text: out.error}], {
          step: 'Đã dừng', updated: Date.now(), quotaBack: out.quotaBack,
          // Nothing was produced, so the user gets their words back to edit.
          ...(typed && round === 0 && !shown && !now?.draft ? {draft: s.draft, files, pasted} : {}),
        }, true);
        break;
      }
      if (opts.compact) {
        say(id, [{type: 'note', text: out.text.trim()}], {step: 'Đã nén hội thoại', updated: Date.now()}, true);
        replied = true; break;
      }
      const parsed: Parsed = directs() ? parseDirectives(out.text) : {text: out.text, directives: [], errors: []};
      for (const d of parsed.directives) if (d.kind === 'title') patch(id, {title: d.title}, true);
      const wanted = parsed.directives.flatMap(d => d.kind === 'switch' ? [d.to] : []).pop();
      const offer = wanted ? switchFor(id, wanted, ownWords(id, prompt, opts, body), parsed) : undefined;
      const pending = parsed.errors.length > 0 || parsed.directives.some(d => !silent(d));
      // Only the answer that ends the turn can leave the person with something to decide.
      const next = pending || session(id)?.moving ? undefined : offer || parsed.directives.flatMap(d => d.kind === 'next' ? [d.next] : []).pop();
      const shown = parsed.text || (pending || wanted && !next ? '' : next ? [next.summary, next.ask].filter(Boolean).join('\n\n') : out.text.trim());
      if (shown) {
        say(id, [{type: 'reply', text: shown, ...(pending ? {detail: out.text} : {}), ...(next ? {next} : {})}], {step: 'Đã trả lời', updated: Date.now()}, true);
        final = shown;
      }
      if (!pending) {
        if (toNewAI()) continue;
        replied = true; break;
      }
      // Only when the user set a number in Điều phối. By default the AI hands out work as often as it sees fit.
      const limit = activeControls().rounds;
      if (limit && round + 1 >= limit) {
        say(id, [{type: 'note', text: 'Đã qua ' + limit + ' vòng giao việc cho một tin nhắn, đúng mức bạn đặt trong Điều phối. Nhắn “tiếp tục” nếu muốn AI làm tiếp.'}]);
        replied = true; break;
      }
      if (state.stopped) break;
      const handed = await execute(id, parsed, state, opts.card);
      anchor = handed.row; message = handed.message; media = handed.media;
    }
  } catch (e) {
    say(id, [{type: 'error', text: reason(e)}], {step: 'Đã dừng'}, true);
  } finally {
    state.feed.finish(replied ? 'finished' : 'stopped');
    live.delete(id);
    setLiveText(id, '');
    const now = session(id);
    // Stopped before the move, or a turn that could not make it: the next message goes to the new AI.
    if (now?.moving) { const {text} = arrive(id); patch(id, {log: [...session(id)!.log, {type: 'note' as const, text: text + '. Nhắn tiếp là làm tiếp từ chỗ đang dở.'}].slice(-logLimit)}); }
    const waiting = now?.queuedMessages || [];
    // Stopping by hand must never start the next message on its own.
    const back = state.stopped && !state.interrupt && waiting.length ? together(waiting, {text: now!.draft, files: now!.files, pasted: now!.pasted}) : undefined;
    patch(id, {
      running: false, job: undefined, ...settled,
      ...(replied ? {} : {step: 'Đã dừng'}),
      ...(!state.stopped && !now?.branch && !looking(id) ? {unread: true} : {}),
      ...(back ? {draft: back.all.text, files: back.all.files || [], pasted: back.all.pasted, queuedMessages: waiting.slice(back.taken)} : {}),
    }, true);
    // One by one, a message that failed holds the ones behind it until the person says so.
    if (!back && waiting.length && (replied || !now?.sendEach)) window.setTimeout(() => void drainMessages(id), 0);
    // Work handed out by another session reports to that session, not to the person.
    else if (!now?.branch && !state.stopped) notify((replied ? 'Đã xong · ' : 'Đã dừng · ') + (now?.title || 'Agent Hub'), final || now?.log[now.log.length - 1]?.text || '');
  }
  return replied ? final : undefined;
}

/** What the person said in this run, never what a file or another AI said. */
function ownWords(id: string, prompt: RecordLine, opts: RunOptions, body: string) {
  const log = session(id)?.log || [], first = opts.review ? '' : opts.card ? [opts.card.goal, opts.card.feedback].filter(Boolean).join('\n') : body;
  return [first, ...log.slice(log.indexOf(prompt) + 1).filter(l => l.type === 'you').map(l => l.text)].join('\n');
}
/** An AI asks for the session to move. It moves when the person asked for that; otherwise the person is asked first. */
function switchFor(id: string, wanted: string, said: string, parsed: Parsed): Next | undefined {
  const s = session(id)!, wish = moveRequest('chuyển sang ' + wanted, board.accounts);
  if (!wish) { parsed.errors.push('Chưa rõ “' + wanted + '” là AI nào. Ví dụ: {"switch":"Claude Opus 5.6 mức cao"}.'); return; }
  const to = resolveMove(wish, goalOf(s), board.accounts, busyKeys(id));
  if ('error' in to) { parsed.errors.push(to.error); return; }
  if (sameGoal(to, goalOf(s))) return;
  if (moveSaid(said, wish)) { patch(id, {moving: {...to, words: ''}}); return; }
  return {ask: 'Chuyển phiên sang ' + goalLabel(to) + '?', actions: ['Chuyển sang ' + wanted + ' và làm tiếp']};
}

/** Has another AI, of another vendor when there is one, check the last answer without changing anything. */
export async function review(id: string) {
  const s = session(id), a = accountOf(s);
  if (!s || !a || busy(s) || live.has(id)) return;
  const at = s.log.map(row => row.type).lastIndexOf('reply');
  if (at < 0) return tell('Chưa có câu trả lời nào để kiểm lại.');
  const asked = s.log.slice(0, at).reverse().find(row => row.type === 'you')?.text || s.goal || '';
  const by = reviewer(a, board.accounts, busyKeys(id));
  await run(id, {text: 'Nhờ AI khác kiểm lại câu trả lời vừa rồi.', review: {by, task: reviewTask(asked, s.log[at].text)}});
}
/** Who `review` would ask, to say so on the button. */
export function reviewerOf(s: Session) {
  const a = accountOf(s), by = a && reviewer(a, board.accounts, busyKeys(s.id));
  return by ? called(by) : '';
}

/** A row in the conversation for what the Workspace is doing, with its own progress feed. */
function handOut(id: string, state: Live, parts: string[]) {
  const row: RecordLine = {type: 'note', text: parts.join(' · ')};
  state.feed.finish('finished');
  state.feed = startProgress(row);
  say(id, [row], {step: 'Workspace đang thực hiện'});
  return row;
}
type FolderInfo = {exists: boolean; root: string};
async function execute(id: string, parsed: Parsed, state: Live, card?: Card) {
  const tasks = parsed.directives.flatMap(d => d.kind === 'delegate' ? d.tasks : []);
  const own = accountOf(session(id)), moving = allowsSwitch(session(id));
  const plan = tasks.length ? pickAccounts(tasks, moving || own ? board.accounts : [], own, busyKeys(id), moving ? undefined : own) : [];
  const parts = parsed.directives.flatMap(d => d.kind === 'open' ? ['Mở ' + short(d.folder)] : d.kind === 'find' ? ['Tìm “' + d.query + '”'] : []);
  if (plan.length) parts.push('Giao ' + plan.length + ' phần việc: ' + describeTasks(plan));
  const row = handOut(id, state, parts.length ? parts : ['Báo lại cho AI lệnh chưa đọc được']);
  const notes: string[] = [];
  let reports: Report[] = [];
  for (const d of parsed.directives) {
    if (state.stopped) break;
    if (d.kind === 'open') notes.push(await openFolder(id, d.folder, state));
    if (d.kind === 'find') notes.push(await findRepos(d.query, state));
  }
  if (plan.length && !state.stopped) {
    const done = await delegate(id, plan, state, card);
    reports = done.reports; notes.push(...done.notes);
  }
  // What the user typed while the work was out reaches the AI together with the
  // results, as a message typed in a terminal would.
  const typed = session(id);
  const waiting = !state.stopped && typed && !typed.sendMode ? typed.queuedMessages || [] : [];
  const {all: more, taken} = together(waiting), added = waiting.slice(0, taken);
  const shown = allowsSwitch(session(id)) ? board.accounts : board.accounts.filter(a => keyOf(a) === session(id)?.key);
  const message = resultsMessage({reports, notes, errors: parsed.errors, status: accountStatus(shown, busyKeys(id)), added: added.map(wordsOf)});
  // Changed in place so the progress feed stays attached to this row.
  row.detail = message;
  const now = session(id);
  if (now) patch(id, {log: [...now.log, ...added.map(m => ({type: 'you' as const, text: shownAs(m)}))].slice(-logLimit), ...(taken ? {queuedMessages: (now.queuedMessages || []).slice(taken)} : {})});
  return {row, message, media: more.files?.length ? mediaForTurn(more) : undefined};
}
async function openFolder(id: string, path: string, state: Live) {
  try {
    const info = await hub<FolderInfo>({action: 'checkFolder', folder: path});
    if (!info.exists) return 'Không mở được ' + path + ': thư mục không tồn tại.';
    const repo = await hub<Repo | null>({action: 'project', folder: info.root}).catch(() => null);
    patch(id, {folder: info.root, repo: repo || undefined}, true);
    update({focusProject: info.root});
    state.feed.add('Workspace', 'Đã chuyển sang ' + info.root, 'done');
    return 'Đã chuyển phiên sang ' + info.root + (repo ? ' · Git ' + (repo.branch || 'detached') + ' @ ' + repo.head.slice(0, 10) +
      (repo.dirty ? ' · có thay đổi chưa commit' : '') : ' · không phải repo Git') + '. Lượt này và các lượt sau chạy tại đó.';
  } catch (e) { return 'Không mở được ' + path + ': ' + reason(e); }
}
async function findRepos(query: string, state: Live) {
  try {
    const found = await hub<{name: string; root: string}[]>({action: 'findRepos', query});
    const word = query.toLowerCase();
    const known = knownProjects().filter(p => short(p).toLowerCase().includes(word) && !found.some(f => projectKey(f.root) === projectKey(p)))
      .map(p => ({name: short(p), root: p}));
    const rows = [...known, ...found].slice(0, 20);
    state.feed.add('Workspace', rows.length ? 'Tìm thấy ' + rows.length + ' thư mục cho “' + query + '”' : 'Không thấy “' + query + '”', rows.length ? 'done' : 'info');
    return rows.length
      ? 'Kết quả tìm “' + query + '” trên máy:\n' + rows.map(r => '- ' + r.name + ' · ' + r.root).join('\n') +
        '\nDùng {"open":"<đường dẫn>"} để chuyển sang thư mục phù hợp. Nếu chưa rõ là thư mục nào, hãy hỏi lại người dùng.'
      : 'Không thấy repo Git nào có tên chứa “' + query + '” ở các thư mục thường dùng. Bạn có thể tự tìm bằng công cụ của mình hoặc hỏi người dùng đường dẫn.';
  } catch (e) { return 'Chưa tìm được “' + query + '”: ' + reason(e); }
}

type Done = Report & {key: string};
async function capacityNow(){
  try{
    const n=await hub<number>({action:'capacity'});
    if(Number.isInteger(n)&&n>=1&&n<=8&&n!==board.parallel)update({parallel:n});
  }catch{ /* Use the most recent measured capacity. */ }
  return workerLimit(board.parallel,activeControls());
}
// One shared budget for sessions the AI opens, across every project. First in, first out.
let inFlight=0;
const waiting:Array<()=>void>=[];
function drain(){
  while(waiting.length&&inFlight<workerLimit(board.parallel,activeControls())){
    inFlight++;waiting.shift()!();
  }
}
async function gated<T>(work:()=>Promise<T>){
  await new Promise<void>(ok=>{waiting.push(ok);drain()});
  try{return await work()}
  finally{inFlight--;drain()}
}
const usable = (a: Identity, model?: string, effort?: string) => {
  if (!model) return {model: '', effort: ''};
  if (a.kind === 'codex') {
    const found = a.models?.find(m => m.id === model);
    return found ? {model, effort: effort && found.efforts.includes(effort) ? effort : ''} : {model: '', effort: ''};
  }
  return /^[\w.\-[\]]{1,80}$/.test(model) ? {model, effort: effort || ''} : {model: '', effort: ''};
};
/** Open the sessions the AI asked for, run them side by side, and collect what they report. */
async function delegate(id: string, plan: Assignment[], state: Live, card?: Card): Promise<{reports: Done[]; notes: string[]}> {
  const lead = session(id);
  if (!lead) return {reports: [], notes: []};
  const group = crypto.randomUUID();
  const ceiling = effectiveAccess(lead.access, activeControls());
  const branch: Branch = {owner: id, batch: group, name: lead.title || titleFrom(state.goal)};
  const reports: (Done | undefined)[] = plan.map(() => undefined);
  const refuse = (i: number, text: string) => { reports[i] = {title: plan[i].task.title, key: '', who: 'Workspace', ok: false, text}; };
  // A follow-up for the same sub-session goes back to it, with its memory intact.
  const again = plan.map(p => p.account && board.sessions.find(r => r.branch?.owner === id && !busy(r) &&
    r.title === p.task.title && r.key === keyOf(p.account!)));
  const wanted = plan.filter((p, i) => p.account && !again[i]).length;
  if (board.sessions.length + wanted > maxSessions) await makeRoom(board.sessions.length + wanted - maxSessions, id);
  let free = maxSessions - board.sessions.length;
  const rows: (string | undefined)[] = [];
  const added: Session[] = [];
  await capacityNow();
  for (const [i, p] of plan.entries()) {
    if (!p.account) { refuse(i, p.note || 'Không có tài khoản nào sẵn sàng.'); continue; }
    let path = lead.folder, repo = lead.repo;
    if (p.task.folder && projectKey(p.task.folder) !== projectKey(lead.folder)) {
      try {
        const info = await hub<FolderInfo>({action: 'checkFolder', folder: p.task.folder});
        if (!info.exists) throw Error('thư mục không tồn tại');
        path = info.root; repo = undefined;
      } catch (e) { refuse(i, 'Không dùng được thư mục ' + p.task.folder + ': ' + reason(e)); continue; }
    }
    const access = capAccess(p.task.access, ceiling);
    const choice = usable(p.account, p.task.model, p.task.effort);
    const job: TeamJob = {id: group, owner: id, role: 'worker'};
    const shared = {job, branch, access: lead.access, autoSwitch: lead.autoSwitch, assigned: access, goal: p.task.task.slice(0, 300), step: 'Đang xếp hàng', accepted: false,
      ...(choice.model ? {model: choice.model, effort: choice.effort, routedModel: choice.model, routedEffort: choice.effort || undefined} : {})};
    const old = again[i];
    if (old) { patch(old.id, shared); rows[i] = old.id; continue; }
    if (free <= 0) { refuse(i, 'Hết chỗ: Workspace mở tối đa ' + maxSessions + ' phiên cùng lúc. Hãy giao lại phần này sau khi các phiên khác xong.'); continue; }
    free--;
    const row: Session = {...fresh(keyOf(p.account), path), ...shared, title: p.task.title, email: p.account.email, space: p.account.space,
      repo, network: lead.network, auto: lead.auto};
    added.push(row); rows[i] = row.id;
  }
  const count = rows.filter(Boolean).length;
  groups.set(group, id); state.group = group;
  update({sessions: [...board.sessions.map(r => r.id === id
    ? {...r, job: {id: group, owner: id, role: 'lead' as const}, step: 'Đang chờ ' + count + ' phiên', distribution: describeTasks(plan)} : r), ...added]}, true);
  for (const path of new Set(added.map(r => r.folder))) if (path && path !== lead.folder) void inspect(path);
  try {
    await Promise.all(plan.map(async (p, i) => {
      const row = rows[i];
      if (row) reports[i] = await gated(() => work(row, p, id, state, !!again[i]));
    }));
  } finally {
    groups.delete(group); state.group = undefined;
    update({sessions: board.sessions.map(r => r.job?.id !== group ? r : r.id === id
      ? {...r, job: undefined, step: 'Đang đọc kết quả'} : {...r, job: undefined, running: false})}, true);
  }
  const done = reports.map((r, i) => r || {title: plan[i].task.title, key: '', who: 'Workspace', ok: false, text: 'Chưa chạy.'});
  if (card) editCard(card.id, {reports: done.map(r => ({name: clean(r.title), key: r.key, text: clean(r.text).slice(0, 12000)}))});
  return {reports: done, notes: plan.flatMap(p => p.account && p.note ? [p.note] : [])};
}
/** Sessions whose AI is answering a sub-session. One question at a time: they share its conversation. */
const asking = new Map<string, Promise<unknown>>();
/**
 * Puts a sub-session's question to the AI that gave it the work. Nothing comes back when that AI
 * leaves it to the person. Permissions never come this way: those always wait for the person.
 */
async function askLead(leadId: string, who: string, title: string, question: string, state: Live): Promise<string | undefined> {
  const before = asking.get(leadId);
  const mine = (async () => {
    await before?.catch(() => { /* the earlier question has its own ending */ });
    if (state.stopped || !session(leadId)) return;
    const row: RecordLine = {type: 'note', text: 'Phiên con “' + title + '” hỏi: ' + question};
    say(leadId, [row], {step: 'Đang trả lời phiên con'});
    const out = await turn(leadId, questionMessage(who, title, question), {feed: state.feed, anchor: row, directives: true});
    const said = out.ok ? parseDirectives(out.text) : undefined;
    const reply = said && !said.directives.some(d => d.kind === 'user') ? said.text : '';
    say(leadId, [{type: 'note', text: reply ? 'Đã trả lời phiên con: ' + reply : 'Câu này cần bạn quyết: ' + question}], {step: 'Đang chờ phiên con'});
    return reply || undefined;
  })();
  asking.set(leadId, mine);
  try { return await mine; } finally { if (asking.get(leadId) === mine) asking.delete(leadId); }
}
/** How many times one piece of work may ask before it has to wait for the person. */
const maxQuestions = 3;
async function work(rowId: string, p: Assignment, leadId: string, state: Live, reused: boolean): Promise<Done> {
  const row = session(rowId), lead = session(leadId);
  const none = (text: string): Done => ({title: p.task.title, key: row?.key || '', who: row?.key ? labelOf(row.key) : 'WORKSPACE', ok: false, text});
  if (!row || !lead) return none('Phiên đã đóng trước khi chạy.');
  if (state.stopped) { patch(rowId, {job: undefined, step: 'Đã dừng'}); return none('Đã dừng trước khi bắt đầu.'); }
  const prompt: RecordLine = {type: 'you', text: p.task.title, detail: p.task.task};
  const feed = startProgress(prompt);
  const mine: Live = {stopped: false, interrupt: false, feed, goal: p.task.task};
  live.set(rowId, mine);
  patch(rowId, {running: true, log: [...row.log, prompt].slice(-logLimit), step: 'Đang kết nối…', updated: Date.now()});
  const label = () => labelOf(session(rowId)?.key || row.key) + ' · ' + p.task.title;
  feed.add('', 'Bắt đầu'); state.feed.add(label(), 'Bắt đầu');
  const started = Date.now();
  const leadName = lead.title || labelOf(lead.key);
  const how: Options = {
    feed, parent: state.feed, label: p.task.title, anchor: prompt, fresh: !reused, access: row.assigned, directives: true,
    brief: (a, s, access) => workerBrief({account: a, folder: s.folder, repo: s.repo, access, lead: leadName, goal: state.goal, notes: projectNotes(s.folder)}),
  };
  let out = await turn(rowId, workOrder(p.task), how), question = '';
  for (let asked = 0; out.ok; asked++) {
    const said = parseDirectives(out.text);
    question = said.directives.flatMap(d => d.kind === 'ask' ? [d.question] : [])[0] || '';
    if (!question) break;
    out = {ok: true, text: said.text};
    say(rowId, [{type: 'reply', text: [said.text, 'Hỏi phiên chính: ' + question].filter(Boolean).join('\n\n')}], {step: 'Đang hỏi phiên chính'});
    const reply = asked < maxQuestions && !mine.stopped ? await askLead(leadId, labelOf(session(rowId)?.key || row.key), p.task.title, question, state) : undefined;
    if (!reply || mine.stopped) break;
    question = '';
    const line: RecordLine = {type: 'note', text: 'Phiên chính trả lời: ' + reply};
    say(rowId, [line], {step: 'Đang làm tiếp'});
    out = await turn(rowId, answerMessage(reply), {...how, anchor: line});
  }
  const now = session(rowId);
  const key = now?.key || row.key;
  if (out.ok && question) patch(rowId, {step: 'Chờ bạn quyết'});
  else if (out.ok) say(rowId, [{type: 'reply', text: out.text}], {step: 'Đã trả lời'});
  else say(rowId, [...(out.partial ? [{type: 'reply' as const, text: out.partial}] : []), {type: 'error', text: out.error}], {step: 'Đã dừng'});
  feed.finish(out.ok ? 'finished' : 'stopped');
  state.feed.add(label(), question ? 'Cần bạn quyết' : out.ok ? 'Đã xong' : 'Chưa xong', question ? 'info' : out.ok ? 'done' : 'error');
  live.delete(rowId);
  patch(rowId, {running: false, job: undefined, updated: Date.now()}, true);
  const account = accountOf({key});
  persist({measures: [...ops().measures || [], {who: account && emailOf(account) || key, slot: key, model: now?.model || 'Mặc định',
    kind: nameOf(kindOfKey(key)), ms: Date.now() - started, tokens: now?.context?.total, ok: out.ok, at: Date.now()}].slice(-480)});
  if (now?.queuedMessages?.length) window.setTimeout(() => void drainMessages(rowId), 0);
  return {
    title: p.task.title, key, who: labelOf(key) + ' · ' + nameOf(kindOfKey(key)), ok: out.ok && !question, note: p.note, question: question || undefined,
    text: out.ok ? out.text : [out.partial && 'Phần đã làm trước khi dừng:\n' + out.partial, 'Lỗi: ' + out.error].filter(Boolean).join('\n\n'),
  };
}
export function cancelTeam(id:string) {
  const lead=session(groups.get(id)||'');
  if(lead)void stop(lead);
}
export type Resources={parallel:number;cpu:number|null;available:number;total:number};
export async function sampleResources(){
  const stats=await hub<Resources>({action:'resources'});
  if(Number.isInteger(stats.parallel)&&stats.parallel>0&&stats.parallel<=8&&board.parallel!==stats.parallel){
    update({parallel:stats.parallel});drain();
  }
  return stats;
}

// ---------------------------------------------------------------------------
// Schedules
let alarmTimer:number|undefined;
let firing=false;
const retryAlarm=new WeakMap<Reminder,number>();
// Keep the exact reservation valid until its receipt is applied. A pause
// changes the next occurrence, never the identity of an in-flight request.
const pauseAfterRun=new WeakSet<Reminder>();
function pauseReminder(x:Reminder){
  if(x.claimed){pauseAfterRun.add(x);return x}
  return x.active?{...x,active:false}:x;
}
export const stoppingReminder=(x:Reminder)=>pauseAfterRun.has(x);
const wakeTime=(x:Reminder)=>Math.max(x.due,retryAlarm.get(x)??0);
function schedule(){
  window.clearTimeout(alarmTimer);
  if(firing||!ops().ready||ops().error)return;
  const times=ops().alarms?.filter(x=>x.active).map(wakeTime)||[];
  if(times.length)alarmTimer=window.setTimeout(()=>void fire(),Math.min(60_000,Math.max(500,Math.min(...times)-Date.now())));
}
export function changeReminder(id:string,active?:boolean){
  const alarms=ops().alarms||[];
  if(active&&alarms.some(x=>x.id===id&&x.claimed))return;
  persist({alarms:active===undefined?alarms.filter(x=>x.id!==id):alarms.map(x=>x.id!==id?x:active?{...x,active:true,reason:undefined}:pauseReminder(x))});
  schedule();
}
export function addReminder(s:Session,a:Identity,due:number,interval:number,visible:boolean,resume=false){
  if(!s.draft.trim()||s.files?.length||busy(s)||!available(a)||!Number.isSafeInteger(due)||due<=Date.now()||
     a.kind==='agy'||(interval!==0&&!periods.includes(interval))||resume&&(!interval||a.kind!=='codex'))return false;
  if(!persist({alarms:[...ops().alarms||[],{id:crypto.randomUUID(),session:s.id,identity:signature(a),folder:s.folder,due,interval,visible,text:s.draft,model:s.model,effort:s.effort,active:true,resume}]}))return false;
  patch(s.id,{draft:'',email:a.email,space:a.space},true);schedule();return true
}
/** Every account is out of quota: send the rest of the work once the first one is back. Started by the user, never by the app. */
export function resumeWhenBack(id:string){
  const s=session(id),a=accountOf(s),back=s?.quotaBack;
  if(!s||!a||!back||busy(s)||back.at<=Date.now()||a.kind==='agy')return false;
  const text=s.draft.trim()||'Tiếp tục phần việc đang dở.';
  // A minute of slack: the provider's window opens a little after the time it reports.
  const alarm:Reminder={id:crypto.randomUUID(),session:s.id,identity:signature(a),folder:s.folder,due:back.at+60_000,interval:0,visible:false,
    text,model:s.model,effort:s.effort,active:true,resume:false};
  if(!persist({alarms:[...ops().alarms||[],alarm]}))return false;
  patch(id,{draft:'',quotaBack:undefined},true);schedule();
  tell('Đã hẹn làm tiếp lúc '+new Date(alarm.due).toLocaleTimeString('vi-VN',{hour:'2-digit',minute:'2-digit'})+'. Xem hoặc hủy trong nút hẹn giờ của phiên.');
  return true;
}
async function fire(){
  if(firing||!ops().ready||ops().error)return;
  const alarm=ops().alarms?.find(x=>x.active&&wakeTime(x)<=Date.now());
  if(!alarm)return schedule();
  firing=true;
  const replace=(old:Reminder,change:Partial<Reminder>)=>{
    if(ops().alarms?.includes(old))persist({alarms:ops().alarms?.map(x=>x===old?{...x,...change}:x)});
  };
  try{
    if(alarm.resume&&alarm.interval>0&&Date.now()-alarm.due>=alarm.interval){
      const next=nextDue(alarm.due,alarm.interval,Date.now());
      if(next)replace(alarm,{due:next,reason:'Đã bỏ qua các kỳ bị lỡ'});
      else replace(alarm,{active:false,reason:'Cần kiểm tra lại chu kỳ'});
      return;
    }
    const s=session(alarm.session);
    const a=accountOf(s);
    if(board.refreshing||a&&board.checking.includes(keyOf(a))||s&&busy(s)||s?.addingImages){
      retryAlarm.set(alarm,Date.now()+15000);return;
    }
    const mismatch=alarmMismatch(alarm,s,a);
    if(!s||!a||mismatch){
      const why=mismatch||'Phiên của lịch không còn';
      replace(alarm,{active:false,reason:why});tell('Đã tạm dừng lịch. '+why+'.');return;
    }
    const reserved={...alarm,active:false,claimed:true,reason:'Đã nhận lượt. Nếu bị ngắt, hãy kiểm tra trước khi bật lại.'};
    if(!persist({alarms:ops().alarms?.map(x=>x===alarm?reserved:x)})||!await flushed()||
       session(s.id)!==s||!ops().alarms?.includes(reserved))return;
    if(pauseAfterRun.has(reserved)){replace(reserved,{reason:'Đã tạm dừng trước khi gửi.'});return}
    if(alarm.visible)zoom(s.id);
    const text=alarm.resume&&alarm.lastReport?alarm.text+'\n\nKết quả kỳ trước, chỉ để đối chiếu:\n'+alarm.lastReport.slice(0,6000):alarm.text;
    const result=await run(s.id,{text,alarm});
    if(!ops().alarms?.includes(reserved))return;
    if(!result){replace(reserved,{reason:'Chưa hoàn tất. Kiểm tra phiên trước khi bật lại.'});return}
    const last=Date.now(),due=nextDue(alarm.due,alarm.interval,last);
    const lastReport=alarm.resume?clean(result).slice(0,12000):undefined;
    const paused=pauseAfterRun.has(reserved);
    const finished={...alarm,due:due??alarm.due,last,lastReport,active:!paused,
      reason:paused?'Đã hoàn tất lượt hiện tại và tạm dừng các kỳ sau.':undefined};
    persist({alarms:ops().alarms?.flatMap(x=>x!==reserved?[x]:due?[finished]:[])});
  }catch{tell('Lịch đã dừng. Hãy kiểm tra kết quả trong phiên.')}
  finally{
    const current=ops().alarms?.find(x=>x.id===alarm.id);
    if(current?.claimed)replace(current,{claimed:false});
    firing=false;schedule();
  }
}
/** What the last pause stopped, to bring it back in one go. Forgotten when the app closes. */
let lastHalt:{armed:string;alarms:string[]}|undefined;
export const haltedWork=()=>lastHalt;
export function resumeAutomation(){
  const was=lastHalt;lastHalt=undefined;
  if(!was)return;
  for(const id of was.alarms)changeReminder(id,true);
  if(was.armed)armQueue(was.armed);
}
export function pauseAutomation(){
  const alarms=(ops().alarms||[]).filter(x=>x.active).map(x=>x.id);
  if(ops().armed||alarms.length)lastHalt={armed:ops().armed,alarms};
  pauseQueue('Đã dừng nhận việc và lịch mới. Các lượt đang làm vẫn tiếp tục.');
  persist({alarms:ops().alarms?.map(pauseReminder)});
  schedule();
}

// ---------------------------------------------------------------------------
// Projects and history
const checkingProjects = new Set<string>();
export async function inspect(path:string) {
  if(!path || checkingProjects.has(path)) return;
  checkingProjects.add(path);
  try {
    const repo = await hub<Repo | null>({action:'project',folder:path});
    const pinned = new Set<string>();
    const sessions = board.sessions.map(row => {
      const s = row.folder === path ? {...row, repo:repo || undefined} : row;
      if (s.lead) {
        if (pinned.has(groupOf(s))) return {...s,lead:false};
        pinned.add(groupOf(s));
      }
      return s;
    });
    update({sessions});
  } catch { /* Manual folders still work when Git isn't installed. */ }
  finally { checkingProjects.delete(path); }
}
/** Opens a session in a Git folder of its own made from `path`, so its work cannot touch the copy in use. */
export async function createSeparate(key: string, path: string) {
  try {
    const repo = await hub<Repo | null>({action:'project',folder:path});
    if (!repo?.head) throw Error('Dự án này chưa có Git hoặc chưa lưu lần nào nên chưa tách riêng được.');
    if (repo.dirty) throw Error('Dự án còn thay đổi chưa lưu vào Git. Lưu xong rồi hãy tách thư mục riêng.');
    const made = await hub<{folder:string}>({action:'worktree',folder:path,head:repo.head,group:repo.group,confirm:true});
    const [id] = create([key], made.folder) || [];
    if (id) { zoom(id); tell('Đã tạo ' + made.folder); }
    return !!id;
  } catch (e) { tell(e instanceof Error ? e.message : String(e)); return false; }
}
export async function separate(id:string) {
  const s = session(id);
  if(!s?.repo || busy(s) || s.repo.dirty || !s.repo.head || board.sessions.length>=maxSessions) return;
  if(!await confirmAction({title:'Tạo thư mục riêng cho phiên?',text:'Workspace tạo một nhánh và thư mục Git mới bên cạnh dự án, từ bản ' + s.repo.head.slice(0,8) + '. Đóng phiên thì thư mục vẫn còn.',action:'Tạo'}))return;
  patch(id,{loading:true});
  try {
    const created=await hub<{folder:string}>({action:'worktree',folder:s.folder,head:s.repo.head,group:s.repo.group,confirm:true});
    if(board.sessions.length>=maxSessions) return tell('Đã tạo thư mục ' + created.folder + '. Đóng bớt phiên để sử dụng.');
    const row={...fresh(s.key,created.folder,s.access),network:s.network,auto:s.auto,autoSwitch:s.autoSwitch};
    update({sessions:[...board.sessions,row],focus:row.id,focusProject:row.folder,view:'agents',notice:'Đã tạo ' + created.folder},true);
    void inspect(row.folder);
  } catch(e) {tell(String(e));} finally {patch(id,{loading:false});}
}
export async function loadHistory(id:string){
  const s=session(id);
  const a=accountOf(s);
  if (!s?.thread || !a || a.kind==='agy' || !available(a) || busy(s) || s.log.length) return;
  patch(id,{loading:true});
  try{
    const log=await hub<RecordLine[]>({action:'history',folder:await place(s),thread:s.thread,slot:a.slot,kind:a.kind,email:a.email,space:a.space});
    if(session(id)?.thread!==s.thread)return;
    // Saved replies still carry the requests the AI made to the Workspace.
    if(log?.length)patch(id,{log:log.map(l=>l.type==='reply'?{...l,text:visibleText(l.text)||l.text}:l)});else tell('Không có tin nhắn cũ để hiển thị.');
  } catch{tell('Chưa tải được lịch sử. Kiểm tra tài khoản và thư mục của phiên.');}
  finally{patch(id,{loading:false});}
}
export function alternative(s:Session,a:Identity){
  if (board.sessions.length>=maxSessions || !available(a) || !board.accounts.includes(a)) return tell('Hãy kiểm tra tài khoản hoặc đóng bớt phiên.');
  const row={...fresh(keyOf(a),s.folder,s.access),repo:s.repo,network:s.network,auto:s.auto,autoSwitch:s.autoSwitch};
  update({sessions:[...board.sessions,row],focus:row.id,focusProject:row.folder,view:'agents',notice:'Đã mở phiên riêng. Nội dung cũ vẫn ở phiên trước.'},true);
}

/** Finished sessions the AI opened, safe to put away. */
export function archiveRows(owner?:string){
  return board.sessions.filter(s=>s.branch&&(!owner||s.branch.owner===owner)&&s.id!==board.focus&&s.id!==board.control
    &&!s.draft&&!s.files?.length&&!s.queuedMessages?.length&&!ops().alarms?.some(a=>a.session===s.id)&&!busy(s)&&!s.ticket&&!s.lead&&!live.has(s.id));
}
async function stash(rows:Session[]){
  if(!rows.length)return false;
  const old=ops().archive||[];
  const slim=({pasted:_p,files:_f,lastFiles:_l,...keep}:Session)=>keep;
  if(!persist({archive:[...old.filter(r=>!rows.some(s=>s.id===r.id)),...rows.map(slim)].slice(-200)}))return false;
  if(!await flushed())return false;
  const gone=rows.filter(r=>{const now=session(r.id);return !!now&&!busy(now)&&!live.has(r.id)});
  if(gone.length!==rows.length)
    persist({archive:(ops().archive||[]).filter(x=>!rows.some(s=>s.id===x.id)||gone.some(s=>s.id===x.id))});
  if(gone.length)update({sessions:board.sessions.filter(s=>!gone.some(r=>r.id===s.id))},true);
  return !!gone.length;
}
/** Oldest first, starting with sessions of the asking lead. */
function makeRoom(count:number,owner:string){
  const mine=archiveRows(owner);
  const rows=[...mine,...archiveRows().filter(r=>!mine.includes(r))].sort((a,b)=>(a.updated||0)-(b.updated||0));
  return stash(rows.slice(0,count));
}
export function archiveDone(path:string,owner?:string){
  return stash(archiveRows(owner).filter(s=>s.folder===path||session(s.branch!.owner)?.folder===path));
}
export function reopenWorker(id:string){
  const row=ops().archive?.find(s=>s.id===id);
  if(!row||board.sessions.length>=maxSessions||session(id))return tell('Hãy đóng bớt phiên trước khi mở lại.');
  const restored:Session={...fresh(row.key,row.folder),...row,
    access:grantOf(row.access),assigned:row.assigned?normalizeAccess(row.assigned):undefined,network:row.network!==false,auto:!!row.auto,
    running:false,job:undefined,loading:false,...settled,log:Array.isArray(row.log)?row.log:[]};
  update({sessions:[...board.sessions,restored],focus:id,focusProject:row.folder,view:'agents'},true);
  persist({archive:ops().archive?.filter(s=>s.id!==id)});
}

// ---------------------------------------------------------------------------
// Board queue. Each card is sent to a session of its project as a normal
// message, so the AI handles it exactly like one typed in the chat.
const occupied=new Set<string>();
const suspended=new Set<string>();
let wake:number|undefined;
let roundRobin=0;
let generation=0;
function pausedProjects(){
  return suspended.size?'Tạm dừng riêng '+[...suspended].map(short).join(', ')+'. ':'';
}
function pauseProject(path:string,note:string){
  if(ops().armed!=='*'){pauseQueue(note);return}
  suspended.add(path);
  signal({notice:pausedProjects()+'Các dự án khác vẫn tiếp tục.'});
}
export function pauseQueue(note='Đã tạm dừng nhận việc mới.'){
  generation++;window.clearTimeout(wake);signal({armed:'',folder:'',notice:pausedProjects()+note});
  suspended.clear();
}
/** Start working through pending cards of one project folder, or of all with "*". */
export function armQueue(target:string){
  if(ops().armed||!ops().ready||ops().error||!target)return;
  generation++;suspended.clear();
  signal({armed:target,folder:target,notice:''});
  advance();
}
export function stopCard(t:Card){
  if(t.status!=='running'||!t.lead)return;
  pauseProject(t.folder,'Đã dừng theo yêu cầu.');
  const s=session(t.lead);
  if(s)void stop(s);
}
export async function acceptCard(t:Card){
  if(!await approve(t))return false;
  advance();
  return true;
}
function cardSession(path:string){
  const free=board.sessions.filter(s=>projectKey(s.folder)===projectKey(path)&&!s.branch&&!busy(s)&&!live.has(s.id)&&available(accountOf(s)));
  const existing=free.find(s=>s.lead)||free.find(s=>!s.draft.trim()&&!s.files?.length);
  if(existing)return existing;
  const account=pool(board.accounts).find(a=>a.kind!=='agy');
  if(!account||board.sessions.length>=maxSessions)return;
  const row:Session={...fresh(keyOf(account),path),email:account.email,space:account.space,repo:board.sessions.find(s=>s.folder===path)?.repo};
  update({sessions:[...board.sessions,row]},true);
  void inspect(path);
  return row;
}
export function advance(){
  const armed=ops().armed;
  if(!armed)return;
  window.clearTimeout(wake);
  const {items}=ops();
  const pendingItems=items.filter(t=>t.status==='pending'&&(armed==='*'||projectKey(t.folder)===projectKey(armed)));
  const folders=[...new Set(pendingItems.map(t=>t.folder))].filter(f=>!suspended.has(f));
  const limit=Math.min(workerLimit(board.parallel,activeControls()),3);
  let next=Infinity;
  const start=folders.length?roundRobin%folders.length:0;
  for(let n=0;n<folders.length;n++){
    const path=folders[(n+start)%folders.length];
    if(occupied.has(path))continue;
    const list=pendingItems.filter(t=>t.folder===path).sort((a,b)=>Number(!!b.priority)-Number(!!a.priority)||a.at-b.at);
    for(const t of list)if(t.due&&t.due>Date.now())next=Math.min(t.due,next);
    const t=list.find(t=>ready(t,items));
    if(!t||occupied.size>=limit)continue;
    const s=cardSession(path);
    if(!s){
      pauseProject(path,board.sessions.length>=maxSessions?'Đã mở đủ '+maxSessions+' phiên. Đóng bớt phiên đã xong rồi tiếp tục.':'Chưa có tài khoản sẵn sàng để nhận việc.');
      if(!ops().armed)return;
      continue;
    }
    occupied.add(path);roundRobin=(n+start+1)%folders.length;
    void dispatchCard(s.id,t,generation);
  }
  if(!occupied.size){
    if(!pendingItems.length)return pauseQueue('Đã hết việc sẵn sàng.');
    signal({notice:pausedProjects()+(Number.isFinite(next)?'Đã hẹn giờ. Hãy giữ Workspace mở.':'Đang chờ bạn duyệt việc trước.')});
  }
  if(Number.isFinite(next))wake=window.setTimeout(advance,Math.min(2147483600,Math.max(50,next-Date.now())));
}
async function dispatchCard(id:string,t:Card,token:number){
  try{
    editCard(t.id,{status:'running',lead:id,attempt:t.attempt+1,result:'',reports:undefined});
    if(!await flushed()||generation!==token||busy(session(id))){
      editCard(t.id,{status:'pending',lead:undefined});
      if(generation===token)pauseProject(t.folder,'Chưa giao được việc. Kiểm tra phiên rồi tiếp tục.');
      return;
    }
    const text=[t.goal,t.feedback?'Yêu cầu sửa của người dùng:\n'+t.feedback:'',approvedInputs(t,ops().items)].filter(Boolean).join('\n\n');
    const before=session(id)?.log.length||0;
    const report=await run(id,{text,card:t});
    const last=session(id)?.log.slice(before).filter(l=>l.type==='reply'||l.type==='error').pop();
    editCard(t.id,{status:report?'review':'blocked',result:clean(report||last?.text||'Chưa nhận đủ kết quả. Hãy kiểm tra phiên.').slice(0,12000)});
    if(!report&&generation===token)pauseProject(t.folder,'Có việc cần kiểm tra. Đã dừng nhận việc mới.');
  }catch(e){
    editCard(t.id,{status:'blocked',result:'Đã ngắt: '+reason(e)});
    if(generation===token)pauseProject(t.folder,'Có việc cần kiểm tra.');
  }finally{
    occupied.delete(t.folder);advance();
  }
}
