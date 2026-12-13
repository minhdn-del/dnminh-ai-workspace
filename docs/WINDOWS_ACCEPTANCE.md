# Nghiệm thu DNMINH AI Workspace 1.1.1 trên Windows

## Bổ sung cho bản tối ưu 1.1.1

Chỉ ghi đạt khi thực chạy trên Windows với đúng artifact và commit. Kiểm tra biên dịch chéo và fixture Chromium chưa xác nhận các thao tác native dưới đây:

1. Khi Codex đang trả lời/chạy công cụ/chờ phê duyệt, bấm đổi tài khoản. Phiên cũ tiếp tục, yêu cầu chuyển hiện chờ; Hủy chỉ hủy yêu cầu chuyển. Hết thời gian chờ không ép đóng. Thử thêm Desktop và CLI dùng cùng CODEX_HOME, cùng nhiều cửa sổ Desktop. Khi trạng thái không đọc được, app giải thích và giữ nguyên phiên.
2. Khi Codex đã rảnh, chuyển tài khoản và kiểm tra tài khoản thực, repo/worktree, thread được tiếp tục, WIP và chương trình con. Gửi một lượt mới gần lúc chuyển để đánh giá giới hạn quan sát rồi đóng; không tuyên bố giao thức chuyển nguyên tử.
3. Tải HTML, JSON, ZIP và file lớn từ ChatGPT thật, bao gồm blob và signed URL. Xác nhận số byte/tệp trên đĩa, đường dẫn mặc định, Save As đổi ổ, Downloads chuyển sang OneDrive/ổ khác, tên trùng, hủy, mất mạng/tiếp tục, không đủ quyền ghi và Explorer reveal. Chỉ hiển thị hoàn tất khi WebView2 báo thành công.
4. Đổi hồ sơ trong khi tải; mở/đóng hộp Tải xuống; xác nhận download vẫn chạy và bản nháp không mất. Xóa danh sách khi có sự kiện tiến độ đang đến, rồi xác nhận mục đã xóa không sống lại. Thoát/mở lại app: tệp còn trên đĩa; lịch sử của lần mở trước không được quảng cáo là còn lưu.
5. Bật LightSession với chat dài có code/table, sửa tin cũ, copy, tìm trong trang, cuộn lên xuống, attachment, voice, canvas, đang streaming và quay lại từ nền. Tắt tối ưu phải trả lại CSS do helper sở hữu và giữ các thay đổi mới của website.
6. Dùng script đo process trước/sau trên cùng máy, cùng 1/3/5 hồ sơ và cùng dữ liệu. Đo CPU, RAM toàn bộ cây process, peak, warm switch, thời gian quay lại từ nền và tải dài. Không dùng số lần selector hoặc kích thước bundle để thay cho số RAM thật.

Đây là bản preview. CI kiểm tra code, fixture, đóng gói và vòng đời trên bản NSIS đã cài với hồ sơ tổng hợp; tài liệu này dành cho nghiệm thu dịch vụ ChatGPT thật trên máy Windows do người dùng tự đăng nhập. Không gửi mật khẩu, OTP, cookie, token hoặc bản sao hồ sơ cho người phát triển hay CI.

## Chuẩn bị và nhận diện đúng bộ cài

1. Dùng artifact từ lượt workflow xanh của `minhdn-del/dnminh-ai-workspace`, không dùng bộ cài 1.0.0 của bản mở browser ngoài.
2. Đối chiếu `BUILD-INFO.json`: version, `sourceCommit`, `workflowRunId`, channel preview và `signed: false`.
3. Tính SHA-256 bằng `Get-FileHash -Algorithm SHA256` rồi so với `SHA256SUMS.txt`. Không coi hash ZIP là hash của từng installer.
4. Ghi phiên bản Windows/WebView2, CPU, RAM, màn hình và DPI. Dùng release build, tắt devtools; không sửa cờ sandbox hay user-agent.
5. Giữ bản cài trước để rollback. Dữ liệu WebView2 mới tách khỏi Chrome/Edge, không phải migration cookie. Archive không xóa dữ liệu và việc gỡ/cài app cần được kiểm chứng với dữ liệu thử trước.

