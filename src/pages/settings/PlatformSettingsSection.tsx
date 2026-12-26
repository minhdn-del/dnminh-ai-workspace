import type { ReactNode } from 'react';

import { usePlatformLayoutStore } from '../../stores/usePlatformLayoutStore';
import type { PlatformId } from '../../types/platform';

/**
 * Container of a platform's settings.
 *
 * Not rendered while the platform is disabled in the platform layout. The order comes from the caller
 * and follows the platform layout.
 */
export function PlatformSettingsSection({
  platformId,
  order,
  children,
}: {
  platformId: PlatformId;
  order: number;
  children: ReactNode;
}) {
  const disabled = usePlatformLayoutStore((state) =>
    state.disabledPlatformIds.includes(platformId),
  );

  if (disabled) {
    return null;
  }

  return <div style={{ order }}>{children}</div>;
}
