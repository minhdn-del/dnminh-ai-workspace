# DNMINH AI Workspace 更新日志

简体中文 · [English](CHANGELOG.md)

## [Unreleased]

## [1.0.0] - 2026-11-30

### 新增

- AI Browser 在 Windows 上管理独立的 Chrome 和 Edge ChatGPT 配置，支持名称、颜色、固定链接以及归档和恢复。
- 验证窗口归属后可复用已有窗口；ChatGPT 直接通过浏览器连接服务。
- 独立的 DNMINH AI Workspace 安装标识、本地浏览器数据和 Windows CI 打包流程。

### 变更

- 当前 Windows 安装包未签名，使用手动更新；请从 DNMINH AI Workspace 仓库下载安装包。
- 系统只注册本产品的 `dnminh-ai-workspace` 导入协议。ZCode OAuth 保留内置窗口回调处理和手动回调输入。
- 保留继承的 AI 提供商、Codex 和 GitHub 登录功能；继承模块的 Google OAuth 客户端由部署者配置。

继承的 Cockpit Tools 记录保存在[上游更新日志](docs/upstream/CHANGELOG.zh-CN.md)。Windows 账号与会话兼容性及性能仍需在目标机器上验证。
