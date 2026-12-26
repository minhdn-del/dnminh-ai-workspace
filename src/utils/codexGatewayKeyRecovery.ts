import type { CodexLocalAccessState } from "../types/codexLocalAccess";

// Match the backend diagnostic only; user-facing guidance uses translation keys.
export function isCodexGatewayKeyRecoveryError(error: string | null | undefined): boolean {
  return error?.replace(/^Error:\s*/, "") ===
    "Gateway không nhận ra API key gửi vào, đã giữ cấu hình cũ; hãy khôi phục tài khoản đang được dùng rồi thử lại";
}

export function clearRecoveredCodexGatewayError(
  error: string,
  state: Pick<CodexLocalAccessState, "running" | "recovering" | "lastError">,
): string {
  return isCodexGatewayKeyRecoveryError(error)
    && (state.recovering || (state.running && !state.lastError)) ? "" : error;
}
