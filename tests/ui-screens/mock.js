// Sample data for the screenshots of the interface. Every account, project and number is invented.
// Runs in the page before the app and stands in for the native side, so nothing real is read or started.
(() => {
  const params = new URLSearchParams(location.search);
  const theme = params.get('theme') === 'light' ? 'light' : 'dark';
  const now = Math.floor(Date.now() / 1000);
  const hour = 3600, day = 86400;

  const token = { access_token: 'sample', refresh_token: 'sample', id_token: 'sample', expires_in: 3600, expiry_timestamp: now + hour, token_type: 'Bearer' };
  const codex = (n, plan, h, w, more = {}) => ({
    id: 'codex_sample_' + n, email: 'codex' + n + '@example.test', auth_mode: 'oauth', plan_type: plan, account_id: 'sample-' + n,
    tokens: token, tags: [], created_at: now - 40 * day, last_used: now - n * hour, last_switched_at: now - n * day,
    usage_updated_at: now - 180, quota: {
      hourly_percentage: h, hourly_reset_time: now + 2 * hour, hourly_window_minutes: 300, hourly_window_present: true,
      weekly_percentage: w, weekly_reset_time: now + 3 * day, weekly_window_minutes: 10080, weekly_window_present: true,
    }, ...more,
  });
  const codexAccounts = [
    codex(1, 'pro', 82, 64, { account_note: 'Tài khoản chính', tags: ['chính'] }),
    codex(2, 'plus', 34, 71),
    codex(3, 'team', 6, 22, { tags: ['nhóm'] }),
    codex(4, 'plus', 0, 48, { requires_reauth: true, reauth_reason: 'refresh_token đã hết hạn' }),
  ];
  const claude = (n, mode, plan, f, s, more = {}) => ({
    id: 'claude_sample_' + n, email: 'claude' + n + '@example.test', auth_mode: mode, plan_type: plan, organization_name: 'Ví dụ ' + n,
    created_at: now - 30 * day, last_used: now - n * hour, last_switched_at: now - n * day, usage_updated_at: now - 240, tags: [],
    quota: { five_hour_percentage: f, five_hour_reset_time: now + 3 * hour, seven_day_percentage: s, seven_day_reset_time: now + 4 * day }, ...more,
  });
  const claudeAccounts = [
    claude(1, 'oauth', 'max', 28, 41), claude(2, 'oauth', 'pro', 76, 58),
    claude(3, 'desktop_oauth', 'pro', 12, 30), claude(4, 'api_key', null, 0, 0, { quota: null, api_provider_name: 'OpenRouter', api_base_url: 'https://openrouter.ai/api' }),
  ];
  const reset = new Date((now + 2 * hour) * 1000).toISOString();
  const agModel = (name, display_name, percentage) => ({ name, display_name, percentage, reset_time: reset });
  const antigravity = (n, tier, a, b, c, more = {}) => ({
    id: 'ag_sample_' + n, email: 'antigravity' + n + '@example.test', name: 'Mẫu ' + n, tags: [], token, created_at: now - 20 * day, last_used: now - n * hour,
    last_switched_at: now - n * day, quota: { last_updated: now - 300, subscription_tier: tier, models: [
      agModel('gemini-3-pro-high', 'Gemini 3 Pro', a), agModel('gemini-3-flash', 'Gemini 3 Flash', b), agModel('claude-sonnet-4-6', 'Claude Sonnet 4.6', c)] }, ...more,
  });
  const antigravityAccounts = [antigravity(1, 'PRO', 92, 100, 64), antigravity(2, 'ULTRA', 48, 80, 21), antigravity(3, 'FREE', 0, 35, 0)];

  const general = {
    ws_enabled: false, ws_port: 19528, language: 'vi', default_terminal: 'system', theme, theme_color: 'default', reduced_motion_enabled: params.get('motion') === 'off', ui_scale: 1,
    auto_refresh_minutes: 10, codex_auto_refresh_minutes: 10, codex_auto_refresh_plan_types: [], claude_auto_refresh_minutes: 10, codex_sync_wsl: false,
    codex_app_ui_injection_enabled: false, codex_wsl_config_dir: '', close_behavior: 'ask', show_tray_icon: true, startup_minimized: false, remember_main_window_state: true,
    startup_page: 'last', app_auto_launch_enabled: false, token_keeper_enabled: true, auto_import_from_local_enabled: true, antigravity_app_path: 'C:\\Mau\\Antigravity.exe',
    antigravity_legacy_app_path: '', codex_app_path: 'C:\\Mau\\ChatGPT.exe', claude_app_path: 'C:\\Mau\\Claude.exe', claude_app_scan_roots: '', claude_cli_path: '', antigravity_cli_path: '',
    codex_specified_app_path: '', codex_launch_on_switch: true, codex_automatic_session_repair: { enabled: false }, codex_auto_restore_takeover_on_launch: false,
    antigravity_launch_on_switch: true, codex_restart_specified_app_on_switch: false, codex_local_access_entry_visible: true, codex_hide_relay_quota: false, top_right_ad_visible: false,
    antigravity_dual_switch_no_restart_enabled: false, auto_switch_enabled: true, auto_switch_threshold: 20, auto_switch_scope_mode: 'any_group', auto_switch_selected_group_ids: [],
    auto_switch_account_scope_mode: 'all_accounts', auto_switch_selected_account_ids: [], codex_auto_switch_enabled: false, codex_auto_switch_primary_threshold: 20,
    codex_auto_switch_secondary_threshold: 20, codex_auto_switch_account_scope_mode: 'all_accounts', codex_auto_switch_selected_account_ids: [], quota_alert_enabled: true,
    quota_alert_threshold: 20, codex_quota_alert_enabled: true, codex_quota_alert_threshold: 20, codex_quota_alert_primary_threshold: 20, codex_quota_alert_secondary_threshold: 20,
    claude_quota_alert_enabled: true, claude_quota_alert_threshold: 20, claude_quota_display_remaining: true, opencode_sync_on_switch: false,
  };

  const talk = [
    { type: 'you', text: 'Trang đơn hàng tải chậm khi có nhiều dòng. Tìm nguyên nhân rồi sửa giúp mình.', turn: '0193bbbb-0000-7000-8000-000000000001' },
    { type: 'reply', text: 'Bảng đang vẽ lại **toàn bộ** dòng mỗi lần gõ vào ô tìm.\n\n| Trước | Sau |\n| --- | --- |\n| 1.200 ms | 90 ms |\n\nEm đã sửa `OrdersTable.tsx`: chỉ vẽ các dòng đang thấy, và chờ 150 ms sau khi ngừng gõ mới tìm.\n\n```ts\nconst rows = useVisibleRows(orders, query);\n```\n\nKiểm thử: 12/12 đạt.' },
  ];
  const session = (n, key, title, folder, more = {}) => ({ id: '00000000-0000-4000-8000-00000000000' + n, key, title, folder, thread: '11111111-1111-4111-8111-11111111111' + n, restored: 'reply', access: 'agent', network: true, model: '', effort: '', updated: Date.now() - n * 600000, ...more });
  if (!localStorage.getItem('dnminh.agentHub.layout.v1')) localStorage.setItem('dnminh.agentHub.layout.v1', JSON.stringify({ folder: 'C:/code/cua-hang', removed: [], sessions: [
    session(1, 'tk1', 'Trang đơn hàng tải chậm', 'C:/code/cua-hang', { lead: true }), session(2, 'claude_sample_1', 'Viết hướng dẫn nhập kho', 'C:/code/cua-hang'),
    session(3, 'tk2', 'Kiểm thử giỏ hàng', 'C:/code/cua-hang', { restored: 'error' }), session(4, 'claude_sample_2', 'Dựng trang giới thiệu', 'C:/code/trang-chu', { unread: true }),
    session(5, 'tk2', 'Đo tốc độ bảng đơn hàng', 'C:/code/cua-hang', { branch: { owner: '00000000-0000-4000-8000-000000000001', batch: 'mau', name: 'Trang đơn hàng tải chậm' } }),
    session(6, 'claude_sample_1', 'Viết lời cho trang đơn hàng', 'C:/code/cua-hang', { branch: { owner: '00000000-0000-4000-8000-000000000001', batch: 'mau', name: 'Trang đơn hàng tải chậm' } }),
  ] }));
  const startPage = params.get('page');
  if (startPage) localStorage.setItem('agtools.active_page', startPage);

  const repo = (root) => ({ group: root, name: root.split('/').pop(), branch: 'main', head: '0123456789abcdef', dirty: root.endsWith('cua-hang'), root, connections: root.endsWith('cua-hang') ? { codex: ['kho-hang', 'tra-cuu'], claude: ['tra-cuu'] } : null });
  const finished = 'Phí giao nay tính theo từng quận, và đơn từ 500.000 đ được miễn phí.\n\n### Đã đổi gì\n\n- `src/phi-giao.ts:4` có thêm mức miễn phí.\n- `src/trang/dat-hoa.tsx` hiện phí ngay khi khách chọn quận.\n- Bản chạy thử: `cua-hang-1.4.0.zip`\n\n| Quận | Trước | Nay |\n| --- | --- | --- |\n| Quận 1 | 30.000 đ | 20.000 đ |\n| Thủ Đức | 30.000 đ | 35.000 đ |\n\n```ts\nif (tong >= 500_000) return 0;\nreturn khuVuc(quan).phi;\n```\n\n'
    + '```dnminh\n' + JSON.stringify({ next: { summary: 'Phí giao đã tính theo quận và chạy thử đạt. Chưa có gì được đưa lên trang thật.', ask: 'Bạn muốn làm gì tiếp?', actions: ['Xem thử trên máy', 'Đưa lên trang thật'] } }) + '\n```';
  const checkpoint = '<!-- dn-resume {"name":"Cửa hàng hoa","summary":"Đặt hoa trên mạng: trang đơn hàng đã nhanh, đang sửa phí giao"} -->\n# Cửa hàng hoa\n\n## Làm tiếp ở đây\n- Phí giao theo quận đã tính đúng, còn thiếu kiểm thử cho đơn trên 500.000 đ.\n- Kế tiếp: hiện phí ngay khi khách chọn quận.\n- Chưa đưa lên trang thật.\n';
  const checked = '**Sai hoặc thiếu**\n- `src/phi-giao.ts:5` chưa có kiểm thử cho đơn đúng 500.000 đ.\n\n**Đã kiểm là đúng**\n- Phí theo quận khớp bảng giá.';
  const weighed = 'Claude Code đọc lại và thấy phần chính đúng, có một chỗ nên bổ sung.\n\n- **Đồng ý:** đơn đúng 500.000 đ chưa có kiểm thử. Nên thêm vì đây là mốc miễn phí.\n- **Phí theo quận:** đã đối chiếu, khớp bảng giá.\n\n'
    + '```dnminh\n' + JSON.stringify({ next: { summary: 'Chưa sửa gì, chờ bạn quyết.', ask: 'Thêm kiểm thử cho mốc 500.000 đ nhé?', actions: ['Thêm kiểm thử', 'Để sau'] } }) + '\n```';
  /** A turn in the middle of its work: what it said, what it did, its checklist, and a command waiting for the person. */
  const running = (channel) => {
    let index = 0;
    const tell = (message) => callbacks.get(channel.id)?.({ index: index++, message });
    const did = (item, kind, text, detail = '') => { tell({ type: 'activity', state: 'started', kind, text, item }); tell({ type: 'activity', state: 'ended', kind, text: '', item, detail }); };
    tell({ type: 'commentary', text: 'Mình đọc trang đặt hoa trước để biết phí giao đang được tính ở đâu.' });
    did('1', 'read', 'Đọc src/trang/dat-hoa.tsx', 'export function DatHoa() {}'); did('2', 'read', 'Đọc src/phi-giao.ts', 'export const PHI = 30000;');
    tell({ type: 'plan', text: 'Kế hoạch', steps: [{ text: 'Đọc trang đặt hoa', status: 'done' }, { text: 'Tính phí giao theo quận', status: 'done' }, { text: 'Chạy thử trang đặt hoa', status: 'doing' }, { text: 'Báo lại những gì đã đổi', status: 'todo' }] });
    tell({ type: 'commentary', text: 'Phí đang ghi cứng 30.000 đ ở `src/phi-giao.ts`. Mình đổi sang tính theo quận.' });
    did('3', 'edit', 'Sửa src/phi-giao.ts', 'update src/phi-giao.ts\n@@ -1 +1,4 @@\n-export const PHI = 30000;\n+import { khuVuc } from "./khu-vuc";\n+export function phiGiao(quan, tong) {\n+  return khuVuc(quan).phi;\n+}');
    did('3b', 'edit', 'Sửa src/trang/dat-hoa.tsx', 'update src/trang/dat-hoa.tsx\n@@ -8 +8,2 @@\n-  <Phi so={PHI} />\n+  <Phi so={phiGiao(quan, tong)} />\n+  <small>Miễn phí từ 500.000 đ</small>');
    did('3c', 'edit', 'Sửa src/khu-vuc.ts, tests/phi-giao.test.ts', 'add src/khu-vuc.ts\n+export const khuVuc = (quan) => bang[quan];\nadd tests/phi-giao.test.ts\n+test("miễn phí từ 500.000 đ", () => {});');
    // Two helpers the AI opened by itself: one has reported, one is at work.
    const helper = (item, state, text = '', detail) => tell({ type: 'helper', item, state, text, detail });
    helper('p1', 'started', 'Đối chiếu bảng phí theo quận'); helper('p1', 'output', 'Đọc data/bang-gia.csv'); helper('p1', 'output', 'Tìm “phi_giao”');
    helper('p1', 'ended', '', 'Đã đối chiếu **12 quận**, khớp bảng giá.\n\n- Quận 9 chưa có trong bảng, đang dùng mức chung 35.000 đ.\n- Không quận nào tính sai.');
    helper('p2', 'started', 'Tìm chỗ khác còn dùng phí cũ'); helper('p2', 'output', 'Tìm “PHI” trong src');
    tell({ type: 'commentary', text: 'Giờ mình chạy thử để chắc là phí tính đúng.' });
    tell({ type: 'activity', state: 'started', kind: 'command', text: '$ npm test dat-hoa', item: '4', detail: 'Tại C:/code/rieng-phi-giao', dir: 'C:/code/rieng-phi-giao' });
    tell({ type: 'approval', ticket: 'mau', text: 'npm test dat-hoa', tool: 'Bash' });
  };
  const shop = (query) => {
    if (query === 'overview') return { tool: 'gioi_thieu', data: { nguoiDung: { ten: 'Người mẫu', ma: 'mau' }, cheDo: 'Chỉ đọc', phapNhan: 'Cửa hàng mẫu', noi: [], quyen: [], traCuu: [{ loai: 'ton', moTa: 'Tồn kho theo mặt hàng' }, { loai: 'doanh-thu', moTa: 'Doanh thu theo ngày' }], nghiepVuGhi: { moQuaCong: ['a', 'b', 'c'], canPhienThietBi: 2 } } };
    if (query === 'schema') return { tool: 'xem_tra_cuu', data: { loai: 'ton', schemaThamSo: { properties: { matHang: { type: 'string', description: 'Tên hoặc mã' }, denNgay: { type: 'string', format: 'date' } } } } };
    return { tool: 'tra_cuu', data: [['Hoa hồng đỏ', 'bó', 42], ['Cẩm chướng', 'bó', 17], ['Baby trắng', 'bó', 8], ['Giấy gói', 'cuộn', 65]].map(([tenHang, donVi, con]) => ({ tenHang, donVi, con })) };
  };
  /** The API service, switched on, with two keys and a week of use. */
  const usage = (requests, failed = 0, tokens = requests * 21000) => ({
    requestCount: requests, successCount: requests - failed, failureCount: failed, clientCanceledCount: 0, upstreamResponseFailedCount: failed, streamIncompleteCount: 0,
    totalLatencyMs: requests * 1900, textRequestCount: requests, imageRequestCount: 0, imageGenerationRequestCount: 0, imageEditRequestCount: 0, imageGenerationCapabilityFailureCount: 0,
    inputTokens: Math.round(tokens * .9), outputTokens: Math.round(tokens * .1), totalTokens: tokens, cachedTokens: Math.round(tokens * .6), reasoningTokens: 0, estimatedCostUsd: tokens * 0.0000021,
  });
  const apiWindow = (days, requests) => ({
    since: now - days * day, updatedAt: now * 1000, totals: usage(requests, 3),
    accounts: codexAccounts.slice(0, 3).map((account, n) => ({ accountId: account.id, email: account.email, usage: usage(Math.round(requests / (n + 2)), n), updatedAt: now })),
    models: ['gpt-5.5-codex', 'gpt-5.5', 'gpt-5.5-mini'].map((modelId, n) => ({ modelId, usage: usage(Math.round(requests / (n + 2))), updatedAt: now })),
    apiKeys: [['khoa-1', 'Máy này'], ['khoa-2', 'Trang bán hoa']].map(([apiKeyId, label], n) => ({ apiKeyId, label, usage: usage(Math.round(requests / (n + 2))), updatedAt: now })),
    trend: Array.from({ length: 7 }, (_, n) => ({ bucketStart: now - (6 - n) * day, usage: usage([42, 65, 38, 90, 71, 24, 56][n]) })), trendHourly: false,
  });
  const apiKey = (n, label, more = {}) => ({ id: 'khoa-' + n, label, key: 'mau-khong-phai-khoa-that-' + n, allowedModels: [], excludedModels: [], tokenUsed: 420000 * n, enabled: true, createdAt: now - 20 * day, updatedAt: now - day, lastUsedAt: (now - n * hour) * 1000, ...more });
  const price = (modelId, input, output, cached) => ({ modelId, inputUsdPerMillion: input, outputUsdPerMillion: output, cachedInputUsdPerMillion: cached });
  const apiService = {
    running: true, preparing: false, preparationTotal: 0, preparationCompleted: 0, refreshingAccounts: false, accountRefreshTotal: 0, accountRefreshCompleted: 0, defaultProfile: null,
    apiPortUrl: 'http://127.0.0.1:1455', baseUrl: 'http://127.0.0.1:1455/v1', lanBaseUrl: null, modelIds: ['gpt-5.5-codex', 'gpt-5.5', 'gpt-5.5-mini'],
    modelPricingPresets: [price('gpt-5.5-codex', 1.5, 12, 0.15), price('gpt-5.5', 1.75, 14, 0.175), price('gpt-5.5-mini', 0.3, 2.4, 0.03)], lastError: null, memberCount: 3, accountPoolHealth: [], quotaReserveStatus: null,
    accountHealth: codexAccounts.slice(0, 3).map((account) => ({ accountId: account.id, email: account.email, available: true, consecutiveFailures: 0, lastSuccessAt: now, lastFailureAt: null, lastFailureStatus: null, lastFailureCategory: null, lastFailureMessage: null, imageGenerationStatus: 'unknown', imageGenerationCheckedAt: null, schedulerAvailable: true, schedulerReason: null, schedulerNextRetryAt: null, cooldowns: [] })),
    stats: { ...apiWindow(30, 900), daily: apiWindow(1, 56), weekly: apiWindow(7, 386), monthly: apiWindow(30, 900), events: [] },
    collection: {
      enabled: true, port: 1455, apiKey: 'mau-khong-phai-khoa-that-1', apiKeys: [apiKey(1, 'Máy này'), apiKey(2, 'Trang bán hoa', { tokenLimit: 2000000 })], accountPools: [{ id: 'nhom-1', label: 'Nhóm chính', accountIds: ['codex_sample_1', 'codex_sample_2'] }],
      accessScope: 'localhost', clientBaseUrlHost: '127.0.0.1', imageGenerationMode: 'enabled', imageGenerationModel: 'gpt-image-2', imageGenerationAccountPolicies: {}, gatewayMode: 'native', routingStrategy: 'auto', customRoutingRules: [], accountModelRules: [],
      modelAliases: [], modelPricingVersion: 1, modelPricings: [], debugLogs: false, immediateSseResponse: false, maxConcurrentImageRequests: 2, maxAccountConcurrency: 0, accountConcurrencyWaitMs: 30000, excludedModels: [], sessionAffinity: true, sessionAffinityTtlMs: 3600000,
      responsesWebsocketsEnabled: false, maxRetryCredentials: 3, maxRetryIntervalMs: 30000, timeouts: {}, activeTimeoutPresetId: 'default', timeoutPresets: [], disableCooling: false, restrictFreeAccounts: false, accountIds: ['codex_sample_1', 'codex_sample_2', 'codex_sample_3'], createdAt: now - 30 * day, updatedAt: now,
    },
  };
  const logSnapshot = {
    log_dir_path: 'C:/Mau/logs', log_file_path: 'C:/Mau/logs/app.log', log_file_name: 'app.log', content_revision: 'mau', line_limit: 200, file_size: 512, modified_at_ms: now * 1000,
    available_files: [{ log_file_path: 'C:/Mau/logs/app.log', log_file_name: 'app.log', file_size: 512, modified_at_ms: now * 1000 }],
    content: [['09:12:44', 'INFO', 'Sao lưu xong, 4,8 MB'], ['14:02:00', 'INFO', 'Mở app, bản 3.2.0'], ['14:26:12', 'ERROR', 'Dịch vụ API hết giờ chờ sau 30 giây, đổi sang Codex An'], ['14:28:07', 'INFO', 'Dịch vụ API trả lời sau 0,9 giây'], ['14:30:02', 'WARN', 'Codex Chi còn 9% trong 5 giờ'], ['14:32:10', 'INFO', 'Làm mới hạn mức xong: 7 tài khoản']]
      .map(([time, level, text]) => `2026-12-26T${time}.000+07:00 ${level.padStart(5)} ${text}`).join('\n'),
  };
  const agentHub = (req, events) => {
    switch (req.action) {
      case 'list': return { parallel: 3, slots: ['tk1', 'tk2', 'tk3'], codex: true, claude: true, agy: true, claudeAccounts: claudeAccounts.slice(0, 2).map((a, i) => ({ id: a.id, email: a.email, plan: a.plan_type, current: i === 0 })) };
      case 'profile': {
        const n = Number(String(req.slot).replace(/\D/g, '')) || 1;
        const span = (hours, week) => [{ used: hours, minutes: 300, reset: now + 2 * hour }, { used: week, minutes: 10080, reset: now + 3 * day }];
        if (req.kind === 'agy') return { logged: true, usage: 'Gemini Models', limits: [{ name: 'Gemini Models', models: ['Gemini Neon', 'Gemini Carbon'], quota: span(5, 68) }, { name: 'Claude and GPT models', models: ['Claude Opus 5.5'], quota: span(3, 34) }],
          models: [['gemini-4-neon', 'Gemini Neon', ['low', 'medium', 'high', 'xhigh']], ['gemini-4-carbon', 'Gemini Carbon', ['low', 'medium', 'high']], ['gemini-pro-orchestrator', 'Orchestrator (Carbon)', []], ['claude-opus-5-5', 'Claude Opus 5.5', ['low', 'medium', 'high']]]
            .map(([id, label, efforts]) => ({ id, label, efforts, tiers: [] })) };
        return { logged: true, email: (req.kind === 'claude' ? 'claude' : req.kind === 'agy' ? 'antigravity' : 'codex') + n + '@example.test', space: 'Ví dụ', plan: 'pro',
          quota: [{ used: 18 + n * 21, minutes: 300, reset: now + 2 * hour }, { used: 36 + n * 9, minutes: 10080, reset: now + 3 * day }],
          models: req.kind === 'claude'
            ? [['default', 'claude-opus-5-6'], ['opus', 'claude-opus-5-6'], ['fable', 'claude-fable-5-2'], ['sonnet', 'claude-sonnet-5-6'], ['haiku', 'claude-haiku-5-5']].map(([id, resolved]) => (
              { id, label: id, resolved, base: id === 'default', efforts: ['low', 'medium', 'high', 'xhigh', 'max'], tiers: id === 'fable' ? ['fast'] : [] }))
            : [{ id: 'mau-lon', label: 'Mẫu lớn', efforts: ['low', 'medium', 'high', 'ultra', 'persistent'], base: true, defaultEffort: 'medium' }] };
      }
      case 'resources': return { parallel: 3, cpu: 23, available: 8589934592, total: 17179869184 };
      case 'capacity': return 3;
      case 'chatFolder': return 'C:/code/chat';
      case 'project': return repo(req.folder || 'C:/code/cua-hang');
      case 'worktrees': return [];
      case 'around': {
        const seen = [...new Set((req.paths || []).map((path) => path.match(/^[A-Z]:\/code\/[^/]+/i)?.[0]).filter(Boolean))].map((root) => ({ ...repo(root), ...(root.includes('rieng') ? { name: 'cua-hang', branch: 'claude/' + root.split('/').pop() } : {}) }));
        return { places: seen, guides: [(req.folder || 'C:/code/chat') + (req.kind === 'claude' ? '/CLAUDE.md' : '/AGENTS.md'), 'C:/Users/vi-du/.codex/AGENTS.md'].slice(0, req.kind === 'claude' ? 1 : 2), connectors: req.kind === 'agy' ? [] : ['kho-hang', 'tra-cuu', 'lich-hop', 'gmail', 'ban-ve'] };
      }
      case 'history': return talk;
      case 'checkFolder': return { exists: true, root: req.folder };
      case 'desktopAccounts': return { codex: null, claude: null, accounts: [] };
      case 'connections': return req.op === 'list' ? { servers: { 'tra-cuu': true, 'lich-hop': false }, plugins: [] } : req.op === 'business' ? shop(req.query) : [];
      case 'threads': case 'files': case 'findRepos': return [];
      case 'readFile': return { path: 'C:\\code\\cua-hang\\src\\phi-giao.ts', inside: 'src/phi-giao.ts', fresh: [[1, 1], [4, 6]], added: 4, removed: 1, new: false,
        text: "import { khuVuc } from './khu-vuc';\n\nexport function phiGiao(quan: string, tong: number) {\n  // Đơn từ 500.000 đ được miễn phí giao.\n  if (tong >= 500_000) return 0;\n  return khuVuc(quan).phi;\n}\n" };
      case 'checkpoint': return req.folder !== 'C:/code/cua-hang' ? null : { path: 'C:\\code\\cua-hang\\CHECKPOINT.md', at: new Date().setHours(0, 0, 0, 0) - 3 * 3600000 + 300000, text: checkpoint };
      case 'run': return req.text.startsWith('Kiểm lại') ? Promise.resolve({ thread: 'mau-kiem', text: checked }) : req.text.startsWith('[DNMINH Workspace') ? Promise.resolve({ thread: 'mau', text: weighed })
        : req.text.startsWith('Xem') ? Promise.resolve({ thread: 'mau', text: finished }) : new Promise(() => running(events));
      default: return null;
    }
  };

  /** Copies of an app, their chats, the providers and the network paths of the same invented person. */
  const folders = (app) => ({ rootDir: 'C:/Mau/ban-chay/' + app, defaultUserDataDir: 'C:/Mau/' + app });
  const copies = (app, accounts) => accounts.map((bindAccountId, n) => ({
    id: n ? app + '-ban-' + n : '__default__', name: n ? ['', 'Việc cửa hàng', 'Dòng lệnh thử'][n] : '', userDataDir: n ? `C:/Mau/ban-chay/${app}/${n}` : 'C:/Mau/' + app, workingDir: null, extraArgs: '', bindAccountId,
    createdAt: now - (9 - n) * day, lastLaunchedAt: now - (n + 1) * hour, lastPid: n ? null : 4242, running: n === 0, initialized: true, isDefault: n === 0, followLocalAccount: n === 0, launchMode: n === 2 ? 'cli' : 'app',
  }));
  const talks = [['Trang đặt hoa', 'trang-ban-hoa', 1, 'conversation'], ['Phí giao ba quận', 'trang-ban-hoa', 2, 'subagent'], ['Đổi màu trang chủ', 'trang-ban-hoa', 26, 'conversation'], ['Báo cáo tháng', 'so-chi-tieu', 28, 'conversation'], ['Hỏi nhanh từ dòng lệnh', 'so-chi-tieu', 96, 'external']]
    .map(([title, project, ago, sessionKind], n) => ({ sessionId: '22222222-2222-4222-8222-22222222222' + n, sessionKind, title, cwd: 'C:/code/' + project, projectName: project, updatedAt: now - ago * hour, locationCount: 1,
      locations: [n === 2 ? { instanceId: 'codex-ban-1', instanceName: 'Việc cửa hàng', running: false } : { instanceId: '__default__', instanceName: '', running: n === 0 }] }));
  const modelProviders = [['n1', 'OpenAI chính thức', 'https://api.openai.com/v1', 9, 1], ['n2', 'Nhà cung cấp Mẫu', 'https://api.vidu.test/v1', 6, 2], ['n3', 'Máy chủ ở nhà', 'http://may-nha.test:8080/v1', 3, 1]].map(([id, name, baseUrl, models, keys], n) => ({
    id, name, baseUrl, modelCatalog: Array.from({ length: models }, (_, i) => 'mo-hinh-mau-' + (i + 1)), supportsVision: n < 2, wireApi: n === 2 ? 'chat' : 'responses', supportsWebsockets: false,
    apiKeys: Array.from({ length: keys }, (_, i) => ({ id: id + '-khoa-' + i, name: 'Khóa ' + (i + 1), apiKey: 'mau-khong-phai-khoa-that', createdAt: now * 1000, updatedAt: now * 1000 })), createdAt: now * 1000, updatedAt: now * 1000 }));
  const networkSources = [
    { id: 'nha', name: 'Nhà', kind: 'subscription', updatedAt: now - hour, lastAttemptAt: now - hour, revision: 1, autoUpdate: true, error: null, nodes: Array.from({ length: 12 }, (_, n) => ({ id: 'nut-' + (n + 1), name: (n < 6 ? 'Nhật Bản ' : 'Singapore ') + (n % 6 + 1), protocol: 'vless', supported: true, error: null })), groups: [], default: null, defaultInvalidated: false, usage: { upload: 2e9, download: 16e9, total: 100e9, expireAt: (now + 35 * day) * 1000, at: now - hour } },
    { id: 'van-phong', name: 'Văn phòng', kind: 'manual', updatedAt: now - day, lastAttemptAt: now - day, revision: 1, autoUpdate: false, error: null, nodes: [{ id: 'vp', name: 'Văn phòng', protocol: 'socks5', supported: true, error: null }], groups: [], default: null, defaultInvalidated: false },
    { id: 'chinh', name: 'Chính, dự phòng', kind: 'strategy', updatedAt: now - day, lastAttemptAt: now - day, revision: 1, autoUpdate: false, error: null, nodes: [], groups: [{ id: 'g1', name: 'Chính, dự phòng', kind: 'fallback', members: ['Nhật Bản 1', 'Nhật Bản 2', 'Văn phòng'], supported: true, error: null }], default: null, defaultInvalidated: false },
  ];
  const quotaHistory = () => {
    const step = 30 * 60000, start = Math.floor(Date.now() / step) * step;
    const points = Array.from({ length: 48 }, (_, n) => ({ observedAt: start - (47 - n) * step, bucketStart: start - (47 - n) * step, shortRemaining: Math.max(8, 100 - (n % 10) * 9), weeklyRemaining: Math.round(88 - n * .5) }));
    return { points, shortConsumed: 214, weeklyConsumed: 24, intervalMinutes: 30 };
  };
  const requests = [['gpt-5.5', 1, true, 12400, 820, 900, 6200], ['gpt-5.5-codex', 1, true, 3100, 210, 500, 1800], ['gpt-5.5', 2, false, 48200, 0, null, 30000], ['gpt-5.5-mini', 1, true, 900, 1200, 4100, 11000]].map(([modelId, n, success, inputTokens, outputTokens, firstResponseMs, latencyMs], i) => ({
    timestamp: Date.now() - (i + 1) * 90000, requestId: 'yeu-cau-' + (i + 1), accountId: 'codex_sample_' + n, email: 'codex' + n + '@example.test', apiKeyId: 'khoa-' + n, apiKeyLabel: n === 1 ? 'Máy này' : 'Trang bán hoa', modelId, requestedModel: modelId, upstreamModel: modelId, requestKind: 'text',
    serviceTier: 'standard', reasoningEffort: 'medium', success, httpStatus: success ? 200 : 504, errorCategory: success ? '' : 'timeout', errorMessage: success ? '' : 'Hết giờ chờ', latencyMs, firstResponseMs, outputGenerationMs: success ? latencyMs - firstResponseMs : null, inputTokens, outputTokens, totalTokens: inputTokens + outputTokens,
    cachedTokens: Math.round(inputTokens * .6), reasoningTokens: 0, estimatedCostUsd: (inputTokens + outputTokens) * 0.0000015, modelPricingVersion: 1, inputUsdPerMillion: 1.5, outputUsdPerMillion: 12, cachedInputUsdPerMillion: .15, connectionSource: { peerIp: '127.0.0.1', kind: 'local' }, proxyRoute: { kind: 'direct' } }));

  const preferences = { values: {}, revisions: {} };
  const webPages = [];
  const answers = {
    codex_proxy_direct_hosts_get: () => [], load_ui_preferences: () => preferences,
    codex_local_access_get_request_payload_logging: () => false, codex_local_access_get_request_payload_logging_status: () => ({ pending: false, error: null }),
    migrate_ui_preference_values: ({ legacy }) => { for (const key of Object.keys(legacy)) { preferences.values[key] ??= legacy[key]; preferences.revisions[key] ??= 1; } return preferences; },
    update_ui_preference: ({ key, value }) => { preferences.values[key] = value; preferences.revisions[key] = (preferences.revisions[key] || 0) + 1; return { values: { [key]: value }, revisions: { [key]: preferences.revisions[key] } }; },
    get_general_config: () => general, patch_general_config: () => general, save_general_config: () => null,
    get_network_config: () => ({ ws_enabled: false, ws_port: 19528, actual_port: null, default_port: 19528, report_enabled: false, report_port: 18081, report_token: '', global_proxy_enabled: false, global_proxy_url: '', global_proxy_no_proxy: '' }),
    list_accounts: () => antigravityAccounts, get_current_account: () => antigravityAccounts[0], list_codex_accounts: () => codexAccounts, get_current_codex_account: () => codexAccounts[0],
    list_claude_accounts: () => claudeAccounts, get_provider_current_account_id: (a) => (a.platform === 'claude' || a.provider === 'claude' ? 'claude_sample_3' : null),
    get_local_timezone: () => 420, load_user_memory: () => ({ dismissed: {}, lists: {} }), load_ui_preferences: () => ({}),
    get_available_terminals: () => ['system', 'Windows Terminal', 'PowerShell'], get_downloads_dir: () => 'C:/Mau/Downloads',
    get_group_settings: () => ({ groupMappings: {}, groupNames: {}, groupOrder: [], updatedAt: 0, updatedBy: 'desktop' }),
    get_auto_backup_settings: () => ({ enabled: true, include_accounts: true, include_config: true, retention_days: 15, last_backup_at: null, directory_path: 'C:/Mau/backups' }),
    get_backup_usage: () => ({ total_file_count: 0, total_size_bytes: 0, entries: [] }), get_data_directory_settings: () => ({ current_path: 'C:/Mau/du-lieu', default_path: 'C:/Mau/du-lieu', pending_path: null }),
    codex_list_instances: () => copies('codex', ['codex_sample_1', 'codex_sample_2', 'codex_sample_3']), codex_get_instance_defaults: () => folders('codex'),
    claude_list_instances: () => copies('claude', ['claude_sample_1', 'claude_sample_2']), claude_get_instance_defaults: () => folders('claude'),
    list_instances: () => copies('antigravity', ['ag_sample_1', 'ag_sample_2']), get_instance_defaults: () => folders('antigravity'),
    codex_list_sessions_across_instances: () => talks, codex_get_session_token_stats_across_instances: () => talks.map(({ sessionId }, n) => ({ sessionId, inputTokens: 90000 - n * 14000, outputTokens: 6000, totalTokens: [184000, 62000, 97000, 91000, 4000][n] })),
    codex_list_device_restrictions: () => [], chatgpt_plan_list_accounts: () => [], codex_list_instance_gateways: () => [], codex_local_access_query_overload_counts: () => ({}), antigravity_proxy_list: () => [],
    codex_local_access_query_stats: () => apiWindow(7, 386), codex_local_access_query_account_window_stats: () => [], codex_local_access_update_image_generation_model_catalog: () => apiService, codex_local_access_set_enabled: () => apiService,
    codex_local_access_query_request_logs: () => ({ events: requests, total: requests.length, page: 1, pageSize: 20, totalPages: 1 }),
    codex_quota_history_settings: () => ({ defaultAccountId: 'codex_sample_1' }), get_codex_quota_history: () => quotaHistory(), get_codex_storage_paths: () => ({ providerStorePath: 'C:/Mau/codex/nha-cung-cap.json', configPath: 'C:/Mau/codex/config.toml', authPath: 'C:/Mau/codex/dang-nhap' }),
    list_auto_backup_files: () => [['Hôm nay', 4.8, 2], ['Hôm qua', 4.7, 20], ['Hôm kia', 4.7, 44]].map(([name, size, ago]) => ({ file_name: 'sao-luu-' + name + '.zip', path: 'C:/Mau/backups/' + name + '.zip', file_kind: 'zip', size_bytes: size * 1048576, modified_at_ms: Date.now() - ago * 3600000 })),
    codex_unified_proxy_get: () => ({ mode: 'all_accounts', binding: { protocol: 'subscription', sourceId: 'nha', itemId: 'nut-1', groupId: null, sourceName: 'Nhà', name: 'Nhật Bản 1', selectedName: 'Nhật Bản 1' }, eligibleAccountIds: codexAccounts.map(({ id }) => id), independentAccountIds: ['codex_sample_3'], disabledAccountIds: [], staleError: null }),
    codex_proxy_activity_summary: () => codexAccounts.slice(0, 3).map(({ id }, n) => ({ accountId: id, supported: true, enabled: n === 0, connectionCount: 3 - n, upload: 420000 * (3 - n), download: 9800000 * (3 - n) })),
    codex_proxy_activity_snapshot: () => ({ supported: true, enabled: true, captureError: null, connectionsError: null, logs: [], connections: [] }),
    codex_local_access_get_state: () => (startPage === 'codex-api-service' ? apiService : null), codex_get_cli_runtime_config: () => ({ codexCliPath: '', nodePath: '' }), load_codex_model_providers: () => JSON.stringify(modelProviders),
    load_account_group_snapshot: () => ({ data: '[]', revision: 1 }),
    get_codex_quick_config: () => ({ context_window_1m: false, auto_compact_token_limit: 0, experimental_model_catalog_enabled: false, experimental_model_catalog_available: true,
      experimental_model_catalog_models: [], experimental_model_catalog_reset_models: [], context_management_experimental_mode: false }),
    get_codex_app_speed_config: () => ({ speed: 'standard', globalStatePath: 'C:/Mau/state.json' }),
    get_codex_api_service_app_speed_config: () => ({ speed: 'standard', globalStatePath: 'C:/Mau/state.json' }),
    // A sign-in that waits for the browser: the address is there, the answer never comes.
    codex_oauth_login_start: () => ({ loginId: 'mau', authUrl: 'https://dang-nhap.example.test/codex' }), codex_oauth_login_completed: () => new Promise(() => {}),
    claude_oauth_login_start: () => ({ loginId: 'mau', verificationUri: 'https://dang-nhap.example.test/claude' }), claude_oauth_login_complete: () => new Promise(() => {}),
    claude_oauth_login_prepare: () => ({ loginId: 'mau', verificationUri: 'https://dang-nhap.example.test/claude' }), list_ssh_servers: () => ({ servers: [] }),
    prepare_oauth_url: () => 'https://dang-nhap.example.test/antigravity', complete_oauth_login: () => new Promise(() => {}),
    ai_browser_list_profiles: () => [{ id: 'web-1', name: 'Hồ sơ chính', browser: 'edge', color: '#7a4df0', created_at: now, last_opened_at: now - hour, archived: false, bookmarks: [{ id: 'ghim-1', title: 'Kế hoạch mùa hoa', url: 'https://chatgpt.com/c/mau-1' }, { id: 'ghim-2', title: 'Bảng giá', url: 'https://chatgpt.com/c/mau-2' }] }, { id: 'web-2', name: 'Công việc', browser: 'chrome', color: '#d65cc6', created_at: now, last_opened_at: null, archived: false, bookmarks: [] }],
    ai_browser_detect_browsers: () => [{ kind: 'edge', name: 'Microsoft Edge', path: 'C:/Mau/msedge.exe' }],
    ai_browser_embedded_status: () => ({ supported: true, engine: 'webview2', lightsession_supported: true, active_profile_id: webPages[0]?.profile_id ?? null, visible: webPages.length > 0, sessions: webPages }),
    ai_browser_embedded_activate: ({ profileId }) => {
      webPages.splice(0, 1, { profile_id: profileId, status: 'ready', visible: true, light_session_enabled: true, zoom_factor: 1, created_at: now, last_activated_at: now, current_origin: 'https://chatgpt.com' });
      return { session: webPages[0], cold_start: true, elapsed_ms: 120 };
    },
    get_platform_launch_path: () => ({ path: 'C:/Mau/app.exe', exists: true }), logs_get_snapshot: () => logSnapshot,
    codex_proxy_engine_status: () => ({ supported: true, version: '1.19.0', installedVersion: '1.19.0', assetName: 'mau.zip', archiveBytes: 14000000, jobId: null, phase: 'idle', receivedBytes: 0, totalBytes: null, error: null }),
    codex_proxy_catalog_list: () => ({ sources: networkSources }),
    'plugin:app|version': () => '3.2.0', 'plugin:window|scale_factor': () => 1, 'plugin:window|is_maximized': () => false, 'plugin:path|resolve_directory': () => 'C:/Mau',
  };
  /** The board, schedules and notes of an invented flower shop. */
  const board = () => {
    const lead = '00000000-0000-4000-8000-00000000000', home = 'C:/code/cua-hang', site = 'C:/code/trang-chu';
    const at = (hours) => Date.now() + hours * 3600000;
    const card = (n, folder, goal, status, more = {}) => ({ id: 'mau-' + n, folder, goal, status, at: at(-n * 3), attempt: 0, ...more });
    const alarm = (n, text, interval, due, more = {}) => ({ id: 'lich-' + n, session: lead + n, identity: '', folder: home, due, interval, visible: false, text, model: '', effort: '', active: true, resume: true, ...more });
    const measure = (n, slot, model, kind, minutes, tokens, ok = true) => ({ who: slot, slot, model, kind, ms: minutes * 60000, tokens, ok, at: at(-n) });
    return {
      items: [
        card(1, home, 'Nhắc khách sắp tới ngày kỷ niệm, soạn sẵn tin cho từng người', 'pending', { priority: true }),
        card(2, home, 'Gộp hai trang giới thiệu làm một', 'pending', { after: 'mau-4' }),
        card(3, site, 'Thay ảnh bìa theo mùa', 'pending', { due: at(20) }),
        card(4, home, 'Viết mô tả cho 12 bó hoa mới', 'review', { lead: lead + 2, attempt: 2, approvalId: 'mau', history: ['Đã viết 12 mô tả, mỗi bó một đoạn dài.'], feedback: 'Câu mở đầu ngắn hơn',
          result: 'Đã viết lại 12 mô tả, mỗi bó 2 câu.\nCâu mở đầu dài nhất còn 9 chữ.', reports: [{ name: 'Soát chính tả', key: 'tk2', text: 'Không còn lỗi chính tả. Đổi "dành dành" thành "dành cho".' }] }),
        card(5, site, 'Sửa chân trang trên điện thoại', 'running', { lead: lead + 4 }),
        card(6, home, 'Sửa lỗi giỏ hàng mất khi tải lại trang', 'done', { lead: lead + 3, result: 'Giỏ hàng được giữ lại sau khi tải lại.' }),
        card(7, home, 'Đổi số điện thoại ở mọi trang', 'done', { result: 'Đã đổi ở 6 trang.' }),
      ],
      notes: { [home]: 'Giá luôn ghi bằng đồng. Chưa đưa gì lên trang thật khi chưa hỏi.' },
      shared: [
        { id: 'nho-1', title: 'Cách viết', text: 'Câu ngắn, xưng "tiệm", không dùng chữ viết tắt.', folders: ['*'], updated: at(-2) },
        { id: 'nho-2', title: 'Giờ mở cửa', text: '7 giờ tới 20 giờ mỗi ngày, Chủ nhật đóng lúc 18 giờ.', folders: [home], updated: at(-30) },
      ],
      alarms: [
        alarm(1, 'Tóm tắt đơn hàng hôm nay và các đơn chưa giao', 86400000, at(5), { last: at(-19), lastReport: 'Hôm nay có 14 đơn, 2 đơn chưa giao.' }),
        alarm(3, 'Soát lại số lượng hoa trong kho', 604800000, at(60)),
      ],
      measures: [measure(4, 'tk1', 'mau-lon', 'viết mã', 6, 48000), measure(9, 'tk1', 'mau-lon', 'viết mã', 4, 36000), measure(12, 'tk2', 'mau-lon', 'soát lại', 2, 15000), measure(20, 'claude_sample_1', 'mau-lon', 'viết chữ', 3, undefined, false)],
      limit: 60, day: new Date().toLocaleDateString('sv-SE'), counts: { mau: 14 }, controls: { autoSwitch: true },
    };
  };
  /** Stores the board the way the app does: encrypted with the key kept beside it. */
  const saveBoard = () => navigator.locks.request('sample-board', async () => {
    const wait = (request) => new Promise((resolve, reject) => { request.onsuccess = () => resolve(request.result); request.onerror = () => reject(request.error); });
    const opening = indexedDB.open('dnminh.agentHub.recovery', 1);
    opening.onupgradeneeded = () => opening.result.createObjectStore('records');
    const database = await wait(opening);
    const records = (mode) => database.transaction('records', mode).objectStore('records');
    let key = await wait(records('readonly').get('_key'));
    if (!key) {
      key = await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt']);
      await wait(records('readwrite').put(key, '_key'));
    }
    const iv = crypto.getRandomValues(new Uint8Array(12)), text = new TextEncoder();
    const additionalData = text.encode(JSON.stringify(['_projectBoard', 'v1', 'local', undefined, '']));
    const data = await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData }, key, text.encode(JSON.stringify(board())));
    await wait(records('readwrite').put({ iv, data }, '_projectBoard'));
    database.close();
  });
  // Usage of the last days, with the same shapes as the three readers.
  const localDay = (back) => { const at = new Date(Date.now() - back * 86400000); return `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, '0')}-${String(at.getDate()).padStart(2, '0')}`; };
  const pace = [62, 88, 40, 95, 71, 30, 54];
  const codexUsage = (args) => {
    const only = args.query?.model;
    const byModel = [['gpt-5.5', 770000, 556000, 10000, 92, 5.2], ['gpt-5.5-codex', 454000, 324000, 6000, 41, 2.1]].filter(([key]) => !only || key === only)
      .map(([key, inputTokens, cachedInputTokens, outputTokens, requestCount, estimatedCostUsd]) => ({ key, label: key, inputTokens, cachedInputTokens, outputTokens, totalTokens: inputTokens + outputTokens, requestCount, estimatedCostUsd }));
    const sum = (field) => byModel.reduce((all, row) => all + row[field], 0);
    const totals = Object.fromEntries(['inputTokens', 'cachedInputTokens', 'outputTokens', 'totalTokens', 'requestCount', 'estimatedCostUsd'].map((field) => [field, sum(field)]));
    return { totals, byModel, byDay: pace.map((share, back) => ({ key: localDay(back), label: '', totalTokens: Math.round(totals.totalTokens * share / 440) })), byHour: [], byInstance: [], byProject: [], projectsPending: false, modelOptions: [], projectOptions: [], instances: [], filesTracked: 12, eventCount: 133, deferredFiles: 0, lastErrorCount: 0 };
  };
  const antigravityUsage = (args) => {
    const only = args.query?.model;
    const byModel = [['gemini-3-pro', 'Gemini 3 Pro', 77000, 189000, 7000, 26, 1.2], ['gemini-3-flash', 'Gemini 3 Flash', 38000, 97000, 2000, 14, 0.3]].filter(([id]) => !only || id === only)
      .map(([modelId, modelDisplayName, inputTokens, cacheReadTokens, outputTokens, exactTurnCount, estimatedCostUsd]) => ({ modelId, modelDisplayName, exactTurnCount, estimatedCostUsd, cacheSavingsUsd: 0.4, exact: { inputTokens, cacheReadTokens, cacheWriteTokens: 0, outputTokens, thinkingTokens: 0, totalTokens: inputTokens + cacheReadTokens + outputTokens } }));
    const exact = Object.fromEntries(['inputTokens', 'cacheReadTokens', 'cacheWriteTokens', 'outputTokens', 'thinkingTokens', 'totalTokens'].map((field) => [field, byModel.reduce((all, row) => all + row.exact[field], 0)]));
    return { summary: { scan: { dataDirExists: true, warnings: [] }, kpi: { exact, estimated: { inputTokens: 9000, outputTokens: 1000, totalTokens: 10000, estimatedTurnCount: 2 }, exactTurns: 40, estimatedTurns: 2, totalConversations: 5 }, byModel, timeSeries: pace.map((share, back) => ({ bucketKey: localDay(back), exact: { totalTokens: Math.round(exact.totalTokens * share / 440) } })) }, conversations: { items: [] }, settings: {} };
  };
  const claudeUsage = () => {
    const byModel = [['claude-opus-5-6', 459000, 331000, 13000, 64, 7.1], ['claude-sonnet-5-6', 303000, 219000, 7000, 58, 2.3], ['claude-haiku-4-5-20251001', 79000, 57000, 1000, 31, 0.2]]
      .map(([model, inputTokens, cachedInputTokens, outputTokens, requestCount, estimatedCostUsd]) => ({ model, requestCount, estimatedCostUsd, cacheSavingsUsd: 1.1, totals: { inputTokens, outputTokens, cachedInputTokens, cacheWriteTokens: 0, totalTokens: inputTokens + outputTokens } }));
    const totals = Object.fromEntries(['inputTokens', 'outputTokens', 'cachedInputTokens', 'cacheWriteTokens', 'totalTokens'].map((field) => [field, byModel.reduce((all, row) => all + row.totals[field], 0)]));
    return { totals, requestCount: 153, sessionCount: 2, recordsFound: 153, rootsFound: 1, filesScanned: 4, partial: false, warningCount: 0, scannedAt: 1, byHour: [],
      sessions: byModel.map((row, back) => ({ sessionId: `mau-${back + 1}`, model: row.model, lastTimestamp: Math.floor(Date.now() / 1000) - back * 5400, requestCount: row.requestCount, totals: row.totals })), byModel,
      byDay: pace.flatMap((share, back) => byModel.map((row) => ({ key: localDay(back), model: row.model, totalTokens: Math.round(row.totals.totalTokens * share / 440) }))) };
  };
  Object.assign(answers, {
    codex_sync_session_usage: (args) => ({ imported: 0, skipped: 0, filesScanned: 12, filesChanged: 0, deferredFiles: 0, errors: [], rebuilt: false, report: codexUsage(args) }),
    codex_query_session_usage: codexUsage, antigravity_sync_token_usage: antigravityUsage, antigravity_query_token_usage: antigravityUsage, claude_query_session_usage: claudeUsage,
  });
  const report = { unknown: {}, errors: [], calls: {}, saveBoard };
  const callbacks = new Map();
  let next = 1;
  window.isTauri = true;
  window.uiScreens = report;
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
    plugins: { path: { sep: '\\', delimiter: ';' } },
    convertFileSrc: (path) => path,
    transformCallback(callback) { const id = next++; callbacks.set(id, callback); return id; },
    unregisterCallback(id) { callbacks.delete(id); },
    async invoke(command, args = {}) {
      report.calls[command] = (report.calls[command] || 0) + 1;
      if (command === 'agent_hub') return structuredClone(await agentHub(args.req, args.events));
      if (command === 'plugin:event|listen') return next++;
      if (command in answers) return structuredClone(await answers[command](args));
      if (!command.startsWith('plugin:')) report.unknown[command] = (report.unknown[command] || 0) + 1;
      return /(^|_)list(_|$)/.test(command) ? [] : null;
    },
  };
  window.addEventListener('error', (event) => report.errors.push(String(event.message)));
  window.addEventListener('unhandledrejection', (event) => report.errors.push('Promise: ' + String(event.reason?.message || event.reason)));
})();
