# DNMINH AI Workspace changelog

English · [Tiếng Việt](CHANGELOG.vi.md)

## [Unreleased]

### Highlights

- Agent Hub now works like the Codex and Claude Code CLIs. Your prompt reaches the AI word for word, with the CLI's own tools, MCP servers, skills and approvals. Commands, file edits, searches and reasoning summaries appear live.
- Sessions you work in are no longer read-only. The AI works inside the project and asks before going further, or you turn on Full access. Answer an approval with Deny, Allow once or Don't ask again, and answer the AI's own questions by picking an option or typing.
- The AI decides when to split work across your accounts, which access and model each part gets, when to find or open a project folder and how to name the session. Workspace carries it out, and returns the results with each account's current quota.
- Switching accounts by itself is off unless you turn it on for a session: tick "Tự đổi tk" under the message box, or say so in your message (for example "tự động đổi tk"). Meant for long or overnight runs, it moves the conversation to the next account when the 5-hour limit has 5% left or a limit is used up; a nearly used weekly limit alone does not move it. While off, the session and everything it delegates stay on the account you chose.
- When the accounts a session may use are out of quota, Workspace shows when work can go on. One click schedules the rest of the work for that time.
- A message sent while the AI is working joins the running turn, as in the CLI. If the lead AI is waiting for other sessions, it reads your message together with their results. Queue and Interrupt remain in the send menu.
- Type `/compact` to summarise the conversation and free context, and `/new` or `/clear` to start an empty conversation in the same session. Both are also under the Context button.
- Codex profiles that use an API key or their own model provider work without a ChatGPT sign-in.
- Removed the CEO routing rules, forced plans, the manual team form, tool allowlists, the read-only lock and the single-writer lock. The two switches and daily turn limits in Điều hành are yours to turn on and are off by default.
- Everything the AI does in a turn is written out in the conversation, in order and as it happens: what it says along the way, its reasoning, the plan as a checklist, each command with its live output, each edit as a diff with line counts, approvals and your answers. The steps stay after the reply. Ctrl+O switches between the full and the short view.
- The message box works like the CLI's: `/` lists the commands (including the CLI's own), `@` finds files in the project, Up and Down bring back earlier messages, and Esc pressed twice stops the running turn.
- `/resume` continues a conversation that Codex or Claude Code saved for the selected folder. `/rewind` (Codex) takes the conversation back to before a message so you can change it and send it again. `/export`, or the **.md** button at the top of the session, saves the conversation and its steps as a Markdown (.md) file.
- Conversations and their steps are kept when the app restarts. When the window is in the background, a system notification tells you that a turn has finished or that the AI needs your approval.
- Redesigned interface: one palette on every page, a conversation that takes most of the window (about 98 px of chrome above it instead of 236 px in a 1440×900 window), a floating message box, and an Activity page that shows what each session is doing.
- Fewer limits set by Workspace: no fixed number of delegation rounds (you can set one), up to 24 pieces of work per request instead of 8, and Workspace no longer adds sentences telling the AI how to answer or report.

## [3.3.3] - 2026-12-28

### Highlights

- Change the AI of a session with one message, and the work goes on. Say "chuyển sang Claude Opus 5.6 mức cao": the AI at work finishes its step, notes where it is, and the new AI carries on. Add "ngay" to move at once.
- Between two accounts of the same vendor, the session goes on in the very same conversation. For another vendor, the AI that did the work rereads all of it and writes a full hand-over first.
- Helpers the AI opens by itself now appear at the top of the right-hand panel: what each one is for, what it is doing and whether it is done. Click one to read its report.
- Every quota now says what percentage has been used, and its bar fills as you use it.

### Added

- Name the exact account by vendor, name and model: "chuyển sang Codex TK2", "chuyển sang Claude khoa Opus 5.6", "chuyển sang anti". A Claude account goes by the part of its email before the @. "Claude khác" is another Claude account, and "chuyển lại sang TK1" goes back.
- With two or more Claude accounts, each one shows its own name in the menu, under the message box and in the notes about a move.
- Another account can be picked in the model menu while the AI works. A bar above the message box says where the session is going, with buttons to move now or stay.
- When you ask for another AI in other words, the AI at work asks Workspace to move the session. It moves by itself only if you named that AI, otherwise you are asked first.
- The new AI also receives the files the session changed and the checklist as it stands, next to the goal, the latest turns and a file with the whole conversation. That file now includes the commands that were run and what came out.

### Changed

- The separate "remaining" or "used" choice for Claude is gone, since every place now shows what is used. The limits for automatic switching and alerts mean what they did before.

### Fixed

- When the AI had answered but a helper was still running, a message you added stayed at "being added to the running turn" until everything ended. The AI now takes it in at once.
- Changing the AI of an older session whose conversation was not loaded yet left the new AI without it. The conversation is now loaded first.

