import { useEffect, useMemo, useRef, useState, type ChangeEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { BarChart3, ChevronDown, ChevronUp, Download, RefreshCw, Upload } from 'lucide-react';
import type { BrowserUsageRecord, UsageChannel, UsageChannelSummary, UsageRange, UsageTokens } from '../../types/unifiedUsage';
import {
  browserUsageJson, loadLocalUsage, readBrowserUsage, saveUsageText, writeBrowserUsage,
  type LocalUsageChannel, type UsageSourceResult,
} from '../../services/unifiedUsageService';
import {
  MAX_BROWSER_USAGE_BYTES, mergeBrowserUsage, parseBrowserUsageImport,
  summarizeBrowserUsage, summarizeUsageChannels, usageRange,
} from '../../utils/unifiedUsage';
import '../../styles/components/unified-usage.css';

const CHANNELS: UsageChannel[] = ['codex', 'chatgpt-web', 'claude-code', 'claude-web', 'antigravity'];
const LOCAL_CHANNELS: LocalUsageChannel[] = ['codex', 'claude-code', 'antigravity'];
const RANGES: UsageRange[] = ['today', '7d', '30d', 'month', 'all'];
const number = new Intl.NumberFormat('vi-VN');
const display = (value: number | null | undefined): string => value == null ? '—' : number.format(value);
type NativeState = Partial<Record<LocalUsageChannel, UsageSourceResult | { error: true; stopped?: boolean; timedOut?: boolean }>>;
interface Props {
  /** Open from the start, where the panel is the whole tab. */
  startOpen?: boolean; onOpenCodexDetail?: () => void }

/** Closed by default: entering a session page never starts another usage scan. */
export function UnifiedUsagePanel({ onOpenCodexDetail, startOpen = false }: Props = {}) {
  const { t } = useTranslation();
  const [expanded, setExpanded] = useState(startOpen);
  const [range, setRange] = useState<UsageRange>('30d');
  const [channel, setChannel] = useState<UsageChannel | 'all'>('all');
  const [refresh, setRefresh] = useState(0);
  const [native, setNative] = useState<NativeState>({});
  const [records, setRecords] = useState<BrowserUsageRecord[]>([]);
  const [actionBusy, setActionBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [actionError, setActionError] = useState('');
  const [showImportHelp, setShowImportHelp] = useState(false);
  const [clearPending, setClearPending] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);
  const stopWaitingRef = useRef<(() => void) | null>(null);
  const lastRefreshRef = useRef(0);
  const time = useMemo(() => usageRange(range), [range, refresh, expanded]);

  useEffect(() => {
    if (!expanded) return;
    try { setRecords(readBrowserUsage()); }
    catch { setActionError(t('unifiedUsage.storageReadError', 'Không đọc được dữ liệu web đã lưu. Hãy kiểm tra quyền lưu trữ hoặc xoá dữ liệu nhập bị lỗi.')); }
  }, [expanded, t]);

  useEffect(() => {
    if (!expanded) return;
    let cancelled = false;
    const force = refresh !== lastRefreshRef.current;
    lastRefreshRef.current = refresh;
    const pending = new Set(LOCAL_CHANNELS);
    const stop = (timedOut: boolean) => {
      cancelled = true;
      setNative((old) => {
        const next = { ...old };
        for (const source of pending) next[source] = { error: true, stopped: !timedOut, timedOut };
        return next;
      });
      clearTimeout(deadline);
      stopWaitingRef.current = null;
    };
    const deadline = setTimeout(() => stop(true), 30_000);
    stopWaitingRef.current = () => stop(false);
    setNative({});
    for (const source of LOCAL_CHANNELS) {
      const settle = () => {
        pending.delete(source);
        if (pending.size === 0) { clearTimeout(deadline); stopWaitingRef.current = null; }
      };
      loadLocalUsage(source, range, time, force).then(
        (result) => { if (!cancelled) { settle(); setNative((old) => ({ ...old, [source]: result })); } },
        () => { if (!cancelled) { settle(); setNative((old) => ({ ...old, [source]: { error: true } })); } },
      );
    }
    return () => { cancelled = true; clearTimeout(deadline); stopWaitingRef.current = null; };
  }, [expanded, range, time, refresh]);

  const names: Record<UsageChannel, string> = {
    codex: t('unifiedUsage.channels.codex', 'Codex · ứng dụng / dòng lệnh'),
    'chatgpt-web': t('unifiedUsage.channels.chatgpt-web', 'ChatGPT · trò chuyện trên web'),
    'claude-code': t('unifiedUsage.channels.claude-code', 'Claude Code · nhật ký trên máy'),
    'claude-web': t('unifiedUsage.channels.claude-web', 'Claude · trò chuyện trên web'),
    antigravity: t('unifiedUsage.channels.antigravity', 'Antigravity'),
  };
  const rangeNames: Record<UsageRange, string> = {
    today: t('unifiedUsage.ranges.today', 'Hôm nay'),
    '7d': t('unifiedUsage.ranges.7d', '7 ngày'),
    '30d': t('unifiedUsage.ranges.30d', '30 ngày'),
    month: t('unifiedUsage.ranges.month', 'Tháng này'),
    all: t('unifiedUsage.ranges.all', 'Toàn bộ dữ liệu'),
  };
  const sourceNames: Record<UsageChannelSummary['source'], string> = {
    'local-codex': t('unifiedUsage.sources.codex', 'Nhật ký Codex trên máy'),
    'local-claude': t('unifiedUsage.sources.claude', 'Trường usage trong nhật ký Claude Code'),
    'local-antigravity': t('unifiedUsage.sources.antigravity', 'Bộ quét Antigravity trên máy'),
    'user-import': t('unifiedUsage.sources.import', 'Báo cáo do bạn nhập'),
  };
  const browser = useMemo(() => ({
    'chatgpt-web': summarizeBrowserUsage(records, 'chatgpt-web', time),
    'claude-web': summarizeBrowserUsage(records, 'claude-web', time),
  }), [records, time]);
  const rows: Partial<Record<UsageChannel, UsageChannelSummary>> = { ...browser };
  for (const source of LOCAL_CHANNELS) {
    const result = native[source];
    if (result && !('error' in result)) rows[source] = result.row;
  }
  const visible = channel === 'all' ? CHANNELS : [channel];
  const totals = summarizeUsageChannels(visible.flatMap((key) => rows[key] ? [rows[key]!] : []));
  const loading = expanded && LOCAL_CHANNELS.some((key) => !native[key]);
  const allVisibleReady = visible.every((key) => rows[key]?.status === 'ready');
  const claude = native['claude-code'];
  const claudeSessions = claude && !('error' in claude) ? claude.claude?.sessions ?? [] : [];
  const scannedAt = Math.max(0, ...Object.values(native).map((entry) => entry && !('error' in entry) ? entry.scannedAt : 0));
  const webRecords = records.filter((row) => (channel === 'all' || row.channel === channel)
    && (time.fromTimestamp == null || Math.floor(Date.parse(row.timestamp) / 1000) >= time.fromTimestamp)
    && Math.floor(Date.parse(row.timestamp) / 1000) <= time.toTimestamp);

  const status = (key: UsageChannel): string => {
    const row = rows[key];
    const result = key in native ? native[key as LocalUsageChannel] : undefined;
    if (result && 'error' in result) {
      if (result.timedOut) return t('unifiedUsage.status.timeout', 'Hết thời gian chờ · có thể cập nhật lại');
      if (result.stopped) return t('unifiedUsage.status.stopped', 'Đã dừng chờ số liệu');
      return t('unifiedUsage.status.error', 'Không đọc được nguồn');
    }
    if (!row) return t('unifiedUsage.status.loading', 'Đang đọc số liệu…');
    if (row.status === 'partial') return t('unifiedUsage.status.partial', 'Số liệu chưa đầy đủ');
    if (row.status === 'unavailable') return t('unifiedUsage.status.unavailable', 'Chưa có số liệu');
    return row.source === 'user-import'
      ? t('unifiedUsage.status.imported', 'Theo báo cáo đã nhập')
      : t('unifiedUsage.status.ready', 'Đã đọc nguồn trên máy');
  };

  async function importFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (!file) return;
    setActionBusy(true); setNotice(''); setActionError('');
    try {
      if (file.size > MAX_BROWSER_USAGE_BYTES) throw new Error(t('unifiedUsage.fileTooLarge', 'Tệp tối đa 2 MB.'));
      const incoming = parseBrowserUsageImport(await file.text());
      const next = mergeBrowserUsage(readBrowserUsage(), incoming);
      writeBrowserUsage(next);
      setRecords(next);
      setNotice(t('unifiedUsage.imported', 'Đã lưu {{count}} dòng thống kê; dòng trùng mã được cập nhật.', { count: next.length }));
    } catch (error) { setActionError(error instanceof Error ? error.message : t('unifiedUsage.importError', 'Không nhập được tệp thống kê.')); }
    finally { setActionBusy(false); }
  }

  async function saveFile(kind: 'csv' | 'json' | 'template') {
    setActionBusy(true); setNotice(''); setActionError('');
    try {
      let filename: string;
      let content: string;
      if (kind === 'csv') {
        const cells = (values: Array<string | number | null>) => values.map((value) => `"${String(value ?? '').replace(/"/g, '""')}"`).join(',');
        const lines = [cells(['Nguồn', 'Mức số liệu', 'Trạng thái', 'Kỳ', 'Token vào (gồm đệm)', 'Đọc đệm (trong đầu vào)', 'Ghi đệm (trong đầu vào)', 'Token ra (gồm suy nghĩ)', 'Suy nghĩ (trong đầu ra)', 'Tổng token', 'Xuất lúc'])];
        for (const key of visible) {
          const row = rows[key];
          for (const confidence of ['reported', 'estimated', 'loadedContent'] as const) {
            const value = row?.[confidence];
            lines.push(cells([names[key], confidence === 'reported' ? 'Ghi nhận từ nguồn' : confidence === 'loadedContent' ? 'Nội dung đã tải · ước tính' : 'Ước tính yêu cầu', status(key), rangeNames[range], value?.inputTokens ?? null,
              confidence === 'loadedContent' ? null : value?.cachedInputTokens ?? null, value?.cacheWriteTokens ?? null, value?.outputTokens ?? null,
              value?.thinkingTokens ?? null, value?.totalTokens ?? null, new Date().toISOString()]));
          }
        }
        filename = `DNMINH-token-${range}.csv`; content = '\uFEFF' + lines.join('\r\n');
      } else {
        filename = kind === 'template' ? 'DNMINH-token-web-mau.json' : 'DNMINH-token-web.json';
        content = browserUsageJson(kind === 'template' ? [] : records);
      }
      if (await saveUsageText(filename, content)) setNotice(t('unifiedUsage.saved', 'Đã lưu tệp thống kê.'));
    } catch { setActionError(t('unifiedUsage.exportError', 'Không lưu được tệp. Hãy chọn thư mục có quyền ghi và thử lại.')); }
    finally { setActionBusy(false); }
  }

  function clearImported() {
    try {
      writeBrowserUsage([]); setRecords([]); setClearPending(false); setActionError('');
      setNotice(t('unifiedUsage.cleared', 'Đã xoá dữ liệu web đã nhập khỏi bảng tổng hợp.'));
    } catch { setActionError(t('unifiedUsage.storageWriteError', 'Không ghi được dữ liệu thống kê vào bộ nhớ ứng dụng.')); }
  }

  function tokenRow(key: UsageChannel, value: UsageTokens | null | undefined, confidence: 'reported' | 'estimated' | 'loadedContent') {
    return <tr key={`${key}-${confidence}`} data-usage-channel={key} data-usage-confidence={confidence}>
      <th scope="row"><span>{names[key]}</span><small>{confidence === 'loadedContent' ? t('unifiedUsage.loadedContent', 'Nội dung đã tải · ước tính') : confidence === 'estimated' ? t('unifiedUsage.estimated', 'Ước tính') : t('unifiedUsage.reported', 'Ghi nhận từ nguồn')}</small></th>
      <td>{display(value?.inputTokens)}</td><td>{display(confidence === 'loadedContent' ? null : value?.cachedInputTokens)}</td>
      <td>{display(value?.outputTokens)}</td><td className="unified-usage__total">{display(value?.totalTokens)}</td>
      <td className="unified-usage__source"><span>{status(key)}</span><small>{rows[key] ? sourceNames[rows[key]!.source] : ''}</small></td>
    </tr>;
  }

  return <section className="unified-usage" aria-label={t('unifiedUsage.title', 'Tổng hợp token đa nền tảng')}>
    <button type="button" className="unified-usage__toggle" aria-expanded={expanded} onClick={() => setExpanded((old) => !old)}>
      <BarChart3 size={18} aria-hidden="true" />
      <span><strong>{t('unifiedUsage.title', 'Tổng hợp token đa nền tảng')}</strong><small>{t('unifiedUsage.subtitle', 'Tách riêng Codex, ChatGPT, Claude Code, Claude web và Antigravity')}</small></span>
      {expanded ? <ChevronUp size={18} aria-hidden="true" /> : <ChevronDown size={18} aria-hidden="true" />}
    </button>
    {expanded && <div className="unified-usage__body">
      <div className="unified-usage__toolbar">
        <label>{t('unifiedUsage.range', 'Thời gian')}<select value={range} onChange={(e) => setRange(e.target.value as UsageRange)}>{RANGES.map((value) => <option key={value} value={value}>{rangeNames[value]}</option>)}</select></label>
        <label>{t('unifiedUsage.channel', 'Kênh sử dụng')}<select value={channel} onChange={(e) => setChannel(e.target.value as UsageChannel | 'all')}><option value="all">{t('unifiedUsage.allChannels', 'Tất cả các kênh')}</option>{CHANNELS.map((key) => <option key={key} value={key}>{names[key]}</option>)}</select></label>
        <button type="button" onClick={() => setRefresh((old) => old + 1)} disabled={loading}><RefreshCw size={14} className={loading ? 'unified-usage__spin' : ''} aria-hidden="true" />{t('unifiedUsage.refresh', 'Cập nhật số liệu')}</button>
        {loading && <button type="button" onClick={() => stopWaitingRef.current?.()}>{t('unifiedUsage.stopWaiting', 'Dừng chờ')}</button>}
        <button type="button" disabled={actionBusy} onClick={() => void saveFile('csv')}><Download size={14} aria-hidden="true" />{t('unifiedUsage.exportCsv', 'Xuất bảng CSV')}</button>
      </div>
      <div className="unified-usage__kpis" aria-live="polite">
        <div><span>{t('unifiedUsage.reportedTotal', 'Tổng token ghi nhận từ nguồn')}</span><strong data-usage-total="reported">{display(totals.reportedTokens)}</strong></div>
        <div><span>{t('unifiedUsage.estimatedTotal', 'Token ước tính · tính riêng')}</span><strong data-usage-total="estimated">{display(totals.estimatedTokens)}</strong></div>
        <div><span>{t('unifiedUsage.loadedContentTotal', 'Token nội dung đã tải · ước tính')}</span><strong data-usage-total="loadedContent">{display(totals.loadedContentTokens)}</strong></div>
        <p>{loading ? t('unifiedUsage.loadingNote', 'Đang đọc từng nguồn; các nguồn đã xong hiển thị ngay.') : allVisibleReady ? t('unifiedUsage.loadedNote', 'Tổng của dữ liệu đã đọc và báo cáo đã nhập trong kỳ.') : t('unifiedUsage.partialNote', 'Tổng của những nguồn hiện có; kênh chưa có số liệu được để trống.')}
          {scannedAt > 0 && <small>{t('unifiedUsage.updatedAt', 'Cập nhật: {{time}}', { time: new Date(scannedAt).toLocaleString('vi-VN') })}</small>}</p>
      </div>
      {totals.overflow && <p className="unified-usage__error" role="alert">{t('unifiedUsage.overflow', 'Tổng vượt giới hạn số nguyên an toàn. Hãy chọn một kênh hoặc rút ngắn thời gian; bảng vẫn giữ số liệu từng nguồn.')}</p>}
      <div className="unified-usage__table-wrap" aria-busy={loading}>
        <table><thead><tr><th>{t('unifiedUsage.channel', 'Kênh sử dụng')}</th><th>{t('unifiedUsage.input', 'Đầu vào')}</th><th>{t('unifiedUsage.cached', 'Đọc đệm¹')}</th><th>{t('unifiedUsage.output', 'Đầu ra')}</th><th>{t('unifiedUsage.total', 'Tổng')}</th><th>{t('unifiedUsage.source', 'Nguồn và trạng thái')}</th></tr></thead>
          <tbody>{visible.flatMap((key) => [tokenRow(key, rows[key]?.reported, 'reported'), ...(rows[key]?.estimated ? [tokenRow(key, rows[key]?.estimated, 'estimated')] : []), ...(rows[key]?.loadedContent ? [tokenRow(key, rows[key]?.loadedContent, 'loadedContent')] : [])])}</tbody>
        </table>
      </div>
      <p className="unified-usage__note">{t('unifiedUsage.formula', '¹ Đầu vào đã gồm token đọc/ghi bộ nhớ đệm; đầu ra đã gồm token suy nghĩ nếu nguồn tách trường này. Tổng = Đầu vào + Đầu ra, không cộng bộ nhớ đệm lần nữa.')}</p>
      <p className="unified-usage__note">{t('unifiedUsage.scopeNote', 'Bảng này theo dõi nhật ký trên máy và báo cáo bạn nhập, theo múi giờ máy. Không thay thế hạn mức tài khoản hay hoá đơn. Bản này chưa tự đọc được số token thực của ChatGPT web, Claude web hoặc trò chuyện Claude Desktop; dấu — nghĩa là chưa có số liệu, không phải 0.')}</p>
      {Object.values(native).some((entry) => entry && 'error' in entry && (entry.stopped || entry.timedOut)) && <p className="unified-usage__note">{t('unifiedUsage.stoppedNote', 'Màn hình đã ngừng chờ; tác vụ đọc trên máy có thể vẫn đang chạy. Bạn có thể xuất số liệu hiện có hoặc bấm Cập nhật số liệu để thử lại.')}</p>}
      {totals.loadedContentTokens != null && <p className="unified-usage__note">{t('unifiedUsage.loadedContentNote', 'Nội dung đã tải chỉ ước tính văn bản đã có trên trang tại lúc xuất, theo ngày chụp báo cáo. Chỉ giữ ảnh chụp mới nhất mỗi phiên; không tính ngữ cảnh gửi lại, token ẩn, hạn mức hoặc số token nhà cung cấp tính phí. Không cộng chỉ số này vào token yêu cầu.')}</p>}
      {(channel === 'all' || channel === 'codex') && onOpenCodexDetail && <button type="button" onClick={onOpenCodexDetail}>{t('unifiedUsage.openCodex', 'Mở chi tiết yêu cầu và phiên Codex')}</button>}
      {(channel === 'all' || channel === 'claude-code') && claudeSessions.length > 0 && <details className="unified-usage__details"><summary>{t('unifiedUsage.claudeSessions', 'Phiên Claude Code · tối đa 200 dòng theo phiên / mô hình')}</summary>
        <div className="unified-usage__table-wrap"><table><thead><tr><th>{t('unifiedUsage.session', 'Mã phiên')}</th><th>{t('unifiedUsage.model', 'Mô hình')}</th><th>{t('unifiedUsage.requests', 'Yêu cầu')}</th><th>{t('unifiedUsage.input', 'Đầu vào')}</th><th>{t('unifiedUsage.output', 'Đầu ra')}</th><th>{t('unifiedUsage.total', 'Tổng')}</th></tr></thead><tbody>{claudeSessions.map((row) => <tr key={`${row.sessionId}:${row.model}`}><td className="unified-usage__id" title={row.sessionId}>{row.sessionId}</td><td>{row.model}</td><td>{display(row.requestCount)}</td><td>{display(row.totals.inputTokens)}</td><td>{display(row.totals.outputTokens)}</td><td>{display(row.totals.totalTokens)}</td></tr>)}</tbody></table></div>
      </details>}
      <details className="unified-usage__details" open={showImportHelp} onToggle={(event) => setShowImportHelp(event.currentTarget.open)}>
        <summary>{t('unifiedUsage.webImport', 'Số liệu trò chuyện web · nhập báo cáo và xem nguồn')}</summary>
        <p>{t('unifiedUsage.importHelp', 'Nhập tệp JSON có số token do bạn xuất từ nguồn tin cậy. Mỗi dòng cần mã yêu cầu, mã phiên, kênh web, thời điểm, số token và nguồn cung cấp. Dữ liệu ước tính được tách riêng. Nhập lại cùng kênh + mã phiên + mã yêu cầu sẽ cập nhật dòng cũ.')}</p>
        <p>{t('unifiedUsage.importTrust', 'Ứng dụng không xác minh số liệu trong tệp với nhà cung cấp. Chỉ nhập siêu dữ liệu thống kê; không cần nội dung hội thoại, cookie hay khoá đăng nhập.')}</p>
        <p>{t('unifiedUsage.extensionImport', 'Với tiện ích DNMINH Chat mượt: bấm Ước tính/Xuất trong tiện ích rồi nhập tệp ở đây. Số token nội dung đã tải được hiển thị riêng; nhập nhiều lần cùng phiên chỉ cập nhật ảnh chụp mới nhất.')}</p>
        <div className="unified-usage__actions">
          <input ref={fileRef} type="file" accept=".json,application/json" hidden onChange={(event) => void importFile(event)} disabled={actionBusy} aria-label={t('unifiedUsage.importJson', 'Nhập báo cáo JSON')} />
          <button type="button" disabled={actionBusy} onClick={() => fileRef.current?.click()}><Upload size={14} aria-hidden="true" />{t('unifiedUsage.importJson', 'Nhập báo cáo JSON')}</button>
          <button type="button" disabled={actionBusy} onClick={() => void saveFile('template')}>{t('unifiedUsage.template', 'Tải tệp mẫu rỗng')}</button>
          <button type="button" disabled={actionBusy || records.length === 0} onClick={() => void saveFile('json')}>{t('unifiedUsage.exportJson', 'Xuất dữ liệu web đã nhập')}</button>
          <button type="button" disabled={actionBusy} onClick={() => setClearPending(true)}>{t('unifiedUsage.clearImported', 'Xoá dữ liệu nhập')}</button>
        </div>
        {clearPending && <div className="unified-usage__confirm" role="group" aria-label={t('unifiedUsage.confirmClear', 'Xoá toàn bộ dữ liệu web đã nhập?')}><span>{t('unifiedUsage.clearHelp', 'Xoá dữ liệu web đã nhập khỏi bảng này? Bạn có thể xuất tệp trước để giữ bản sao.')}</span><button type="button" onClick={clearImported}>{t('unifiedUsage.confirm', 'Xác nhận xoá')}</button><button type="button" onClick={() => setClearPending(false)}>{t('unifiedUsage.cancel', 'Huỷ')}</button></div>}
        <details><summary>{t('unifiedUsage.schema', 'Xem cấu trúc một dòng (số bên dưới chỉ là ví dụ)')}</summary><pre>{JSON.stringify({ version: 1, records: [{ id: 'request-001', channel: 'chatgpt-web', sessionId: 'session-001', timestamp: '2026-12-14T10:00:00+07:00', inputTokens: 100, outputTokens: 20, cachedInputTokens: 40, confidence: 'estimated', provenance: 'Tên công cụ hoặc báo cáo đã tạo số liệu' }] }, null, 2)}</pre><p>{t('unifiedUsage.schemaHelp', 'channel: chatgpt-web hoặc claude-web. confidence: reported nếu nguồn có đếm token, estimated nếu chỉ ước tính. inputTokens đã bao gồm cachedInputTokens. Tối đa 2 MB và 5.000 dòng.')}</p></details>
        {webRecords.length > 0 && <div className="unified-usage__table-wrap"><table><caption>{t('unifiedUsage.importPreview', 'Báo cáo web trong kỳ · {{count}} dòng, hiển thị 50 dòng gần nhất', { count: webRecords.length })}</caption><thead><tr><th>{t('unifiedUsage.channel', 'Kênh sử dụng')}</th><th>{t('unifiedUsage.session', 'Mã phiên')}</th><th>{t('unifiedUsage.total', 'Tổng')}</th><th>{t('unifiedUsage.source', 'Nguồn và trạng thái')}</th></tr></thead><tbody>{webRecords.slice(-50).reverse().map((row) => <tr key={`${row.channel}:${row.sessionId}:${row.measurement}:${row.id}`}><td>{names[row.channel]}</td><td className="unified-usage__id" title={row.sessionId}>{row.sessionId}</td><td>{display(row.inputTokens + row.outputTokens)}</td><td>{row.provenance}<small>{row.measurement === 'loaded-content' ? t('unifiedUsage.loadedContent', 'Nội dung đã tải · ước tính') : row.confidence === 'estimated' ? t('unifiedUsage.estimated', 'Ước tính') : t('unifiedUsage.reported', 'Ghi nhận từ nguồn')}{row.method ? ` · ${row.method}` : ''}</small></td></tr>)}</tbody></table></div>}
      </details>
      {notice && <p className="unified-usage__notice" role="status">{notice}</p>}
      {actionError && <p className="unified-usage__error" role="alert">{actionError}</p>}
    </div>}
  </section>;
}
