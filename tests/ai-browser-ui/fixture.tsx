import '../../src/App.css';
import '../../src/pages/agentHub/hub.css';
import {AttachmentTray,ComposerFrame} from '../../src/pages/agentHub/AttachmentTray';
import {appendFiles,withoutFile,type DraftFiles} from '../../src/pages/agentHub/attachments';
import AgentHubPage from '../../src/pages/agentHub/AgentHubPage';
import { WorkspaceShell } from '../../src/components/layout/WorkspaceShell';
import '../../src/styles/layout.css';
import {addReminder,changeReminder,changeView,openPanel,pauseAutomation,patch,run,sendChat,session,stop,zoom} from '../../src/pages/agentHub/hub';
import {ops,flushed,backupOps,recoverOps,persist,activeControls} from '../../src/pages/agentHub/operations';
import {Message} from '../../src/pages/agentHub/Message';
import React, { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { TurnProgress } from '../../src/pages/agentHub/TurnProgress';
import { startProgress } from '../../src/pages/agentHub/activity';
import { createInstance } from 'i18next';
import { I18nextProvider, initReactI18next } from 'react-i18next';
import { AiBrowserPage } from '../../src/pages/AiBrowserPage';
import { HeadingSlot } from '../../src/components/layout/HeadingActions';
import { QuickSearch } from '../../src/components/layout/QuickSearch';
import { CloseConfirmDialog } from '../../src/components/CloseConfirmDialog';
import { CodexChatGptProfileAction } from '../../src/components/codex/CodexChatGptProfileAction';
import type { EmbeddedSession } from '../../src/types/embeddedBrowser';
import type { AiBrowserProfile, AiBrowserOpenResult } from '../../src/types/aiBrowser';
import en from '../../src/locales/en.json';
import vi from '../../src/locales/vi.json';

// This fixture has no real account data and never starts a browser profile.
// Only native command boundaries are mocked; all page interactions use React.
Object.defineProperty(navigator, 'platform', { value: 'Win32', configurable: true });
const i18n = createInstance();
const profiles: AiBrowserProfile[] = [];
const calls: Array<{ command: string; args: Record<string, unknown> }> = [];
// The provider CLI is replaced by a script: every run waits here until the
// test answers it, so the real conversation engine and the real UI are used.
type HubRun={request:Record<string,any>;resolve:(v:unknown)=>void;reject:(e:unknown)=>void;channel:{id:number};sent:number};
const requests:Array<Record<string,any>>=[];
const openRuns:HubRun[]=[];
const decisions:Array<Record<string,any>>=[];
/** Requests for the actions added with the composer: files, threads, rewind, export, notify. */
const hubCalls:Array<Record<string,any>>=[];
/** Messages the user added while a turn was running. */
const steers:Array<Record<string,any>>=[];
let failConnect=false,stopCount=0;
const closeRun=(entry:HubRun)=>{const at=openRuns.indexOf(entry);if(at>=0)openRuns.splice(at,1)};
const answer=(entry:HubRun,text:string,thread='11111111-1111-4111-8111-111111111111')=>{closeRun(entry);entry.resolve({thread,text})};
const refuse=(entry:HubRun,error:string)=>{closeRun(entry);entry.reject(error)};
const hubEvent=(entry:HubRun,message:Record<string,unknown>)=>callbacks.get(entry.channel.id)?.({index:entry.sent++,message});
// For scripts that drive a conversation by hand, such as the screenshots of the interface.
Object.assign(window,{fixtureHub:{openRuns,requests,steers,decisions,calls:hubCalls,hubEvent,answer,refuse,patch,run,session,sendChat,stop,zoom,changeView,openPanel}});
const failures = new Map<string, string>();
const opened = new Set<string>();
let holdOpen = false;
let releaseOpen: (() => void) | null = null;
let holdBookmark = false;
let releaseBookmark: (() => void) | null = null;
const callbacks = new Map<number, (value: unknown) => void>();
const listeners = new Map<number, { event: string; handler: number }>();
let nextCallback = 1;
let nextListener = 1;
let newestRequest = 0;
let activeProfile: string | null = null;
let nativeVisible = false;
let lastBounds = { x: 0, y: 0, width: 0, height: 0 };
let setPageVisible: (value: boolean) => void = () => {};
let setCloseDialogVisible: (value: boolean) => void = () => {};
let setLinkPageVisible: (value: boolean) => void = () => {};
let overlay: HTMLDialogElement | null = null;
let heldActivation: string | null = null;
let releaseActivation: (() => void) | null = null;
const nativePages = new Map<string, { session: EmbeddedSession; element: HTMLDivElement; draft: HTMLTextAreaElement; navigations: number }>();
const emit = (event: string, payload: unknown) => {
  for (const [id, listener] of listeners) if (listener.event === event) callbacks.get(listener.handler)?.({ event, id, payload: clone(payload) });
};
const paintNative = () => {
  for (const [id, page] of nativePages) {
    page.session.visible = id === activeProfile && nativeVisible;
    Object.assign(page.element.style, { display: page.session.visible ? 'flex' : 'none', left: `${lastBounds.x}px`, top: `${lastBounds.y}px`, width: `${lastBounds.width}px`, height: `${lastBounds.height}px` });
  }
};
const makeNativePage = (id: string) => {
  const element = document.createElement('div');
  element.className = 'fixture-native-surface';
  element.dataset.profileId = id;
  const label = document.createElement('strong');
  label.textContent = 'VÙNG WEBVIEW NATIVE · KIỂM THỬ GIAO DIỆN';
  const description = document.createElement('p');
  description.textContent = 'Bản kiểm thử mô phỏng biên lệnh Windows. Trang ChatGPT thật sẽ xuất hiện ở đây khi chạy ứng dụng trên Windows.';
  const draft = document.createElement('textarea');
  draft.placeholder = 'Bản nháp kiểm thử: giữ nguyên khi đổi hồ sơ';
  draft.setAttribute('aria-label', 'Bản nháp kiểm thử');
  element.append(label, description, draft);
  document.body.append(element);
  const now = Math.floor(Date.now() / 1000);
  const page = { session: { profile_id: id, status: 'ready', visible: true, light_session_enabled: false, zoom_factor: 1, created_at: now, last_activated_at: now } as EmbeddedSession, element, draft, navigations: 1 };
  nativePages.set(id, page);
  return page;
};
let availableBrowsers = [{ kind: 'chrome', name: 'Google Chrome', path: 'C:/fixture/chrome.exe' }, { kind: 'edge', name: 'Microsoft Edge', path: 'C:/fixture/msedge.exe' }];
let nextId = 1;
const makeId = () => `00000000-0000-4000-8000-${String(nextId++).padStart(12, '0')}`;
const getProfile = (id: unknown) => {
  const profile = profiles.find((item) => item.id === id);
  if (!profile) throw new Error('AI_BROWSER_PROFILE_NOT_FOUND');
  return profile;
};
const clone = <T,>(value: T): T => structuredClone(value);
/** Codex slots the scenario marked as out of quota, with the time their window opens again. */
const spent: Record<string, number> = {};

Object.assign(window, {
  isTauri: true,
  __TAURI_EVENT_PLUGIN_INTERNALS__: {
    unregisterListener(_event: string, id: number) { listeners.delete(id); },
  },
  __TAURI_INTERNALS__: {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
    transformCallback: (callback: (value: unknown) => void) => { const id = nextCallback++; callbacks.set(id, callback); return id; },
    unregisterCallback(id: number) { callbacks.delete(id); },
    async invoke(command: string, args: Record<string, unknown> = {}) {
      if(command==='agent_hub'){
        const request=args.req as {action:string;slot:string;op?:string;query?:string;code?:string;
          profile?:string;entity?:string;user?:string;revision?:string;params?:{legalEntityId?:string}};
        switch(request.action){
          case 'run':
            requests.push(request);
            if(failConnect){failConnect=false;throw 'Chưa gửi tin · Codex chưa trả lời thread/start.'}
            return new Promise((resolve,reject)=>{openRuns.push({request,resolve,reject,channel:args.events as {id:number},sent:0})});
          case 'stop':{
            stopCount++;
            const entry=openRuns.find(run=>run.request.id===(request as {id?:string}).id);
            if(entry)refuse(entry,'Đã dừng. Những thay đổi trước đó vẫn được giữ.');
            return;
          }
          case 'decision':decisions.push(request);return;
          case 'steer':
            if(!openRuns.some(run=>run.request.id===(request as {id?:string}).id))throw 'Phiên đã kết thúc.';
            steers.push(request);return null;
          case 'chatFolder':return 'C:/example/chat';
          case 'capacity':return 3;
          case 'project':case 'worktrees':return null;
          case 'history':return request.thread==='0193aaaa-0000-7000-8000-000000000001'
            ?[{type:'you',text:'Thêm trang đơn hàng',turn:'0193bbbb-0000-7000-8000-000000000001'},{type:'reply',text:'Đã thêm trang đơn hàng và kiểm thử.'}]:[];
          case 'files':{
            const all=['src/','src/pages/','src/pages/Orders.tsx','src/pages/OrdersTable.tsx','src/api/orders.ts','src/main.tsx','docs/orders/','docs/orders/README.md','package.json','README.md'];
            const query=String(request.query||'').toLowerCase();
            hubCalls.push(request);
            return all.filter(path=>path.toLowerCase().includes(query));
          }
          case 'threads':hubCalls.push(request);return [
            {id:'0193aaaa-0000-7000-8000-000000000001',text:'Thêm trang đơn hàng',at:Date.now()-45*60000,model:'gpt-5.5'},
            {id:'0193aaaa-0000-7000-8000-000000000002',text:'Sửa lỗi đăng nhập khi phiên hết hạn',at:Date.now()-26*3600000,model:'gpt-5.5'},
            {id:'0193aaaa-0000-7000-8000-000000000003',text:'Rà soát bảo mật API thanh toán',at:Date.now()-9*86400000}];
          case 'rewind':case 'notify':hubCalls.push(request);return true;
          case 'export':hubCalls.push(request);return 'C:/Users/example/Documents/'+String(request.name)+'.md';
          case 'checkFolder':{
            const folder=(request as {folder?:string}).folder||'';
            return {exists:folder.startsWith('C:/code/'),root:folder};
          }
          case 'findRepos':return (request.query||'').includes('shop')?[{name:'shop',root:'C:/code/shop'}]:[];
          case 'list':return {parallel:3,slots:['tk1','tk2'],codex:true,claude:false,agy:false};
          case 'profile':return {logged:true,email:request.slot+'@example.test',space:'Example',
            quota:[spent[request.slot]?{used:100,minutes:300,reset:spent[request.slot]}:{used:20,minutes:300,reset:0}]};
          case 'resources':return {parallel:3,cpu:23,available:8589934592,total:17179869184};
          case 'connections':
            if(request.op==='list')return {servers:{demo:true}};
            if(request.op==='business'&&request.query==='overview')
              return {tool:'gioi_thieu',data:{nguoiDung:{ten:'Minh họa',ma:'demo-user'},cheDo:'STANDARD',phapNhan:'demo',traCuu:[{loai:'ton',moTa:'Tồn kho'}]}};
            if(request.op==='business'&&(request.user!=='demo-user'||request.entity!=='demo'||request.profile!=='STANDARD'))
              throw Error('User or company binding missing');
            if(request.op==='business'&&request.query==='books')
              return {tool:'code_mode_search',data:{operations:[{id:'accounting:GET:/demo',kind:'accounting',namespace:'accounting',
                title:'Báo cáo minh họa',readOnly:true,available:true}]}};
            if(request.op==='business'&&request.query==='bookForm'&&request.code==='accounting:GET:/demo')
              return {tool:'code_mode_describe',data:{loai:request.code,revision:'r1',schemaThamSo:{properties:{legalEntityId:{type:'string'}}}}};
            if(request.op==='business'&&request.query==='bookRead'&&request.revision==='r1'&&request.params?.legalEntityId==='demo')
              return {tool:'code_mode_read',data:{status:'completed',value:{rows:[{doanhThu:75000}]},receipts:[]}};
            if(request.op==='business'&&request.query==='schema')
              return {tool:'xem_tra_cuu',data:{loai:'ton',schemaThamSo:{properties:{legalEntityId:{type:'string'}}}}};
            if(request.op==='business'&&request.query==='lookup')
              return {tool:'tra_cuu',data:[{hang:'Táo',gram:9000}]};
        }
        throw Error('Unexpected Hub operation '+request.action);
      }
      calls.push({ command, args: clone(args) });
      const failure = failures.get(command);
      if (failure) { failures.delete(command); throw new Error(failure); }
      switch (command) {
        case 'plugin:clipboard-manager|write_text': Object.assign(window,{spreadsheetText:args.text});return;
        case 'plugin:window|scale_factor': return 1;
        case 'plugin:event|listen': { const id = nextListener++; listeners.set(id, { event: String(args.event), handler: Number(args.handler) }); return id; }
        case 'plugin:event|unlisten': listeners.delete(Number(args.eventId)); return;
        case 'ai_browser_embedded_status': return { supported: true, engine: 'webview2', lightsession_supported: true, active_profile_id: activeProfile, visible: nativeVisible, sessions: [...nativePages.values()].map((page) => clone(page.session)) };
        case 'ai_browser_embedded_activate': {
          const profile = getProfile(args.profileId);
          const requestId = Number(args.requestId);
          newestRequest = Math.max(newestRequest, requestId);
          if (heldActivation === profile.id) await new Promise<void>((resolve) => { releaseActivation = resolve; });
          if (requestId < newestRequest) throw new Error('AI_BROWSER_EMBEDDED_STALE_REQUEST');
          const cold = !nativePages.has(profile.id);
          const page = nativePages.get(profile.id) ?? makeNativePage(profile.id);
          if (args.url && !cold) { page.navigations++; page.draft.value = ''; }
          activeProfile = profile.id;
          nativeVisible = true;
          lastBounds = args.bounds as typeof lastBounds;
          page.session.last_activated_at = Math.floor(Date.now() / 1000);
          paintNative();
          emit('ai-browser:embedded-status', page.session);
          return { session: clone(page.session), cold_start: cold, elapsed_ms: 1 };
        }
        case 'ai_browser_embedded_set_visible': {
          const requestId = Number(args.requestId);
          if (requestId < newestRequest) return;
          newestRequest = requestId;
          nativeVisible = Boolean(args.visible);
          paintNative(); return;
        }
        case 'ai_browser_embedded_set_bounds': lastBounds = args.bounds as typeof lastBounds; paintNative(); return;
        case 'ai_browser_embedded_action': {
          const page = nativePages.get(String(args.profileId));
          if (!page) throw new Error('AI_BROWSER_EMBEDDED_NOT_FOUND');
          if (args.action === 'zoom') page.session.zoom_factor = Number(args.zoomFactor);
          else if (args.action !== 'downloads' && args.action !== 'downloadfolder') { page.navigations++; page.draft.value = ''; }
          emit('ai-browser:embedded-status', page.session); return;
        }
        case 'ai_browser_embedded_close': {
          const page = nativePages.get(String(args.profileId));
          page?.element.remove(); nativePages.delete(String(args.profileId));
          if (activeProfile === args.profileId) { activeProfile = null; nativeVisible = false; }
          paintNative(); return;
        }
        case 'ai_browser_embedded_set_lightsession': {
          const page = nativePages.get(String(args.profileId));
          if (!page) throw new Error('AI_BROWSER_EMBEDDED_NOT_FOUND');
          page.session.light_session_enabled = Boolean(args.enabled);
          getProfile(args.profileId).light_session_enabled = Boolean(args.enabled);
          emit('ai-browser:embedded-status', page.session); return;
        }
        case 'ai_browser_embedded_open_external': return;
        case 'ai_browser_embedded_discard_external': return;
        case 'ai_browser_list_profiles': return clone(profiles);
        case 'ai_browser_detect_browsers': return clone(availableBrowsers);
        case 'ai_browser_create_profile': {
          const profile: AiBrowserProfile = {
            id: makeId(), name: String(args.name), browser: args.browser as 'chrome' | 'edge',
            color: String(args.color), created_at: Math.floor(Date.now() / 1000),
            last_opened_at: null, archived: false, bookmarks: [],
          };
          profiles.push(profile);
          return clone(profile);
        }
        case 'ai_browser_update_profile': {
          const profile = getProfile(args.profileId);
          Object.assign(profile, { name: args.name, color: args.color, archived: args.archived });
          return clone(profile);
        }
        case 'ai_browser_open_profile': {
          const profile = getProfile(args.profileId);
          if (profile.archived) throw new Error('AI_BROWSER_PROFILE_ARCHIVED');
          if (holdOpen) await new Promise<void>((resolve) => { releaseOpen = resolve; });
          const result: AiBrowserOpenResult = { action: opened.has(profile.id) && !args.url ? 'focused' : 'opened', profile_id: profile.id };
          opened.add(profile.id);
          profile.last_opened_at = Math.floor(Date.now() / 1000);
          return result;
        }
        case 'ai_browser_save_bookmark': {
          const profile = getProfile(args.profileId);
          if (holdBookmark) await new Promise<void>((resolve) => { releaseBookmark = resolve; });
          const old = profile.bookmarks.find((item) => item.url === args.url);
          if (old) old.title = String(args.title);
          else profile.bookmarks.push({ id: makeId(), title: String(args.title), url: String(args.url) });
          return clone(profile);
        }
        case 'ai_browser_remove_bookmark': {
          const profile = getProfile(args.profileId);
          profile.bookmarks = profile.bookmarks.filter((item) => item.id !== args.bookmarkId);
          return clone(profile);
        }
        default: throw new Error(`Unexpected fixture command: ${command}`);
      }
    },
  },
  fixture: {
    get profiles() { return clone(profiles); },
    setBrowsers(value: typeof availableBrowsers) { availableBrowsers = value; },
    get calls() { return clone(calls); },
    get bookmarkPending() { return Boolean(releaseBookmark); },
    get native() { return { activeProfile, visible: nativeVisible, bounds: clone(lastBounds), sessions: [...nativePages.entries()].map(([id, page]) => ({ id, ...clone(page.session), draft: page.draft.value, navigations: page.navigations })) }; },
    holdActivate(profileId: string) { heldActivation = profileId; },
    get activationPending() { return Boolean(releaseActivation); },
    releaseActivate() { heldActivation = null; releaseActivation?.(); releaseActivation = null; },
    setPageVisible(value: boolean) { setPageVisible(value); },
    setLinkPageVisible(value: boolean) { setLinkPageVisible(value); },
    showCloseDialog() { setCloseDialogVisible(true); },
    showOverlay() { overlay = document.createElement('dialog'); overlay.className = 'fixture-overlay'; overlay.textContent = 'Shell dialog'; document.body.append(overlay); overlay.showModal(); },
    closeOverlay() { overlay?.close(); overlay?.remove(); overlay = null; },
    externalLink(origin = 'https://example.com') { emit('ai-browser:external-link', { profile_id: activeProfile, request_id: 'external-fixture-1', origin }); },
    blockedPopup() { emit('ai-browser:popup-blocked', { profile_id: activeProfile }); },
    commandPalette() { nativeVisible = false; paintNative(); emit('ai-browser:command-palette', {}); },
    failNext(command: string, error: string) { failures.set(command, error); },
    holdOpen() { holdOpen = true; },
    releaseOpen() { holdOpen = false; releaseOpen?.(); releaseOpen = null; },
    holdBookmark() { holdBookmark = true; },
    releaseBookmark() { holdBookmark = false; releaseBookmark?.(); releaseBookmark = null; },
  },
});

// Mount only on request, after the profile tests. No CLI or user data.
function ChatExample(){
  const [media,setMedia]=useState<DraftFiles>({});
  const [busy,setBusy]=useState(false);
  const [error,warn]=useState('');
  const [text,stream]=useState('## So sánh hai phiên bản\n\n| Tính năng | 1.7 | 1.8 |\n| --- | :---: | :---: |\n| Bảng Markdown | — | **Có** |');
  Object.assign(window,{streamMore:()=>stream(t=>t+'\n| Dán ảnh bằng Ctrl+V | — | Có |\n| Xem trước ảnh | — | Có |\n\n**Mẹo** Dùng `Windows + Shift + S` để chụp một vùng rồi dán vào ô bên dưới.'),
    unsafeMessage:()=>stream('1. **Đậm**\n2. [Tài liệu](https://example.com/)\n\n<img src=x onerror=alert(1)>\n\n[Bị chặn](javascript:alert(1))\n\n```ts\nconst a = 2;\n```'),
    simulateDrop:()=>{
      const rect=document.querySelector('.dn-sample textarea')!.getBoundingClientRect();
      emit('tauri://drag-drop',{paths:['C:/example/tong-hop.pdf'],position:{x:(rect.left+20)*devicePixelRatio,y:(rect.top+10)*devicePixelRatio}});
    }});
  return <div className="dn-sample dh-pane" style={{padding:'16px',height:'auto',flex:'none',width:'min(760px,100%)',margin:'auto'}}>
    <div className="dh-chat" style={{flex:'none'}}><div className="dh-flow">
      <div className="dh-msg you">So sánh tính năng chat bản 1.7 và 1.8 theo bảng.</div>
      <div className="dh-msg reply"><Message text={text}/></div>
    </div></div>
    <ComposerFrame enabled={!busy} busy={busy} notice={warn} onBusy={setBusy}
      onPaths={paths=>setMedia(m=>appendFiles(m,paths))} onClips={clips=>setMedia(m=>appendFiles(m,[],clips))}>
      <AttachmentTray media={media} read={async()=>''} remove={path=>setMedia(m=>withoutFile(m,path))}/>
      <textarea aria-label="Tin nhắn" placeholder="Hỏi thêm hoặc dán ảnh…"/>
      {error&&<p role="alert">{error}</p>}
    </ComposerFrame>
  </div>;
}
Object.assign(window, {showTurnProgress(){
  nativeVisible=false;
  paintNative();
  const container=document.createElement('div');
  container.className='dh';
  container.style.cssText='position:fixed;inset:0;z-index:2147483647;background:#141722;color:white;padding:20px;overflow:auto';
  document.body.appendChild(container);
  const prompt={text:'Kiểm tra kết nối và rà soát thay đổi'};
  const feed=startProgress(prompt);
  feed.add('Workspace','Đã giao 2 phần việc');
  feed.event('TK2',{type:'activity',state:'started',kind:'read',text:'Đọc src/main.rs',item:'item-1',detail:'$ cat src/main.rs'});
  // What a turn of real work looks like: a plan, an edit as a diff, a command still printing.
  Object.assign(window,{fillTurn(){
    feed.event('',{type:'status',text:'Đang suy nghĩ'});
    feed.event('',{type:'thinking',text:'Cần sửa hàm **chào** rồi chạy lại kiểm thử.'});
    feed.event('',{type:'plan',text:'Kế hoạch · 1/2 bước · Chạy kiểm thử',steps:[{text:'Sửa hàm chào',status:'done'},{text:'Chạy kiểm thử',status:'doing'}]});
    feed.event('',{type:'activity',state:'started',kind:'edit',text:'Sửa src/chao.ts',item:'e1'});
    feed.event('',{type:'activity',state:'ended',kind:'edit',text:'',item:'e1',detail:'update src/chao.ts\n@@ -1 +1,2 @@\n-export const chao = "hi";\n+export const chao = "xin chào";\n+export const tam_biet = "tạm biệt";'});
    feed.event('',{type:'activity',state:'started',kind:'command',text:'$ npm test',item:'c9',detail:'Tại C:/example'});
    feed.event('',{type:'activity',state:'output',text:'',item:'c9',detail:'RUN v3\n ✓ chao.test.ts (2 tests)'});
  }});
  Object.assign(window,{turnFeed:feed});
  const root=createRoot(container);
  Object.assign(window,{showChat:()=>root.render(<ChatExample/>),
    showControl:()=>{container.className='';container.style.padding='0';root.render(<AgentHubPage/>)},
    // The whole window as the app shows it: the side rail next to Agent Hub.
    showWorkspace:()=>{container.className='';container.style.padding='0';root.render(<div className="app-container dn-workspace">
      <WorkspaceShell page="agent-hub" setPage={()=>{}} onOpenLogViewer={()=>{}}>
        <div className="main-wrapper"><AgentHubPage/></div></WorkspaceShell></div>)},
    boardReady:()=>ops().ready&&!ops().saving&&!ops().error,
    async verifyRuntime(){
      const id=JSON.parse(localStorage.getItem('dnminh.agentHub.layout.v1')!).sessions[0].id;
      const waitUntil=async (condition:()=>boolean)=>{
        for(let n=0;n<120&&!condition();n++)await new Promise(resolve=>setTimeout(resolve,30));
        if(!condition())throw Error('Hub runtime fixture timed out. Requests '+requests.length+' · '+session(id)?.step);
      };
      const a={slot:'tk1',kind:'codex' as const,logged:true,installed:true,email:'tk1@example.test',space:'Example'};
      // The test turned on "Không cho dùng toàn quyền". It caps a turn, it does not refuse it.
      if(!activeControls().blockFull)throw Error('The policy switch was not saved');
      patch(id,{folder:'C:/example',draft:'First read',access:'full'});
      failConnect=true;
      const first=run(id);
      await waitUntil(()=>!!session(id)?.step.startsWith('Kết nối lại'));
      await stop(session(id)!);
      await first;
      if(requests.length!==1)throw Error('Stop did not cancel backoff');
      if(requests[0].access!=='agent'||requests[0].text!=='First read')throw Error('The switch must cap access and leave the prompt untouched');
      if(session(id)?.draft!=='First read')throw Error('An unsent message must return to the composer');
      patch(id,{draft:'Try again'});
      failConnect=true;
      const stops=stopCount;
      const second=run(id);
      await waitUntil(()=>openRuns.length===1);
      await stop(session(id)!);
      await second;
      if(Number(requests.length)!==3||stopCount!==stops+1||openRuns.length)throw Error('Live request missed stop');
      patch(id,{draft:'Read once',thread:'22222222-2222-4222-8222-222222222222',email:a.email,space:a.space});
      if(!addReminder(session(id)!,a,Date.now()+150,3600000,false,true))throw Error('Could not schedule');
      await waitUntil(()=>openRuns.length===1);
      const claimed=ops().alarms![0];
      changeReminder(claimed.id,true);
      if(!claimed.claimed||ops().alarms![0].active)throw Error('Claim replay');
      const sent=requests[3];
      if(sent.thread||sent.ephemeral!==true||sent.access!=='agent'||sent.text!=='Read once')throw Error('Schedule scope');
      answer(openRuns[0],'ok password=example','33333333-3333-4333-8333-333333333333');
      await waitUntil(()=>!!ops().alarms?.[0].last);
      if(Number(requests.length)!==4||session(id)?.thread!=='22222222-2222-4222-8222-222222222222'||!ops().alarms![0].active)throw Error('Unexpected replay or thread replacement');
      if(ops().alarms?.[0].lastReport!=='ok [đã ẩn]')throw Error('Last encrypted report missing or not redacted');
      changeReminder(claimed.id);
      return flushed();
    },
    async verifyPause(){
      const id=JSON.parse(localStorage.getItem('dnminh.agentHub.layout.v1')!).sessions[0].id;
      const a={slot:'tk1',kind:'codex' as const,logged:true,installed:true,email:'tk1@example.test',space:'Example'};
      const waitUntil=async (condition:()=>boolean)=>{
        for(let n=0;n<120&&!condition();n++)await new Promise(resolve=>setTimeout(resolve,30));
        if(!condition())throw Error('Timeout while pausing an in-flight claim');
      };
      for(const interval of [3600000,0]){
        const start=requests.length;
        patch(id,{draft:'Check paused occurrence'});
        if(!addReminder(session(id)!,a,Date.now()+150,interval,false,!!interval))throw Error('Missing reminder');
        await waitUntil(()=>openRuns.length===1);
        const claim=ops().alarms![0];
        pauseAutomation();pauseAutomation();changeReminder(claim.id,true);
        if(ops().alarms![0].active||!ops().alarms![0].claimed)throw Error('Premature reactivation');
        answer(openRuns[0],'completed during pause','33333333-3333-4333-8333-333333333333');
        await waitUntil(()=>!ops().alarms?.[0]?.claimed);
        const receipt=ops().alarms?.[0];
        if(interval){
          if(!receipt||receipt.active||!receipt.last||receipt.lastReport!=='completed during pause'||
             receipt.due!==claim.due+interval)throw Error('Lost receipt or wrong next occurrence');
          changeReminder(claim.id,true);
          if(!ops().alarms![0].active||ops().alarms![0].due<=Date.now())throw Error('Resent completed occurrence');
          changeReminder(claim.id);
        }else if(receipt)throw Error('Completed one-shot was not removed');
        if(requests.length!==start+1)throw Error('More than one dispatch for the occurrence');
        await waitUntil(()=>!session(id)?.running);
      }
      return flushed();
    },
    // The AI decides. The Workspace only carries out what it asks for.
    async verifyAutonomy(){
      const id=JSON.parse(localStorage.getItem('dnminh.agentHub.layout.v1')!).sessions[0].id;
      const waitUntil=async (condition:()=>boolean,what:string)=>{
        for(let n=0;n<200&&!condition();n++)await new Promise(resolve=>setTimeout(resolve,30));
        if(!condition())throw Error('Timed out: '+what+' · open '+openRuns.map(r=>r.request.slot).join(',')+' · '+session(id)?.step);
      };
      const block=(value:unknown)=>'```dnminh\n'+JSON.stringify(value)+'\n```';
      const stored=()=>JSON.parse(localStorage.getItem('dnminh.agentHub.layout.v1')!).sessions as Array<Record<string,any>>;
      const mine=()=>openRuns.find(r=>r.request.id===id);
      if(!persist({controls:{...activeControls(),blockFull:false}}))throw Error('Could not release the switch');
      patch(id,{folder:'C:/example',thread:undefined,log:[],access:'agent',draft:'Chia việc kiểm thử và rà soát cho các tài khoản'});
      changeView('agents');zoom(id);
      // The user grants full access or not. Read-only is no longer theirs to pick: the AI narrows the work it hands out.
      await waitUntil(()=>!!document.querySelector('.cb-access'),'access button');
      (document.querySelector('.cb-access') as HTMLButtonElement).click();
      await waitUntil(()=>!!document.querySelector('.dn-menu [role="switch"]'),'access menu');
      const menu=document.querySelector('.dn-menu')!;
      await (window as any).fixturePause?.('access');
      if(menu.textContent!.includes('Chỉ đọc')||menu.querySelector('.l-row--pick')||!menu.textContent!.includes('Toàn quyền')||
         menu.querySelector('[role="switch"]')!.getAttribute('aria-checked')!=='false')throw Error('The session offers full access as a switch, and nothing read-only');
      (document.querySelector('.cb-access') as HTMLButtonElement).click();
      await waitUntil(()=>!document.querySelector('.dn-menu'),'access menu closed');
      // Moving between accounts is off until the user ticks it. Everything below that uses tk2 needs the tick.
      const switching=()=>document.querySelector<HTMLButtonElement>('.dn-menu [role="switch"]');
      const switched=()=>switching()?.getAttribute('aria-checked')==='true';
      (document.querySelector('.dn-plus') as HTMLButtonElement).click();
      await waitUntil(()=>!!switching(),'the switch under the message box');
      if(switched()||session(id)!.autoSwitch)throw Error('Switching accounts must start off');
      switching()!.click();
      await waitUntil(()=>switched()&&session(id)?.autoSwitch===true,'the tick turns switching on');
      (document.querySelector('.dn-plus') as HTMLButtonElement).click();
      await waitUntil(()=>!document.querySelector('.dn-menu'),'the menu closes');
      const start=requests.length,rows=stored().length;
      const job=run(id);
      await waitUntil(()=>!!mine(),'lead request');
      const lead=mine()!;
      if(lead.request.text!=='Chia việc kiểm thử và rà soát cho các tài khoản')throw Error('The prompt must reach the AI word for word');
      if(lead.request.access!=='agent'||lead.request.slot!=='tk1')throw Error('Lead scope');
      const context=String(lead.request.context||'');
      if(!context.startsWith('[DNMINH Workspace')||!context.includes('tk2')||!context.includes('"delegate"')||context.includes('@example.test'))
        throw Error('The AI must be told what it can use, without personal data');
      hubEvent(lead,{type:'activity',state:'started',text:'$ git status --short',item:'c1',detail:'Tại C:/example'});
      hubEvent(lead,{type:'activity',state:'ended',text:'',item:'c1',detail:' M src/app.ts'});
      hubEvent(lead,{type:'approval',ticket:'ticket-1',text:'$ npm install\nTại C:/example'});
      await waitUntil(()=>document.querySelectorAll('.dh-approval button').length===3,'three answers to an approval');
      (document.querySelectorAll('.dh-approval button')[1] as HTMLButtonElement).click();
      await waitUntil(()=>decisions.length===1,'decision sent');
      if(decisions[0].ticket!=='ticket-1'||decisions[0].approve!==true||decisions[0].always!==true)throw Error('Decision');
      hubEvent(lead,{type:'decision',text:'Đã cho phép đến hết lượt'});
      await waitUntil(()=>!document.querySelector('.dh-approval'),'approval closed');
      // A question from the AI: pick one of its answers, or type your own.
      hubEvent(lead,{type:'approval',ticket:'ticket-2',text:'Kiểm thử\nChạy bộ kiểm thử nào?',free:true,
        options:[{label:'Nhanh',detail:'Chỉ kiểm thử đơn vị'},{label:'Đầy đủ',detail:'Cả kiểm thử giao diện'}]});
      await waitUntil(()=>document.querySelectorAll('.dh-question .dh-options button').length===2,'the answers the AI offers');
      // Lets the scenario script look at the question before it is answered.
      await (window as any).fixturePause?.('question');
      if(session(id)!.step!=='Chờ bạn trả lời'||!document.querySelector('.dh-question input'))throw Error('A question must take a typed answer too');
      (document.querySelectorAll('.dh-question .dh-options button')[1] as HTMLButtonElement).click();
      await waitUntil(()=>decisions.length===2,'answer sent');
      if(decisions[1].ticket!=='ticket-2'||decisions[1].approve!==true||decisions[1].answer!=='Đầy đủ'||decisions[1].always!==false)throw Error('Answer');
      hubEvent(lead,{type:'decision',text:'Đã trả lời: Đầy đủ'});
      await waitUntil(()=>!document.querySelector('.dh-approval'),'question closed');
      hubEvent(lead,{type:'approval',ticket:'ticket-3',text:'Mã truy cập máy chủ thử nghiệm?',options:[],free:true,secret:true});
      await waitUntil(()=>!!document.querySelector('.dh-question input[type=password]'),'a secret answer is typed hidden');
      (Array.from(document.querySelectorAll('.dh-question button')).find(b=>b.textContent==='Bỏ qua') as HTMLButtonElement).click();
      await waitUntil(()=>decisions.length===3,'question skipped');
      if(decisions[2].ticket!=='ticket-3'||decisions[2].approve!==false||'answer' in decisions[2])throw Error('Skip');
      hubEvent(lead,{type:'decision',text:'Đã bỏ qua câu hỏi'});
      await waitUntil(()=>!document.querySelector('.dh-approval'),'skipped question closed');
      answer(lead,'Tôi chia làm hai phần.\n\n'+block({delegate:[
        {title:'Kiểm thử',task:'Chạy npm test và báo lỗi',account:'tk2',access:'full'},{title:'Rà soát',task:'Xem diff và nêu rủi ro',access:'read'}]}));
      await waitUntil(()=>openRuns.filter(r=>r.request.id!==id).length===2,'two delegated sessions');
      const workers=openRuns.filter(r=>r.request.id!==id);
      const tester=workers.find(r=>r.request.text.includes('Chạy npm test'))!;
      const reviewer=workers.find(r=>r.request.text.includes('Xem diff'))!;
      if(!tester||!reviewer||tester.request.slot!=='tk2')throw Error('The account the AI named must be used');
      if(tester.request.access!=='agent')throw Error('A delegated session cannot exceed the access of the one that asked');
      if(reviewer.request.access!=='read')throw Error('The AI narrows a piece of work to reading');
      const given=stored().filter(r=>r.branch);
      if(given.length!==2||given.some(r=>r.access!=='agent')||given.map(r=>r.assigned).sort().join()!=='agent,read')
        throw Error('A session keeps what the user granted, the work keeps what the AI chose: '+JSON.stringify(given.map(r=>[r.access,r.assigned])));
      await waitUntil(()=>Array.from(document.querySelectorAll('.dn-team .l-row__subtitle')).some(e=>e.textContent!.includes('chỉ đọc')),'the access the AI chose is shown');
      const brief=String(tester.request.context);
      if(!brief.startsWith('[DNMINH Workspace')||!brief.includes('Phiên chính')||!brief.includes('Chia việc kiểm thử và rà soát')||brief.includes('"delegate"'))
        throw Error('A delegated session knows who asked and why, and does not delegate further: '+brief.slice(0,300));
      if(stored().length!==rows+2||!document.querySelector('.dh-msg.note'))throw Error('Delegated sessions and the Workspace note must be visible');
      answer(tester,'Đạt 12/12 kiểm thử.');
      answer(reviewer,'Không thấy rủi ro.');
      await waitUntil(()=>!!mine(),'results returned to the lead');
      const back=mine()!;
      for(const part of ['[DNMINH Workspace · kết quả','Đạt 12/12 kiểm thử.','Không thấy rủi ro.','Kiểm thử','Rà soát'])
        if(!back.request.text.includes(part))throw Error('Missing in results: '+part);
      if(back.request.thread!=='11111111-1111-4111-8111-111111111111')throw Error('The lead must continue its own conversation');
      answer(back,'Tổng kết: kiểm thử đạt, không có rủi ro.\n\n'+block({title:'Kiểm thử và rà soát'}));
      if(await job!=='Tổng kết: kiểm thử đạt, không có rủi ro.')throw Error('Final answer');
      const log=session(id)!.log.map(l=>l.type);
      if(log.join()!=='you,reply,note,reply'||session(id)!.title!=='Kiểm thử và rà soát')throw Error('Conversation '+log.join());
      if(requests.length!==start+4)throw Error('Exactly four provider calls were expected');

      // Finding and opening a project when the prompt asks for it.
      patch(id,{draft:'Mở repo shop rồi xem README'});
      const moving=run(id);
      await waitUntil(()=>!!mine(),'find request');
      answer(mine()!,block({find:'shop'}));
      await waitUntil(()=>!!mine(),'find result');
      if(!mine()!.request.text.includes('C:/code/shop'))throw Error('Search results must return to the AI');
      answer(mine()!,block({open:'C:/code/shop'}));
      await waitUntil(()=>!!mine(),'open result');
      if(mine()!.request.folder!=='C:/code/shop'||session(id)!.folder!=='C:/code/shop')throw Error('The session must move to the folder the AI opened');
      answer(mine()!,'Đã mở shop.');
      if(await moving!=='Đã mở shop.')throw Error('Open answer');

      // An account that runs out hands the conversation to the next one.
      patch(id,{draft:'Làm tiếp phần còn lại'});
      const before=requests.length;
      const handed=run(id);
      await waitUntil(()=>!!mine(),'request before hand-over');
      refuse(mine()!,"Codex · failed You've hit your usage limit. Try again later.");
      await waitUntil(()=>!!mine(),'request after hand-over');
      const next=mine()!;
      if(next.request.slot!=='tk2'||session(id)!.key!=='tk2'||next.request.thread)throw Error('The next account must take over with a new conversation');
      if(!next.request.text.includes('Tin nhắn hiện tại của người dùng:\nLàm tiếp phần còn lại')||!next.request.text.includes('Đã mở shop.'))
        throw Error('The hand-over must carry the conversation');
      answer(next,'Đã làm tiếp.','44444444-4444-4444-8444-444444444444');
      if(await handed!=='Đã làm tiếp.'||requests.length!==before+2)throw Error('Hand-over answer');
      if(!session(id)!.log.some(l=>l.type==='note'&&l.text.includes('Chuyển từ TK1 sang TK2')))throw Error('The hand-over must be shown');

      // Every account runs out. The Workspace names the first one to come back, and one click picks the work up then.
      const soon=Math.floor(Date.now()/1000)+1800;
      Object.assign(spent,{tk2:soon,tk1:soon+1800});
      const alarms=ops().alarms?.length||0;
      patch(id,{draft:'Viết nốt báo cáo'});
      const stuck=run(id);
      await waitUntil(()=>!!mine(),'request before every account runs out');
      refuse(mine()!,"Codex · failed You've hit your usage limit. Try again later.");
      await waitUntil(()=>mine()?.request.slot==='tk1','the other account is tried first');
      refuse(mine()!,"Codex · failed You've hit your usage limit. Try again later.");
      if(await stuck!==undefined)throw Error('Nobody could answer');
      const reset=session(id)!.quotaBack;
      if(reset?.key!=='tk2'||reset.at!==soon*1000)throw Error('The first account to come back must be named: '+JSON.stringify(reset));
      if(session(id)!.draft!=='Viết nốt báo cáo')throw Error('A message nobody answered returns to the composer');
      const offer=()=>Array.from(document.querySelectorAll('.tm-low')).find(b=>b.textContent!.includes('Hẹn làm tiếp')) as HTMLButtonElement|undefined;
      await waitUntil(()=>!!offer(),'offer to continue when quota is back');
      await (window as any).fixturePause?.('quota');
      offer()!.click();
      await waitUntil(()=>(ops().alarms?.length||0)===alarms+1,'continuation scheduled');
      const later=ops().alarms![alarms];
      if(later.session!==id||later.due!==soon*1000+60000||later.interval!==0||later.text!=='Viết nốt báo cáo'||session(id)!.draft||session(id)!.quotaBack||offer())
        throw Error('The continuation must carry the message and wait for the quota: '+JSON.stringify(later));
      changeReminder(later.id);
      for(const slot of Object.keys(spent))delete spent[slot];
      return flushed();
    },
    // The message box as the CLIs have it: "/" for commands, "@" for files, ↑ for earlier
    // messages, Esc Esc to stop, and the commands that reach saved conversations.
    async verifyComposer(){
      const id=JSON.parse(localStorage.getItem('dnminh.agentHub.layout.v1')!).sessions[0].id;
      const waitUntil=async (condition:()=>boolean,what:string)=>{
        for(let n=0;n<200&&!condition();n++)await new Promise(resolve=>setTimeout(resolve,30));
        if(!condition())throw Error('Timed out: '+what+' · '+session(id)?.step+' · '+JSON.stringify({draft:session(id)?.draft,
          list:Array.from(document.querySelectorAll('.dn-suggest button'),b=>(b.getAttribute('aria-selected')==='true'?'>':'')+b.querySelector('b')?.textContent),
          focused:document.activeElement===document.querySelector('.dh-pane textarea'),boxes:document.querySelectorAll('.dh-pane textarea').length}));
      };
      const mine=()=>openRuns.find(r=>r.request.id===id);
      const box=()=>document.querySelector<HTMLTextAreaElement>('.dh-pane textarea')!;
      const write=(text:string)=>{
        const el=box();el.focus();
        Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value')!.set!.call(el,text);
        el.setSelectionRange(text.length,text.length);
        el.dispatchEvent(new Event('input',{bubbles:true}));
      };
      const key=(name:string,more:KeyboardEventInit={})=>box().dispatchEvent(new KeyboardEvent('keydown',{key:name,bubbles:true,cancelable:true,...more}));
      const offered=()=>Array.from(document.querySelectorAll('.dn-suggest button b'),b=>b.textContent);
      const did=(action:string)=>hubCalls.filter(c=>c.action===action);
      // A picture taken from outside takes the focus away, which closes the list as it should. Coming back opens it again.
      const pause=async (name:string)=>{await (window as any).fixturePause?.(name);box()?.dispatchEvent(new FocusEvent('focusin',{bubbles:true}))};
      patch(id,{folder:'C:/code/shop',thread:undefined,log:[],draft:'',sendMode:undefined});
      changeView('agents');zoom(id);
      await waitUntil(()=>!!box(),'the message box');

      // "/" lists the commands, typing narrows the list and Enter runs the chosen one.
      write('/');
      await waitUntil(()=>offered().length===8,'commands after "/"');
      if(offered().join(' ')!=='/new /clear /compact /resume /rewind /export /model /help')throw Error('Commands: '+offered());
      await pause('slash');
      await waitUntil(()=>offered().length===8,'the commands are back when the window is');
      // A pointer resting where the list opens does not choose a row; one that really moves does.
      const row=(n:number)=>document.querySelectorAll<HTMLButtonElement>('.dn-suggest button')[n];
      const chosen=()=>document.querySelector('.dn-suggest button[aria-selected=true] b')?.textContent;
      for(let n=0;n<2;n++)row(3).dispatchEvent(new MouseEvent('mousemove',{bubbles:true,clientX:300,clientY:300}));
      key('ArrowDown');
      await waitUntil(()=>chosen()==='/clear','the keyboard chooses under a resting pointer: '+chosen());
      row(3).dispatchEvent(new MouseEvent('mousemove',{bubbles:true,clientX:301,clientY:300}));
      await waitUntil(()=>chosen()==='/resume','a moving pointer chooses: '+chosen());
      write('/he');
      await waitUntil(()=>offered().join()==='/help','commands narrowed');
      key('Enter');
      await waitUntil(()=>document.querySelectorAll('.dn-keys dt code').length===8&&session(id)!.draft==='','the sheet of commands and keys');
      document.querySelector<HTMLButtonElement>('[aria-modal="true"] button[aria-label="Đóng"]')!.click();
      await waitUntil(()=>!document.querySelector('.dn-keys'),'the sheet closes');
      // A message that only starts like a command is not one.
      write('/new rồi làm lại');
      await new Promise(resolve=>setTimeout(resolve,60));
      if(document.querySelector('.dn-suggest'))throw Error('A sentence is not a command');

      // "@" finds files of the project; Enter puts the path where the word was.
      write('Sửa lỗi trong @ord');
      await waitUntil(()=>offered().includes('OrdersTable.tsx'),'files after "@"');
      if(did('files').at(-1)!.query!=='ord'||did('files').at(-1)!.folder!=='C:/code/shop')throw Error('File search request');
      await pause('files');
      await waitUntil(()=>offered().includes('OrdersTable.tsx'),'the list is back when the window is');
      key('ArrowDown');
      await waitUntil(()=>document.querySelector('.dn-suggest button[aria-selected=true] b')?.textContent==='OrdersTable.tsx','the second file is chosen');
      key('Enter');
      await waitUntil(()=>session(id)!.draft==='Sửa lỗi trong src/pages/OrdersTable.tsx ','the path in the message: '+session(id)!.draft);
      if(document.querySelector('.dn-suggest'))throw Error('The list closes after a choice');

      // Sent as typed. The turn's id is kept with the message, and the conversation gets the session's name.
      write('Sửa lỗi trong src/pages/OrdersTable.tsx rồi chạy kiểm thử');
      key('Enter');
      await waitUntil(()=>!!mine(),'the message is sent');
      if(mine()!.request.text!=='Sửa lỗi trong src/pages/OrdersTable.tsx rồi chạy kiểm thử'||!mine()!.request.title)throw Error('Request: '+JSON.stringify(mine()!.request));
      hubEvent(mine()!,{type:'turn',text:'0193bbbb-0000-7000-8000-0000000000bb'});
      // Esc once only warns; the second press stops the turn.
      const stopsBefore=stopCount;
      key('Escape');
      await new Promise(resolve=>setTimeout(resolve,60));
      if(!session(id)!.running||!document.querySelector('.dh-toast')?.textContent?.includes('Esc lần nữa'))throw Error('One Esc must not stop the turn');
      hubEvent(mine()!,{type:'activity',state:'started',item:'c1',kind:'command',text:'$ npm test'});
      hubEvent(mine()!,{type:'activity',state:'ended',item:'c1',kind:'command',text:'',detail:'2 passed'});
      answer(mine()!,'Đã sửa và kiểm thử **đạt**.','77777777-7777-4777-8777-777777777777');
      await waitUntil(()=>!session(id)!.running&&session(id)!.log.length===2,'the answer');
      if(session(id)!.log[0].turn!=='0193bbbb-0000-7000-8000-0000000000bb'||stopCount!==stopsBefore)throw Error('Turn id on the message');
      if(!did('notify').some(c=>String(c.title).startsWith('Đã xong · ')))throw Error('A finished turn is announced outside the window');

      // ↑ brings back what was sent, ↓ returns to the empty box, and typed text is never replaced.
      key('ArrowUp');
      await waitUntil(()=>session(id)!.draft==='Sửa lỗi trong src/pages/OrdersTable.tsx rồi chạy kiểm thử','recall with ↑');
      key('ArrowDown');
      await waitUntil(()=>session(id)!.draft==='','back to the empty box with ↓');
      write('đang gõ');key('ArrowUp');
      await new Promise(resolve=>setTimeout(resolve,60));
      if(session(id)!.draft!=='đang gõ')throw Error('↑ replaced typed text');
      write('');

      // A sent message can be copied, written again, or the conversation taken back to it.
      const actions=Array.from(document.querySelectorAll('.dh-msg.you .dh-mine button'),b=>b.getAttribute('aria-label'));
      if(actions.join('|')!=='Sao chép tin nhắn|Soạn lại tin này|Sửa từ đây')throw Error('Message actions: '+actions);

      // /export writes the conversation with its steps to a file the person picks.
      write('/export');key('Enter');
      await waitUntil(()=>did('export').length===1,'export');
      const file=did('export')[0];
      if(!String(file.text).startsWith('# ')||!file.text.includes('## Bạn')||!file.text.includes('$ npm test')||!file.text.includes('2 passed')||!file.text.includes('Đã sửa và kiểm thử'))
        throw Error('Exported file: '+file.text);
      await waitUntil(()=>!!document.querySelector('.dh-toast')?.textContent?.includes('Đã xuất hội thoại ra tệp .md'),'where the file went');
      // The same export is in the menu of the session.
      document.querySelector<HTMLButtonElement>('.dn-session-menu')!.click();
      await waitUntil(()=>!!document.querySelector('.dh-export'),'the menu of the session');
      document.querySelector<HTMLButtonElement>('.dh-export')!.click();
      // The third line says when it was written, to the second.
      const written=(text:string)=>text.split('\n').filter((_,at)=>at!==2).join('\n');
      await waitUntil(()=>did('export').length===2&&written(did('export')[1].text)===written(file.text),'export from the button');

      // /rewind takes the last turn out of the AI's memory and gives the message back to be changed.
      write('/rewind');key('Enter');
      await waitUntil(()=>did('rewind').length===1&&session(id)!.log.length===0,'rewind');
      const undone=did('rewind')[0];
      if(undone.turn!=='0193bbbb-0000-7000-8000-0000000000bb'||undone.thread!=='77777777-7777-4777-8777-777777777777'||session(id)!.draft!=='Sửa lỗi trong src/pages/OrdersTable.tsx rồi chạy kiểm thử'||!session(id)!.thread)
        throw Error('Rewind: '+JSON.stringify([undone,session(id)!.draft]));
      write('');

      // /resume lists what the CLI saved for this folder and opens the chosen conversation with its history.
      write('/res');
      await waitUntil(()=>offered().join()==='/resume','resume offered');
      key('Enter');
      await waitUntil(()=>document.querySelectorAll('.dn-saved button').length===3,'saved conversations');
      if(did('threads').at(-1)!.folder!=='C:/code/shop')throw Error('Saved conversations are asked for this folder');
      await pause('resume');
      document.querySelector<HTMLButtonElement>('.dn-saved button')!.click();
      await waitUntil(()=>session(id)!.log.length===2,'the saved conversation opens');
      const opened=session(id)!;
      if(opened.thread!=='0193aaaa-0000-7000-8000-000000000001'||opened.title!=='Thêm trang đơn hàng'||opened.log[0].turn!=='0193bbbb-0000-7000-8000-000000000001'||opened.log[1].type!=='reply')
        throw Error('Resumed conversation: '+JSON.stringify(opened.log));
      patch(id,{draft:'Làm tiếp'});
      const next=run(id);
      await waitUntil(()=>!!mine(),'the next turn of the resumed conversation');
      // It continues that conversation, and the AI is told its surroundings again because this app never briefed it.
      if(mine()!.request.thread!=='0193aaaa-0000-7000-8000-000000000001'||!String(mine()!.request.context||'').startsWith('[DNMINH Workspace'))throw Error('Resumed turn: '+JSON.stringify(mine()!.request));
      answer(mine()!,'Tiếp tục đây.','0193aaaa-0000-7000-8000-000000000001');
      await next;

      // Ctrl O switches between the full and the short transcript, for every session.
      if(document.querySelector('.dn-progress ol'))throw Error('A finished turn must start as one line');
      key('o',{ctrlKey:true});
      await waitUntil(()=>localStorage.getItem('dnminh.agentHub.steps.v1')==='full','the full transcript');
      key('o',{ctrlKey:true});
      await waitUntil(()=>localStorage.getItem('dnminh.agentHub.steps.v1')==='brief'&&!document.querySelector('.dn-progress ol'),'the short transcript again');
      return true;
    },
    // What a terminal session does without asking the AI: a message added
    // mid-turn, /compact and /new.
    async verifyCommands(){
      const id=JSON.parse(localStorage.getItem('dnminh.agentHub.layout.v1')!).sessions[0].id;
      const waitUntil=async (condition:()=>boolean,what:string)=>{
        for(let n=0;n<200&&!condition();n++)await new Promise(resolve=>setTimeout(resolve,30));
        if(!condition())throw Error('Timed out: '+what+' · '+session(id)?.step);
      };
      const stored=()=>JSON.parse(localStorage.getItem('dnminh.agentHub.layout.v1')!).sessions.find((r:{id:string})=>r.id===id) as Record<string,any>;
      const mine=()=>openRuns.find(r=>r.request.id===id);
      const type=(text:string)=>{patch(id,{draft:text});sendChat(session(id)!)};
      changeView('agents');zoom(id);
      patch(id,{draft:'Xin chào'});
      const hello=run(id);
      await waitUntil(()=>!!mine(),'first request');
      answer(mine()!,'Chào bạn.','66666666-6666-4666-8666-666666666666');
      await hello;
      const thread=session(id)!.thread,account=session(id)!.key;
      if(thread!=='66666666-6666-4666-8666-666666666666'||session(id)!.sendMode)throw Error('The scenario needs a conversation, and joining the running turn is the default');

      // Typed while the AI works: the running turn takes it in, and no second call is made.
      let start=requests.length;
      patch(id,{draft:'Liệt kê các tệp đã đổi'});
      const working=run(id);
      await waitUntil(()=>!!mine(),'request to add to');
      const turn=mine()!;
      hubEvent(turn,{type:'delta',text:'Đang xem'});
      type('Chỉ xem thư mục src');
      await waitUntil(()=>steers.length===1,'message sent to the running turn');
      if(steers[0].id!==id||steers[0].text!=='Chỉ xem thư mục src'||session(id)!.draft||session(id)!.queuedMessages?.length)throw Error('Steer request');
      await waitUntil(()=>!!document.querySelector('.tm-steering'),'the added message waits in view');
      await (window as any).fixturePause?.('steer');
      hubEvent(turn,{type:'steered',text:'Chỉ xem thư mục src'});
      hubEvent(turn,{type:'clear',text:''});
      await waitUntil(()=>!document.querySelector('.tm-steering'),'the added message joined the conversation');
      answer(turn,'Trong src có 2 tệp đã đổi.',thread);
      if(await working!=='Trong src có 2 tệp đã đổi.'||requests.length!==start+1)throw Error('One call must answer both messages');
      if(session(id)!.log.slice(-3).map(l=>l.type+':'+l.text).join('|')!=='you:Liệt kê các tệp đã đổi|you:Chỉ xem thư mục src|reply:Trong src có 2 tệp đã đổi.')
        throw Error('Conversation after a message added mid-turn: '+JSON.stringify(session(id)!.log.slice(-3)));

      // Added too late for the turn to take in: it goes out as the next message by itself.
      start=requests.length;
      patch(id,{draft:'Chạy kiểm thử'});
      const first=run(id);
      await waitUntil(()=>!!mine(),'request that ends early');
      type('Rồi tóm tắt kết quả');
      await waitUntil(()=>steers.length===2,'late message sent');
      answer(mine()!,'Kiểm thử đạt.',thread);
      await first;
      await waitUntil(()=>!!mine(),'the late message becomes the next turn');
      if(mine()!.request.text!=='Rồi tóm tắt kết quả'||mine()!.request.thread!==thread||session(id)!.steering?.length)throw Error('Late message');
      answer(mine()!,'Tất cả đều đạt.',thread);
      await waitUntil(()=>!session(id)!.running&&requests.length===start+2,'late message answered');

      // /compact is the CLI's own command, not a message for the AI.
      start=requests.length;
      if(!stored().briefed)throw Error('The conversation already holds what the Workspace told the AI');
      type('/compact');
      await waitUntil(()=>!!mine(),'compact request');
      const packing=mine()!;
      if(packing.request.compact!==true||packing.request.text!=='/compact'||packing.request.thread!==thread)throw Error('Compact request');
      hubEvent(packing,{type:'status',text:'Đang nén hội thoại'});
      hubEvent(packing,{type:'compacted',text:''});
      answer(packing,'Đã nén hội thoại. Các lượt sau dùng bản tóm tắt thay cho toàn bộ nội dung cũ.',thread);
      await waitUntil(()=>!session(id)!.running,'compact finished');
      const last=session(id)!.log.slice(-2);
      if(last[0].text!=='/compact'||last[1].type!=='note'||!last[1].text.startsWith('Đã nén hội thoại')||requests.length!==start+1)throw Error('Compact result');
      if(stored().briefed||stored().thread!==thread)throw Error('After compacting the conversation stays and the context is sent again');
      patch(id,{draft:'Tiếp tục'});
      const after=run(id);
      await waitUntil(()=>!!mine(),'turn after compact');
      if(!String(mine()!.request.context||'').startsWith('[DNMINH Workspace')||mine()!.request.compact)throw Error('The first turn after compacting carries the context again');
      answer(mine()!,'Tiếp tục đây.',thread);
      await after;

      // Commands wait for the running turn instead of being sent to the AI as text.
      patch(id,{draft:'Việc dài'});
      const long=run(id);
      await waitUntil(()=>!!mine(),'long turn');
      start=requests.length;
      type('/new');
      if(steers.length!==2||session(id)!.draft!=='/new'||!session(id)!.thread)throw Error('A command typed mid-turn must wait');
      answer(mine()!,'Xong việc dài.',thread);
      await long;

      // /new keeps the session and its settings and starts an empty conversation.
      patch(id,{draft:''});
      type('/new');
      const empty=session(id)!;
      if(empty.thread||empty.log.length||empty.draft||empty.context||empty.running||requests.length!==start)throw Error('New conversation: '+JSON.stringify([empty.thread,empty.log.length,empty.draft]));
      if(stored().thread||stored().briefed||stored().folder!=='C:/code/shop'||stored().key!==account)throw Error('A new conversation keeps the account and the folder');
      await waitUntil(()=>!document.querySelector('.dh-msg'),'empty conversation in view');
      patch(id,{draft:'Bắt đầu lại'});
      const again=run(id);
      await waitUntil(()=>!!mine(),'first turn of the new conversation');
      if(mine()!.request.thread||!String(mine()!.request.context||'').startsWith('[DNMINH Workspace')||mine()!.request.text!=='Bắt đầu lại')throw Error('First turn of a new conversation');
      answer(mine()!,'Chào lại.','55555555-5555-4555-8555-555555555555');
      if(await again!=='Chào lại.'||session(id)!.thread!=='55555555-5555-4555-8555-555555555555'||session(id)!.title!=='Bắt đầu lại')throw Error('New conversation answer');

      // Typed while sub-sessions work: the lead reads it together with their results.
      const block=(value:unknown)=>'```dnminh\n'+JSON.stringify(value)+'\n```';
      patch(id,{draft:'Nhờ tài khoản khác đếm số tệp'});
      const shared=run(id);
      await waitUntil(()=>!!mine(),'lead request for a delegation');
      start=requests.length;
      answer(mine()!,block({delegate:[{title:'Đếm tệp',task:'Đếm số tệp trong src'}]}),'55555555-5555-4555-8555-555555555555');
      await waitUntil(()=>openRuns.some(r=>r.request.id!==id),'sub-session at work');
      const worker=openRuns.find(r=>r.request.id!==id)!;
      type('Chỉ đếm tệp .ts');
      if(steers.length!==2||session(id)!.queuedMessages?.length!==1||session(id)!.draft)throw Error('Between two calls a message waits for the next one');
      answer(worker,'Có 14 tệp.');
      await waitUntil(()=>!!mine(),'results back at the lead');
      const report=String(mine()!.request.text);
      if(!report.includes('Có 14 tệp.')||!report.endsWith('Đây là lời người dùng:\nChỉ đếm tệp .ts'))throw Error('The added message must travel with the results: '+report.slice(-200));
      if(session(id)!.queuedMessages?.length||session(id)!.log.slice(-1)[0].text!=='Chỉ đếm tệp .ts')throw Error('The added message joins the conversation');
      // While the AI works, the send menu offers the three ways a message can go.
      (document.querySelector('.cb-send') as HTMLButtonElement).click();
      await waitUntil(()=>!!document.querySelector('.dn-menu'),'send menu');
      const ways=Array.from(document.querySelectorAll('.dn-menu .l-row--pick')).map(b=>[b.querySelector('.l-row__title')!.textContent,b.getAttribute('aria-current')]);
      if(JSON.stringify(ways.slice(0,3))!==JSON.stringify([['Đưa vào lượt đang chạy','true'],['Xếp sau lượt này',null],['Ngắt rồi gửi',null]]))throw Error('Send menu: '+JSON.stringify(ways));
      await (window as any).fixturePause?.('send');
      (document.querySelector('.cb-send') as HTMLButtonElement).click();
      await waitUntil(()=>!document.querySelector('.dn-menu'),'send menu closed');
      answer(mine()!,'Có 9 tệp .ts.','55555555-5555-4555-8555-555555555555');
      if(await shared!=='Có 9 tệp .ts.'||requests.length!==start+2)throw Error('The added message must not cost a call of its own');
      return flushed();
    },
    async verifySnapshot(){
      const text='Thông tin thử nghiệm';
      if(!persist({notes:{demo:text}})||!await flushed()||!await backupOps())return false;
      if(!persist({notes:{}})||!await flushed()||!await recoverOps())return false;
      const {readBoard}=await import('../../src/pages/agentHub/recovery');
      return JSON.parse(await readBoard()).notes.demo===text&&!JSON.stringify(localStorage).includes(text);
    }
  });
  root.render(<div style={{width:'min(640px,100%)',margin:'auto',containerType:'inline-size'}}>
    <p>{prompt.text}</p><TurnProgress prompt={prompt} follow={()=>{}}/>
  </div>);
}});

function FixtureApp() {
  const [visible, setVisible] = useState(true);
  const [closeVisible, setCloseVisible] = useState(false);
  const [linkVisible, setLinkVisible] = useState(false);
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  setPageVisible = setVisible;
  setCloseDialogVisible = setCloseVisible;
  setLinkPageVisible = setLinkVisible;
  useEffect(() => {
    const navigate = (event: Event) => {
      if ((event as CustomEvent).detail === 'ai-browser') { setLinkVisible(false); setVisible(true); }
    };
    window.addEventListener('app-request-navigate', navigate);
    return () => window.removeEventListener('app-request-navigate', navigate);
  }, []);
  return <div className="fixture-shell"><div className="fixture-search"><QuickSearch onGo={(place) => {document.body.dataset.navigated = place.page;}} onOpenSession={() => {}} onOpenLogViewer={() => {}} /></div><div className="ai-browser-header" ref={setSlot} /><HeadingSlot.Provider value={slot}>{linkVisible
    ? <section className="fixture-codex-links"><h2>Tài khoản Codex minh họa</h2><CodexChatGptProfileAction accountId="fixture-codex-account" email="codex-fixture@example.invalid" className="btn btn-secondary" /></section>
    : visible && <AiBrowserPage />}</HeadingSlot.Provider>{closeVisible && <CloseConfirmDialog trayVisible onClose={() => setCloseVisible(false)} />}<p className="fixture-note">Bản kiểm thử giao diện · Hồ sơ và liên kết minh họa</p></div>;
}

void i18n.use(initReactI18next).init({
  lng: 'vi', fallbackLng: 'en', interpolation: { escapeValue: false },
  resources: { vi: { translation: { aiBrowser: vi.aiBrowser, nav: vi.nav, common: vi.common, closeDialog: vi.closeDialog } }, en: { translation: { aiBrowser: en.aiBrowser, nav: en.nav, common: en.common, closeDialog: en.closeDialog } } },
}).then(() => {
  createRoot(document.getElementById('root')!).render(
    <React.StrictMode><I18nextProvider i18n={i18n}><FixtureApp /></I18nextProvider></React.StrictMode>,
  );
});