## [3.3.2] - 2026-12-28

### Highlights

- A session no longer stalls now and then and says the AI has not answered while everything is fine.

### Fixed

- Now and then a question stayed on the computer and never reached the AI, so the session waited until it timed out and said the AI had not answered. The fault was in a runtime library, now replaced by its corrected version.

## [3.3.1] - 2026-12-28

### Highlights

- The session panel has an Environment part: the folder and branch the AI is working in. A session that goes through several worktrees lists every one, with the current one first.
- The share of the 5-hour quota that is left is always shown under the message box, also with several sessions in view.
- Pictures can be pasted, dropped or attached, and the model changed, while the AI is working.
- Antigravity has its models and reasoning levels to choose from.

### Added

- Click a folder under Environment to open it on the computer, start a session there or copy its path.
- The session panel lists the instruction files the AI reads as it starts, and its connectors.
- Antigravity's quota is shown for each group of models.

### Changed

- Results also list the files the AI names in its replies, such as pictures, documents and installers, not only the code it edited.
- A model chosen while the AI is working counts from the next turn.

### Fixed

- A read-only Antigravity session can no longer edit files or run commands. That level had no effect before.

## [3.3.0] - 2026-12-27

### Highlights

- A panel beside the conversation shows the session's goal, the work in progress, the files the AI changed with their line counts, its sub-sessions and a few main settings. Pin it on the right or let it float, and drag its edge to resize it. The app remembers both.
- With several sessions in view, one panel serves the whole grid and follows the session you click.
- One line under the message box says where the AI works and with what: folder, branch, access, account, model and quota. Click an item to change it.

### Added

- Click a file under Results to view it in the app.
- Click a session's name to rename it in place.
- Open the session's folder on the computer from the line under the message box.

### Changed

- The session settings drawer is gone. Its contents are now in the panel, the line under the message box and the "…" menu.
- Attaching files is in the plus button. Pasting pictures and dropping files work as before.
- Full access shows in orange under the message box, and so does a quota that is nearly used up.

### Fixed

- A session's goal is kept when the app closes and opens again, encrypted on this computer.
- Escape pressed the moment the quick search appears closes it. A key pressed that early used to be lost, leaving the web page hidden behind it.

## [3.2.0] - 2026-12-27

### Highlights

- Faster answers from the second message on: Codex and Claude Code stay open between turns, and open ahead as soon as you start typing. They close by themselves after a few idle minutes.
- The AI's text is written at an even pace. Long conversations open faster, and scrolling and typing stay smooth while the AI answers.
- A new session in a project with a CHECKPOINT.md shows where the work stopped, when that was written, and a button to continue. The app only reads that file.
- "Have another AI check" under the last answer: another AI, of another vendor when there is one, looks over the work without changing anything, and the main AI tells you what it makes of it.

### Added

- A sub-session that is stuck asks the main AI first. What the main AI cannot answer comes to you. Permissions are always yours to give.
- A form for handing out work (goal, files it may change, what done means) and for reporting back (done, checked, remaining).
- Unsent text and waiting messages are still there after the app restarts, stored encrypted on this computer. Opening the app does not send what was waiting.
- A dot on sessions with an answer you have not seen.
- "Keep the computer awake while the AI works" in Coordination, on by default. The screen still turns off as usual.
- An option to send waiting messages one by one. By default they are still joined into one.

### Changed

- Changing the AI midway takes the whole conversation along instead of the last eight messages. Keys and passwords are masked first.
- Project notes now reach sub-sessions and Antigravity too.
- More kinds of keys are masked: private keys, AWS, Google and newer GitHub tokens.
- A long conversation draws only the part in view; scroll up or press Ctrl+F to bring back the rest.

### Fixed

- The state of other sessions no longer redraws the whole screen while one of them is answering.
- Settings read at the same moment now share one read.
- The whole window no longer slides to the left, leaving a gap on the right, when the focus moves.

## [3.1.0] - 2026-12-27

### Highlights

- Calmer answers in Sessions: what the AI says stays in view, and reading, editing and commands fold into single lines. Select one or press Ctrl+O to open them. File names in an answer open the file.
- Start a session by choosing the project, then the account. Rarely used actions are behind "+" and "…".
- Work is rearranged into Activity, Board, Results, Schedules, Notes and Shop. Operations is now the Coordination drawer. Deleting a task, schedule or note can be undone.
- New Token tab under Accounts: what Codex, Claude Code, Antigravity and imported web chats used, by place or by model, with a chart and the cost at API list prices.
- Accounts, Settings, Browser and Extensions share one style: one account card, questions asked in the app instead of a Windows dialog, secondary actions behind "…".
- Changing screens, tabs, switches and numbers have light motion. Turn on "Reduce motion" in Settings to stop all of it.

