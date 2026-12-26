import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { readGeneralConfig } from '../../utils/generalConfig';
import { Blocks, Globe2, ListChecks, MessageSquare, PanelLeft, Plus, SlidersHorizontal, UserRound } from 'lucide-react';
import { version } from '../../../package.json';
import type { Page } from '../../types/navigation';
import { changeView, openPanel, useBoard, zoom } from '../../pages/agentHub/hub';
import { approvalTarget } from '../../pages/agentHub/control';
import { BoardBadge } from '../../pages/agentHub/BoardBadge';
import { Button, Rail, SilkStrip, type RailItem } from '../../ui';
import { isReducedMotionEnabled } from '../../utils/reducedMotion';
import { claudePage, entryFrom, placeOf, placesIn, rememberClaudePage, sectionLabels, type Place, type Section } from './places';
import { HeadingNoteSlot, HeadingSlot } from './HeadingActions';
import { QuickSearch } from './QuickSearch';
import { SessionList } from './SessionList';
import { SilkBackdrop } from './SilkBackdrop';
import './workspace.css';

interface WorkspaceShellProps {
  page: Page;
  setPage: (page: Page) => void;
  onOpenLogViewer: () => void;
  children: ReactNode;
}

const icons: Record<Section, ReactNode> = {
  sessions: <MessageSquare />, work: <ListChecks />, accounts: <UserRound />,
  browser: <Globe2 />, tools: <Blocks />, settings: <SlidersHorizontal />,
};
const main: readonly Section[] = ['sessions', 'work', 'accounts', 'browser', 'tools'];
const listKey = 'dnminh.workspace.compact';

/** Whether the settings keep the API service among the account tabs. */
function useApiTabShown() {
  const [shown, setShown] = useState(true);
  useEffect(() => {
    let current = true;
    const read = () => void readGeneralConfig<{ codex_local_access_entry_visible?: boolean }>()
      .then((config) => { if (current) setShown(config.codex_local_access_entry_visible !== false); }, () => {});
    read();
    window.addEventListener('config-updated', read);
    return () => { current = false; window.removeEventListener('config-updated', read); };
  }, []);
  return shown;
}

