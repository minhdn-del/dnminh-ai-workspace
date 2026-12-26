import { useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button, Card, confirmAction, Row } from "../../ui";
import type { CodexAccount } from "../../types/codex";
import type { CodexLocalAccessAccountPool } from "../../types/codexLocalAccess";
import { selectCodexApiKeyScopeAccounts } from "../../utils/codexApiKeyAccountScope";
import { buildCodexAccountPresentation } from "../../presentation/platformAccountPresentation";
import "./CodexNamedAccountPools.css";

interface Props {
  pools: CodexLocalAccessAccountPool[];
  accounts: CodexAccount[];
  busy: boolean;
  maskAccountText: (value: string) => string;
  onSave: (poolId: string | null, label: string, accountIds: string[]) => Promise<boolean>;
  onRemove: (poolId: string) => Promise<boolean>;
}

type Draft = { id: string | null; label: string; accountIds: string[] };

export function CodexNamedAccountPools({
  pools, accounts, busy, maskAccountText, onSave, onRemove,
}: Props) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState<Draft | null>(null);
  const poolLabel = t("codex.apiService.accountPools.title");
  const selectableAccounts = draft ? selectCodexApiKeyScopeAccounts({
    accounts, scopedAccountIds: draft.accountIds,
  }) : [];

  const remove = async (pool: CodexLocalAccessAccountPool) => {
    if (!await confirmAction({
      title: t("codex.apiService.accountPools.deleteTitle", { name: pool.label }),
      text: t("codex.apiService.accountPools.deleteHint"),
      action: t("common.delete"),
      danger: true,
    })) return;
    if (await onRemove(pool.id) && draft?.id === pool.id) setDraft(null);
  };

  return (
    <Card className="codex-named-pools" title={poolLabel} subtitle={t("codex.apiService.accountPools.hint")}
      action={!draft && <Button variant="quiet" disabled={busy} onClick={() => setDraft({ id: null, label: "", accountIds: [] })}>
        <Plus size={16} aria-hidden="true" />{t("codex.apiService.accountPools.addShort")}
      </Button>}>
      {pools.map((pool) => (
        <Row key={pool.id} title={pool.label}
          subtitle={t("codex.apiService.keys.accountScopeSelected", { count: pool.accountIds.length })}
          trailing={<>
            <Button variant="quiet" disabled={busy} onClick={() => setDraft(pool)}>{t("codex.apiService.keys.rowEdit")}</Button>
            <Button variant="quiet" iconOnly disabled={busy} title={t("common.delete")} aria-label={`${t("common.delete")} ${pool.label}`}
              onClick={() => void remove(pool)}><Trash2 size={16} /></Button>
          </>} />
      ))}
      {draft && (
            <form className="codex-named-pools-form" onSubmit={async (event) => {
              event.preventDefault();
              if (busy || !draft.label.trim()) return;
              if (await onSave(draft.id, draft.label.trim(), draft.accountIds)) setDraft(null);
            }}>
              <label>
                {t("codex.apiService.accountPools.name")}
                <input className="form-input" value={draft.label} required disabled={busy}
                  onChange={(event) => setDraft({ ...draft, label: event.target.value })} />
              </label>
              <div className="codex-named-pools-members">
                {selectableAccounts.map((account) => {
                  const presentation = buildCodexAccountPresentation(account, t);
                  return (
                    <label key={account.id} className="codex-named-pools-member">
                      <input type="checkbox" checked={draft.accountIds.includes(account.id)} disabled={busy}
                        onChange={(event) => {
                          const checked = event.target.checked;
                          setDraft((current) => current && ({
                            ...current,
                            accountIds: checked ? [...current.accountIds, account.id]
                              : current.accountIds.filter((id) => id !== account.id),
                          }));
                        }}
                      />
                      <span>{maskAccountText(presentation.displayName)}</span>
                      <small>{presentation.planLabel}</small>
                    </label>
                  );
                })}
                {selectableAccounts.length === 0 && <p>{t("codex.localAccess.emptyMembers")}</p>}
              </div>
              <div className="codex-named-pools-actions">
                <button type="button" className="btn btn-secondary btn-sm" disabled={busy}
                  onClick={() => setDraft(null)}>{t("common.cancel")}</button>
                <button type="submit" className="btn btn-primary btn-sm" disabled={busy || !draft.label.trim()}>
                  {t("common.save")}
                </button>
              </div>
            </form>
      )}
    </Card>
  );
}
