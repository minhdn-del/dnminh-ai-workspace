import assert from "node:assert/strict";
import test from "node:test";
import { conciseCodexCredentialFailure } from "./codexCredentialProgress.ts";

test("extracts the actionable OAuth failure shared by switch and instance progress", () => {
  assert.equal(
    conciseCodexCredentialFailure(
      "Đăng nhập Codex đã mất hiệu lực. Lỗi gốc: Làm mới token thất bại: status=401 Unauthorized, error_code=refresh_token_reused, body_len=231",
    ),
    "Làm mới token thất bại: status=401 Unauthorized, error_code=refresh_token_reused, body_len=231",
  );
});