/** Rail, page heading, session list and quick search around whatever page is open. */
export function WorkspaceShell({ page, setPage, onOpenLogViewer, children }: WorkspaceShellProps) {
  const b = useBoard();
  const place = placeOf(page, b.view);
  const { section } = place;
  const apiTabShown = useApiTabShown();
  const tabs = placesIn(section).filter((tab) => tab.id !== 'codex-api' || apiTabShown || tab === place);
  const [listOpen, setListOpen] = useState(() => window.innerWidth > 820 && localStorage.getItem(listKey) !== '1');
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const [noteSlot, setNoteSlot] = useState<HTMLElement | null>(null);
  // Each section reopens on the tab it was left on.
  const lastTab = useRef<Partial<Record<Section, Place>>>({});
  lastTab.current[section] = place;
  const entry = useRef<{ place: Place; from: [number, number] }>({ place, from: [0, 10] });
  if (entry.current.place !== place) entry.current = { place, from: entryFrom(entry.current.place, place) };

  // The line under the open tab glides over from the tab that was open before.
  const tabsRef = useRef<HTMLElement>(null);
  const lineRef = useRef<{ section: Section; left: number; width: number } | null>(null);
  useLayoutEffect(() => {
    const tab = tabsRef.current?.querySelector<HTMLElement>('[aria-current]');
    const old = lineRef.current;
    lineRef.current = tab ? { section, left: tab.offsetLeft, width: tab.offsetWidth } : null;
    if (!tab || old?.section !== section || isReducedMotionEnabled() || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    tab.animate(
      [{ transformOrigin: '0 0', transform: `translateX(${old.left - tab.offsetLeft}px) scaleX(${(old.width - 24) / (tab.offsetWidth - 24)})` }, { transformOrigin: '0 0', transform: 'none' }],
      { duration: 380, easing: 'cubic-bezier(0.16, 1, 0.3, 1)', pseudoElement: '::after' },
    );
  }, [place, section]);

  const go = useCallback((to: Place) => {
    if (to.view) changeView(to.view);
    setPage(to.id === 'claude' ? claudePage() : to.page);
  }, [setPage]);
  useEffect(() => rememberClaudePage(page), [page]);
  const openSession = useCallback((id: string) => {
    zoom(id);
    setPage('agent-hub');
    if (window.innerWidth <= 820) setListOpen(false);
  }, [setPage]);
  const toggleList = () => {
    setListOpen(!listOpen);
    localStorage.setItem(listKey, listOpen ? '1' : '0');
  };

  useEffect(() => {
    const visit = (event: Event) => {
      const target = (event as CustomEvent<string>).detail;
      if (target === 'codex' || target === 'claude' || target === 'ai-browser' || target === 'claude-cli') setPage(target);
    };
    window.addEventListener('dn-hub-account-page', visit);
    return () => window.removeEventListener('dn-hub-account-page', visit);
  }, [setPage]);

  const running = b.sessions.filter((s) => s.running && !s.ticket).length;
  const asking = b.sessions.filter((s) => s.ticket);
  // The question on screen needs no button that leads to it.
  const elsewhere = section === 'sessions' && b.view === 'agents' ? asking.filter((s) => approvalTarget(b.sessions, s) !== b.focus) : asking;
  const question = asking.length ? (asking.length === 1 ? 'Một phiên đang chờ bạn' : asking.length + ' phiên đang chờ bạn') : undefined;

  const railItem = (id: Section): RailItem<Section> => ({
    id, label: sectionLabels[id], icon: icons[id], attention: id === 'sessions' ? question : undefined,
  });
  const showList = section === 'sessions' && listOpen;

  return (
    <>
      <SilkBackdrop step={section === 'settings' ? main.length : main.indexOf(section)} />
      <Rail
        label="Các mục chính"
        brand={<span className="ws-brand" title={'DNMINH AI Workspace ' + version} aria-hidden="true">D</span>}
        items={main.map(railItem)}
        footerItems={[railItem('settings')]}
        value={section}
        onValueChange={(id) => { if (id !== section) go(lastTab.current[id] ?? placesIn(id)[0]); }}
      />
      <div className="ws-main">
        <header className="ws-head">
          {section === 'sessions' && !listOpen && (
            <Button variant="quiet" iconOnly title="Hiện danh sách phiên" aria-label="Hiện danh sách phiên" onClick={toggleList}><PanelLeft size={18} /></Button>
          )}
          <h1>{sectionLabels[section]}</h1>
          {tabs.length > 1 && (
            <nav ref={tabsRef} className="ws-tabs" aria-label={'Trong mục ' + sectionLabels[section]}>
              {tabs.map((tab) => (
                <button key={tab.id} type="button" aria-current={tab === place ? 'page' : undefined} onClick={() => go(tab)}>
                  {tab.label}{tab.id === 'activity' && asking.length > 0 && <small>{asking.length}</small>}{tab.id === 'board' && <BoardBadge />}
                </button>
              ))}
            </nav>
          )}
          {section === 'sessions' && <span className="ws-running">{running ? running + ' phiên đang chạy' : 'Không có phiên nào đang chạy'}</span>}
          <span className="ws-running ws-head__note" ref={setNoteSlot} />
          <span className="ws-head__gap" />
          {elsewhere.length > 0 && <Button className="ws-alert" onClick={() => openSession(approvalTarget(b.sessions, elsewhere[0]))}>{asking.length} việc cần bạn</Button>}
          {section === 'sessions' && !listOpen && <Button onClick={() => openPanel('open')}><Plus size={17} />Phiên mới</Button>}
          <div className="ws-head__actions" ref={setSlot} />
          <QuickSearch onGo={go} onOpenSession={openSession} onOpenLogViewer={onOpenLogViewer} />
        </header>
        <SilkStrip active={running > 0} label={running + ' phiên đang chạy'} className="ws-silk" />
        <div className={'ws-body' + (showList ? ' ws-body--list' : '')} style={{ '--ws-x': entry.current.from[0] + 'px', '--ws-y': entry.current.from[1] + 'px' } as CSSProperties}>
          {showList && <SessionList open={openSession} hide={toggleList} />}
          <HeadingSlot.Provider value={slot}>
            <HeadingNoteSlot.Provider value={noteSlot}>{children}</HeadingNoteSlot.Provider>
          </HeadingSlot.Provider>
        </div>
      </div>
    </>
  );
}
