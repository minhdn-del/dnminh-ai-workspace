import { uiLocale } from '../utils/locale';
import { useLogContentFilter } from '../hooks/useLogContentFilter';
import type { LogLevelFilter } from '../utils/logContentFilter';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Copy, Eraser, FolderOpen, RefreshCw, Search } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { getLogSnapshot, openLogDirectory, type LogSnapshot } from '../services/logService';
import { Button, Card, Segmented, Select } from '../ui';
import './LogViewer.css';


const LINE_LIMITS = ['200', '1000', '5000'] as const;
const POLL_INTERVAL_MS = 1000;
const FEEDBACK_DURATION_MS = 1200;

const LINE = /^(\d{4}-\d\d-\d\d)T(\d\d:\d\d:\d\d)\S*\s+(TRACE|DEBUG|INFO|WARN|ERROR)\s+(.*)$/;

/** Splits the log into events; a line without a time belongs to the event above it. */
export function readLog(content: string) {
  const rows: { time: string; level: string; text: string; raw: string }[] = [];
  for (const raw of content.split('\n')) {
    if (!raw.trim()) continue;
    const match = LINE.exec(raw);
    const last = rows[rows.length - 1];
    if (match) rows.push({ time: match[2], level: match[3], text: match[4], raw });
    else if (last?.time) { last.text += '\n' + raw; last.raw += '\n' + raw; }
    else rows.push({ time: '', level: '', text: raw, raw });
  }
  return rows;
}