### Added

- Right-click a file name in a conversation to open it, open its folder or copy its path.
- Preview Mermaid diagrams, HTML pages and SVG pictures inside the conversation. A page is shown in a sealed frame that runs no code and loads nothing from the network.
- New backdrops: Pure black, Charcoal, Silk, Early forest, Night sea, and your own pictures. An older backdrop you use is kept.
- A notice when an account is about to run out of quota, with a Try button.

### Changed

- Quota is shown as what is left everywhere. Older installations switch to this once.
- Claude Code and Claude Desktop share one Claude tab.
- The API service is split into Overview, Keys, Models and Log; how it runs is in its Settings drawer.
- Codex: conversations are grouped by project, Network has four parts, and each provider card has Open Codex, Test and Edit. Reordering the Codex tabs moved to Settings.
- The API service log shows one line per request; select a row to see its details. More columns are under the Columns button.
- The “API service” switch in Settings now hides or shows the API service tab at the top of the Accounts screen.
- Emails on account cards start partly hidden. Choose Show emails to see them in full; the app remembers your choice.
- The Claude model list comes straight from Claude Code on this PC, with the right version (for example Claude Opus 5.6), reasoning levels and fast mode for each model. The “Account default” row says which model that is. When Claude Code cannot be asked, the app uses a short list without version numbers.
- The Codex reasoning levels “ultra” and “persistent” have Vietnamese names.
- The session list shows a summary and the time; delegated sessions sit under the one that started them.
- The system log is a section of Settings.
- The token summary is no longer repeated on the Codex, Claude Code and Antigravity pages.
- "Switch account automatically" under Quota applies to every open session and to new ones; each session can still be set on its own.

### Fixed

- Claude models are priced from the current list. A model without a known price is left blank instead of guessed.
- The API service log no longer opens More filters by itself when nothing is filtered. The question shown when you close the app now appears in the middle of the window, not inside the Settings column.
- A Claude session saved with fast mode on a model that no longer has it now shows “Automatic” and no longer turns fast mode on.

## [3.0.0] - 2026-12-26

### Highlights

- New app frame: the side rail has five sections (Sessions, Work, Accounts, Browser, Extensions), with Settings at the bottom. The screens of a section are tabs in the heading.
- Ctrl+K searches sessions, screens and actions; Enter opens the match.
- Sessions are listed by project beside the conversation, and the list can be hidden. A session waiting for your approval is marked on the rail and in the heading.
- One smoke-grey palette on every screen, in dark and light. The smallest text is 12 px and has enough contrast to read.
- The classic side bar, the platform menu on each page and repeated page titles are gone. The older color themes can still be chosen in Settings.

## [2.3.0] - 2026-12-26

### Highlights

- Messages, errors and logs written by the app are now in Vietnamese. No Chinese text is left on the screens or in the log files.
- Errors about expired sign-ins, quota, proxies and blocked launches still lead to the same advice and buttons; the app recognises them by the new wording.
- The badge of official OpenAI API accounts reads "API chính thức".
- Routing names built from account names keep their letters: "Cổng Đà Nẵng" becomes `cong-da-nang`.
- An error saved by an earlier version keeps its old text until that account is refreshed once.

## [2.2.0] - 2026-12-26

### Highlights

- The app is now built around Claude, Codex and Antigravity. Other AI tools (Grok, CodeBuddy, WorkBuddy, Zcode and the ones hidden earlier) are gone. Their account data on disk is left as it is; the app no longer reads it.
- Only Vietnamese and English remain. Times and token counts in the Codex session list follow the chosen language.
- The model provider list keeps the official entries, AWS Bedrock, OpenRouter and your own entries. Accounts added earlier still work.
- Backup and restore work on this computer only.
- Switching Codex accounts no longer copies the sign-in to OpenCode, OpenClaw or Hermes.
- The app no longer checks for or downloads new versions; update with the installer.
- The "Allow external network" switch is gone, because what it blocked (WebDAV, update checks, remote notices) has been removed.
- The log no longer records full account import links.
- The Claude page marks the account in use.
- The installer and the source are for Windows only.

## [2.1.0] - 2026-12-26

### Highlights

- Claude Code works in Agent Hub with the account you are already signed in to.
- The internal port 19528 now accepts connections from this computer only.
- Workspace no longer downloads the model price list from the original author's repository.
- Antigravity no longer tries to refresh an account when Google OAuth is not configured.
- The About page and the startup log line show the commit the build was made from, so you can tell which build is running.
- Fixed the note on the Claude accounts page: the Claude Code sign-in is kept in the `.credentials.json` file, not in macOS Keychain.
- Removed unused screens of AI tools that were already hidden, and the hidden game.

## [2.0.0] - 2026-12-20

