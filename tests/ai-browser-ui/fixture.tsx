import '../../src/App.css';
import '../../src/pages/agentHub/hub.css';
import {AttachmentTray,ComposerFrame} from '../../src/pages/agentHub/AttachmentTray';
import {appendFiles,withoutFile,type DraftFiles} from '../../src/pages/agentHub/attachments';
import AgentHubPage from '../../src/pages/agentHub/AgentHubPage';
import {addReminder,changeReminder,pauseAutomation,patch,run,session,stop} from '../../src/pages/agentHub/hub';
import {ops,flushed,backupOps,recoverOps,persist,allowance} from '../../src/pages/agentHub/operations';
import {Message} from '../../src/pages/agentHub/Message';
import React, { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { TurnProgress } from '../../src/pages/agentHub/TurnProgress';
import { startProgress } from '../../src/pages/agentHub/activity';
import { createInstance } from 'i18next';
import { I18nextProvider, initReactI18next } from 'react-i18next';
import { AiBrowserPage } from '../../src/pages/AiBrowserPage';
import { PlatformSearch } from '../../src/components/layout/PlatformSearch';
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
const requests:Array<Record<string,unknown>>=[];
let completeHub:((v:unknown)=>void)|undefined;
let failConnect=false,stopCount=0;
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
            return new Promise(resolve=>{completeHub=resolve});
          case 'stop':
            stopCount++;
            completeHub?.({thread:'old',text:''});completeHub=undefined;
            return;
          case 'list':return {parallel:3,slots:['tk1','tk2'],codex:true,claude:false,agy:false};
          case 'profile':return {logged:true,email:request.slot+'@example.test',space:'Example',quota:[{used:20,minutes:300,reset:0}]};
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
    <div className="dh-chat" style={{flex:'none'}}>
      <div className="dh-msg you">So sánh tính năng chat bản 1.7 và 1.8 theo bảng.</div>
      <div className="dh-msg reply"><Message text={text}/></div>
    </div>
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
  feed.add('CEO','Đã giao 2 phần việc');
  feed.event('TK2',{type:'activity',state:'started',text:'Đọc tệp · main.rs',item:'item-1'});
  Object.assign(window,{turnFeed:feed});
  const root=createRoot(container);
  Object.assign(window,{showChat:()=>root.render(<ChatExample/>),
    showControl:()=>{container.className='';container.style.padding='0';root.render(<AgentHubPage/>)},
    boardReady:()=>ops().ready&&!ops().saving&&!ops().error,
    async verifyRuntime(){
      const id=JSON.parse(localStorage.getItem('dnminh.agentHub.layout.v1')!).sessions[0].id;
      const waitUntil=async (condition:()=>boolean)=>{
        for(let n=0;n<120&&!condition();n++)await new Promise(resolve=>setTimeout(resolve,30));
        if(!condition())throw Error('Hub runtime fixture timed out. Requests '+requests.length);
      };
      const a={slot:'tk1',kind:'codex' as const,logged:true,installed:true,email:'tk1@example.test',space:'Example'};
      patch(id,{folder:'C:/example',draft:'Write test',mode:'write'});
      const before=allowance();
      await run(id);
      if(requests.length||allowance()!==before)throw Error('Blocked turn must not spend a slot');
      patch(id,{mode:'read',draft:'First read'});
      failConnect=true;
      const first=run(id);
      await waitUntil(()=>!!session(id)?.step.startsWith('Kết nối lại'));
      await stop(session(id)!);
      await first;
      if(requests.length!==1||stopCount)throw Error('Stop did not cancel backoff');
      patch(id,{draft:'Try again'});
      failConnect=true;
      const second=run(id);
      await waitUntil(()=>!!completeHub);
      await stop(session(id)!);
      await second;
      if(Number(requests.length)!==3||Number(stopCount)!==1)throw Error('Live request missed stop');
      patch(id,{draft:'Read once',thread:'original',email:a.email,space:a.space});
      if(!addReminder(session(id)!,a,Date.now()+150,3600000,false,true))throw Error('Could not schedule');
      await waitUntil(()=>!!completeHub);
      const claimed=ops().alarms![0];
      changeReminder(claimed.id,true);
      if(!claimed.claimed||ops().alarms![0].active)throw Error('Claim replay');
      const sent=requests[3];
      if(sent.interactive||sent.thread||sent.purpose!=='schedule'||sent.mode!=='read')throw Error('Schedule scope');
      completeHub!({thread:'temporary',text:'ok password=example'});completeHub=undefined;
      await waitUntil(()=>!!ops().alarms?.[0].last);
      if(Number(requests.length)!==4||session(id)?.thread!=='original'||!ops().alarms![0].active)throw Error('Unexpected replay or thread replacement');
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
        await waitUntil(()=>!!completeHub);
        const claim=ops().alarms![0];
        pauseAutomation();pauseAutomation();changeReminder(claim.id,true);
        if(ops().alarms![0].active||!ops().alarms![0].claimed)throw Error('Premature reactivation');
        completeHub!({thread:'temporary',text:'completed during pause'});completeHub=undefined;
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
      }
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
  return <div className="fixture-shell"><div className="fixture-search"><PlatformSearch showLabel={false} iconSize={16} onNavigate={(page) => {document.body.dataset.navigated = page;}} /></div>{linkVisible
    ? <section className="fixture-codex-links"><h2>Tài khoản Codex minh họa</h2><CodexChatGptProfileAction accountId="fixture-codex-account" email="codex-fixture@example.invalid" className="btn btn-secondary" /></section>
    : visible && <AiBrowserPage />}{closeVisible && <CloseConfirmDialog trayVisible onClose={() => setCloseVisible(false)} />}<p className="fixture-note">Bản kiểm thử giao diện · Hồ sơ và liên kết minh họa</p></div>;
}

void i18n.use(initReactI18next).init({
  lng: 'vi', fallbackLng: 'en', interpolation: { escapeValue: false },
  resources: { vi: { translation: { aiBrowser: vi.aiBrowser, nav: vi.nav, common: vi.common, closeDialog: vi.closeDialog } }, en: { translation: { aiBrowser: en.aiBrowser, nav: en.nav, common: en.common, closeDialog: en.closeDialog } } },
}).then(() => {
  createRoot(document.getElementById('root')!).render(
    <React.StrictMode><I18nextProvider i18n={i18n}><FixtureApp /></I18nextProvider></React.StrictMode>,
  );
});
