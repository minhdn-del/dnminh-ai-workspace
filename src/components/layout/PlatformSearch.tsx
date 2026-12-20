import { Globe2, PanelsTopLeft, Search, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Page } from '../../types/navigation';
import { MENU_VISIBLE_PLATFORM_IDS, PLATFORM_PAGE_MAP } from '../../types/platform';
import { getPlatformLabel, renderPlatformIcon } from '../../utils/platformMeta';
import { matchesAiBrowserSearch, matchesPlatformSearch } from '../../utils/platformSearch';
import '../../styles/platform-search.css';

interface PlatformSearchProps {
  showLabel: boolean;
  iconSize: number;
  onNavigate: (page: Page) => void;
}

export function PlatformSearch({ showLabel, iconSize, onNavigate }: PlatformSearchProps) {
  const { t } = useTranslation();
  const trigger = useRef<HTMLButtonElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState('');
  const title = t('nav.platformSearch', 'Find a platform');

  const browserResults = matchesAiBrowserSearch(query, t('nav.aiBrowser', 'AI Browser'))
    ? [{ id: 'ai-browser', name: t('nav.aiBrowser', 'AI Browser'), page: 'ai-browser' as Page, platform: null }] : [];
  const hub = !query.trim() || 'agent hub điều phối cli codex claude antigravity'.includes(query.trim().toLowerCase())
    ? [{ id: 'agent-hub', name: 'Agent Hub', page: 'agent-hub' as Page, platform: null }] : [];
  const results = [...browserResults, ...hub, ...MENU_VISIBLE_PLATFORM_IDS.map((id) => ({
    id,
    name: getPlatformLabel(id, t),
    page: PLATFORM_PAGE_MAP[id],
    platform: id,
  })).filter(({ id, name }) => matchesPlatformSearch(query, id, name))];

  function goTo(page: Page) {
    dialog.current?.close();
    onNavigate(page);
  }

  function openSearch() {
    const element = dialog.current;
    if (!element) return;
    if (!element.open) element.showModal();
    input.current?.focus();
  }

  useEffect(() => {
    let disposed = false;
    let stopNativeShortcut: (() => void) | null = null;
    function handleKey(event: KeyboardEvent) {
      if (!event.defaultPrevented && (event.ctrlKey || event.metaKey)
        && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        openSearch();
      }
    }
    window.addEventListener('keydown', handleKey);
    // The native WebView2 child receives its own keyboard events. Rust forwards
    // only a real Ctrl+K accelerator, without giving remote pages any shell IPC.
    if (isTauri()) {
      void listen('ai-browser:command-palette', () => { if (!disposed) openSearch(); }).then((unlisten) => {
        if (disposed) void Promise.resolve(unlisten()).catch(() => {});
        else stopNativeShortcut = unlisten;
      }).catch(() => {});
    }
    return () => {
      disposed = true;
      window.removeEventListener('keydown', handleKey);
      if (stopNativeShortcut) void Promise.resolve(stopNativeShortcut()).catch(() => {});
    };
  }, []);

  return (
    <>
      <button
        ref={trigger}
        type="button"
        className="nav-item"
        onClick={openSearch}
        title={`${title} (Ctrl+K)`}
        aria-label={title}
        aria-haspopup="dialog"
        aria-keyshortcuts="Control+k Meta+k"
      >
        <Search size={iconSize} />
        {showLabel && <span className="nav-item-text">{title}</span>}
      </button>
      <dialog
        ref={dialog}
        className="platform-search-dialog"
        aria-labelledby="platform-search-title"
        onClose={() => {
          setQuery('');
          trigger.current?.focus();
        }}
      >
        <header className="platform-search-heading">
          <h2 id="platform-search-title">{title}</h2>
          <button type="button" className="btn btn-ghost" aria-label={t('common.close')} onClick={() => dialog.current?.close()}>
            <X size={18} />
          </button>
        </header>
        <form
          role="search"
          onSubmit={(event) => {
            event.preventDefault();
            const match = results[0];
            if (match) goTo(match.page);
          }}
        >
          <label className="platform-search-field">
            <Search size={17} aria-hidden="true" />
            <input
              ref={input}
              type="search"
              aria-label={title}
              placeholder={t('nav.platformSearchPlaceholder', 'Search by platform name')}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
            />
          </label>
        </form>
        {results.length ? (
          <ul className="platform-search-results">
            {results.map(({ id, name, page, platform }) => (
              <li key={id}>
                <button className="platform-search-result" type="button" onClick={() => goTo(page)}>
                  {platform ? renderPlatformIcon(platform, 18) : id === 'agent-hub' ? <PanelsTopLeft size={18}/> : <Globe2 size={18} />}
                  {name}
                </button>
              </li>
            ))}
          </ul>
        ) : <p className="platform-search-empty" role="status">{t('nav.platformSearchEmpty', 'No matching platform')}</p>}
      </dialog>
    </>
  );
}
