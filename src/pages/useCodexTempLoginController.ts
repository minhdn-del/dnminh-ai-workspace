import { useCallback, useEffect, useRef, useState } from "react";
import type { UnlistenFn } from "@tauri-apps/api/event";
import * as codexTempLoginService from "../services/codexTempLoginService";
import type { CodexTempLoginPhase } from "../services/codexTempLoginService";
import type { CodexAccount } from "../types/codex";
import { emitAccountsChanged } from "../utils/accountSyncEvents";
import { parseWindowsOperationError } from "../utils/windowsOperationError";
import type { useCodexAccountsBaseController } from "./useCodexAccountsBaseController";
import type { useCodexAccountsOAuthController } from "./useCodexAccountsOAuthController";

type CodexTempLoginControllerContext = Pick<
  ReturnType<typeof useCodexAccountsBaseController> &
    ReturnType<typeof useCodexAccountsOAuthController>,
  | "assignCodexAccountsToTargetGroup"
  | "closeAddModal"
  | "codexAccountsRef"
  | "fetchAccounts"
  | "maskAccountText"
  | "page"
  | "showAddModal"
  | "syncImportedAccountsToApiService"
  | "syncImportedToApiService"
  | "t"
>;

/**
 * Official sign-in: opens the client on a one-time empty profile.
 * The backend closes the client, reads the credentials, imports them and removes the profile.
 */
