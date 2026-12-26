import { useEffect, useMemo, useState } from 'react';
import { Search } from 'lucide-react';
import { isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { folder, labelOf, openPanel, short, useBoard } from '../../pages/agentHub/hub';
import { CommandPalette, type CommandItem } from '../../ui';
import { places, sectionLabels, type Place } from './places';

type Command = CommandItem & { run: () => void };

const board = places.find((place) => place.id === 'board')!;

interface QuickSearchProps {
  onGo: (place: Place) => void;
  onOpenSession: (id: string) => void;
  onOpenLogViewer: () => void;
}

/** The search field in the heading, and the Ctrl+K palette it opens: sessions, places and a few actions. */
export function QuickSearch({ onGo, onOpenSession, onOpenLogViewer }: QuickSearchProps) {
  const { sessions } = useBoard();
  const [searching, setSearching] = useState(false);

  useEffect(() => {
    let disposed = false;
    let stopNativeShortcut: (() => void) | null = null;
    const handleKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey
        || event.key.toLowerCase() !== 'k') return;
      event.preventDefault();
      // A native dialog sits above everything else, so the search would open unseen behind it.
      if (!document.querySelector('dialog[open]')) setSearching(true);
    };
    window.addEventListener('keydown', handleKey);
    // The native WebView2 child receives its own keyboard events. Rust forwards
    // only a real Ctrl+K accelerator, without giving remote pages any shell IPC.
    if (isTauri()) {
      void listen('ai-browser:command-palette', () => { if (!disposed) setSearching(true); }).then((unlisten) => {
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

  const commands = useMemo<Command[]>(() => searching ? [
    ...sessions.map((s) => ({
      id: 'session-' + s.id, label: s.title || labelOf(s.key), kind: 'Phiên, ' + (s.repo?.name || short(s.folder) || 'chưa chọn dự án'),
      run: () => onOpenSession(s.id),
    })),
    ...places.map((place) => ({
      id: place.id, label: place.label, keywords: place.keywords,
      kind: place.section === 'settings' ? 'Màn' : sectionLabels[place.section], run: () => onGo(place),
    })),
    { id: 'card', label: 'Thêm việc vào bảng', keywords: 'giao việc hàng đợi', kind: 'Việc', run: () => { onGo(board); openPanel('newCard'); } },
    { id: 'dispatch', label: 'Điều phối', keywords: 'điều hành phiên con quyền giới hạn máy', kind: 'Việc', run: () => { onGo(board); openPanel('controls'); } },
    { id: 'folder', label: 'Chọn dự án cho phiên mới', keywords: 'thư mục mở', kind: 'Việc', run: () => { void folder(); } },
    { id: 'log', label: 'Nhật ký hệ thống', keywords: 'log lỗi', kind: 'Cài đặt', run: onOpenLogViewer },
  ] : [], [searching, sessions, onGo, onOpenSession, onOpenLogViewer]);

  return (
    <>
      <button type="button" className="ws-find" onClick={() => setSearching(true)} aria-label="Tìm nhanh" title="Tìm nhanh (Ctrl+K)"
        aria-haspopup="dialog" aria-keyshortcuts="Control+k Meta+k">
        <Search size={17} aria-hidden="true" /><span>Tìm nhanh</span><kbd>Ctrl K</kbd>
      </button>
      <CommandPalette
        open={searching}
        onClose={() => setSearching(false)}
        items={commands}
        onRun={(command) => command.run()}
        label="Tìm nhanh"
        placeholder="Tìm phiên, tài khoản, cài đặt…"
        emptyText="Không tìm thấy mục nào."
        limit={9}
      />
    </>
  );
}
