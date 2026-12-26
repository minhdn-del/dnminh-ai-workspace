import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import postcss from 'postcss';
import { deferred, loadHookModule, settlePromises } from '../../../tests/helpers/reactHookHarness';
import { filterCodexSessionsByKind } from '../../utils/codexSessionFilters';

function nodes(tree: any): any[] {
  if (Array.isArray(tree)) return tree.flatMap(nodes);
  return tree && typeof tree === 'object' ? [tree, ...nodes(tree.props?.children)] : [];
}
function text(tree: any): string {
  if (Array.isArray(tree)) return tree.map(text).join('');
  return tree && typeof tree === 'object' ? text(tree.props?.children) : String(tree ?? '');
}
const prefix = 'codex.sessionManager.actions.';
async function harness(options: { read?: (options: unknown) => Promise<unknown[]>; deadline?: (promise: Promise<unknown>) => Promise<unknown> } = {}) {
  const sessions = Array.from({ length: 18 }, (_, index) => ({
    sessionId: `chat-${index}`, cwd: index < 10 ? '/project-a' : '/project-b',
    title: `Chat ${index}`, updatedAt: 1, locations: [], sessionKind: 'conversation',
  }));
  const store = { instances: [], listSessionsAcrossInstances: options.read ?? (async () => sessions),
    getSessionTokenStatsAcrossInstances: async () => [] };
  const t = (key: string, vars?: { count?: number }) => vars?.count === undefined ? key : `${key} ${vars.count}`;
  const error = { message: null, scrollKey: 0, set() {} };
  const h = loadHookModule(new URL('./CodexSessionManager.tsx', import.meta.url), {
    'react-i18next': { useTranslation: () => ({ t, i18n: { resolvedLanguage: 'en' } }) },
    '@tauri-apps/plugin-dialog': {},
    '@tauri-apps/api/event': { listen: async () => () => {} },
    '../../hooks/useEscClose': { useEscClose() {} },
    '../../hooks/useDurableUiSetting': { useDurableUiSetting: () => null },
    '../../stores/useCodexInstanceStore': { useCodexInstanceStore: (selector: any) => selector(store) },
    '../../services/codexInstanceService': {},
    '../../utils/codexSessionFilters': { filterCodexSessionsByKind },
    '../../utils/usageReadDeadline': { withUsageReadDeadline: options.deadline ?? ((promise: Promise<unknown>) => promise) },
    '../ModalErrorMessage': { ModalErrorMessage: 'error', useModalErrorState: () => error },
    '../SingleSelectDropdown': { SingleSelectDropdown: 'dropdown' },
    '../../ui': { ActionMenu: 'menu', Button: 'button', Card: 'section', Select: 'select-box', showToast() {} },
    './CodexSessionVisibilityRepairModal': { CodexSessionVisibilityRepairModal: 'repair-dialog' },
    './CodexSessionUsagePanel': { CodexSessionUsagePanel: 'usage-panel' },
  }, { localStorage: { getItem: () => null }, window: { setTimeout, clearTimeout }, console });
  h.render(() => h.exports.CodexSessionManager());
  await settlePromises(); h.flush(); await settlePromises();
  const rendered = () => nodes(h.flush());
  /** A button, or an entry of the "..." menu. */
  const buttons = (key: string) => rendered().flatMap((node) => {
    if (node.type === 'button') return text(node).includes(key) ? [node] : [];
    if (node.type !== 'menu') return [];
    return node.props.items.filter((item: any) => item.label === key)
      .map((item: any) => ({ props: { disabled: item.disabled, onClick: item.onSelect } }));
  });
  const button = (key: string) => {
    const matches = buttons(prefix + key);
    assert.ok(matches.length > 0, `${key} must have a button`);
    return matches[0];
  };
  const groups = () => rendered().filter((node) => node.props?.className === 'codex-session-folder__checkbox');
  const rows = () => rendered().filter((node) => node.props?.className === 'codex-session-row__checkbox');
  /** The bar with the batch actions is there only while something is selected. */
  const assertCount = (count: number) => {
    for (const action of ['copyToInstance', 'exportSessions', 'moveToTrash']) {
      const matches = buttons(prefix + action);
      assert.equal(matches.length, count === 0 ? 0 : 1);
      if (count) assert.equal(matches[0].props.disabled, false);
    }
    const bar = rendered().filter((node) => node.props?.className === 'codex-session-manager__picked');
    assert.equal(bar.length, count === 0 ? 0 : 1);
    if (count) assert.ok(text(bar[0]).startsWith(`codex.sessionManager.selectedCount ${count}`));
  };
  return { h, rendered, button, buttons, groups, rows, assertCount };
}

