import test from 'node:test';
import assert from 'node:assert/strict';
import {
  accessLabel, accountStatus, capAccess, contextBlock, contextKey, contextMark, fingerprint, grantOf, handoffText, low, nextReset, normalizeAccess,
  parseDirectives, pickAccounts, pool, quotaError, resultsMessage, successor, signature, visibleText, workerBrief,
} from '../src/pages/agentHub/workspace';
import type {Identity} from '../src/pages/agentHub/hub';

const account = (slot: string, used: number, more: Partial<Identity> = {}): Identity => ({
  kind: 'codex', slot, email: slot + '@example.test', logged: true, installed: true,
  quota: [{used, minutes: 300, reset: 0}], ...more,
});
const claude: Identity = {kind: 'claude', slot: '', email: 'c@example.test', logged: true, installed: true};
const block = (json: string) => '```dnminh\n' + json + '\n```';

test('a session of the user is never read-only, and work the AI hands out never exceeds the session that asked', () => {
  // What the user grants: work in the project and ask first, or full access. A saved "read" is an old layout.
  for (const saved of ['read', 'agent', 'write', undefined, null, 7]) assert.equal(grantOf(saved), 'agent');
  assert.equal(grantOf('full'), 'full');
  // What the AI picks for one piece of work.
  assert.equal(normalizeAccess('full'), 'full');
  assert.equal(normalizeAccess('write'), 'agent');
  assert.equal(normalizeAccess(undefined, 'read'), 'read');
  assert.equal(capAccess('full', 'agent'), 'agent');
  assert.equal(capAccess('read', 'full'), 'read');
  assert.equal(capAccess('read', 'agent'), 'read');
  assert.equal(capAccess(undefined, 'agent'), 'agent');
  assert.equal(capAccess(undefined, 'full'), 'full');
  assert.deepEqual((['read', 'agent', 'full'] as const).map(a => accessLabel(a)), ['Chỉ đọc', 'Đọc và sửa', 'Toàn quyền']);
});

test('a reply without a dnminh block is left exactly as the AI wrote it', () => {
  const reply = 'Đã sửa xong.\n\n```ts\nconst a = 1;\n```\n\nBạn kiểm tra giúp.';
  assert.deepEqual(parseDirectives(reply), {text: reply, directives: [], errors: []});
  assert.equal(visibleText(reply), reply);
});

test('the AI decides what to delegate, to whom and with which access', () => {
  const reply = 'Tôi chia làm hai phần.\n\n' + block(JSON.stringify({delegate: [
    {title: 'Kiểm thử', task: 'Chạy npm test và báo lỗi', account: 'TK2', access: 'read'},
    {task: 'Rà soát giao diện\nXem trang chính', account: 'claude', effort: 'high', model: 'opus', folder: 'D:/other'},
    'Tóm tắt thay đổi',
  ]}));
  const parsed = parseDirectives(reply);
  assert.equal(parsed.text, 'Tôi chia làm hai phần.');
  assert.deepEqual(parsed.errors, []);
  assert.equal(parsed.directives.length, 1);
  const d = parsed.directives[0];
  assert.ok(d.kind === 'delegate');
  assert.deepEqual(d.tasks[0], {title: 'Kiểm thử', task: 'Chạy npm test và báo lỗi', account: 'tk2', access: 'read',
    folder: undefined, model: undefined, effort: undefined});
  assert.equal(d.tasks[1].title, 'Rà soát giao diện');
  assert.deepEqual([d.tasks[1].account, d.tasks[1].effort, d.tasks[1].model, d.tasks[1].folder], ['claude', 'high', 'opus', 'D:/other']);
  assert.deepEqual([d.tasks[2].task, d.tasks[2].account], ['Tóm tắt thay đổi', undefined]);
});

test('open, find and title requests are read from one or several blocks', () => {
  const parsed = parseDirectives(['Để tôi tìm.', block('{"find":"ai-workspace"}'), 'Rồi mở.',
    block('[{"open":"D:\\\\code\\\\app"},{"title":"Sửa lỗi đăng nhập"}]')].join('\n\n'));
  assert.deepEqual(parsed.directives, [{kind: 'find', query: 'ai-workspace'}, {kind: 'open', folder: 'D:\\code\\app'},
    {kind: 'title', title: 'Sửa lỗi đăng nhập'}]);
  assert.equal(parsed.text, 'Để tôi tìm.\n\nRồi mở.');
});