export function useCodexTempLoginController(
  context: CodexTempLoginControllerContext,
) {
  const {
    assignCodexAccountsToTargetGroup,
    closeAddModal,
    codexAccountsRef,
    fetchAccounts,
    maskAccountText,
    page,
    showAddModal,
    syncImportedAccountsToApiService,
    syncImportedToApiService,
    t,
  } = context;

  const [tempLoginPhase, setTempLoginPhase] =
    useState<CodexTempLoginPhase | null>(null);
  const [tempLoginRunning, setTempLoginRunning] = useState(false);
  const [tempLoginCancelling, setTempLoginCancelling] = useState(false);
  const [tempLoginError, setTempLoginError] = useState<string | null>(null);
  const [tempLoginNotice, setTempLoginNotice] = useState<string | null>(null);
  const [tempLoginRecoverable, setTempLoginRecoverable] = useState(false);
  const sessionIdRef = useRef<string | null>(null);
  const recoverySessionIdRef = useRef<string | null>(null);
  const syncToApiServiceRef = useRef(syncImportedToApiService);
  syncToApiServiceRef.current = syncImportedToApiService;

  const phaseMessage = useCallback(
    (phase: CodexTempLoginPhase): string => {
      switch (phase) {
        case "preparing":
          return t("codex.tempLogin.phase.prepare", "Chuẩn bị hồ sơ tạm");
        case "launching":
          return t("codex.tempLogin.phase.launch", "Mở ứng dụng chính thức");
        case "waiting-login":
          return t(
            "codex.tempLogin.phase.wait",
            "Chờ đăng nhập",
          );
        case "importing":
          return t("codex.tempLogin.phase.import", "Đọc thông tin đăng nhập");
        case "closing":
          return t("codex.tempLogin.phase.close", "Đóng ứng dụng chính thức");
        case "cleaning":
          return t("codex.tempLogin.phase.clean", "Xóa hồ sơ tạm");
        default:
          return "";
      }
    },
    [t],
  );

  const resetTempLoginState = useCallback(() => {
    sessionIdRef.current = null;
    setTempLoginRunning(false);
    setTempLoginCancelling(false);
    setTempLoginPhase(null);
  }, []);

  /**
   * When Windows refuses every way to start the Store app, the backend returns an internal message.
   * Show a useful explanation and keep the original reason.
   */
  const describeTempLoginFailure = useCallback(
    (message: string): string => {
      if (message.startsWith("CODEX_TEMP_LOGIN_RECOVERY:")) {
        const path = message.slice("CODEX_TEMP_LOGIN_RECOVERY:".length).split("|")[0];
        return t("codex.tempLogin.recovery", { path });
      }
      if (message === "CODEX_TEMP_LOGIN_CLOSED") return t("codex.tempLogin.closedWithoutLogin");
      const parsed = parseWindowsOperationError(message, {
        operation: "launch_app",
      });
      if (!parsed || parsed.code !== "codex_store_launch_blocked") {
        return message;
      }
      return `${t(
        "common.windowsOperation.storeLaunchBlockedDescription",
        "Không thể xác nhận phiên bản cô lập từ cửa hàng đã khởi động thành công. Workspace không chuyển sang mở tài khoản mặc định. Hãy dò lại đường dẫn ứng dụng rồi thử lại. Nếu vẫn thất bại, hãy sao chép thông tin chẩn đoán hoặc chuyển phiên bản này sang chế độ CLI.",
      )}\n${parsed.originalReason}`;
    },
    [t],
  );

  const reportTempLoginFailure = useCallback(
    (message: string) => {
      setTempLoginError(describeTempLoginFailure(message));
      page.setAddStatus("error");
      page.setAddMessage(
        t("codex.tempLogin.failed", "Đăng nhập chính thức thất bại: {{error}}").replace(
          "{{error}}",
          describeTempLoginFailure(message),
        ),
      );
    },
    [describeTempLoginFailure, page, t],
  );

  const handleTempLoginCompleted = useCallback(
    async (account: CodexAccount | null, accountId: string | null) => {
      const email = account?.email ?? null;
      page.setAddStatus("success");
      page.setAddMessage(
        t("codex.tempLogin.success", "Đã lấy tài khoản: {{email}}").replace(
          "{{email}}",
          maskAccountText(email ?? ""),
        ),
      );
      try {
        await fetchAccounts();
        // The event carries the account; older events need the account list.
        const imported =
          account ??
          (accountId
            ? codexAccountsRef.current.find((item) => item.id === accountId) ?? null
            : null);
        if (imported) {
          await assignCodexAccountsToTargetGroup([imported]);
        }
        await emitAccountsChanged({ platformId: "codex", reason: "import" });
        if (imported && syncToApiServiceRef.current) {
          try {
            await syncImportedAccountsToApiService([imported.id]);
          } catch (error) {
            page.setAddStatus("error");
            page.setAddMessage(
              t(
                "codex.importApiService.syncFailed",
                "Tài khoản đã được nhập nhưng không thể thêm vào dịch vụ API: {{error}}",
              ).replace("{{error}}", String(error).replace(/^Error:\s*/, "")),
            );
            return;
          }
        }
      } catch (error) {
        // The account is saved already; a failed list refresh only affects this view.
        console.warn("[Codex Temp Login] Không làm mới được danh sách tài khoản:", error);
      }
      setTimeout(() => {
        closeAddModal();
      }, 1200);
    },
    [
      assignCodexAccountsToTargetGroup,
      closeAddModal,
      codexAccountsRef,
      fetchAccounts,
      maskAccountText,
      page,
      syncImportedAccountsToApiService,
      t,
    ],
  );

  useEffect(() => {
    let disposed = false;
    let unlisten: UnlistenFn | null = null;

    void codexTempLoginService
      .listenCodexTempLoginProgress((payload) => {
        if (disposed) return;
        if (sessionIdRef.current && payload.sessionId !== sessionIdRef.current) {
          return;
        }

        if (payload.phase === "completed") {
          recoverySessionIdRef.current = null;
          setTempLoginRecoverable(false);
          resetTempLoginState();
          setTempLoginError(null);
          setTempLoginNotice(null);
          void handleTempLoginCompleted(
            payload.account ?? null,
            payload.accountId ?? null,
          );
          return;
        }

        if (payload.phase === "failed") {
          if (payload.error?.startsWith("CODEX_TEMP_LOGIN_RECOVERY:")) { recoverySessionIdRef.current = payload.sessionId; setTempLoginRecoverable(true); }
          resetTempLoginState();
          reportTempLoginFailure(
            payload.error?.trim() ||
              t("codex.tempLogin.failed", "Đăng nhập chính thức thất bại: {{error}}").replace(
                "{{error}}",
                "-",
              ),
          );
          return;
        }

        if (payload.phase === "cancelled") {
          resetTempLoginState();
          if (payload.error) {
            reportTempLoginFailure(payload.error);
            return;
          }
          setTempLoginError(null);
          setTempLoginNotice(
            t("codex.tempLogin.cancelled", "Đã hủy đăng nhập chính thức và xóa hồ sơ tạm."),
          );
          page.setAddStatus("idle");
          page.setAddMessage("");
          return;
        }

        setTempLoginPhase(payload.phase);
        page.setAddStatus("loading");
        page.setAddMessage(phaseMessage(payload.phase));
      })
      .then((dispose) => {
        if (disposed) {
          dispose();
          return;
        }
        unlisten = dispose;
      })
      .catch((error) => {
        console.warn("[Codex Temp Login] Không theo dõi được tiến độ đăng nhập:", error);
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [handleTempLoginCompleted, page, phaseMessage, reportTempLoginFailure, resetTempLoginState, t]);

  /** Closing the add dialog ends a running official sign-in, so no temporary profile is left behind. */
  useEffect(() => {
    if (showAddModal || !sessionIdRef.current) return;
    const sessionId = sessionIdRef.current;
    resetTempLoginState();
    void codexTempLoginService.cancelCodexTempLogin(sessionId).catch(() => {});
  }, [resetTempLoginState, showAddModal]);

  useEffect(
    () => () => {
      const sessionId = sessionIdRef.current;
      if (!sessionId) return;
      void codexTempLoginService.cancelCodexTempLogin(sessionId).catch(() => {});
    },
    [],
  );

  const handleStartCodexTempLogin = useCallback(async (fresh = false) => {
    if (sessionIdRef.current) return;
    setTempLoginError(null);
    setTempLoginNotice(null);
    setTempLoginPhase("preparing");
    setTempLoginRunning(true);
    page.setAddStatus("loading");
    page.setAddMessage(phaseMessage("preparing"));
    try {
      if (fresh) { recoverySessionIdRef.current = null; setTempLoginRecoverable(false); }
      const session = recoverySessionIdRef.current
        ? await codexTempLoginService.retryCodexTempLoginImport(recoverySessionIdRef.current)
        : await codexTempLoginService.startCodexTempLogin();
      sessionIdRef.current = session.sessionId;
    } catch (error) {
      resetTempLoginState();
      reportTempLoginFailure(String(error).replace(/^Error:\s*/, ""));
    }
  }, [
    page,
    phaseMessage,
    reportTempLoginFailure,
    resetTempLoginState,
  ]);

  const handleCancelCodexTempLogin = useCallback(async () => {
    const sessionId = sessionIdRef.current;
    if (!sessionId || tempLoginCancelling) return;
    setTempLoginCancelling(true);
    page.setAddStatus("loading");
    page.setAddMessage(
      t("codex.tempLogin.cancelling", "Đang hủy đăng nhập chính thức…"),
    );
    try {
      await codexTempLoginService.cancelCodexTempLogin(sessionId);
    } catch (error) {
      setTempLoginCancelling(false);
      reportTempLoginFailure(String(error).replace(/^Error:\s*/, ""));
    }
  }, [page, reportTempLoginFailure, t, tempLoginCancelling]);

  return {
    handleCancelCodexTempLogin,
    handleStartCodexTempLogin,
    tempLoginCancelling,
    tempLoginError,
    tempLoginRecoverable,
    tempLoginNotice,
    tempLoginPhase,
    tempLoginPhaseMessage: phaseMessage,
    tempLoginRunning,
  };
}