test('rapid batched group toggles use the latest selection and preserve other groups', async () => {
  const app = await harness();
  try {
    app.assertCount(0);
    const toggle = app.groups()[0].props.onChange;
    toggle(); toggle();
    app.assertCount(0);
    app.groups()[1].props.onChange();
    app.assertCount(8);
    const again = app.groups()[0].props.onChange;
    for (let index = 0; index < 20; index++) again();
    app.assertCount(8);
    assert.equal(app.groups()[0].props.checked, false);
    assert.equal(app.groups()[1].props.checked, true);
    again(); app.assertCount(18);
    again(); app.assertCount(8);
  } finally { app.h.unmount(); }
});

test('single, group and select-all changes keep one batch bar with the right count', async () => {
  const app = await harness();
  try {
    app.assertCount(0);
    for (let index = 0; index < 20; index++) {
      app.button('selectAllSessions').props.onClick(); app.assertCount(18);
      app.button('clearSelectedSessions').props.onClick(); app.assertCount(0);
      if (!app.rows().length) {
        app.rendered().find((node) => node.props?.className === 'codex-session-folder__expand').props.onClick();
      }
      app.rows()[0].props.onChange(); app.assertCount(1);
      app.rows()[0].props.onChange(); app.assertCount(0);
    }
  } finally { app.h.unmount(); }
});

test('direct index repair and visibility entries route to one dialog with the selected chats', async () => {
  const app = await harness();
  try {
    app.groups()[1].props.onChange();
    app.button('repairIndex').props.onClick();
    let dialogs = app.rendered().filter((node) => node.type === 'repair-dialog');
    assert.equal(dialogs.length, 1);
    assert.equal(dialogs[0].props.open, true);
    assert.equal(dialogs[0].props.repairKind, 'history');
    assert.equal(dialogs[0].props.selectedSessionIds.length, 8);
    dialogs[0].props.onClose();
    assert.equal(app.rendered().find((node) => node.type === 'repair-dialog').props.open, false);
    app.button('repairVisibility').props.onClick();
    dialogs = app.rendered().filter((node) => node.type === 'repair-dialog');
    assert.equal(dialogs.length, 1);
    assert.equal(dialogs[0].props.repairKind, 'visibility');
  } finally { app.h.unmount(); }
});

test('selection toolbar overrides inherited fading transitions and reserves numeric width', () => {
  const css = postcss.parse(readFileSync(new URL('../../styles/pages/codex-session-manager.css', import.meta.url), 'utf8'));
  const values = (selector: string) => {
    const found: Record<string, string> = {};
    css.walkRules(selector, (rule) => { rule.walkDecls((decl) => { found[decl.prop] = decl.value; }); });
    return found;
  };
  const scope = '.codex-session-manager.codex-session-manager .is-selection .codex-session-manager__action-button';
  assert.equal(values(scope).transition, 'none');
  assert.equal(values(`${scope}:disabled`).opacity, '1');
  assert.equal(values(`${scope}:disabled`).color, 'var(--text-muted)');
  assert.equal(values('.codex-session-manager__action-count')['font-variant-numeric'], 'tabular-nums');
  assert.equal(values('.codex-session-manager__action-count')['flex-shrink'], '0');
});

test('a session-list deadline releases the loading controls instead of trapping the page', async () => {
  const app = await harness({ read: () => new Promise(() => {}), deadline: () => Promise.reject(new Error('Đọc số liệu quá thời gian chờ.')) });
  try {
    assert.equal(app.buttons('common.refresh')[0].props.disabled, false);
    assert.match(text(app.h.flush()), /quá thời gian chờ/);
  } finally { app.h.unmount(); }
});

test('a debounced title change during an older read fetches the latest query after that read', async () => {
  const reads: Array<{ query: any; task: ReturnType<typeof deferred<any[]>> }> = [];
  const app = await harness({ read: (query) => { const task = deferred<any[]>(); reads.push({ query, task }); return task.promise; } });
  try {
    assert.equal(reads.length, 1);
    app.rendered().find((node) => node.type === 'input' && node.props.type === 'text').props.onChange({ target: { value: 'latest title' } });
    app.h.flush();
    await new Promise((resolve) => setTimeout(resolve, 330));
    app.h.flush();
    assert.equal(reads.length, 1, 'the old read is shared while it is pending');
    reads[0].task.resolve([]);
    await settlePromises(); app.h.flush();
    assert.equal(reads.length, 2);
    assert.equal(reads[1].query.titleQuery, 'latest title');
    reads[1].task.resolve([]);
    await settlePromises(); app.h.flush();
    assert.equal(app.buttons('common.refresh')[0].props.disabled, false);
  } finally { app.h.unmount(); }
});
