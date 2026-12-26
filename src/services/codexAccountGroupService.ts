/**
 * Codex account groups, saved in the local database through Tauri commands.
 * A copy in memory avoids frequent reads.
 *
 * Same structure as accountGroupService but its own storage, since these are different accounts.
 */

import { invoke } from '@tauri-apps/api/core'
import { isGroupRevisionConflict, parseAccountGroups, type AccountGroupSnapshot } from './accountGroupService';

let idCounter = 0;
function generateId(): string {
  return `cgrp_${Date.now()}_${++idCounter}`;
}

/** Same presets as on the settings page, without inherit */
export const CODEX_GROUP_QUOTA_REFRESH_PRESETS = ['-1', '2', '5', '10', '15'] as const;

export const CODEX_GROUP_QUOTA_REFRESH_MIN = 1;
export const CODEX_GROUP_QUOTA_REFRESH_MAX = 999;

/**
 * Quota refresh policy of a group (highest priority)
 * - null: follow the platform's `codex_auto_refresh_minutes`
 * - -1: no refresh
 * - 1..999: own interval in minutes
 */
export type CodexGroupQuotaAutoRefreshMinutes = number | null;

export interface CodexAccountGroup {
  id: string;
  name: string;
  sortOrder: number;
  accountIds: string[];
  createdAt: number;
  /**
   * Quota refresh of the group.
   * null = follow the platform; -1 = no refresh; positive = minutes.
   * The old `quotaRefreshEnabled: false` becomes -1.
   */
  quotaAutoRefreshMinutes: CodexGroupQuotaAutoRefreshMinutes;
}

/** null follows the platform; -1 is off; 1..999 is custom */
export function normalizeCodexGroupQuotaAutoRefreshMinutes(
  value: unknown,
): CodexGroupQuotaAutoRefreshMinutes {
  if (value === null || value === undefined || value === '' || value === 'inherit') {
    return null;
  }
  const parsed = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(parsed)) {
    return null;
  }
  const floored = Math.floor(parsed);
  if (floored <= -1) {
    return -1;
  }
  if (floored < CODEX_GROUP_QUOTA_REFRESH_MIN) {
    return CODEX_GROUP_QUOTA_REFRESH_MIN;
  }
  if (floored > CODEX_GROUP_QUOTA_REFRESH_MAX) {
    return CODEX_GROUP_QUOTA_REFRESH_MAX;
  }
  return floored;
}

/**
 * Policy of a raw group object.
 * Order: quotaAutoRefreshMinutes > quotaRefreshEnabled (false → -1) > follow the platform
 */
export function resolveCodexGroupQuotaAutoRefreshMinutes(
  raw: {
    quotaAutoRefreshMinutes?: unknown;
    quotaRefreshEnabled?: unknown;
  } | null | undefined,
): CodexGroupQuotaAutoRefreshMinutes {
  if (!raw) return null;
  if (
    Object.prototype.hasOwnProperty.call(raw, 'quotaAutoRefreshMinutes') &&
    raw.quotaAutoRefreshMinutes !== undefined
  ) {
    return normalizeCodexGroupQuotaAutoRefreshMinutes(raw.quotaAutoRefreshMinutes);
  }
  // Old switch: false = no refresh; true or missing = follow the platform
  if (raw.quotaRefreshEnabled === false) {
    return -1;
  }
  return null;
}

/** Whether the group takes part in automatic and full refreshes (not with -1) */
export function isCodexGroupQuotaRefreshEnabled(
  group:
    | Pick<CodexAccountGroup, 'quotaAutoRefreshMinutes'>
    | { quotaRefreshEnabled?: unknown; quotaAutoRefreshMinutes?: unknown }
    | null
    | undefined,
): boolean {
  const minutes = resolveCodexGroupQuotaAutoRefreshMinutes(group ?? undefined);
  return minutes !== -1;
}

export function isCodexGroupQuotaRefreshInherit(
  group: Pick<CodexAccountGroup, 'quotaAutoRefreshMinutes'> | null | undefined,
): boolean {
  return resolveCodexGroupQuotaAutoRefreshMinutes(group) === null;
}

/**
 * Refresh interval of an account in minutes.
 * The group policy wins; without a group the platform interval applies.
 * A result <= 0 means no automatic refresh.
 */
export function resolveCodexAccountAutoRefreshMinutes(
  accountId: string,
  groups: CodexAccountGroup[],
  platformMinutes: number,
): number {
  const group = groups.find((item) => item.accountIds.includes(accountId));
  const policy = resolveCodexGroupQuotaAutoRefreshMinutes(group);
  if (policy === -1) {
    return -1;
  }
  if (typeof policy === 'number' && policy > 0) {
    return policy;
  }
  const platform = Number(platformMinutes);
  if (!Number.isFinite(platform) || platform <= 0) {
    return -1;
  }
  return Math.floor(platform);
}