test('a malformed request is reported back to the AI instead of being guessed', () => {
  const bad = parseDirectives('x\n' + block('{delegate: nope}'));
  assert.equal(bad.directives.length, 0);
  assert.match(bad.errors[0], /JSON/);
  const unknown = parseDirectives(block('{"shell":"rm -rf /"}'));
  assert.equal(unknown.directives.length, 0);
  assert.match(unknown.errors[0], /chưa được hỗ trợ: shell/);
  // A request for eleven pieces of work is taken whole: there is no ceiling apart from the sessions that fit.
  const eleven = parseDirectives(block(JSON.stringify({delegate: Array.from({length: 11}, (_, i) => ({task: 'việc ' + i}))})));
  assert.ok(eleven.directives[0].kind === 'delegate' && eleven.directives[0].tasks.length === 11);
  assert.deepEqual(eleven.errors, []);
  const many = parseDirectives(block(JSON.stringify({delegate: Array.from({length: 30}, (_, i) => ({task: 'việc ' + i}))})));
  assert.ok(many.directives[0].kind === 'delegate' && many.directives[0].tasks.length === 24);
  assert.match(many.errors[0], /mở được 24 phiên/);
  assert.match(parseDirectives(block('{"delegate":[{"title":"thiếu"}]}')).errors[0], /thiếu trường task/);
});

test('a block that is still streaming is hidden, ordinary code is not', () => {
  assert.equal(visibleText('Đang chia việc.\n\n```dnminh\n{"delegate":[{"ta'), 'Đang chia việc.');
  assert.equal(visibleText('Xong.\n\n' + block('{"title":"A"}') + '\n'), 'Xong.');
  assert.equal(visibleText('```json\n{"dnminh":1}\n```'), '```json\n{"dnminh":1}\n```');
});

test('named accounts are honoured and auto spreads work over the accounts with most quota', () => {
  const accounts = [account('tk1', 80), account('tk2', 10), account('tk3', 40), claude, account('tk9', 0, {logged: false})];
  const picked = pickAccounts([{title: 'a', task: 'a', account: 'tk1'}, {title: 'b', task: 'b'}, {title: 'c', task: 'c'},
    {title: 'd', task: 'd', account: 'claude'}, {title: 'e', task: 'e', account: 'tk9'}], accounts, accounts[0]);
  assert.equal(picked[0].account?.slot, 'tk1');
  // The lead and the first task already use tk1, so the other accounts take the automatic ones.
  assert.deepEqual(new Set([picked[1].account, picked[2].account].map(a => a?.slot || a?.kind)).has('tk1'), false);
  assert.equal(picked[3].account?.kind, 'claude');
  assert.match(picked[4].note || '', /Không có tài khoản tk9/);
  assert.ok(picked[4].account);
  assert.equal(pickAccounts([{title: 'x', task: 'x'}], [])[0].account, undefined);
});

test('two slots of one subscription count as one person when spreading work', () => {
  const twin = account('tk2', 5, {email: 'tk1@example.test'});
  assert.deepEqual(pool([account('tk1', 5), twin, account('tk3', 50)]).map(a => a.slot), ['tk1', 'tk3']);
});

test('quota hand-over prefers an idle account of the same provider and never returns to a tried one', () => {
  const a = account('tk1', 99), b = account('tk2', 30), c = account('tk3', 20);
  assert.equal(low(a), true);
  assert.equal(low(b), false);
  assert.equal(low({...claude, quota: [{used: 97, minutes: 300, reset: 0}]}), true);
  assert.equal(successor(a, [a, b, c, claude], new Set())?.slot, 'tk3');
  assert.equal(successor(a, [a, b, c, claude], new Set(), ['tk3'])?.slot, 'tk2');
  assert.equal(successor(a, [a, b, c, claude], new Set([signature(b), signature(c)]))?.kind, 'claude');
  assert.equal(successor(a, [a, {...a, slot: 'tk4'}], new Set()), undefined);
  assert.equal(successor(a, [a, account('tk5', 99)], new Set()), undefined);
  for (const text of ["You've hit your usage limit. Try again at 3pm.", 'HTTP 429', 'Rate limit exceeded', "You've hit your limit · resets 3am", 'Hạn mức đã hết'])
    assert.equal(quotaError(text), true, text);
  for (const text of ['Đã dừng.', 'thread/resume · not found', 'ECONNRESET']) assert.equal(quotaError(text), false, text);
});

