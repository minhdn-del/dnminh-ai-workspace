import { Page } from './navigation';

export type PlatformId =
  | 'antigravity'
  | 'antigravity_ide'
  | 'codex'
  | 'codex_api_service'
  | 'claude_manager';

export const ALL_PLATFORM_IDS: PlatformId[] = [
  'claude_manager',
  'codex',
  'codex_api_service',
  'antigravity',
  'antigravity_ide',
];

export const MENU_HIDDEN_PLATFORM_IDS: PlatformId[] = ['antigravity_ide'];

export const MENU_VISIBLE_PLATFORM_IDS: PlatformId[] = ALL_PLATFORM_IDS.filter(
  (platformId) => !MENU_HIDDEN_PLATFORM_IDS.includes(platformId),
);

export function isMenuVisiblePlatform(platformId: PlatformId): boolean {
  return !MENU_HIDDEN_PLATFORM_IDS.includes(platformId);
}

export const PLATFORM_PAGE_MAP: Record<PlatformId, Page> = {
  antigravity: 'overview',
  antigravity_ide: 'overview',
  codex: 'codex',
  codex_api_service: 'codex-api-service',
  claude_manager: 'claude',
};
