import assert from 'node:assert/strict';
import test from 'node:test';
import { reusableCodexDesktopInstance } from './codexRunningInstance.ts';
import type { InstanceProfile } from '../types/instance.ts';

const desktop: InstanceProfile = {
  id: 'profile-a', name: 'Existing work', userDataDir: '/test/profile-a',
  extraArgs: '', bindAccountId: 'account-a', launchMode: 'app',
  createdAt: 1, running: true,
};

test('reuses the selected running desktop without redirecting to another profile', () => {
  assert.equal(reusableCodexDesktopInstance([desktop], 'profile-a', 'account-a'), desktop);
  assert.equal(reusableCodexDesktopInstance([desktop], 'profile-b', 'account-a'), undefined);
  assert.equal(reusableCodexDesktopInstance([desktop], 'profile-a', 'account-b'), undefined);
});

test('stopped, CLI and changed credential profiles still require the guarded launch flow', () => {
  for (const change of [
    { running: false },
    { launchMode: 'cli' as const },
    { codexLaunchCredentialChange: { from: 'api' as const, to: 'account' as const } },
  ]) {
    assert.equal(reusableCodexDesktopInstance([{ ...desktop, ...change }], 'profile-a', 'account-a'), undefined);
  }
  assert.equal(reusableCodexDesktopInstance([desktop], 'profile-a', 'account-a', 'fast'), undefined);
});
