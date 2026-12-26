/**
 * Account groups, saved in the local database through Tauri commands.
 * A copy in memory avoids frequent reads
 */

import { invoke } from '@tauri-apps/api/core'

const LEGACY_STORAGE_KEY = 'agtools.account_groups';

let idCounter = 0;
function generateId(): string {
  return `grp_${Date.now()}_${++idCounter}`;
}

export interface AccountGroup {
  id: string;
  name: string;
  accountIds: string[];
  createdAt: number;
}

let cachedGroups: AccountGroup[] | null = null;
let cachedRevision: number | undefined;
let legacyChecked = false;

export interface AccountGroupSnapshot {
  data: string;
  revision: number;
}

export function isGroupRevisionConflict(error: unknown): boolean {
  return String(error).endsWith('ACCOUNT_GROUPS_CHANGED');
}

// Serialize read-modify-write operations so concurrent UI actions cannot
// overwrite a newer group membership snapshot with a stale one.
let groupsOperation: Promise<unknown> = Promise.resolve();

function enqueue<T>(operation: () => Promise<T>): Promise<T> {
  const run = async () => {
    try {
      return await operation();
    } catch (error) {
      if (!isGroupRevisionConflict(error)) throw error;
      cachedGroups = null;
      return operation();
    }
  };
  const next = groupsOperation.then(run, run);
  groupsOperation = next.then(
    () => undefined,
    () => undefined,
  );
  return next;
}

function cloneGroups(groups: AccountGroup[]): AccountGroup[] {
  return groups.map((group) => ({
    ...group,
    accountIds: [...group.accountIds],
  }));
}

export function parseAccountGroups(raw: string): AccountGroup[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (error) {
    throw new Error(`[AccountGroups] Invalid JSON: ${String(error)}`);
  }

  if (!Array.isArray(parsed)) {
    throw new Error('[AccountGroups] Stored data must be a JSON array');
  }

  const groups = parsed.map((value, index) => {
    if (!value || typeof value !== 'object' || Array.isArray(value)) {
      throw new Error(`[AccountGroups] Invalid group at index ${index}`);
    }

    const group = value as Record<string, unknown>;
    if (typeof group.id !== 'string' || !group.id.trim()) {
      throw new Error(`[AccountGroups] Group ${index} has an invalid id`);
    }
    if (typeof group.name !== 'string') {
      throw new Error(`[AccountGroups] Group ${index} has an invalid name`);
    }
    if (!Array.isArray(group.accountIds) || group.accountIds.some((id) => typeof id !== 'string')) {
      throw new Error(`[AccountGroups] Group ${index} has invalid account ids`);
    }

    return {
      ...group,
      id: group.id,
      name: group.name,
      accountIds: [...group.accountIds],
      // Keep older files without createdAt readable without treating them as
      // an empty data set.
      createdAt: typeof group.createdAt === 'number' ? group.createdAt : 0,
    } as AccountGroup;
  });

  return cloneGroups(groups);
}

async function loadGroupsFromDisk(): Promise<AccountGroup[]> {
  try {
    const { data, revision } = await invoke<AccountGroupSnapshot>('load_account_group_snapshot', {
      platform: 'antigravity',
    });
    const groups = parseAccountGroups(data);
    cachedRevision = revision;
    return groups;
  } catch (error) {
    if (error instanceof Error && error.message.startsWith('[AccountGroups]')) {
      throw error;
    }
    throw new Error(`[AccountGroups] Failed to load groups: ${String(error)}`);
  }
}

async function saveGroupsToDisk(groups: AccountGroup[]): Promise<void> {
  try {
    cachedRevision = await invoke<number>('save_account_groups', {
      data: JSON.stringify(groups, null, 2),
      expectedRevision: cachedRevision,
    });
  } catch (e) {
    if (isGroupRevisionConflict(e)) cachedGroups = null;
    console.error('[AccountGroups] Failed to save to disk:', e);
    throw e;
  }
}

/** An old WebView copy may only fill in when no native groups exist. */
async function migrateLegacyData(): Promise<void> {
  if (legacyChecked) return;
  try {
    const raw = localStorage.getItem(LEGACY_STORAGE_KEY);
    if (raw && parseAccountGroups(raw).length > 0) {
      await invoke('seed_account_groups', { data: raw });
    }
    legacyChecked = true;
  } catch (error) {
    console.error('[AccountGroups] Failed to read legacy groups:', error);
  }
}

async function loadGroups(): Promise<AccountGroup[]> {
  if (cachedGroups !== null) return cloneGroups(cachedGroups);

  // Move the localStorage data over on the first load
  await migrateLegacyData();

  cachedGroups = await loadGroupsFromDisk();
  return cloneGroups(cachedGroups);
}

