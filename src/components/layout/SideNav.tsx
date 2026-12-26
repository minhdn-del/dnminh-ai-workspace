import {version as workspaceVersion} from '../../../package.json';
import { memo, useCallback, useEffect, useState, type ReactNode } from 'react';
import {
  Blocks, ChevronDown, FileText, FolderClosed, FolderPlus, Globe2, KeyRound, LayoutGrid,
  PanelLeft, Settings2, ShieldCheck, ArrowUpCircle, PanelsTopLeft, Timer,
  Pin, ChevronRight, Crown,
} from 'lucide-react';
import type { Page } from '../../types/navigation';
import { PlatformSearch } from './PlatformSearch';
import { renderPlatformIcon } from '../../utils/platformMeta';
import { changeView,folder, kindOfKey, labelOf, short, useBoard, zoom, type Session } from '../../pages/agentHub/hub';
import { groupOf, phase, projectKey, railOrder, statusLabels } from '../../pages/agentHub/coordination';
import './workspace.css';

interface SideNavProps {
  page: Page;
  setPage: (page: Page) => void;
  onOpenPlatformLayout: () => void;
  easterEggClickCount: number;
  onEasterEggTriggerClick: () => void;
  hasBreakoutSession: boolean;
  updateActionState: 'hidden' | 'available' | 'downloading' | 'installing' | 'ready';
  updateProgress: number;
  onUpdateActionClick: () => void;
  updateRemindersEnabled: boolean;
  onOpenLogViewer: () => void;
}


const apps: [Page, string][] = [
  ['codex','Codex Desktop'],['claude','Claude Desktop'],['claude-cli','Claude Code'],
  ['overview','Antigravity'],['codex-api-service','Dịch vụ API Codex'],['t3code','T3 Code'],['zed','Zed'],
];

const SessionRow = memo(function SessionRow({id, label, provider, lead, leading, status, selected, open}: {
  id: string; label: string; provider: string; lead: boolean; leading: boolean;
  status: keyof typeof statusLabels; selected: boolean; open: (id: string) => void;
}) {
  const kind = provider === 'agy' ? 'antigravity' : provider === 'claude' ? 'claude_manager' : 'codex';
  const account = kind === 'codex' ? 'Codex ' + provider.toUpperCase() : kind === 'antigravity' ? 'Antigravity' : 'Claude Code';
  return (
    <button className={'ws-session' + (selected ? ' current' : '')} aria-current={selected || undefined}
      onClick={() => open(id)} title={(label || account) + ' · ' + statusLabels[status]}>
      {leading?<Crown className="ws-crown"/>:renderPlatformIcon(kind, 17)}
      <span>
        <strong>{label || account}</strong>
        <small className={'ws-phase ' + status}>
          {leading?<><b className="ws-crown">Điều phối</b><span>·</span></>:lead&&<><Pin size={11}/>Chính<span>·</span></>}
          <i className={status}/>{statusLabels[status]}
        </small>
      </span>
    </button>
  );
});

function ProjectTree({open}: {open:(id:string)=>void}) {
  const b=useBoard();
  const [frozen, freeze] = useState<string[]>();
  const [collapsed,fold] = useState<Record<string,boolean>>({});
  // A Claude session may run on an account whose key is an id: the row is told its provider, not that id.
  const item=(s:Session)=><SessionRow key={s.id} id={s.id} label={s.id===b.control?'★ '+(s.title||labelOf(s.key)):s.title}
    provider={kindOfKey(s.key)==='claude'?'claude':s.key} status={phase(s)} lead={!!s.lead} leading={s.job?.role==='lead'}
    selected={b.focus === s.id && b.view === 'agents'} open={open}/>;
  const groups=new Map<string,Session[]>();
  for(const s of b.sessions){
    const path = groupOf(s);
    const rows=groups.get(path) || [];
    rows.push(s);
    groups.set(path,rows);
  }
  if(b.folder && !b.sessions.some(s=>s.folder===b.folder) && !groups.has(projectKey(b.folder))) groups.set(projectKey(b.folder),[]);
  const hold = () => freeze(order => order ?? railOrder(b.sessions).map(s => s.id));
  return <div className="ws-projects" onPointerEnter={e => { if(e.pointerType === 'mouse') hold(); }}
    onPointerLeave={e => { if (!e.currentTarget.querySelector(':focus-visible')) freeze(undefined); }}
    onFocus={e => { if(e.target.matches(':focus-visible')) hold(); }}
    onBlur={e => {
      if (!e.currentTarget.matches(':hover') && !e.currentTarget.contains(e.relatedTarget)) freeze(undefined);
    }}>
    <div className="ws-section"><span>Dự án</span>
      <button title="Chọn dự án cho phiên mới" aria-label="Chọn dự án cho phiên mới" onClick={()=>folder()}><FolderPlus size={16}/></button>
    </div>
    {!groups.size && <button onClick={()=>folder()}><FolderClosed size={16}/><span>{b.refreshing?'Đang kết nối…':'Chọn thư mục'}</span></button>}
    {Array.from(groups,([key,rows]) => {
      const path = rows[0]?.folder ?? b.folder;
      return <div className="ws-project" key={key}>
        <div className="ws-project-name" title={path}><FolderClosed size={15}/><span>{rows[0]?.repo?.name||short(path)||'Chưa chọn dự án'}</span><small>{rows.length}</small></div>
        {railOrder(rows,frozen).filter(s=>!s.branch||!rows.some(p=>!p.branch&&p.id===s.branch?.owner)).map(s=>{
          const children=rows.filter(c=>c.branch?.owner===s.id);
          if(!children.length)return item(s);
          const batches=[...new Set(children.map(c=>c.branch!.batch))].reverse();
          return <div key={s.id} className="ws-tree">{item(s)}{batches.map((batch,index)=>{
            const branch=children.filter(c=>c.branch!.batch===batch);
            const attention=branch.some(c=>c.ticket||phase(c)==='error');
            const reveal=attention||branch.some(c=>c.id===b.focus);
            const closed=collapsed[batch]??(index>0&&!reveal);
            const count=branch.filter(c=>phase(c)==='accepted'||phase(c)==='reply').length;
            const label=branch[0].branch!.name;
            return <div key={batch} className={'ws-branch'+(attention?' alert':'')}>
              <button className="ws-fold" aria-expanded={!closed} title={label} onClick={()=>fold(p=>({...p,[batch]:!closed}))}>
                {closed?<ChevronRight/>:<ChevronDown/>}<span>{label}</span><small>{attention?'! ':''}{count}/{branch.length}</small>
              </button>
              {!closed&&<div className="ws-children">{railOrder(branch,frozen).map(item)}</div>}
            </div>
          })}</div>
        })}
      </div>;
    })}
  </div>;
}