## Mở ChatGPT và quản lý phiên

Vào **ChatGPT** trên thanh điều hướng, chọn **Thêm hồ sơ**, đặt tên rồi chọn hồ sơ ở sidebar. Hồ sơ mới mở website ChatGPT trong vùng nội dung của app; người dùng tự đăng nhập trên website đó. Cấu hình Chrome/Edge của hồ sơ dành cho **Mở ngoài** và sử dụng kho đăng nhập riêng.

Ứng dụng giữ tối đa **12 phiên đang mở** để chuyển nhanh, không giới hạn tổng số hồ sơ đã lưu ở con số này. Khi đủ 12 phiên, phải chủ động đóng trang của một hồ sơ trước khi mở thêm. Chuyển hồ sơ, chuyển module hoặc lưu trữ hồ sơ không tự giải phóng renderer; những phiên còn mở ở nền vẫn có thể dùng RAM.

Để giải phóng một phiên, chọn hồ sơ rồi bấm biểu tượng **X trên thanh công cụ ChatGPT**, cạnh nút zoom. Tooltip của nút là **Giải phóng bộ nhớ của hồ sơ này**. Đọc cảnh báo và chọn **Đóng trang, giữ đăng nhập** khi đã xử lý công việc chưa lưu. Thao tác này giữ dữ liệu đăng nhập trên máy nhưng có thể làm mất bản nháp, vị trí cuộn hoặc gián đoạn streaming, upload và voice. Nút này khác với X đóng cửa sổ ứng dụng.

### Kiểm tra restart thật

1. Đăng nhập hồ sơ A/B và kiểm tra danh tính trong ChatGPT. Hoàn tất hoặc lưu công việc đang làm; bài kiểm tra restart không đòi giữ bản nháp chưa gửi qua lần thoát ứng dụng.
2. Mở Task Manager, tìm đúng tiến trình DNMINH AI Workspace và ghi PID trong thẻ **Details**. Giữ thông tin này để phân biệt với app cũ hoặc các tiến trình browser khác.
3. Với cài đặt mặc định, bấm **X cửa sổ** rồi chọn **Thoát ứng dụng** trong hộp thoại. Nếu đã đổi nút X thành ẩn về khay, nhấp chuột phải biểu tượng DNMINH cạnh đồng hồ Windows và chọn **Quit** (Thoát); menu khay hiện dùng nhãn **Quit** cả khi app dùng tiếng Việt. Ghi rõ đường thoát đã thử, vì kiểm tra một đường không chứng minh đường còn lại.
4. Kiểm tra trong Task Manager rằng tiến trình ứng dụng với PID đã ghi đã kết thúc. Chỉ bấm X cửa sổ rồi mở lại có thể là ẩn/hiện ứng dụng còn chạy, chưa chứng minh đăng nhập tồn tại sau khi process kết thúc. Nếu tiến trình không thoát, ghi **Không đạt** và hiện tượng quan sát được; không coi thao tác End task là lần thoát bình thường.
5. Khởi chạy lại từ lối tắt đã cài, mở **ChatGPT**, chọn A rồi B. Kiểm tra đúng tài khoản và lịch sử, ghi nhận nếu dịch vụ yêu cầu xác thực lại. Lặp lại sau khi restart Windows. Ghi kết quả restart app và restart Windows riêng.

## Bài kiểm tra chức năng

Ghi **Đạt / Không đạt / Chưa thử / Không có quyền tài khoản**, commit và ghi chú cho từng dòng. Chỉ dùng ảnh đã che thông tin riêng nếu cần báo lỗi.

