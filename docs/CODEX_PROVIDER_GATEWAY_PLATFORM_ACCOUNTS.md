# 平台账号接入 Codex Provider Gateway

Cockpit 的 Provider Gateway 可以把部分平台账号作为本地、可复用的上游来源提供给 Codex 等客户端。

## WorkBuddy

在 WorkBuddy 账号页选择「接入 Codex」，可通过 Native Rust 网关发送独立的纯文本请求。每次请求创建临时会话，读取完整回复后返回给客户端，并尝试删除会话。