export function SideNav({page,setPage,onOpenLogViewer,updateActionState,onUpdateActionClick,updateRemindersEnabled}:SideNavProps) {
  const [compact,toggle]=useState(()=>window.innerWidth <= 580 || localStorage.getItem('dnminh.workspace.compact')==='1');
  const [showTools,tools]=useState(false);
  useEffect(()=>{
    const visit=(event:Event)=>{
      const page=(event as CustomEvent<string>).detail;
      if(page==='codex'||page==='claude'||page==='ai-browser'||page==='claude-cli')setPage(page);
    };
    window.addEventListener('dn-hub-account-page',visit);
    return ()=>window.removeEventListener('dn-hub-account-page',visit);
  },[setPage]);
  const open = useCallback((id:string) => {
    zoom(id);
    setPage('agent-hub');
    if (window.innerWidth <= 580) toggle(true);
  },[setPage]);
  const link=(target:Page,label:string,icon:ReactNode)=><button key={target} title={label}
    aria-label={label} aria-current={target===page?'page':undefined}
    className={page===target?'current':''} onClick={()=>target==='agent-hub'?open(''):setPage(target)}>
    {icon}<span>{label}</span>
  </button>;
  return <nav className={'ws-rail'+(compact?' compact':'')} aria-label="Không gian làm việc">
    <div className="ws-brand">
      <svg viewBox="0 0 32 32" width="30" height="30" aria-hidden><path fill="#bda1ff" d="M2 6 14 1l14 7-12 6z"/><path fill="#8e64e5" d="M2 10l12 7v14L2 24z"/><path fill="#d9c9ff" d="m18 17 12-7v14l-12 7z"/><path fill="#312049" d="m6 17 4 2v5l-4-2z"/></svg>
      <span><b>DNMINH</b><small>AI Workspace {workspaceVersion}</small></span>
      <button aria-label={compact?'Mở rộng thanh bên':'Thu gọn thanh bên'} onClick={()=>{toggle(!compact);localStorage.setItem('dnminh.workspace.compact',compact?'0':'1')}}><PanelLeft size={17}/></button>
    </div>
    <div className="ws-nav">
      <div className="ws-search"><PlatformSearch showLabel={!compact} iconSize={16} onNavigate={setPage}/><kbd>Ctrl K</kbd></div>
      {link('agent-hub','Agent Hub',<LayoutGrid/>)}
      <button title="Tiện ích và MCP" aria-label="Tiện ích và MCP" onClick={()=>{setPage('agent-hub');changeView('connections')}}><Blocks/><span>Tiện ích và MCP</span></button>

      {link('ai-browser','Trình duyệt AI',<Globe2/>)}
    </div>
    <div className="ws-scroll">
      {!compact && <ProjectTree open={open}/>}
      <div className="ws-nav ws-tools">
        <button aria-expanded={showTools} title="Công cụ" aria-label="Công cụ" onClick={()=>{if(compact){toggle(false);localStorage.setItem('dnminh.workspace.compact','0');tools(true)}else tools(!showTools)}}>
          <Blocks/><span>Công cụ</span><ChevronDown className={showTools?'flipped':''}/>
        </button>
        {!compact && showTools && <div className="ws-extra">
          {apps.map(([target,label])=>link(target,label,<PanelsTopLeft/>))}
          {link('wakeup','Lịch tác vụ',<Timer/>)}
          {link('api-relay','Kho khóa API',<KeyRound/>)}
          {link('2fa','Quản lý 2FA',<ShieldCheck/>)}
        </div>}
      </div>
    </div>
    <div className="ws-nav ws-foot">
      {updateRemindersEnabled && updateActionState!=='hidden' && <button title="Cập nhật" onClick={onUpdateActionClick}><ArrowUpCircle/><span>Cập nhật</span></button>}
      <button title="Nhật ký hệ thống" aria-label="Nhật ký hệ thống" onClick={onOpenLogViewer}><FileText/><span>Nhật ký hệ thống</span></button>
      {link('settings','Cài đặt',<Settings2/>)}
    </div>
  </nav>
}