| Nhóm | Cách thử | Điều kiện đạt |
| --- | --- | --- |
| Trong app | Vào ChatGPT, chọn hồ sơ A | Trang ChatGPT thật xuất hiện trong vùng chat của cửa sổ DNMINH; không mở Chrome/Edge trong luồng mặc định |
| Hai tài khoản | Tạo A và B, tự đăng nhập hai tài khoản khác nhau | Email/workspace trong chính ChatGPT đúng với từng hồ sơ; lịch sử không bị lẫn |
| Email | Đăng nhập bằng phương thức email mà tài khoản cho phép | Hoàn tất trên website chính thức; không có form mật khẩu của DNMINH |
| Google/Microsoft/SSO | Thử đúng phương thức tài khoản đang dùng | Ghi phương thức thực sự thành công. Nếu dịch vụ từ chối embedded browser, dùng Mở ngoài; không đánh dấu nhúng đạt |
| 2FA/passkey | Hoàn thành bước xác thực trên Windows nếu tài khoản yêu cầu | Prompt hợp lệ, đúng origin. Nếu chưa có thiết bị/tài khoản phù hợp, ghi Chưa thử |
| Restart | Thực hiện quy trình restart thật ở trên: Thoát ứng dụng hoặc Quit ở khay, xác nhận PID đã kết thúc, mở lại A/B; thử riêng sau restart Windows | Đã kết thúc process trước khi mở lại; đúng hồ sơ và phiên còn hạn được giữ, dịch vụ vẫn có thể yêu cầu xác thực lại |
| Đổi tên/màu | Đổi tên và màu A rồi mở lại | Vẫn đúng phiên A, không phát sinh kho dữ liệu mới |
| Warm switch | Nhập bản nháp tiếng Việt dài ở A, cuộn giữa hội thoại, đổi B rồi về A | Không reload do app, bản nháp và vị trí trang còn nguyên |
| Streaming | Cho A tạo câu trả lời rồi đổi B và quay về A | App không đóng/navigate A; ghi nhận hành vi thực tế của browser/dịch vụ |
| Model/Project/GPT | Mở chức năng tài khoản được cấp quyền | Nội dung và quyền sử dụng theo đúng tài khoản/workspace |
| Tệp/ảnh | Dùng file picker, kéo thả, dán ảnh; tải tệp được ChatGPT tạo | Dialog, đường lưu và clipboard đúng phiên; không tự chạy tệp tải xuống |
| Voice | Cấp/từ chối microphone, dùng thoại, đổi hồ sơ | Quyền minh bạch. Việc renderer ẩn vẫn phát audio/tác vụ phải được ghi nhận |
| Popup | Mở flow có popup, đóng popup, đổi/giải phóng hồ sơ | Popup thuộc đúng môi trường hồ sơ; không còn popup mồ côi sau release |
| Liên kết ngoài | Bấm một liên kết HTTPS ngoài ChatGPT | Shell hỏi xác nhận origin trước khi mở browser hệ thống; scheme thực thi không được mở |
| Quay lại/zoom | Back/forward, tải lại chủ động, trang chủ, zoom | Đúng hồ sơ; thao tác điều hướng chủ động có thể bỏ bản nháp như browser thông thường |
| LightSession | Dùng hội thoại dài, bật/tắt, sửa một lượt cũ và tiếp tục streaming | Composer không mất; tắt khôi phục cách hiển thị mà không reload. Không mặc định tương đương extension gốc |
| Modal/menu | Mở thêm/sửa hồ sơ, ghim, release, Ctrl+K, menu của shell | Child view đã ẩn trước khi tương tác; không che dialog hoặc để thao tác rơi vào chat |
| Chuyển module | Từ ChatGPT sang Codex/Claude/Settings rồi trở lại | Chat không che module khác; renderer còn mở được tái sử dụng |
| Resize/DPI | 900×600, 1280×800, maximize/restore; 100/125/150/200%; chuyển màn hình | Viewport khớp vùng chat, không che toolbar/sidebar; focus và IME tiếng Việt đúng |
| Chuyển nhanh | Bấm A/B/C liên tục, mở modal trong lúc C cold-start | Chỉ hồ sơ chọn cuối được hiển thị; không có nhãn B trên nội dung A |
| Mạng/crash | Mất mạng rồi khôi phục; thử sự cố renderer với dữ liệu thử | Có lỗi/retry rõ ràng; không ghi URL nhạy cảm vào log; explicit release/reopen phục hồi được |
| Giải phóng | Bấm X có tooltip Giải phóng bộ nhớ của hồ sơ này; hủy xác nhận rồi thử Đóng trang, giữ đăng nhập khi không có việc chưa lưu | Hủy giữ phiên; xác nhận hủy renderer, giữ kho đăng nhập; draft/scroll có thể mất |
| Archive | Lưu trữ/khôi phục A | Giữ UUID, bookmark, session data; không tự xóa hoặc kill phiên |
| Hồi quy AI | Kiểm tra Codex, Claude, GitHub login và provider/model đang sử dụng | Chức năng vẫn tồn tại và hoạt động với cấu hình tài khoản thực tế |
| Fallback | Mở Chrome/Edge từ đúng hồ sơ | Dùng đúng kho browser cũ; thông báo rõ đăng nhập nhúng và ngoài là riêng biệt |

