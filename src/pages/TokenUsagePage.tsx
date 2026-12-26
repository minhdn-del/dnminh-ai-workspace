import { useEffect, useMemo, useRef, useState, type ChangeEvent, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Download, RefreshCw, X } from 'lucide-react';
import { Button, Card, confirmAction, Drawer, RollingText, Row, Segmented, Select, showToast, SilkStrip } from '../ui';
import { AntigravityIcon } from '../components/icons/AntigravityIcon';
import { ClaudeIcon } from '../components/icons/ClaudeIcon';
import { CodexIcon } from '../components/icons/CodexIcon';
import { openCodexPage } from '../components/codex/openCodexPage';
import { useUsageSources, type SourceState } from '../components/usage/useUsageSources';
import {
  browserUsageJson, loadModelTimeline, readBrowserUsage, saveUsageText, writeBrowserUsage, type LocalUsageChannel,
} from '../services/unifiedUsageService';
import type { Page } from '../types/navigation';
import type { BrowserUsageRecord, ModelUsage, UsageChannel, UsageRange, UsageTimeline } from '../types/unifiedUsage';
import {
  claudeModelLabel, MAX_BROWSER_USAGE_BYTES, mergeBrowserUsage, parseBrowserUsageImport, summarizeBrowserUsage, sumModels, usageColumns, type UsageSum,
} from '../utils/unifiedUsage';
import './token-usage.css';

