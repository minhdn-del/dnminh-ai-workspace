import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

test('service pages retire the standalone grant tab and use the shared account guide', () => {
  const page = readFileSync(new URL('../pages/CodexApiServicePage.tsx', import.meta.url), 'utf8');
  const view = readFileSync(new URL('../pages/CodexApiServiceView.tsx', import.meta.url), 'utf8');
  const app = readFileSync(new URL('../App.tsx', import.meta.url), 'utf8');
  assert.doesNotMatch(page, /CHATGPT_PLAN_OPEN_REQUEST|hasPendingChatgptPlanAuthorization/);
  assert.doesNotMatch(view, /<ChatGptPlanAccounts/);
  assert.doesNotMatch(page, /requestCodexOfficialAuthorizationCheck/);
  assert.match(app, /<CodexAccountServiceHost activePage=/);
});
