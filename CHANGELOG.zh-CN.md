# DNMINH AI Workspace 更新日志

简体中文 · [English](CHANGELOG.md)

## [Unreleased]

## [1.1.1] - 2026-12-14

### 修复与性能

- 切换 Codex 账号前等待同一配置目录下的 Desktop/CLI 工作空闲；支持取消、超时和最后一次状态复查。无法确认状态时保留原会话。这不是跨账号迁移正在运行的任务。
- 增加原生下载列表、实际保存路径、打开文件夹、取消/继续和清理记录；保留 WebView2 的另存为与重名处理。
- 后台网页使用低内存目标，回到前台恢复正常；不自动挂起或销毁会话。
- LightSession 2 按变化的消息处理长对话，减少流式更新中的全历史扫描，保留 DOM、草稿、编辑器和最近 12 条消息。
- 自动刷新按最近截止时间调度；API 页面首次访问才加载，隐藏时暂停统计读取；中文资源按需加载。
- 新增长对话 Chromium 回归及真实 Windows API 类型检查。详见 [优化报告](docs/OPTIMIZATION-1.1.1.md)。真实账号兼容性和内存/FPS 仍需 Windows 实机验收。

## [1.1.0] - 2026-11-30

### 新增

- Windows 预览版：在 Workspace 窗口内通过原生 WebView2 子视图显示 ChatGPT 网站，每个配置使用独立持久化目录。
- 切换已初始化的配置时保留页面，不自动重新加载；只有用户明确操作才释放会话。
- 页面导航、缩放、原生下载界面、受限的同配置认证弹窗以及明确的 Chrome/Edge 外部兼容模式。
- 每个配置可独立启用 DNMINH 编写的 LightSession 安全渲染模式。它不是原版 Chrome 扩展，不拦截 ChatGPT API 响应。
- Windows 原生测试覆盖存储隔离、重启持久化、保留草稿的切换、尺寸调整与原生桥隔离；增加实机验收及性能测量流程。

### 变更

- 使用 hosonhapkhau.web.app 的 DNMINH 配色，新配置默认越南语和浅色主题。
- 将桌面权限限定于受信任的本地界面，远程 ChatGPT 不接入 Tauri IPC。
- 并行编译安装包和执行检查；仅在检查通过后公布安装包，附源提交、SHA-256、许可与测试证据。

本预览版仍需使用真实账号完成 Windows 验收。CI 测试不能证明 ChatGPT 登录、语音兼容性或与 Chrome 的性能一致。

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