/** The app log, read again every second while it is on screen. */
export function LogViewer() {
  const { t } = useTranslation();
  const levelOptions: Array<{ value: LogLevelFilter; label: string }> = useMemo(
    () => [
      { value: 'ALL', label: t('logViewer.levels.all', 'Tất cả') },
      { value: 'INFO', label: t('logViewer.levels.info', 'INFO') },
      { value: 'WARN', label: t('logViewer.levels.warn', 'WARN') },
      { value: 'ERROR', label: t('logViewer.levels.error', 'ERROR') },
    ],
    [t],
  );

  const [lineLimit, setLineLimit] = useState<typeof LINE_LIMITS[number]>('200');
  const [selectedFileName, setSelectedFileName] = useState<string>('');
  const [levelFilter, setLevelFilter] = useState<LogLevelFilter>('ALL');
  const [contentFilter, setContentFilter] = useState('');
  const [useRegex, setUseRegex] = useState(false);
  const filterInputRef = useRef<HTMLInputElement>(null);
  const errorRef = useRef<HTMLParagraphElement>(null);
  const [snapshot, setSnapshot] = useState<LogSnapshot | null>(null);
  const [rawContent, setRawContent] = useState<string>('');
  const [visibleRawContent, setVisibleRawContent] = useState<string>('');
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string>('');
  const [snapshotError, setSnapshotError] = useState('');
  const displayedError = error || snapshotError;
  const snapshotInFlightRef = useRef(false);
  const snapshotVersionRef = useRef(0);
  const contentRevisionRef = useRef<string | undefined>(undefined);
  const [copied, setCopied] = useState<boolean>(false);

  const viewRef = useRef<HTMLDivElement>(null);
  const shouldStickToBottomRef = useRef<boolean>(true);
  const clearMarkerRef = useRef<string | null>(null);

  const updatedAtText = useMemo(() => {
    if (!snapshot?.modified_at_ms) {
      return '-';
    }
    const date = new Date(snapshot.modified_at_ms);
    if (Number.isNaN(date.getTime())) {
      return '-';
    }
    return date.toLocaleString(uiLocale());
  }, [snapshot?.modified_at_ms]);

  const filtered = useLogContentFilter(true, {
    content: visibleRawContent, level: levelFilter, pattern: contentFilter, regex: useRegex,
  });
  const displayedContent = filtered.content;
  const rows = useMemo(() => readLog(displayedContent).reverse(), [displayedContent]);
  const filterError = filtered.error ? t(`logViewer.search.errors.${filtered.error}`) : '';
  useEffect(() => {
    if (filterError) { filterInputRef.current?.focus(); filterInputRef.current?.scrollIntoView({ block: 'nearest' }); }
  }, [filterError]);
  useEffect(() => {
    if (displayedError) errorRef.current?.scrollIntoView({ block: 'nearest' });
  }, [displayedError]);

  const loadSnapshot = useCallback(
    async (showLoading: boolean) => {
      if (snapshotInFlightRef.current) return;
      if (showLoading) { setError(''); setSnapshotError(''); setLoading(true); }
      snapshotInFlightRef.current = true;
      const version = snapshotVersionRef.current;
      try {
        const next = await getLogSnapshot(
          selectedFileName || undefined,
          Number(lineLimit),
          showLoading ? undefined : contentRevisionRef.current,
        );
        if (version !== snapshotVersionRef.current) return;
        setSnapshot(next);
        setSnapshotError('');
        contentRevisionRef.current = next.content_revision ?? undefined;
        if (next.content === null) return;
        setRawContent(next.content);

        const marker = clearMarkerRef.current;
        let nextVisible = next.content;
        if (marker !== null) {
          if (next.content === marker) {
            nextVisible = '';
          } else if (next.content.startsWith(marker)) {
            nextVisible = next.content.slice(marker.length).replace(/^\n+/, '');
          }

          if (nextVisible.length > 0) {
            clearMarkerRef.current = null;
          }
        }

        setVisibleRawContent(nextVisible);
      } catch (err) {
        if (version === snapshotVersionRef.current) setSnapshotError(String(err));
      } finally {
        snapshotInFlightRef.current = false;
        if (version === snapshotVersionRef.current) setLoading(false);
      }
    },
    [lineLimit, selectedFileName],
  );

  useEffect(() => {
    snapshotVersionRef.current++;
    contentRevisionRef.current = undefined;
    void loadSnapshot(true);
    const timer = window.setInterval(() => {
      void loadSnapshot(false);
    }, POLL_INTERVAL_MS);

    return () => {
      window.clearInterval(timer);
      snapshotVersionRef.current++;
    };
  }, [loadSnapshot]);

  useEffect(() => {
    clearMarkerRef.current = null;
  }, [selectedFileName]);

  useEffect(() => {
    const view = viewRef.current;
    if (!view || !shouldStickToBottomRef.current) {
      return;
    }
    view.scrollTop = view.scrollHeight;
  }, [displayedContent]);

  const activeFileName = selectedFileName || snapshot?.log_file_name || '';
  const hasFilteredOutContent =
    (levelFilter !== 'ALL' || Boolean(contentFilter.trim())) &&
    visibleRawContent.trim().length > 0 &&
    displayedContent.trim().length === 0;

  const handleClearOutput = () => {
    clearMarkerRef.current = rawContent;
    setVisibleRawContent('');
    setError('');
  };

  const handleCopyLogs = async () => {
    setError('');
    try {
      await navigator.clipboard.writeText(displayedContent);
      setCopied(true);
      window.setTimeout(() => setCopied(false), FEEDBACK_DURATION_MS);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleOpenDir = async () => {
    setError('');
    try {
      await openLogDirectory();
    } catch (err) {
      setError(String(err));
    }
  };

  const levels: Record<string, string> = Object.fromEntries(levelOptions.map(({ value, label }) => [value, label]));
  return (
    <div className="settings-panel">
      <div className="log-tools">
        {!!snapshot?.available_files?.length && <Select label={t('logViewer.fileLabel')} value={activeFileName}
          options={snapshot.available_files.map((file) => ({ value: file.log_file_name, label: file.log_file_name }))}
          onValueChange={(value) => { setSelectedFileName(value); setError(''); }} />}
        <Segmented compact label={t('logViewer.levelLabel')} value={levelFilter} options={levelOptions} onValueChange={setLevelFilter} />
        <div className="log-find">
          <Search size={16} aria-hidden="true" />
          <input ref={filterInputRef} type="search" className="l-input" value={contentFilter} maxLength={256}
            placeholder={t('logViewer.search.placeholder')} aria-label={t('logViewer.search.placeholder')}
            aria-invalid={Boolean(filterError)} aria-describedby={filterError ? 'log-filter-error' : undefined}
            onChange={(event) => setContentFilter(event.target.value)} />
        </div>
      </div>
      <div className="log-tools">
        <Select label={t('logViewer.lines')} value={lineLimit} onValueChange={setLineLimit}
          options={LINE_LIMITS.map((value) => ({ value, label: t('logViewer.lineCount', { value: Number(value).toLocaleString(uiLocale()) }) }))} />
        <label className="log-regex">
          <input type="checkbox" checked={useRegex} onChange={(event) => setUseRegex(event.target.checked)} />{t('logViewer.search.regex')}
        </label>
        <Button variant="quiet" onClick={() => void loadSnapshot(true)}><RefreshCw size={16} className={loading ? 'l-spin' : undefined} />{t('common.refresh', 'Làm mới')}</Button>
        <Button variant="quiet" disabled={filtered.loading || Boolean(filterError)} onClick={() => void handleCopyLogs()}><Copy size={16} />{copied ? t('logViewer.copied') : t('logViewer.copy')}</Button>
        <Button variant="quiet" onClick={() => void handleOpenDir()}><FolderOpen size={16} />{t('logViewer.openFolder', 'Mở thư mục')}</Button>
        <Button variant="quiet" onClick={handleClearOutput}><Eraser size={16} />{t('logViewer.clear')}</Button>
      </div>
      {filterError && <p id="log-filter-error" className="log-error" role="alert">{filterError}</p>}
      {displayedError && <p ref={errorRef} role="alert" className="log-error">{displayedError}</p>}
      <Card>
        <div className="log-lines" ref={viewRef} role="log" aria-live="off" tabIndex={0} aria-label={t('settings.tabs.logs')}
          onScroll={(event) => {
            const target = event.currentTarget;
            shouldStickToBottomRef.current = target.scrollHeight - target.scrollTop - target.clientHeight <= 24;
          }}>
          {rows.map((row, index) => <div className="log-line" data-level={row.level || undefined} key={index}>
            {row.time && <time>{row.time}</time>}{row.level && <b>{levels[row.level] ?? row.level}</b>}<span>{row.text}</span>
          </div>)}
          {!rows.length && <div className="log-line"><span>{loading ? t('common.loading', 'Đang tải...')
            : hasFilteredOutContent ? t('logViewer.noMatches', 'Không có dòng nào khớp') : t('common.none', 'Không có')}</span></div>}
        </div>
      </Card>
      <p className="log-foot">{[snapshot?.log_dir_path, updatedAtText !== '-' && t('logViewer.updated', { time: updatedAtText })].filter(Boolean).join(', ')}</p>
    </div>
  );
}
