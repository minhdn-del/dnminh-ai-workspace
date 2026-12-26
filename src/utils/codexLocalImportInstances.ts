import type { InstanceProfile } from "../types/instance";

/** One instance offered when importing the local account. */
export type CodexLocalImportInstanceOption = {
  id: string;
  /** Instance name; empty for the default one, which the UI names itself. */
  name: string;
  userDataDir: string;
  running: boolean;
  isDefault: boolean;
};

/**
 * Instances offered when importing the local account.
 *
 * The official client keeps its credentials per `CODEX_HOME`, so choosing an instance means choosing a profile.
 * The default one comes first, the others are sorted by name.
 */
export function buildCodexLocalImportInstanceOptions(
  instances: InstanceProfile[],
): CodexLocalImportInstanceOption[] {
  return instances
    .filter((instance) => Boolean(instance?.id))
    .map((instance) => ({
      id: instance.id,
      name: instance.name ?? "",
      userDataDir: instance.userDataDir ?? "",
      running: Boolean(instance.running),
      isDefault: Boolean(instance.isDefault),
    }))
    .sort((left, right) => {
      if (left.isDefault !== right.isDefault) {
        return left.isDefault ? -1 : 1;
      }
      return (left.name || left.id).localeCompare(right.name || right.id);
    });
}
