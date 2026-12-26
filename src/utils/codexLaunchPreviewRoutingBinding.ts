import type { CodexAccount } from "../types/codex";
import { isStandardCodexOAuthAccount } from "../types/codex";

/**
 * Base account for third-party API routing (mixed routing).
 *
 * Order: the previewed account → the account bound to the instance, if usable → any OAuth subscription account that can
 * sign in directly. Returns null if there is none, and the caller must tell the user.
 */
export function resolveLaunchPreviewRoutingBaseAccount(
  accounts: CodexAccount[],
  launchAccount?: CodexAccount | null,
  preferredAccountId?: string | null,
): CodexAccount | null {
  if (launchAccount && isStandardCodexOAuthAccount(launchAccount)) {
    return launchAccount;
  }
  const preferred = preferredAccountId?.trim();
  if (preferred) {
    const preferredAccount = accounts.find((item) => item.id === preferred);
    if (preferredAccount && isStandardCodexOAuthAccount(preferredAccount)) {
      return preferredAccount;
    }
  }
  return accounts.find((item) => isStandardCodexOAuthAccount(item)) ?? null;
}

/**
 * Account currently bound to the target instance.
 *
 * If the default instance follows the local account, that one replaces the saved binding.
 */
export function resolveInstanceEffectiveBindAccountId(options: {
  isDefaultInstance: boolean;
  followLocalAccount: boolean;
  bindAccountId?: string | null;
  localCurrentAccountId?: string | null;
}): string | null {
  if (options.isDefaultInstance && options.followLocalAccount) {
    return options.localCurrentAccountId?.trim() || null;
  }
  return options.bindAccountId?.trim() || null;
}

/**
 * Account to save with the routing settings.
 *
 * The backend checks the routing against the account currently bound to the instance, so send this OAuth account
 * unless it is bound already. As in the instance form, an unchanged binding is not sent.
 */
export function resolveLaunchPreviewRoutingBindAccountId(options: {
  routingEnabled: boolean;
  routingBaseAccountId?: string | null;
  instanceEffectiveBindAccountId?: string | null;
}): string | undefined {
  if (!options.routingEnabled) {
    return undefined;
  }
  const routingBaseAccountId = options.routingBaseAccountId?.trim();
  if (!routingBaseAccountId) {
    return undefined;
  }
  if (routingBaseAccountId === (options.instanceEffectiveBindAccountId?.trim() || null)) {
    return undefined;
  }
  return routingBaseAccountId;
}
