# DNMINH AI Workspace 更新日志

简体中文 · [English](CHANGELOG.md)

## [Unreleased]

### 重要更新

- Agent Hub 的使用方式与 Codex CLI 和 Claude Code 一致。提示词原样发送给 AI，并保留 CLI 自带的工具、MCP、技能和审批流程。命令、文件修改、搜索和推理摘要会实时显示。
- 你使用的会话不再有只读级别。AI 在项目文件夹内自行工作，超出范围前先询问；也可以开启完全访问。审批请求可以拒绝、允许一次或不再询问；AI 向你提问时，可以选择选项或直接输入回答。
- 由 AI 自行决定何时把工作分给你的多个账号、每部分工作使用的权限和模型、何时查找或打开项目文件夹以及如何命名会话。Workspace 负责执行，并把结果连同各账号的最新额度送回同一对话。
- 自动切换账号默认关闭，按会话单独开启：勾选输入框下方的“Tự đổi tk”，或在消息里说明（例如“tự động đổi tk”）。适用于长时间或通宵运行：当 5 小时额度仅剩 5% 或某项额度用完时，对话转到下一个账号；仅每周额度接近用完时不会转移。关闭时，该会话及其分派的子会话都留在你选择的账号上。
- 会话可用的账号额度都用完时，Workspace 会显示何时可以继续，点击一次即可预约在那时继续。
- AI 工作时发送的消息会加入正在进行的这一轮，与 CLI 相同。如果主 AI 正在等待其他会话，你的消息会和它们的结果一起送达。发送方式菜单中仍可选择排队或中断并发送。
- 输入 `/compact` 可压缩对话并释放上下文，输入 `/new` 或 `/clear` 可在同一会话中开始空白对话。这两个操作也在“上下文”按钮中。
- 使用 API key 或自定义模型提供方的 Codex 配置无需登录 ChatGPT 即可使用。
- 移除了 CEO 调度规则、强制计划、手动分组表单、工具白名单、只读锁和单写入锁。控制面板中的两个开关和每日轮次上限由你自行开启，默认全部关闭。
- AI 在一轮中所做的一切都按顺序实时显示在对话里：途中的说明、思考过程、清单形式的计划、每条命令及其实时输出、每次文件修改的差异和增删行数、审批请求和你的回答。AI 回复后这些步骤仍然保留。按 Ctrl+O 可在完整视图和精简视图之间切换。
- 输入框与 CLI 的用法一致：输入 `/` 列出命令（包括 CLI 自带的命令），输入 `@` 查找项目中的文件，按 ↑ 和 ↓ 取回已发送的消息，连按两次 Esc 停止当前这一轮。
- `/resume` 继续 Codex 或 Claude Code 为当前文件夹保存的对话。`/rewind`（Codex）把对话退回到某条消息之前，便于修改后重新发送。`/export` 或会话顶部的 **.md** 按钮把对话及其步骤导出为 Markdown（.md）文件。
- 重新打开应用后，对话和步骤仍然保留。窗口不在前台时，一轮结束或 AI 需要你审批时会弹出系统通知。
- 界面重新设计：所有页面使用同一套配色，对话区占据窗口的大部分（在 1440×900 的窗口中，上方的界面元素约 98 像素，原来是 236 像素），输入框悬浮在底部，“活动”页面显示每个会话正在做什么。
- 减少了 Workspace 自行设置的限制：不再有固定的分派轮数（你可以自行设置），每次请求最多可分派 24 项工作（原来是 8 项），Workspace 也不再添加要求 AI 如何回答或汇报的语句。

## [2.0.0] - 2026-12-20

### 重要更新

- 在控制面板中查看会话与资源用量，使用 Ctrl+Shift+K 切换会话，设置权限和模型选择策略。
- 为指定项目共享笔记，备份加密任务板，并可选择在重启后恢复定期只读任务。
- 通过已连接的 Codex MCP 配置查询 Mộc Sinh 的权限和业务数据。

