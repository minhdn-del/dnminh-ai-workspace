import { isCodexAgentIdentityAccount, isCodexEffectiveFreePlan, type CodexAccount } from "../../types/codex";
import { getCodexServiceEndpoint } from "../../utils/chatgptPlanOverview";

/** The Free filter hides accounts that could be added, never the ones already joined. */
export function selectCodexLocalAccessMemberRows(input: {
  codexAccounts: CodexAccount[];
  restrictFreeAccounts: boolean;
  isSelected: (account: CodexAccount) => boolean;
}): CodexAccount[] {
  if (!input.restrictFreeAccounts) return input.codexAccounts;
  return input.codexAccounts.filter((account) => {
    const endpoint = getCodexServiceEndpoint(account);
    return isCodexAgentIdentityAccount(endpoint)
      || !isCodexEffectiveFreePlan(endpoint)
      || input.isSelected(account);
  });
}
