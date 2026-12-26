import { Shield, ShieldCheck } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { Account } from '../../types/account';
import { useAntigravityProxyStore } from '../../stores/useAntigravityProxyStore';
import { proxySummary } from '../../utils/codexProxyPresentation';

/**
 * Own proxy of an Antigravity account on its card and row:
 * highlighted with the address when bound; a click opens the proxy panel.
 */
export function AntigravityAccountProxyButton({ account, onOpen, onlyBound = false, children }: {
  account: Account;
  onOpen?: (accountId: string) => void;
  /** Stay out of the way while the account has no proxy of its own. */
  onlyBound?: boolean;
  /** Draws the state its own way instead of the small button. */
  children?: (status: string) => ReactNode;
}) {
  const { t } = useTranslation();
  const view = useAntigravityProxyStore((state) => state.views[account.id]);
  const failed = useAntigravityProxyStore((state) => state.failed);
  const saved = Boolean(view?.binding || view?.legacyBound || view?.error);
  const status = failed ? t('codex.proxy.runtimeReadFailed') : view?.error ? t('codex.proxy.unified.errorStale')
    : view?.binding ? proxySummary(view.binding) : view?.legacyBound ? t('codex.proxy.legacyBoundHint') : t('codex.proxy.filter_unbound');
  if (children) return <>{children(status)}</>;
  if (onlyBound && !saved) return null;
  const Icon = saved ? ShieldCheck : Shield;
  return (
    <button
      type="button"
      className={`ag-account-proxy-btn${saved ? ' is-bound' : ''}`}
      title={`${status} · ${t('codex.proxy.management')}`}
      onClick={(event) => {
        event.stopPropagation();
        onOpen?.(account.id);
      }}
    >
      <Icon size={13} aria-hidden="true" />
      {t('codex.proxy.action')}
    </button>
  );
}
