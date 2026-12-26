import { registerHooks } from 'node:module';

registerHooks({ load(url, context, next) {
  return url.endsWith('.css') ? { format: 'module', source: '', shortCircuit: true } : next(url, context);
} });
import assert from 'node:assert/strict';
import test from 'node:test';
import { loadHookModule } from '../../../tests/helpers/reactHookHarness';

function nodes(value: any): any[] {
  if (Array.isArray(value)) return value.flatMap(nodes);
  return value && typeof value === 'object' && value.props ? [value, ...nodes(value.props.children)] : [];
}

function loadSettingsPanel() {
  const callbacks: string[] = [];
  const hook = loadHookModule(new URL('../../pages/SettingsCodexPlatformPanel.tsx', import.meta.url), {
    '../components/CodexRefreshPlanScopeControl': { CodexRefreshPlanScopeControl: 'Scope' },
    '../components/codex/CodexAppEnhancementSettings': { CodexAppEnhancementSettings: 'Enhancements' },
    '../components/codex/CodexRequestPayloadSetting': { CodexRequestPayloadSetting: 'PayloadPrivacy' },
    '../components/codex/CodexQuotaHistorySettings': { CodexQuotaHistorySettings: 'QuotaHistoryStorage' },
    '../components/AutoSwitchAccountScopeSelector': { AutoSwitchAccountScopeSelector: 'AccountScope' },
    '../components/codex/CodexContextManagementControl': { CodexContextManagementControl: 'Context' },
    '../components/codex/CodexSshSyncSettingsControl': { CodexSshSyncSettingsControl: 'SshSync' },
  });
  const props = new Proxy({
    t: (key: string) => key,
    platformSettingsOrder: { codex: 0 },
    codexAutoRefresh: '5', codexAutoRefreshPlanTypes: ['plus'],
    codexGroups: [], codexScopeAccounts: [], codexLaunchCandidates: [], isAppPathResetDetecting: () => false,
    renderPlatformRefreshRows: ({ platform }: { platform: string }) => { callbacks.push(platform); return 'RefreshRows'; },
  } as Record<string, any>, {
    get(target, key: string) { return key in target ? target[key] : /^(set|handle|get|sanitize|normalize)/.test(key) ? () => {} : false; },
  });
  return {
    callbacks,
    render: (overrides: Record<string, unknown> = {}) => {
      Object.assign(props, overrides);
      return nodes(hook.render(() => hook.exports.SettingsCodexPlatformPanel(props)));
    },
    unmount: () => hook.unmount(),
  };
}

/** Types into the number box of a threshold row and leaves it. */
function typeNumber(props: Record<string, any>, typed: string) {
  const hook = loadHookModule(new URL('../../pages/settings/SettingsRow.tsx', import.meta.url), {
    '../../ui': { Switch: 'Switch' },
  });
  const input = () => nodes(hook.render(() => hook.exports.SettingsNumber(props))).find((entry) => entry.type === 'input');
  assert.equal(input().props.value, props.value);
  input().props.onChange({ target: { value: typed } });
  input().props.onBlur();
  hook.unmount();
}

test('general settings retain payload privacy, refresh scope and account refresh controls after automatic controls are removed', () => {
  const { callbacks, render, unmount } = loadSettingsPanel();
  const tree = render();
  assert.equal(tree.filter((entry) => entry.type === 'PayloadPrivacy').length, 1);
  assert.equal(tree.filter((entry) => entry.type === 'Scope').length, 1);
  assert.equal(tree.filter((entry) => entry.type === 'Enhancements').length, 1);
  assert.equal(tree.filter((entry) => entry.type === 'QuotaHistoryStorage').length, 1);
  assert.deepEqual(callbacks, ['codex']);
  assert.equal(tree.some((entry) => /^(multiAgent|capabilityFallback|codex\.quotaSync)\./.test(String(entry.props.children))), false);
  unmount();
});

test('Codex general settings edit each quota alert window independently', () => {
  const { render, unmount } = loadSettingsPanel();
  const updates: [string, number][] = [];
  const tree = render({
    codexQuotaAlertEnabled: true,
    codexQuotaAlertPrimaryThreshold: 10,
    codexQuotaAlertSecondaryThreshold: 30,
    setCodexQuotaAlertPrimaryThreshold: (value: number) => updates.push(['short', value]),
    setCodexQuotaAlertSecondaryThreshold: (value: number) => updates.push(['weekly', value]),
  });
  const short = tree.find((entry) => entry.props.label === 'quickSettings.quotaAlert.threshold, codex.thresholds.shortCycle');
  const weekly = tree.find((entry) => entry.props.label === 'quickSettings.quotaAlert.threshold, codex.thresholds.weekly');
  assert.equal(short?.props.value, '10');
  assert.equal(weekly?.props.value, '30');
  typeNumber(short.props, '0');
  typeNumber(weekly.props, '105');
  typeNumber(short.props, '');
  assert.deepEqual(updates, [['short', 0], ['weekly', 100], ['short', 10]]);
  unmount();
});
