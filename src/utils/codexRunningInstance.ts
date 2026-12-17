import type { CodexAppSpeed } from '../types/codex';
import type { InstanceProfile } from '../types/instance';

/** Reuse only the user's selected, freshly probed desktop with unchanged settings. */
export function reusableCodexDesktopInstance(
  instances: InstanceProfile[],
  instanceId: string,
  accountBinding: string,
  appSpeed: CodexAppSpeed = 'standard',
): InstanceProfile | undefined {
  return instances.find((instance) =>
    instance.id === instanceId && instance.running && instance.launchMode !== 'cli' &&
    instance.bindAccountId === accountBinding && !instance.codexLaunchCredentialChange &&
    (instance.appSpeed ?? 'standard') === appSpeed,
  );
}