function normalizeCodexGroup(
  raw: Partial<CodexAccountGroup> & {
    id?: string;
    quotaRefreshEnabled?: unknown;
  },
): CodexAccountGroup {
  return {
    ...raw,
    id: String(raw.id ?? ''),
    name: String(raw.name ?? ''),
    sortOrder: typeof raw.sortOrder === 'number' ? raw.sortOrder : 0,
    accountIds: Array.isArray(raw.accountIds)
      ? raw.accountIds.map(String).filter(Boolean)
      : [],
    createdAt: typeof raw.createdAt === 'number' ? raw.createdAt : Date.now(),
    quotaAutoRefreshMinutes: resolveCodexGroupQuotaAutoRefreshMinutes(raw),
  };
}

let cachedGroups: CodexAccountGroup[] | null = null;
let cachedRevision: number | undefined;

// All legacy and shared UI entry points serialize the entire read-modify-write.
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
  groupsOperation = next.then(() => undefined, () => undefined);
  return next;
}

function cloneGroups(groups: CodexAccountGroup[]): CodexAccountGroup[] {
  return groups.map((group) => ({
    ...normalizeCodexGroup(group),
    accountIds: [...group.accountIds],
  }));
}

async function loadGroupsFromDisk(): Promise<CodexAccountGroup[]> {
  const { data, revision } = await invoke<AccountGroupSnapshot>('load_account_group_snapshot', {
    platform: 'codex',
  });
  const groups = cloneGroups(parseAccountGroups(data).map((group) => normalizeCodexGroup(group)));
  cachedRevision = revision;
  return groups;
}

async function saveGroupsToDisk(groups: CodexAccountGroup[]): Promise<void> {
  try {
    // Save only the new field, so the two can never disagree
    const payload = groups.map((group) => {
      const { quotaRefreshEnabled: _legacy, ...retained } = group as CodexAccountGroup & {
        quotaRefreshEnabled?: unknown;
      };
      return { ...retained, accountIds: [...group.accountIds] };
    });
    cachedRevision = await invoke<number>('save_codex_account_groups', {
      data: JSON.stringify(payload, null, 2),
      expectedRevision: cachedRevision,
    });
  } catch (e) {
    if (isGroupRevisionConflict(e)) cachedGroups = null;
    console.error('[CodexAccountGroups] Failed to save to disk:', e);
    throw e;
  }
}

async function loadGroups(): Promise<CodexAccountGroup[]> {
  if (cachedGroups !== null) return cloneGroups(cachedGroups);
  cachedGroups = await loadGroupsFromDisk();
  return cloneGroups(cachedGroups);
}

async function saveGroups(groups: CodexAccountGroup[]): Promise<void> {
  const nextGroups = cloneGroups(groups);
  await saveGroupsToDisk(nextGroups);
  cachedGroups = nextGroups;
}

export async function getCodexAccountGroups(): Promise<CodexAccountGroup[]> {
  return enqueue(async () => {
    const groups = await loadGroups();
    return groups.sort((a, b) => a.sortOrder - b.sortOrder);
  });
}

export async function createCodexGroup(name: string, sortOrder?: number): Promise<CodexAccountGroup> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const maxOrder = groups.length > 0 ? Math.max(...groups.map(g => g.sortOrder)) : 0;
    const group: CodexAccountGroup = {
      id: generateId(),
      name: name.trim(),
      sortOrder: sortOrder ?? maxOrder + 1,
      accountIds: [],
      createdAt: Date.now(),
      quotaAutoRefreshMinutes: null,
    };
    groups.push(group);
    await saveGroups(groups);
    return group;
  });
}

export async function deleteCodexGroup(groupId: string): Promise<void> {
  return enqueue(async () => {
    const groups = (await loadGroups()).filter((g) => g.id !== groupId);
    await saveGroups(groups);
  });
}

export async function renameCodexGroup(groupId: string, name: string): Promise<CodexAccountGroup | null> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const group = groups.find((g) => g.id === groupId);
    if (!group) return null;
    group.name = name.trim();
    await saveGroups(groups);
    return group;
  });
}

export async function updateCodexGroupSortOrder(groupId: string, sortOrder: number): Promise<CodexAccountGroup | null> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const group = groups.find((g) => g.id === groupId);
    if (!group) return null;
    group.sortOrder = sortOrder;
    await saveGroups(groups);
    return group;
  });
}