## [1.8.1] - 2026-12-20

### 重要更新

- 修复 Windows 切换账号后 Codex 与 Skydive 共用 ChatGPT.exe 时无法启动的问题。工作区会选择主窗口，如仍存在多个默认入口则给出提示。

## [1.8.0] - 2026-12-20

### 重要更新

- 实时显示表格、列表、标题、链接和代码。支持复制表格到电子表格。
- 支持粘贴图片、拖放文件，在发送到当前会话前预览、放大或移除图片。

## [1.7.0] - 2026-12-20

### 重要更新

- 聊天中实时查看每个请求的耗时、进度和各会话的操作，收到答复后可展开查看步骤。
- CEO 在分派查询前核对 Codex 账号、MCP 连接与可用工具。

## [1.6.0] - 2026-12-17

### 重要更新

- 两个独立工作目录并行修改，在第三个目录中核对结果。
- 保存任务进度与目录，检查重复工作。
- 按项目查找已审核结果，按账户与模型查看性能。

## [1.5.0] - 2026-12-17

### 重要更新

- 协调员按任务选择账户和推理级别，并可复用符合条件的只读会话。
- 交接前保存进度，核查中断的编辑，并限制重复审核次数。
- 可按用户要求创建独立的 Git 工作树，保留原分支。

## [1.4.0] - 2026-12-17

### 重要更新

- 选择 Codex 或 Claude 负责项目。在同一对话中设置账号数量上限并接收汇总结果。
- 在本机查找项目和保存的进度。切换账号时开启新对话。
- 任务进行期间禁止更换负责人。分配任务和汇总结果不会授予文件写入权限。

## [1.3.2] - 2026-12-17

### Kiểm tra MCP

- Dùng đúng thư mục khi kiểm tra kết nối của Claude Code. Chỉ rõ khi thư mục chưa được tin cậy hoặc tên máy chủ bị trùng.
- Báo tệp khởi động bị thiếu trong cấu hình MCP của Codex.

## [1.3.1] - 2026-12-17

### Thư mục và kết nối

- Tìm worktree theo tên nhánh, thư mục hoặc mã Git. Xem thay đổi và các khai báo MCP của Codex và Claude Code trước khi giao việc.
- Kiểm tra lại vị trí và nhánh khi xác nhận. Giữ nguyên phiên có lịch, tệp đính kèm hoặc hội thoại.

## [1.3.0] - 2026-12-17

### Điều phối trên Windows
- Bảng việc, quan hệ phụ thuộc, ghi nhớ theo thư mục và hạn mức lượt AI mỗi ngày.
- CEO có thể giao việc, soát độc lập, yêu cầu sửa và chuyển tiếp giữa các tài khoản được chọn.
- Tính số phiên đồng thời theo tải máy. Khi mở lại, quyền sửa và tự động chạy đều tắt.

## [1.2.0] - 2026-12-17

### Điều phối công việc

- Bật CEO trong một phiên Codex để tự phân công, mở và đổi tên các phiên con, theo dõi theo nhóm và báo cáo ngay tại phiên đó.
- Tự lưu và tạm dừng khi một cửa sổ hạn mức Codex còn tối đa 5%. Xem lại nội dung trước khi chuyển sang bản nháp ở tài khoản khác.
- Quản lý các phiên Codex, Claude Code và Antigravity trong giao diện tiếng Việt. Hiển thị tài khoản, hạn mức và ngữ cảnh khi có dữ liệu.
- Ghim phiên chính theo dự án, xem mã thay đổi, mở lại các lượt Codex gần đây và gom báo cáo theo lựa chọn.
- Chia việc cho nhiều phiên Codex. Có thể phân tích song song hoặc để một phiên thực hiện trước khi các phiên khác kiểm tra độc lập.
- Tạo thư mục Git riêng khi có xác nhận. Đưa quyền ghi về tắt khi mở lại ứng dụng.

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