### Highlights

- Monitor sessions and resource use, switch with Ctrl+Shift+K, manage limits and choose a worker model strategy.
- Share selected notes across projects, back up the encrypted board and opt in to resuming recurring read schedules.
- Inspect Mộc Sinh permissions and run read-only lookups through a connected Codex MCP profile.

## [1.8.1] - 2026-12-20

### Highlights

- Fixed Codex startup after switching accounts on Windows when Codex and Skydive share ChatGPT.exe. Workspace now selects the main window and reports any remaining ambiguity.

## [1.8.0] - 2026-12-20

### Highlights

- Stream formatted tables, lists, headings, links and code. Copy table rows into spreadsheets.
- Paste images, drop files into chat and preview or remove images before sending to the current session.

## [1.7.0] - 2026-12-20

### Highlights

- Follow each prompt with a live timeline, elapsed time, public updates and worker activity. Expand the steps after the reply.
- Check MCP availability and the requested tool before assigning a read to a Codex profile.

## [1.6.0] - 2026-12-17

### Highlights

- Parallel edits in two separate Git folders with a third folder for review.
- Recovery snapshots include partial progress and work paths.
- Approved project history and local performance by account and model.

## [1.5.0] - 2026-12-17

### Highlights

- The coordinator allocates accounts, selects supported reasoning levels and reuses matching read sessions.
- Reassignment uses saved progress, checks interrupted edits and limits repeated review cycles.
- A direct request can start a task in a separate Git worktree and keep the original branch intact.

## [1.4.0] - 2026-12-17

### Highlights

- Choose Codex or Claude as the project lead. Set an account limit and receive results in the same conversation.
- Locate projects and checkpoints on this PC. Start a fresh thread when switching accounts.
- Prevent a change of lead during active work. Planning and synthesis do not grant write access.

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

### Added

- Windows preview: display the real ChatGPT website in a native child WebView2 inside the Workspace window, using isolated persistent profile directories.
- Keep initialized sessions warm during account switches; preserve browser state without unconditional navigation. Release a session only through an explicit user action.
- Embedded navigation, zoom, native download UI, restricted same-profile authentication popups and a clear external Chrome/Edge fallback.
- Per-profile LightSession safe rendering toggle: reversible presentation-only optimization written by DNMINH. This is not the upstream Chrome extension and does not intercept ChatGPT API responses.
- Windows native fixture checks for storage isolation, restart persistence, warm switching, resize, and disabled native bridges; reproducible Windows acceptance and performance procedures.

### Changed

- Match the live DNMINH reference palette at hosonhapkhau.web.app and default new configurations to Vietnamese and a light theme.
- Scope desktop capabilities to trusted shell webviews and keep remote ChatGPT outside Tauri's IPC runtime.
- Compile Windows installers alongside checks, and publish their artifacts only after the checks pass, with source commit metadata, SHA-256, notices and test evidence.
- Exercise the installed release itself in Windows CI: two synthetic profiles, warm switches, modal round trips, release/reopen, normal application exit and uninstall. Include the process measurement script with the installer artifact.

### Fixed

- Dispatch cold WebView2 and authentication-popup construction outside Tao's active event callback so the native message pump can service warm switches and shell actions.
- Keep warm switches out of the cold-creation queue while excluding profiles with a pending release; cancel queued construction when its shell is destroyed.
- Retry a failed warm activation by showing the existing page, preserving its draft without an unnecessary reload.
- Reconcile native viewport bounds after a pending activation so sidebar or window changes cannot leave stale geometry.
- Hide the native ChatGPT surface while the application's close confirmation is open, and restore the same session when the dialog is canceled.
- Invalidate the native display state immediately on Ctrl+K so closing the command palette before the next animation frame cannot leave ChatGPT hidden.

This is a preview build pending real-account Windows acceptance. CI fixtures do not establish ChatGPT authentication compatibility, voice support or performance parity with Chrome.

## [1.0.0] - 2026-11-30

### Added

- AI Browser manages dedicated Chrome and Edge profiles for ChatGPT on Windows, with profile names, colors, pinned links, and archive/restore.
- Existing profile windows can be reused when ownership is verified; ChatGPT connects directly through the browser.
- Independent DNMINH AI Workspace installer identity, local browser data, and Windows CI packaging.

### Changed

- Updates are manual while Windows installers remain unsigned. Download builds from the DNMINH AI Workspace repository.
- Register only the product-owned `dnminh-ai-workspace` import protocol. ZCode OAuth retains its embedded callback handling and manual callback input.
- Preserve the inherited AI providers, Codex and GitHub sign-in features. Google OAuth clients for inherited modules are deployment configuration.

The inherited Cockpit Tools history is kept in the upstream project. Native Windows account/session compatibility and performance require testing on the target machine.
