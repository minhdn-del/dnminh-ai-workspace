import assert from 'node:assert/strict';
import test from 'node:test';
import { loadHookModule, settlePromises } from '../../tests/helpers/reactHookHarness';
import { codexLaunchErrorKey } from '../utils/codexLaunchProgress';

function fixture() {
  const listeners = new Map<string, Set<(event: unknown) => void>>();
  const calls: { command: string; args: unknown }[] = [];
  const dispatch = (detail: unknown) => {
    for (const listener of listeners.get('codex-switch-progress') ?? []) listener({ detail });
  };
  const t = (key: string) => key;
  const window = {
    addEventListener(name: string, handler: (event: unknown) => void) {
      let handlers = listeners.get(name);
      if (!handlers) listeners.set(name, handlers = new Set());
      handlers.add(handler);
    },
    removeEventListener(name: string, handler: (event: unknown) => void) { listeners.get(name)?.delete(handler); },
    dispatchEvent() { return true; },
    setTimeout, clearTimeout,
  };
  const h = loadHookModule(new URL('./CodexSwitchProgressModal.tsx', import.meta.url), {
    './useCodexCountryProgress': { useCodexCountryProgress() {} },
    '../utils/codexCountryProgress': { countryProgressLines() { return []; } },
    '../utils/codexProxyCountry': { codexCountryErrorKey() { return null; }, codexCountryErrorValues() { return {}; } },
    '../utils/codexAccountDisplayName': { resolveCodexAccountDisplayName() { return 'Next account'; } },
    'react-i18next': { useTranslation: () => ({ t, i18n: { language: 'en', resolvedLanguage: 'en' } }) },
    '@tauri-apps/api/event': { listen: async () => () => {} },
    '@tauri-apps/api/core': { invoke: async (command: string, args: unknown) => {
      calls.push({ command, args });
      dispatch({ type: 'cancelled', accountId: 'next-account', cancelled: true });
    } },
    '../stores/useCodexAccountStore': { useCodexAccountStore: (selector: (value: unknown) => unknown) => selector({ accounts: [] }) },
    '../services/codexLocalAccessService': {},
    '../utils/codexAddAccountRequest': { requestCodexOpenAddAccount() {} },
    '../utils/codexCredentialProgress': { conciseCodexCredentialFailure(value: unknown) { return value; } },
    '../utils/codexProxyEnginePrerequisite': { proxyEnginePrerequisiteKey() { return null; } },
    '../utils/codexLaunchProgress': { codexLaunchErrorKey },
    '../utils/windowsOperationError': { parseWindowsOperationError() { return null; } },
  }, { window, console, Intl });
  h.render(() => h.exports.CodexSwitchProgressModal());
  return { h, dispatch, calls };
}

function descendants(node: any): any[] {
  if (node == null || typeof node !== 'object') return [];
  if (Array.isArray(node)) return node.flatMap(descendants);
  return [node, ...descendants(node.props?.children)];
}

test('a waiting account change is visible, cancellable, and issues only the cancel command', async () => {
  const f = fixture();
  f.dispatch({ type: 'start', accountId: 'next-account', launchAfterSwitch: false });
  f.dispatch({ accountId: 'next-account', step: 'waitForIdle', stepStatus: 'running', progress: 5, details: { waitingForIdle: true } });
  const tree = f.h.flush();
  assert.ok(descendants(tree).some(node => node.props?.children === 'codex.switchSafety.waiting'));
  const cancel = descendants(tree).find(node => node.type === 'button' && node.props.children === 'codex.switchSafety.cancel');
  assert.ok(cancel);
  cancel.props.onClick();
  await settlePromises();
  assert.equal(f.calls.length, 1);
  assert.equal(f.calls[0].command, 'codex_cancel_account_switch');
  assert.equal((f.calls[0].args as { accountId: string }).accountId, 'next-account');
  assert.equal(f.h.flush(), null);
  f.h.unmount();
});

test('unconfirmed activity explains protection without presenting reauthorization', () => {
  const f = fixture();
  f.dispatch({ type: 'start', accountId: 'next-account', launchAfterSwitch: false });
  f.dispatch({ type: 'error', accountId: 'next-account', error: 'CODEX_SWITCH_ACTIVITY_UNKNOWN', canRetry: true });
  const nodes = descendants(f.h.flush());
  assert.ok(nodes.some(node => node.props?.role === 'alert' && node.props.children === 'codex.switchSafety.unknown'));
  assert.ok(!nodes.some(node => node.type === 'button' && node.props.children === 'common.reauthorize'));
  assert.equal(f.calls.length, 0);
  f.h.unmount();
});
