import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import ts from 'typescript';
import { reusableCodexDesktopInstance } from '../utils/codexRunningInstance.ts';

const source = ts.createSourceFile('controller.tsx', readFileSync(new URL('./useCodexAccountsAccessController.tsx', import.meta.url), 'utf8'), ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
let execute = '';
ts.forEachChild(source, function visit(node) {
  if (ts.isVariableDeclaration(node) && node.name.getText(source) === 'handleExecuteLaunchPreview' && node.initializer && ts.isCallExpression(node.initializer)) {
    execute = node.initializer.arguments[0].getText(source);
  }
  ts.forEachChild(node, visit);
});
assert.ok(execute);
const compiled = ts.transpileModule(`globalThis.execute = ${execute};`, { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;

function harness(focusError?: string, running = true) {
  const calls: string[] = [];
  const context: Record<string, any> = {
    activeLaunchPreviewAccount: { id: 'account-a', app_speed: 'standard' },
    launchPreviewInstanceId: '__default__', launchPreviewCliIntent: false,
    DEFAULT_CODEX_INSTANCE_ID: '__default__',
    persistCodexLaunchPreviewLastInstanceId() {},
    isCodexApiKeyAccount: () => false,
    reusableCodexDesktopInstance,
    resolveCodexProviderBindAccountId: (account: { id: string }) => account.id,
    codexInstanceService: {
      async listInstancesForLaunchConfirmation() {
        calls.push('fresh-status');
        return [{ id: '__default__', isDefault: true, name: 'Default', running,
          bindAccountId: 'account-a', launchMode: 'app', appSpeed: 'standard' }];
      },
      async openInstanceWindow(id: string, expected: string) {
        calls.push(`focus:${id}:${expected}`);
        if (focusError) throw new Error(focusError);
      },
    },
    async executeCodexAccountSwitch() { calls.push('guarded-switch'); },
    setLaunchPreviewAccount() { calls.push('close-preview'); },
    setMessage() { calls.push('opened-message'); },
    t: (key: string) => key,
    console: { warn() {} },
  };
  vm.runInNewContext(compiled, context);
  return { calls, run: (options?: { reuseRunningInstance: boolean }) => context.execute(true, options) };
}

test('an already matching desktop is focused with native identity verification and no switch', async () => {
  const h = harness();
  assert.equal(await h.run(), true);
  assert.deepEqual(h.calls, ['fresh-status', 'focus:__default__:account-a', 'close-preview', 'opened-message']);
});

test('a stale binding or a stopped desktop continues through the guarded switch', async () => {
  for (const h of [harness('CODEX_SWITCH_BINDING_FAILED'), harness(undefined, false)]) {
    assert.equal(await h.run(), true);
    assert.ok(h.calls.includes('guarded-switch'));
    assert.ok(!h.calls.includes('opened-message'));
  }
});

test('a failed focus does not restart a running desktop as an implicit fallback', async () => {
  const h = harness('window-unavailable');
  await assert.rejects(h.run(), /codex\.switchSafety\.focusFailed/);
  assert.ok(!h.calls.includes('guarded-switch'));
});

test('configuration changes can require a guarded restart instead of focusing the old runtime', async () => {
  const h = harness();
  assert.equal(await h.run({ reuseRunningInstance: false }), true);
  assert.ok(!h.calls.includes('fresh-status'));
  assert.ok(h.calls.includes('guarded-switch'));
});
