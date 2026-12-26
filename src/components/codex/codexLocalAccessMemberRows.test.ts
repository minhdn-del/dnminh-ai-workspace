import assert from 'node:assert/strict';
import test from 'node:test';
import type { CodexAccount } from '../../types/codex';
import { selectCodexLocalAccessMemberRows } from './codexLocalAccessMemberRows';

const ids = (rows: CodexAccount[]) => rows.map((account) => account.id);

test('the Free filter hides non-members and keeps joined Free accounts visible', () => {
  const free = { id: 'free', auth_mode: 'apikey', plan_type: 'free' } as CodexAccount;
  const joined = { ...free, id: 'joined-free' };
  const members = {
    codexAccounts: [free, joined],
    restrictFreeAccounts: true,
    isSelected: (account: CodexAccount) => account.id === joined.id,
  };
  assert.deepEqual(ids(selectCodexLocalAccessMemberRows(members)), [joined.id]);
  assert.deepEqual(
    ids(selectCodexLocalAccessMemberRows({ ...members, restrictFreeAccounts: false })),
    [free.id, joined.id],
  );
});
