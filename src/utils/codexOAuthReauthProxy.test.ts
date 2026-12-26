import assert from 'node:assert/strict';
import test from 'node:test';
import type { CodexAccount } from '../types/codex';
import {
  oauthProxyUseAfterStart,
  oauthStartProxyArgs,
  shouldDefaultReauthProxy,
} from './codexOAuthReauthProxy';

function oauthAccount(overrides: Partial<CodexAccount> = {}): CodexAccount {
  return {
    id: 'account-1',
    email: 'user@example.com',
    created_at: 0,
    last_used: 0,
    tokens: { access_token: 'access', id_token: 'id' },
    ...overrides,
  };
}

test('signing in again reuses the active proxy of the account, a first sign-in is unchanged', () => {
  const account = oauthAccount();
  assert.equal(shouldDefaultReauthProxy({ active: true, account }), true);
  // A first sign-in has no account, so no proxy is assumed.
  assert.equal(shouldDefaultReauthProxy({ active: true, account: null }), false);
  // The default stays unchanged unless the dialog is open on the OAuth tab.
  assert.equal(shouldDefaultReauthProxy({ active: false, account }), false);
  // Only plain OAuth accounts have an account proxy.
  for (const overrides of [
    { auth_mode: 'apikey' },
    { token_source_mode: 'chatgpt_web_session' },
    {
      agent_identity: {
        agent_runtime_id: 'agent-runtime',
        agent_private_key: 'key',
        account_id: 'account-1',
        chatgpt_user_id: 'user-1',
      },
    },
    { api_provider_mode: 'custom' as const },
    { api_provider_id: 'provider-1' },
  ] satisfies Partial<CodexAccount>[]) {
    assert.equal(
      shouldDefaultReauthProxy({ active: true, account: oauthAccount(overrides) }),
      false,
    );
  }
});

test('the proxy is sent only when enabled, an empty value lets the backend resolve it', () => {
  // Switched off: no proxy is sent.
  assert.deepEqual(
    oauthStartProxyArgs({ enabled: false, input: 'socks5://127.0.0.1:1080', usesAccountExit: true, reauthAccountId: 'account-1' }),
    { proxyUrl: null, reauthAccountId: null },
  );
  // Account proxy mode with an empty input: send only the account id.
  assert.deepEqual(
    oauthStartProxyArgs({ enabled: true, input: '  ', usesAccountExit: true, reauthAccountId: 'account-1' }),
    { proxyUrl: null, reauthAccountId: 'account-1' },
  );
  // The user typed another address: use it, not the account's proxy.
  assert.deepEqual(
    oauthStartProxyArgs({ enabled: true, input: ' http://127.0.0.1:8080 ', usesAccountExit: true, reauthAccountId: 'account-1' }),
    { proxyUrl: 'http://127.0.0.1:8080', reauthAccountId: null },
  );
  // First sign-in: only the address typed by the user.
  assert.deepEqual(
    oauthStartProxyArgs({ enabled: true, input: 'http://127.0.0.1:8080', usesAccountExit: false, reauthAccountId: '' }),
    { proxyUrl: 'http://127.0.0.1:8080', reauthAccountId: null },
  );
  // Account proxy mode without input and account id: send no proxy.
  assert.deepEqual(
    oauthStartProxyArgs({ enabled: true, input: '', usesAccountExit: true, reauthAccountId: '' }),
    { proxyUrl: null, reauthAccountId: null },
  );
});

test('the confirmed proxy address is shown and filled in without replacing user input', () => {
  const accountExit = oauthProxyUseAfterStart({
    usesAccountExit: true,
    input: '',
    proxy: {
      source: 'account',
      summary: { protocol: 'HTTP', server: 'proxy.example', port: 8080 },
      input: 'http://user:secret@proxy.example:8080',
    },
  });
  assert.deepEqual(accountExit, {
    enabled: true,
    usesAccountExit: true,
    label: 'HTTP · proxy.example:8080',
    input: 'http://user:secret@proxy.example:8080',
  });

  const resourceExit = oauthProxyUseAfterStart({
    usesAccountExit: true,
    input: 'http://127.0.0.1:8080',
    proxy: {
      source: 'account',
      summary: { protocol: 'RESOURCE', name: 'Alpha', sourceName: 'Demo' },
    },
  });
  assert.equal(resourceExit?.label, 'Demo · Alpha');
  // With an address typed, only the description is added; a resource snapshot is not filled in.
  assert.equal(resourceExit?.input, null);
});

test('without an active proxy the default sign-in path is used, manual addresses are unaffected', () => {
  assert.deepEqual(
    oauthProxyUseAfterStart({ usesAccountExit: true, input: '', proxy: null }),
    { enabled: false, usesAccountExit: false, label: null, input: null },
  );
  // An address typed by the user is not replaced by what the backend returns.
  assert.equal(
    oauthProxyUseAfterStart({
      usesAccountExit: false,
      input: 'http://127.0.0.1:8080',
      proxy: { source: 'explicit', summary: { protocol: 'HTTP', server: '127.0.0.1', port: 8080 } },
    }),
    null,
  );
});