/** Set the refresh policy of a group (null = follow, -1 = off, >0 = minutes) */
export async function setCodexGroupQuotaAutoRefreshMinutes(
  groupId: string,
  minutes: CodexGroupQuotaAutoRefreshMinutes,
): Promise<CodexAccountGroup | null> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const group = groups.find((g) => g.id === groupId);
    if (!group) return null;
    group.quotaAutoRefreshMinutes = normalizeCodexGroupQuotaAutoRefreshMinutes(minutes);
    await saveGroups(groups);
    // Rebuild the refresh schedule, as after a change on the settings page
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('config-updated'));
    }
    return group;
  });
}

/**
 * @deprecated Use setCodexGroupQuotaAutoRefreshMinutes.
 * Kept for old callers: enabled=false → -1, true → follow the platform
 */
export async function setCodexGroupQuotaRefreshEnabled(
  groupId: string,
  enabled: boolean,
): Promise<CodexAccountGroup | null> {
  return setCodexGroupQuotaAutoRefreshMinutes(groupId, enabled ? null : -1);
}

/**
 * Accounts whose group turned the quota refresh off.
 * Ungrouped accounts are not included.
 */
export async function getCodexQuotaRefreshDisabledAccountIds(): Promise<Set<string>> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const disabled = new Set<string>();
    for (const group of groups) {
      if (isCodexGroupQuotaRefreshEnabled(group)) continue;
      for (const accountId of group.accountIds) {
        disabled.add(accountId);
      }
    }
    return disabled;
  });
}

/**
 * Accounts by their own interval (only >0).
 * Key = minutes, value = account ids.
 */
export async function getCodexCustomQuotaRefreshAccountIdsByMinutes(): Promise<
  Map<number, string[]>
> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const map = new Map<number, string[]>();
    for (const group of groups) {
      const minutes = resolveCodexGroupQuotaAutoRefreshMinutes(group);
      if (typeof minutes !== 'number' || minutes <= 0) continue;
      const list = map.get(minutes) ?? [];
      for (const accountId of group.accountIds) {
        if (accountId && !list.includes(accountId)) {
          list.push(accountId);
        }
      }
      map.set(minutes, list);
    }
    return map;
  });
}

/** Accounts that follow the platform setting, ungrouped ones included */
export async function getCodexInheritPlatformQuotaRefreshAccountIds(
  allAccountIds: string[],
): Promise<string[]> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const grouped = new Map<string, CodexAccountGroup>();
    for (const group of groups) {
      for (const accountId of group.accountIds) {
        grouped.set(accountId, group);
      }
    }
    return allAccountIds.filter((accountId) => {
      const group = grouped.get(accountId);
      if (!group) return true;
      return resolveCodexGroupQuotaAutoRefreshMinutes(group) === null;
    });
  });
}

export async function addAccountsToCodexGroup(groupId: string, accountIds: string[]): Promise<CodexAccountGroup | null> {
  return assignAccountsToCodexGroup(groupId, accountIds);
}

export async function setCodexGroupAccounts(groupId: string, accountIds: string[]): Promise<CodexAccountGroup | null> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const group = groups.find((g) => g.id === groupId);
    if (!group) return null;
    group.accountIds = Array.from(new Set(accountIds));
    await saveGroups(groups);
    return group;
  });
}

export async function assignAccountsToCodexGroup(groupId: string, accountIds: string[]): Promise<CodexAccountGroup | null> {
  return enqueue(async () => {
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
  });
}

export async function removeAccountsFromCodexGroup(groupId: string, accountIds: string[]): Promise<CodexAccountGroup | null> {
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
export async function removeAccountIdsFromAllCodexGroups(
  accountIds: string[],
): Promise<void> {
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
export async function cleanupDeletedCodexAccounts(existingAccountIds: Set<string>): Promise<void> {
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

export async function moveAccountsBetweenCodexGroups(
  fromGroupId: string,
  toGroupId: string,
  accountIds: string[],
): Promise<CodexAccountGroup | null> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const source = groups.find((group) => group.id === fromGroupId);
    const target = groups.find((group) => group.id === toGroupId);
    if (!source || !target) return null;
    if (source === target) return target;

    const selected = new Set(accountIds);
    const moving = source.accountIds.filter((id) => selected.has(id));
    if (moving.length === 0) return target;

    source.accountIds = source.accountIds.filter((id) => !selected.has(id));
    target.accountIds = [...new Set([...target.accountIds, ...moving])];
    await saveGroups(groups);
    return target;
  });
}

export async function reorderCodexGroups(orderedGroupIds: string[]): Promise<CodexAccountGroup[]> {
  return enqueue(async () => {
    const groups = await loadGroups();
    const groupMap = new Map(groups.map((g) => [g.id, g]));
    const reordered: CodexAccountGroup[] = [];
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
    reordered.forEach((group, index) => { group.sortOrder = index; });
    await saveGroups(reordered);
    return cloneGroups(reordered);
  });
}

/** The next getCodexAccountGroups reads from disk again */
export function invalidateCodexGroupCache(): void {
  cachedGroups = null;
}