test('the context tells the AI what it has, names accounts by slot and never by email', () => {
  const me = account('tk1', 20, {space: 'Team'});
  const around = {account: me, folder: 'D:/code/app', access: 'agent' as const, accounts: [me, account('tk2', 60), claude],
    busy: ['tk2'], projects: ['D:/code/app', 'D:/code/shop'], notes: 'Dùng pnpm.', preference: '', free: 5,
    repo: {group: 'g', root: 'D:/code/app', head: 'abcdef1234567', dirty: true, branch: 'main', name: 'app'}};
  const text = contextBlock(around);
  assert.ok(text.startsWith(contextMark));
  for (const part of ['tk1', 'tk2', 'claude', 'D:/code/app', 'D:/code/shop', 'main', 'Dùng pnpm.', '```dnminh', '"delegate"', '"open"', '"find"'])
    assert.ok(text.includes(part), part);
  assert.doesNotMatch(text, /@example\.test/);
  // Quota moves all the time. It must not force the block to be sent again.
  assert.equal(contextKey(around), contextKey({...around, accounts: [me, account('tk2', 61), claude]}));
  assert.notEqual(contextKey(around), contextKey({...around, folder: 'D:/code/shop'}));
  assert.notEqual(contextKey(around), contextKey({...around, access: 'full' as const}));
  // The AI is told that the access of each piece of work is its own call, and what it shares with the sessions it opens.
  for (const part of ['"read"', '"agent"', 'do bạn chọn', 'dùng chung thư mục', 'git worktree'])
    assert.ok(text.includes(part), part);
  assert.ok(!text.includes('"full" khi'), 'a session without full access cannot hand it out');
  assert.ok(contextBlock({...around, access: 'full'}).includes('"full" khi'));
  const brief = workerBrief({account: claude, folder: 'D:/code/app', access: 'read', lead: 'TK1', goal: 'Sửa lỗi đăng nhập'});
  assert.ok(brief.startsWith(contextMark) && brief.includes('TK1') && brief.includes('Sửa lỗi đăng nhập'));
  assert.doesNotMatch(brief, /@example\.test|```dnminh/);
  // What the Workspace sends is facts. It tells no AI how to think, what language to answer in or how to report.
  const told = /Trả lời bằng|Hãy tự suy nghĩ|báo cáo cụ thể|Hãy tự đánh giá|Tối đa \d+ phần việc/;
  const results = resultsMessage({reports: [{title: 'A', who: 'TK2', text: 'ok', ok: true}]});
  for (const sent of [text, brief, results]) assert.doesNotMatch(sent, told);
  assert.ok(text.includes('không đặt thêm luật nào') && text.includes('còn chỗ cho 5 phiên con'));
  assert.ok(brief.includes('gửi nguyên văn về phiên chính') && results.includes('Các phiên con đã dừng ở đây'));
  // Whether work moves to another account by itself is the user's switch, and the AI is told how it stands.
  assert.ok(text.includes('tự chuyển phần việc sang tài khoản khác'));
  const fixed = contextBlock({...around, moves: false});
  assert.ok(fixed.includes('đã tắt tự chuyển tài khoản') && !fixed.includes('tự chuyển phần việc sang tài khoản khác'));
  assert.notEqual(contextKey(around), contextKey({...around, moves: false}));
});

test('the AI learns which models each provider offers, and that one account can still run work side by side', () => {
  const me = account('tk1', 20, {models: [{id: 'gpt-main', label: 'Main', efforts: ['low', 'high'], base: true}, {id: 'gpt-mini', label: 'Mini', efforts: []}]});
  const other = account('tk2', 60, {models: [{id: 'gpt-main', label: 'Main', efforts: ['low', 'high']}]});
  const base = {account: me, folder: 'D:/code/app', access: 'agent' as const, accounts: [me, other, claude]};
  const text = contextBlock(base);
  assert.ok(text.includes('Codex: gpt-main, gpt-mini') && text.includes('Claude Code: opus, sonnet, haiku'), 'model names');
  assert.notEqual(contextKey(base), contextKey({...base, accounts: [{...me, models: []}, other, claude]}));
  const alone = contextBlock({...base, accounts: [me]});
  assert.ok(alone.includes('chính tài khoản này') && !alone.includes('Claude Code: opus'));
  assert.ok(!contextBlock({...base, accounts: [{...me, models: undefined}]}).includes('Mô hình có thể chỉ định'));
});

test('when every account is out of quota the Workspace knows which one is back first', () => {
  const now = 1_000_000_000_000, at = (minutes: number) => now / 1000 + minutes * 60;
  const spent = (slot: string, ...windows: [number, number][]) =>
    account(slot, 0, {quota: windows.map(([used, minutes]) => ({used, minutes: 300, reset: at(minutes)}))});
  // An account works again only when each of its used-up windows has passed.
  assert.deepEqual(nextReset([spent('tk1', [100, 90]), spent('tk2', [100, 30], [97, 240]), spent('tk3', [40, 10])], now), {key: 'tk1', at: now + 90 * 60_000});
  assert.deepEqual(nextReset([spent('tk2', [100, 30], [50, 240])], now), {key: 'tk2', at: now + 30 * 60_000});
  // No reported window, a window already over, an account that is signed out: nothing to wait for.
  assert.equal(nextReset([claude, spent('tk1', [100, -5]), {...spent('tk2', [100, 30]), logged: false}], now), undefined);
  assert.equal(nextReset([], now), undefined);
});

test('results go back to the AI whole, long reports keep their start and their end', () => {
  const long = 'ĐẦU ' + 'x'.repeat(200000) + ' CUỐI';
  const text = resultsMessage({reports: [{title: 'Kiểm thử', who: 'TK2', text: 'Đạt 12/12', ok: true},
    {title: 'Rà soát', who: 'CLAUDE', text: long, ok: false, note: 'hết hạn mức'}], notes: ['Đã mở 2 phiên.'], errors: ['sai JSON']});
  assert.ok(text.startsWith(contextMark));
  for (const part of ['Đã mở 2 phiên.', 'sai JSON', 'Kiểm thử · TK2 · xong', 'Đạt 12/12', 'Rà soát · CLAUDE · chưa xong · hết hạn mức', 'ĐẦU', 'CUỐI', 'đã lược'])
    assert.ok(text.includes(part), part);
  assert.ok(text.length < 110000);
  assert.ok(!resultsMessage({notes: ['Đã chuyển thư mục.']}).includes('Các phiên con đã dừng'));
  // Quota has moved since the session was briefed, so the current figures travel with the results.
  const status = accountStatus([account('tk1', 38), account('tk2', 92), claude], ['tk2']);
  assert.equal(status, 'Tài khoản lúc này: tk1 · còn 62% hạn mức | claude | tk2 · còn 8% hạn mức · đang bận');
  assert.doesNotMatch(status, /@example\.test/);
  assert.ok(resultsMessage({reports: [{title: 'A', who: 'TK2', text: 'ok', ok: true}], status}).includes(status));
  assert.ok(!resultsMessage({notes: ['Đã chuyển thư mục.'], status}).includes(status), 'no delegation, no status line');
  // What the user typed while the work was out comes last, in their own words.
  const withWords = resultsMessage({reports: [{title: 'A', who: 'TK2', text: 'ok', ok: true}], status, added: ['Bỏ phần giao diện.', 'Thêm kiểm thử.']});
  assert.ok(withWords.endsWith('Đây là lời người dùng:\nBỏ phần giao diện.\n\nThêm kiểm thử.'), withWords.slice(-200));
  assert.ok(!resultsMessage({reports: [{title: 'A', who: 'TK2', text: 'ok', ok: true}], added: []}).includes('nhắn thêm'));
});

test('a hand-over carries the goal, the recent turns and the unfinished answer, with secrets masked', () => {
  const text = handoffText({from: 'TK1', reason: 'sắp hết hạn mức', goal: 'Sửa lỗi đăng nhập',
    log: [{type: 'you', text: 'Sửa lỗi đăng nhập'}, {type: 'note', text: 'bỏ qua'}, {type: 'reply', text: 'Đã tìm ra nguyên nhân. password=abc123XYZ'}],
    partial: 'Đang sửa auth.ts', text: 'Làm tiếp đi'});
  assert.ok(text.startsWith(contextMark));
  for (const part of ['TK1', 'sắp hết hạn mức', 'Mục tiêu ban đầu: Sửa lỗi đăng nhập', 'Người dùng: Sửa lỗi đăng nhập', 'AI: Đã tìm ra nguyên nhân.',
    'Đang sửa auth.ts', 'Tin nhắn hiện tại của người dùng:\nLàm tiếp đi'])
    assert.ok(text.includes(part), part);
  assert.doesNotMatch(text, /abc123XYZ|bỏ qua/);
  assert.equal(handoffText({from: 'TK1', reason: 'x', log: [], text: 'Câu hỏi mới'}), 'Câu hỏi mới');
  assert.equal(fingerprint('a'), fingerprint('a'));
  assert.notEqual(fingerprint('a'), fingerprint('b'));
});