## Đo hiệu năng có thể so sánh

Không lấy tốc độ fixture hoặc thời gian native dispatch làm tốc độ tương tác ChatGPT. Không dùng một mẫu thời gian trả lời của model để kết luận hiệu năng shell.

1. Dùng cùng máy, mạng, thời điểm gần nhau, browser/runtime, tài khoản/model tương đương. Ghi phiên bản build và tổng số hồ sơ thật sự đang mở.
2. So sánh cấu hình 1, 3, 5 và 10 hồ sơ nếu máy đủ RAM. Với mỗi cấu hình, đo idle 60 giây và khi một hồ sơ đang streaming; chạy riêng baseline Chrome/Edge với số phiên tương đương.
3. Đo cold-start riêng với UDF đã tồn tại và cold cache riêng nếu thực sự tạo fixture mới; không xóa dữ liệu tài khoản thật để làm sạch cache.
4. Thực hiện tối thiểu 30 lần warm switch. Ghi từ thao tác chọn đến **khi trang nhận nhập liệu được**, median/p50, p95, số lần lỗi. Mục tiêu đề xuất p95 dưới 200 ms, không phải cam kết đã đạt.
5. Đo tổng cây process, gồm renderer/browser/GPU. Script dưới đây thu số tổng, không thu command line, URL hay nội dung trang:

Artifact mới kèm **`scripts/measure-workspace.ps1` từ cùng commit với bộ cài**. Giải nén toàn bộ artifact, xem script rồi mở PowerShell tại thư mục gốc đã giải nén. Với artifact cũ chưa kèm script, tải file này từ đúng `sourceCommit` ghi trong `BUILD-INFO.json`; không lấy script từ một nhánh khác để đo build cũ.

```powershell
# Thay 1234 bằng PID của app trong Task Manager.
.\scripts\measure-workspace.ps1 -RootProcessId 1234 -Label app-3-profiles -DurationSeconds 60
# Chạy riêng với PID browser baseline trên cùng máy, sau khi điều kiện tương đương.
.\scripts\measure-workspace.ps1 -RootProcessId 5678 -Label edge-3-profiles -DurationSeconds 60
```

`workingSetMiB` là tổng working set các process có thể nhận diện theo cây PID, có thể đếm trùng trang nhớ chia sẻ. `privateCommitMiB` là private commit, không phải RAM vật lý duy nhất. CPU tính theo tổng logical core, không phải tốc độ model. Browser dùng chung process với phiên ngoài cây đo có thể làm so sánh không đầy đủ; ghi hạn chế đó. GPU VRAM không nằm trong số này.

## Mẫu ghi kết quả

| Build / máy | Engine / phiên bản | Số phiên mở | Cold p50/p95 | Warm tương tác p50/p95 | Working set idle/stream | Private commit idle/stream | CPU idle/stream | Lỗi/ghi chú |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Chưa đo | Chưa đo | 1 | — | — | — | — | — | Cần Windows và tài khoản thật |
| Chưa đo | Chưa đo | 3 | — | — | — | — | — | Cần cùng baseline |
| Chưa đo | Chưa đo | 5 | — | — | — | — | — | Cần cùng baseline |

Các mục chưa thực hiện phải để trống hoặc ghi Chưa thử; không điền theo suy đoán từ test code. Chỉ hoàn tất nghiệm thu khi kết quả dịch vụ thật và giới hạn đăng nhập được ghi rõ.