const CHANNELS: UsageChannel[] = ['codex', 'claude-code', 'antigravity', 'chatgpt-web', 'claude-web'];
const RANGES: UsageRange[] = ['today', '7d', '30d', 'month', 'all'];
const plain = new Intl.NumberFormat('vi-VN');
const short = new Intl.NumberFormat('vi-VN', { maximumFractionDigits: 2 });
const dollars = new Intl.NumberFormat('vi-VN', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
const logos: Record<UsageChannel, ReactNode> = {
  codex: <CodexIcon size={18} />, 'claude-code': <ClaudeIcon size={18} />, antigravity: <AntigravityIcon className="" />,
  'chatgpt-web': <CodexIcon size={18} />, 'claude-web': <ClaudeIcon size={18} />,
};
const idOf = (row: ModelUsage) => `${row.channel}:${row.model}`;

export function TokenUsagePage({ onNavigate }: { onNavigate?: (page: Page) => void }) {
  const { t } = useTranslation();
  const [range, setRange] = useState<UsageRange>('7d');
  const [channel, setChannel] = useState<UsageChannel | 'all'>('all');
  const [picked, setPicked] = useState('');
  const [layout, setLayout] = useState<'place' | 'model'>('place');
  const [detail, setDetail] = useState<UsageChannel | null>(null);
  const [records, setRecords] = useState<BrowserUsageRecord[]>([]);
  const [focused, setFocused] = useState<{ id: string; timeline: UsageTimeline } | null>(null);
  const [busy, setBusy] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);
  const { sources, time, loading, reload, stop } = useUsageSources(range);

  useEffect(() => {
    try { setRecords(readBrowserUsage()); }
    catch { showToast({ message: t('tokenUsage.storageReadError'), tone: 'danger' }); }
  }, [t]);

  const amount = (value: number) => value >= 1e9 ? t('tokenUsage.billion', { value: short.format(value / 1e9) })
    : value >= 1e6 ? t('tokenUsage.million', { value: short.format(value / 1e6) })
      : value >= 1e4 ? t('tokenUsage.thousand', { value: plain.format(Math.round(value / 1e3)) }) : plain.format(value);
  const money = (value: number | null) => value === null ? '–' : `${dollars.format(value)} USD`;
  const names: Record<UsageChannel, string> = {
    codex: 'Codex', 'claude-code': 'Claude Code', antigravity: 'Antigravity',
    'chatgpt-web': t('tokenUsage.chatgptWeb'), 'claude-web': t('tokenUsage.claudeWeb'),
  };
  const rangeNames: Record<UsageRange, string> = {
    today: t('tokenUsage.today'), '7d': t('tokenUsage.week'), '30d': t('tokenUsage.days30'), month: t('tokenUsage.month'), all: t('tokenUsage.all'),
  };

  const web = useMemo(() => ({
    'chatgpt-web': summarizeBrowserUsage(records, 'chatgpt-web', time),
    'claude-web': summarizeBrowserUsage(records, 'claude-web', time),
  }), [records, time]);
  const local = (key: UsageChannel): SourceState | undefined => sources[key as LocalUsageChannel];
  /** Web chats have no model name, so each web source is one row. */
  const rowsOf = (key: UsageChannel): ModelUsage[] => {
    if (key === 'chatgpt-web' || key === 'claude-web') {
      const { reported, requestCount } = web[key];
      return reported ? [{ channel: key, model: '', label: names[key], tokens: reported, requestCount: requestCount ?? 0, costUsd: null, savingsUsd: null }] : [];
    }
    return local(key)?.result?.models ?? [];
  };
  const shown = channel === 'all' ? CHANNELS : [channel];
  const rows = shown.flatMap(rowsOf);
  const models = rows.filter((row) => row.model);
  const chosen = models.find((row) => idOf(row) === picked);
  const counted = chosen ? [chosen] : rows;
  let total: UsageSum | null = null;
  let everything: UsageSum | null = null;
  // Sums past the safe integer range are not shown as if they were exact.
  try { total = sumModels(counted); everything = sumModels(rows); } catch { /* reported below */ }
  const largest = Math.max(1, ...rows.map((row) => row.tokens.totalTokens));
  const estimated = shown.reduce((all, key) => all + ((key === 'chatgpt-web' || key === 'claude-web' ? web[key] : local(key)?.result?.row)?.estimated?.totalTokens ?? 0), 0);
  const claude = sources['claude-code']?.result?.claude;

  useEffect(() => {
    if (!chosen) return;
    let gone = false;
    loadModelTimeline(chosen, range, time, claude).then(
      (timeline) => { if (!gone) setFocused({ id: idOf(chosen), timeline }); },
      () => { if (!gone) setFocused({ id: idOf(chosen), timeline: { days: {}, hours: null } }); },
    );
    return () => { gone = true; };
  }, [chosen && idOf(chosen), range, time, claude]);

  const timelines = chosen
    ? focused?.id === idOf(chosen) ? [focused.timeline] : []
    : shown.flatMap((key) => local(key)?.result?.timeline ?? []);
  const columns = usageColumns(range, timelines);
  const tallest = Math.max(1, ...columns.map((column) => column.tokens));
  const noHours = range === 'today' && (chosen ? chosen.channel === 'antigravity' : shown.includes('antigravity') && rowsOf('antigravity').length > 0);

  const status = (key: UsageChannel): string => {
    if (key === 'chatgpt-web' || key === 'claude-web') return t('tokenUsage.fromImport');
    const state = local(key);
    if (!state) return t('tokenUsage.reading');
    if (state.failure === 'timeout') return t('tokenUsage.timeout');
    if (state.failure === 'stopped') return t('tokenUsage.stopped');
    if (state.failure) return t('tokenUsage.failed');
    if (state.result?.row.status === 'partial') return t('tokenUsage.partial');
    return t('tokenUsage.fromLogs');
  };

  const act = async (work: () => Promise<string | void>) => {
    setBusy(true);
    try {
      const message = await work();
      if (message) showToast({ message });
    } catch (error) {
      showToast({ message: error instanceof Error ? error.message : t('tokenUsage.saveError'), tone: 'danger' });
    } finally { setBusy(false); }
  };
  const importFile = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (!file) return;
    void act(async () => {
      if (file.size > MAX_BROWSER_USAGE_BYTES) throw new Error(t('tokenUsage.tooLarge'));
      const next = mergeBrowserUsage(readBrowserUsage(), parseBrowserUsageImport(await file.text()));
      writeBrowserUsage(next);
      setRecords(next);
      return t('tokenUsage.imported', { count: next.length });
    });
  };
  const save = (filename: string, content: string) => act(async () => {
    if (await saveUsageText(filename, content)) return t('tokenUsage.saved');
  });
  const saveTable = () => {
    const line = (cells: Array<string | number>) => cells.map((cell) => `"${String(cell).replace(/"/g, '""')}"`).join(',');
    const table = [line([t('tokenUsage.place'), t('tokenUsage.model'), t('tokenUsage.total'), t('tokenUsage.input'), t('tokenUsage.cached'), t('tokenUsage.output'), t('tokenUsage.requests'), 'USD']),
      ...rows.map(({ channel: key, label, tokens, requestCount, costUsd }) => line([names[key], label, tokens.totalTokens, tokens.inputTokens - tokens.cachedInputTokens, tokens.cachedInputTokens, tokens.outputTokens, requestCount, costUsd === null ? '' : costUsd.toFixed(4)]))];
    // Excel needs the byte order mark to read the text as UTF-8.
    void save(`DNMINH-token-${range}.csv`, '\uFEFF' + table.join('\r\n'));
  };
  const clearWeb = async () => {
    if (!await confirmAction({ title: t('tokenUsage.clearTitle'), text: t('tokenUsage.clearText'), action: t('tokenUsage.clear'), danger: true })) return;
    void act(async () => { writeBrowserUsage([]); setRecords([]); return t('tokenUsage.cleared'); });
  };

  const cells = (sum: UsageSum | null) => sum && sum.requests + sum.total > 0
    ? <><span>{amount(sum.total)}</span><span>{amount(sum.input)}</span><span>{amount(sum.cached)}</span><span>{amount(sum.output)}</span><span>{plain.format(sum.requests)}</span><span>{money(sum.costUsd)}</span></>
    : [0, 1, 2, 3, 4, 5].map((cell) => <span key={cell}>–</span>);
  const bar = (part: number, whole: number) => <span className="tku-bar" aria-hidden="true"><i style={{ width: `${Math.max(1, part / Math.max(1, whole) * 100)}%` }} /></span>;
  const modelRow = (row: ModelUsage, withPlace: boolean) => {
    const on = idOf(row) === picked;
    return <button key={idOf(row)} type="button" className="tku-row tku-model" aria-pressed={on} disabled={!row.model}
      title={!row.model ? undefined : on ? t('tokenUsage.unfilter') : t('tokenUsage.only', { model: row.label })} onClick={() => setPicked(on ? '' : idOf(row))}>
      <span><span className="tku-cut">{row.label}</span>{withPlace && row.model && <small>{names[row.channel]}</small>}</span>
      {bar(row.tokens.totalTokens, largest)}{cells(sumModels([row]))}
    </button>;
  };
  const placeRows = (key: UsageChannel) => {
    const own = rowsOf(key);
    return <div key={key} role="group" aria-label={names[key]} data-usage-channel={key}>
      <button type="button" className="tku-row tku-place" title={t('tokenUsage.details', { place: names[key] })} onClick={() => setDetail(key)}>
        <span className="tku-name">{logos[key]}<span className="tku-cut">{names[key]}</span></span><span className="tku-note">{status(key)}</span>{cells(own.length ? sumModels(own) : null)}
      </button>
      {own.filter((row) => row.model).map((row) => modelRow(row, false))}
    </div>;
  };

  const tiles: Array<[string, string, string]> = total ? [
    [t('tokenUsage.recorded'), rows.length ? amount(total.total) : '–', loading ? t('tokenUsage.reading') : rangeNames[range]],
    [t('tokenUsage.cost'), money(total.costUsd), total.costUsd !== null && !total.priced ? t('tokenUsage.costPartial')
      : total.savingsUsd ? t('tokenUsage.savedByCache', { value: money(total.savingsUsd) }) : t('tokenUsage.costHint')],
    [t('tokenUsage.requests'), rows.length ? plain.format(total.requests) : '–', chosen && everything ? t('tokenUsage.shareOfRequests', { value: Math.round(total.requests / Math.max(1, everything.requests) * 100) }) : t('tokenUsage.requestsHint')],
    [t('tokenUsage.estimated'), estimated ? amount(estimated) : '–', t('tokenUsage.estimatedHint')],
  ] : [];
  const detailRows = detail ? rowsOf(detail) : [];
  const detailSum = detailRows.length ? sumModels(detailRows) : null;
  const sessions = detail === 'claude-code' ? claude?.sessions ?? [] : [];
  const openDetail = () => {
    if (detail === 'codex') openCodexPage('sessions');
    onNavigate?.(detail === 'codex' ? 'codex' : 'antigravity-usage');
  };

  return <div className="tku-page">
    <div className="tku-tools">
      <Segmented label={t('tokenUsage.range')} value={range} onValueChange={(value) => setRange(value as UsageRange)} options={RANGES.map((value) => ({ value, label: rangeNames[value] }))} />
      <Select label={t('tokenUsage.place')} value={channel} onValueChange={(value) => { setChannel(value as UsageChannel | 'all'); setPicked(''); }}
        options={[{ value: 'all', label: t('tokenUsage.everyPlace') }, ...CHANNELS.map((value) => ({ value, label: names[value] }))]} />
      <Select label={t('tokenUsage.model')} value={chosen ? picked : ''} onValueChange={setPicked}
        options={[{ value: '', label: t('tokenUsage.everyModel') }, ...models.map((row) => ({ value: idOf(row), label: row.label, hint: names[row.channel] }))]} />
      <span className="tku-gap" />
      {loading && <Button variant="quiet" onClick={stop}>{t('tokenUsage.stop')}</Button>}
      <Button variant="quiet" iconOnly aria-label={t('tokenUsage.reload')} title={t('tokenUsage.reload')} disabled={loading} onClick={reload}><RefreshCw size={16} /></Button>
      <Button variant="quiet" disabled={busy || rows.length === 0} onClick={saveTable}><Download size={16} />{t('tokenUsage.saveTable')}</Button>
    </div>
    {loading && <SilkStrip active label={t('tokenUsage.reading')} />}
    {!total && <p className="tku-alert" role="alert">{t('tokenUsage.overflow')}</p>}
    <div className="tku-tiles">{tiles.map(([title, value, hint]) => <Card key={title} padded><div className="tku-note">{title}</div><div className="tku-big"><RollingText>{value}</RollingText></div><div className="tku-note">{hint}</div></Card>)}</div>

    <Card title={t(range === 'today' ? 'tokenUsage.byHour' : range === 'all' ? 'tokenUsage.byMonth' : 'tokenUsage.byDay')}
      subtitle={noHours ? t('tokenUsage.noHours') : chosen ? t('tokenUsage.chartOf', { model: chosen.label }) : t('tokenUsage.chartHint')}
      action={chosen && <Button variant="soft" onClick={() => setPicked('')}>{chosen.label}<X size={14} aria-label={t('tokenUsage.unfilter')} /></Button>}>
      <div className="tku-chart" role="img" aria-label={columns.map((column) => `${column.label}: ${amount(column.tokens)}`).join(', ')}>
        {columns.map((column, i) => <div key={i} title={`${column.label}: ${plain.format(column.tokens)} token`}>
          <span className="tku-value">{column.tokens ? amount(column.tokens) : ''}</span>
          <span className="tku-track"><i style={{ height: column.tokens ? `${Math.max(2, column.tokens / tallest * 100)}%` : 0 }} /></span>
          <span>{column.label}</span>
        </div>)}
      </div>
    </Card>

    <Card title={t('tokenUsage.table')} subtitle={t('tokenUsage.tableHint')}
      action={<Segmented compact label={t('tokenUsage.arrange')} value={layout} onValueChange={(value) => setLayout(value as 'place' | 'model')} options={[{ value: 'place', label: t('tokenUsage.byPlace') }, { value: 'model', label: t('tokenUsage.byModel') }]} />}>
      <div className="tku-table" aria-busy={loading} data-filtered={!!chosen || undefined}>
        <div className="tku-row tku-head"><span>{layout === 'place' ? t('tokenUsage.placeAndModel') : t('tokenUsage.model')}</span><span>{t('tokenUsage.share')}</span>
          <span>{t('tokenUsage.total')}</span><span>{t('tokenUsage.input')}</span><span>{t('tokenUsage.cached')}</span><span>{t('tokenUsage.output')}</span><span>{t('tokenUsage.requests')}</span><span>{t('tokenUsage.cost')}</span></div>
        {layout === 'place' ? shown.map(placeRows) : [...rows].sort((a, b) => b.tokens.totalTokens - a.tokens.totalTokens).map((row) => modelRow(row, true))}
        {rows.length > 0 && <div className="tku-row tku-sum"><span>{t('tokenUsage.sum')}</span><span />{cells(everything)}</div>}
      </div>
      <p className="tku-foot">{t('tokenUsage.foot')}</p>
    </Card>

    <Card title={t('tokenUsage.webTitle')} subtitle={t('tokenUsage.webHint')}>
      <input ref={fileRef} type="file" accept=".json,application/json" hidden aria-label={t('tokenUsage.chooseFile')} onChange={importFile} />
      <Row title={t('tokenUsage.importTitle')} subtitle={t('tokenUsage.importHint')} trailing={<Button variant="soft" disabled={busy} onClick={() => fileRef.current?.click()}>{t('tokenUsage.chooseFile')}</Button>} />
      <Row title={t('tokenUsage.template')} subtitle={t('tokenUsage.templateHint')} trailing={<Button variant="quiet" disabled={busy} onClick={() => void save('DNMINH-token-web-mau.json', browserUsageJson([]))}>{t('tokenUsage.saveTemplate')}</Button>} />
      <Row title={t('tokenUsage.webData')} subtitle={t('tokenUsage.lines', { count: records.length })} trailing={<>
        <Button variant="quiet" disabled={busy || !records.length} onClick={() => void save('DNMINH-token-web.json', browserUsageJson(records))}>{t('tokenUsage.export')}</Button>
        <Button variant="quiet" disabled={busy || !records.length} onClick={() => void clearWeb()}>{t('tokenUsage.clear')}</Button>
      </>} />
    </Card>

    <Drawer open={!!detail} onClose={() => setDetail(null)} closeLabel={t('common.close')} title={detail ? t('tokenUsage.detailTitle', { place: names[detail] }) : ''} description={detail ? `${status(detail)}, ${rangeNames[range].toLowerCase()}` : undefined}
      footer={(detail === 'codex' || detail === 'antigravity') && onNavigate ? <Button variant="soft" onClick={openDetail}>{t('tokenUsage.openSessions')}</Button> : undefined}>
      <div className="tku-detail">
        {!detailSum && <p className="tku-note">{t('tokenUsage.none')}</p>}
        {detailSum && <Card title={t('tokenUsage.madeOf')} padded>{([[t('tokenUsage.cachedLong'), detailSum.cached], [t('tokenUsage.input'), detailSum.input], [t('tokenUsage.outputLong'), detailSum.output]] as Array<[string, number]>).map(([title, value]) =>
          <div key={title} className="tku-part"><span>{title}</span><span className="tku-note">{amount(value)}</span>{bar(value, detailSum.total)}</div>)}</Card>}
        {detail && web[detail as 'chatgpt-web' | 'claude-web']?.loadedContent && <p className="tku-note">{t('tokenUsage.loadedContent', { value: amount(web[detail as 'chatgpt-web' | 'claude-web'].loadedContent!.totalTokens) })}</p>}
        {detailRows.some((row) => row.model) && <Card title={t('tokenUsage.byModel')}>{detailRows.map((row) => <Row key={idOf(row)} title={row.label} subtitle={t('tokenUsage.modelLine', { count: row.requestCount, value: money(row.costUsd) })} trailing={<span>{amount(row.tokens.totalTokens)}</span>} />)}</Card>}
        {sessions.length > 0 && <Card title={t('tokenUsage.recentSessions')} subtitle={t('tokenUsage.recentSessionsHint')}>{sessions.slice(0, 50).map((row) => <Row key={`${row.sessionId}:${row.model}`} title={new Date(row.lastTimestamp * 1000).toLocaleString('vi-VN')} subtitle={`${claudeModelLabel(row.model)}, ${row.sessionId}`} trailing={<span>{amount(row.totals.totalTokens)}</span>} />)}</Card>}
      </div>
    </Drawer>
  </div>;
}