async function saveGroups(groups: AccountGroup[]): Promise<void> {
  const nextGroups = cloneGroups(groups);
  await saveGroupsToDisk(nextGroups);
  cachedGroups = nextGroups;
}

export function getAccountGroups(): Promise<AccountGroup[]> {
  return enqueue(() => loadGroups());
}

export function createGroup(name: string): Promise<AccountGroup> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const group: AccountGroup = {
      id: generateId(),
      name: name.trim(),
      accountIds: [],
      createdAt: Date.now(),
    };
    groups.push(group);
    await saveGroups(groups);
    return group;
  });
}

export function deleteGroup(groupId: string): Promise<void> {
  return enqueue(async () => {
    const groups = (await loadGroups()).filter((g) => g.id !== groupId);
    await saveGroups(groups);
  });
}

export function renameGroup(groupId: string, name: string): Promise<AccountGroup | null> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const group = groups.find((g) => g.id === groupId);
    if (!group) return null;
    group.name = name.trim();
    await saveGroups(groups);
    return group;
  });
}

export function addAccountsToGroup(groupId: string, accountIds: string[]): Promise<AccountGroup | null> {
  return enqueue(() => assignAccountsToGroupInternal(groupId, accountIds));
}

export function setGroupAccounts(groupId: string, accountIds: string[]): Promise<AccountGroup | null> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const group = groups.find((g) => g.id === groupId);
    if (!group) return null;
    group.accountIds = Array.from(new Set(accountIds));
    await saveGroups(groups);
    return group;
  });
}

async function assignAccountsToGroupInternal(groupId: string, accountIds: string[]): Promise<AccountGroup | null> {
  const groups = await loadGroups();
  const group = groups.find((g) => g.id === groupId);
  if (!group) return null;

  const existing = new Set(group.accountIds);
  for (const id of accountIds) {
    if (!existing.has(id)) {
      group.accountIds.push(id);
      existing.add(id);
    }
  }
  await saveGroups(groups);
  return group;
}

export function assignAccountsToGroup(groupId: string, accountIds: string[]): Promise<AccountGroup | null> {
  return enqueue(() => assignAccountsToGroupInternal(groupId, accountIds));
}

export function removeAccountsFromGroup(groupId: string, accountIds: string[]): Promise<AccountGroup | null> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const group = groups.find((g) => g.id === groupId);
    if (!group) return null;
    const toRemove = new Set(accountIds);
    group.accountIds = group.accountIds.filter((id) => !toRemove.has(id));
    await saveGroups(groups);
    return group;
  });
}

/** Remove only accounts known to be deleted; an empty list must never clear a group. */
export function removeAccountIdsFromAllGroups(accountIds: string[]): Promise<void> {
  return enqueue(async () => {
    const toRemove = new Set(accountIds.map((id) => id.trim()).filter(Boolean));
    if (toRemove.size === 0) return;
    const groups = await loadGroups();
    let changed = false;
    for (const group of groups) {
      const next = group.accountIds.filter((id) => !toRemove.has(id));
      if (next.length !== group.accountIds.length) {
        group.accountIds = next;
        changed = true;
      }
    }
    if (changed) await saveGroups(groups);
  });
}

/** Remove unknown account ids (only with a complete account list) */
export function cleanupDeletedAccounts(existingAccountIds: Set<string>): Promise<void> {
  return enqueue(async () => {
    if (existingAccountIds.size === 0) return;
    const groups = await loadGroups();
    let changed = false;
    for (const group of groups) {
      const before = group.accountIds.length;
      group.accountIds = group.accountIds.filter((id) => existingAccountIds.has(id));
      if (group.accountIds.length !== before) changed = true;
    }
    if (changed) await saveGroups(groups);
  });
}

export function moveAccountsBetweenGroups(
  fromGroupId: string,
  toGroupId: string,
  accountIds: string[]
): Promise<void> {
  return enqueue(async () => {
    if (fromGroupId === toGroupId) return;
    await assignAccountsToGroupInternal(toGroupId, accountIds);
  });
}

export function reorderGroups(orderedGroupIds: string[]): Promise<AccountGroup[]> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const groupMap = new Map(groups.map((g) => [g.id, g]));
    const reordered: AccountGroup[] = [];
    for (const id of orderedGroupIds) {
      const g = groupMap.get(id);
      if (g) {
        reordered.push(g);
        groupMap.delete(id);
      }
    }
    for (const remaining of groupMap.values()) {
      reordered.push(remaining);
    }
    await saveGroups(reordered);
    return cloneGroups(reordered);
  });
}

/** The next getAccountGroups reads from disk again */
export function invalidateCache(): void {
  cachedGroups = null;
}

