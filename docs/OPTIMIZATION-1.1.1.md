# DNMINH AI Workspace 1.1.1 — bảo vệ phiên, tải tệp và hiệu năng

Bản tối ưu được phát triển từ đúng bộ mã nguồn **1.1.0, commit `a1b32d247dd60900409ad8e6021a208d4f554355`**, nhánh `feat/embedded-chatgpt`. Cây tệp của ZIP đã được đối chiếu với commit nguồn. Đây là bản preview cần nghiệm thu trên Windows với phiên ChatGPT/Codex thật trước khi xem là bản đã nghiệm thu sử dụng hằng ngày.

## Kết quả chính

| Phần | Nguyên nhân trong bản nguồn | Cách xử lý ở 1.1.1 |
| --- | --- | --- |
| Chuyển tài khoản Codex | Chuyển thủ công đi tới đóng Codex trước khi ghi tài khoản mới; kiểm tra bận trước đó chủ yếu dành cho chuyển tự động | Chờ trạng thái rảnh, cho phép hủy, kiểm tra lại ngay trước thao tác dừng; trạng thái chưa xác định không cho phép dừng |
| Tải tệp trong ChatGPT | Chỉ có UI mặc định của WebView2; app không hiện đường dẫn; một số redirect/blob bị bộ điều hướng chặn | Bộ theo dõi tải native và nút Tải xuống trong app, hiển thị đường dẫn thật, mở thư mục, hủy và tiếp tục khi engine cho phép |
| RAM của hồ sơ nền | Giữ WebView khi ẩn nhưng chưa hạ mức bộ nhớ mục tiêu | Dùng Low khi ẩn, Normal khi hiện; giữ script và kết nối; không tự ngủ hoặc loại bỏ hồ sơ |
| Chat dài | Quét lại toàn bộ lượt cũ và widget khi thuộc tính của lượt đang streaming đổi | Theo dõi lượt thay đổi, xử lý theo lô nhỏ; giữ DOM, bản nháp và 12 lượt mới nhất |
| Giao diện quản lý | Bộ hẹn giờ đánh thức mỗi 5 giây; màn API được dựng ngay khi chỉ mở danh sách tài khoản | Một bộ hẹn giờ đến hạn gần nhất; dựng màn API khi thực sự truy cập; dừng các lượt đọc thống kê của màn bị ẩn |
| Khởi động | Nạp cả từ điển tiếng Anh và tiếng Trung cho mọi người dùng | Tiếng Anh làm fallback; từ điển khác chỉ nạp khi được chọn |

## Chuyển tài khoản mà vẫn giữ công việc

### ChatGPT trong mục browser

Mỗi hồ sơ vẫn có kho WebView2 riêng. Chọn hồ sơ khác chỉ thay WebView đang hiển thị; WebView cũ được giữ để tiếp tục xử lý công việc của nó. Cookie và đăng nhập không bị chuyển qua lại giữa các tài khoản. Không có lệnh tải lại trang trong thao tác chuyển hồ sơ đã mở.

Mở hộp Tải xuống che vùng web để giao diện quản lý có thể nhận thao tác, rồi trả lại đúng trang khi đóng hộp. Tải tệp và phiên web vẫn hoạt động. Hồ sơ còn download đang chạy hoặc còn operation có thể tiếp tục không được giải phóng bằng nút đóng trang; cần hoàn tất hoặc hủy tải trước.

### Codex Desktop/CLI

Nút chuyển tài khoản thủ công ở trang tổng quan chuyển sang trạng thái **chờ phiên hiện tại rảnh** nếu quan sát được công việc đang chạy. Người dùng có thể hủy yêu cầu chuyển. Giới hạn chờ là 10 phút; hết thời gian chỉ hủy yêu cầu đổi tài khoản, không ép dừng Codex.

Nếu không đọc được trạng thái hoặc gặp phiên bản giao thức chưa nhận diện, app báo chưa xác định được trạng thái và giữ nguyên phiên. Một lần thăm dò có timeout 8 giây. Đường chuyển tài khoản dành cho instance/khởi chạy instance dùng cùng nguyên tắc bảo vệ; các đường không có UI chờ sẽ từ chối khi bận hoặc chưa xác định thay vì âm thầm dừng.

Trạng thái của Desktop và CLI dùng cùng `CODEX_HOME` được xem xét độc lập với lựa chọn kiểu khởi chạy đã lưu. Chỉ app-server con được xác nhận thuộc Desktop mới được loại khỏi kiểm tra CLI độc lập. Kiểm tra lại ở sát bước dừng giúp phát hiện công việc bắt đầu trong lúc chuẩn bị chuyển.

**Giới hạn:** khi phiên đã rảnh, luồng chuyển hiện tại vẫn có thể đóng/mở lại Codex và dùng cơ chế tiếp tục thread có sẵn. Đây không phải chuyển một phản hồi đang chạy sang tài khoản khác. Hoạt động được quan sát rồi tiến trình được đóng bằng hai thao tác riêng; không có giao thức khóa nguyên tử ngăn người dùng gửi một lượt mới đúng giữa hai thao tác. Vì vậy, không quảng cáo “hot swap 100% không gián đoạn”. Muốn tài khoản A tiếp tục chạy đồng thời bắt đầu việc bằng B, dùng hai hồ sơ/instance riêng. Nếu cùng sửa một repo, dùng worktree riêng.

`codex --no-daemon` hiện được tài liệu OpenAI liệt kê cho CLI. Nó điều khiển việc dùng máy chủ CLI nền chung, không cung cấp khả năng chuyển lượt Desktop đang chạy sang tài khoản khác.

## Tệp tải về ở đâu?

### Với bản 1.1.0 đang dùng

Mã cũ không tự đặt lại đường dẫn tải xuống. Theo WebView2, giá trị mặc định là thư mục Downloads của tài khoản Windows. Hộp Save As có thể chọn chỗ khác. Có thể mở **Win+R → `shell:Downloads` → Enter**, sắp theo ngày và tìm tên tệp. Đây là hướng dẫn tìm theo mặc định, không phải xác nhận một tệp cụ thể đã tải thành công trên máy người dùng.

### Với 1.1.1

Nút **Tải xuống** trên thanh công cụ mở danh sách tải trong lần chạy app hiện tại. Thư mục mặc định là:

```text
<Downloads thực tế của Windows>\DNMINH AI Workspace
```

App lấy thư mục từ Windows thay vì ghép cứng tên người dùng hoặc ổ C. Nếu chọn đường dẫn khác trong Save As, danh sách hiển thị đường dẫn thực do native operation báo về. Tên trùng, hộp chọn chỗ lưu và kiểm tra an toàn vẫn do WebView2 quản lý; app không tự ghi đè một tệp đã có bằng mã riêng.

- **Mở thư mục:** mở nơi tải mặc định.
- **Hiện trong thư mục:** chọn đúng tệp đã tải xong trong Explorer.
- **Hủy tải / Tiếp tục:** gọi operation native; chỉ hiện tiếp tục khi engine cho phép.
- **Xóa danh sách đã xong:** dọn metadata hiển thị, không xóa tệp trên đĩa.

UI phân biệt đang tải, hoàn tất, bị ngắt, đã hủy và bị chặn. Tải chưa xong không hiện 100%; thiếu tổng dung lượng thì hiện tiến độ không xác định. Lịch sử tối đa 100 mục, operation theo dõi tối đa 16 và cập nhật tiến độ được giới hạn khoảng 500 ms/lần. File lớn đi trực tiếp qua engine xuống đĩa; không tải toàn bộ file vào bộ nhớ JavaScript của app.

Lịch sử này chưa phải cơ sở dữ liệu tải xuống lưu qua lần khởi động. Sau khi thoát app, tệp vẫn ở trên đĩa; dùng nút mở thư mục để tìm lại. App cũng không có cách khôi phục toàn bộ lịch sử download của bản cũ chỉ từ mã nguồn.

## Tối ưu RAM và chat dài

Ứng dụng vốn đã dùng Rust + Tauri + WebView2. Bản này tiếp tục dùng các thành phần đó, thay đổi cách lên lịch, hiển thị và sử dụng tài nguyên. Không thêm một browser engine Electron vào bản cài; Electron trong dependency phát triển kế thừa không phải engine của mục ChatGPT nhúng.

`MemoryUsageLevel::Low` là gợi ý best effort cho WebView2 giảm cache/bộ nhớ của hồ sơ bị ẩn, không phải giới hạn RAM cứng. Khi quay lại, app trả về Normal. Script và kết nối của trang vẫn chạy. Không dùng `TrySuspend`, không thu gom renderer theo LRU và không tự đóng phiên đang phát sinh nội dung để đạt chỉ số RAM.

LightSession trong repo là **helper do DNMINH viết và nhúng**, không phải mã nguồn của extension LightSession bên thứ ba. Bản 2 dùng CSS `content-visibility` cho các lượt cũ phù hợp, giữ nguyên nội dung/DOM và khôi phục CSS khi tắt. Editor, media, canvas, live widget, phần đang focus và 12 lượt mới nhất được bảo vệ. Trong ảnh người dùng gửi, công tắc LightSession đang tắt; bản cập nhật giữ lựa chọn đó. **Cần bật LightSession cho hồ sơ muốn tối ưu chat dài.**

Helper không quét mọi lượt mỗi khi streaming. Nó duy trì tập lượt đủ điều kiện và hàng đợi lượt vừa đổi; tối đa 16 lượt trong một frame và nhường sau khoảng 4 ms. Một lần layout riêng lẻ vẫn có thể vượt ngân sách này. Không đo layout khi trang bị ẩn, không thay fetch/WebSocket, không cắt tin nhắn khỏi React hoặc sao chép nội dung lên dịch vụ khác.

### Số đo đã chạy

Cùng fixture 1.200 lượt, cùng Chromium 158, mọi yêu cầu trang được chặn/đáp bằng dữ liệu thử cục bộ:

| Thao tác đo | Trước | Sau |
| --- | ---: | ---: |
| Quét toàn bộ lịch sử qua 12 đợt thay thuộc tính của lượt streaming | 12 | 0 |
| Kiểm tra widget cũ qua 12 đợt đó | 14.256 | 0 |
| Quét lịch sử khi bật/tắt widget của một lượt cũ | 2 | 0 |
| Kiểm tra widget trong tình huống đó | 2.376 | 1 |
| Kiểm tra widget khi thêm 12 lượt | 1.212 | 12 |
| Đo kích thước khi thêm 12 lượt | 12 | 12 |

Bộ kiểm tra mới chạy với helper cũ thất bại đúng lỗi quét lại lịch sử. Helper mới đạt các kiểm tra giữ bản nháp, caret, cuộn, chỉnh sửa tin cũ, SPA, ẩn/hiện, khôi phục trang và cleanup. Bằng chứng nằm ở [lightsession-v2-fixture.json](evidence/lightsession-v2-fixture.json).

Trong build production, chunk từ điển nạp sớm giảm từ **925.691 byte xuống 483.375 byte**; từ điển tiếng Trung được chuyển sang nạp theo nhu cầu. Đây là dung lượng JavaScript của một chunk, không phải tổng dung lượng app hay số RAM tiết kiệm. Bộ hẹn giờ có bài thử cho lịch một giờ: không có lần đánh thức nào trước hạn, thay vì thăm dò mỗi 5 giây.

Chưa có benchmark RAM/FPS của ChatGPT thật trên cùng máy Windows. Nhiều hồ sơ web đồng thời vẫn cần RAM; giữ công việc chạy nền luôn có chi phí. Dùng [quy trình nghiệm thu Windows](WINDOWS_ACCEPTANCE.md) và `scripts/measure-workspace.ps1` để đo cùng hội thoại, cùng số hồ sơ và cùng thời điểm.

## Kiểm chứng và cài bản preview

Lượt kiểm tra tổng frontend đạt **2.576/2.576** test, không có test bỏ qua. Policy bảo vệ Codex đạt **8/8**, browser core đạt **38/38**; fixture giao diện browser không ghi nhận lỗi runtime. Xem [bản ghi kiểm chứng](evidence/optimization-1.1.1-validation.json) để phân biệt kiểm tra nguồn, fixture và những phần vẫn cần chạy trên Windows thật.

Các lệnh được bổ sung hoặc dùng trong kiểm tra:

```sh
npm ci
npm run typecheck
npm test
npm run build
node scripts/test-codex-switch-safety.cjs
node scripts/test-ai-browser-ui.cjs
node scripts/test-lightsession-browser.cjs
cargo test --locked --manifest-path tests/ai-browser-core/Cargo.toml
cargo check --locked --manifest-path tests/ai-browser-downloads-native/Cargo.toml --target x86_64-pc-windows-msvc
```

Crate kiểm tra download sử dụng toàn bộ browser host/commands/dispatcher, download manager và profile storage từ mã production với Tauri, WRY và WebView2 thật. Đây là kiểm tra kiểu/API cho Windows, chưa thay thế chạy Save As, Explorer và download thật trên Windows. Fixture Chromium kiểm tra giao diện bằng dữ liệu giả, không đăng nhập tài khoản.

Quy trình `.github/workflows/dnminh-windows.yml` còn biên dịch toàn app, tạo NSIS/MSI và chạy kiểm tra cài đặt. Chỉ lấy artifact **DNMINH-AI-Workspace-Windows-x64-unsigned** từ lượt chạy xanh của đúng commit; đối chiếu `BUILD-INFO.json` và `SHA256SUMS.txt`. Phiên bản preview chưa ký số. Đóng công việc đang chạy trước khi cài cập nhật vì quá trình thay bộ cài không phải thao tác đổi hồ sơ đang mở.

## Nguồn kỹ thuật chính thức

- [Microsoft — WebView2 Profile, thư mục tải và Save As](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile).
- [Microsoft — DownloadStartingEventArgs](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2downloadstartingeventargs).
- [Microsoft — DownloadOperation](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2downloadoperation).
- [Microsoft — MemoryUsageTargetLevel](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19).
- [Microsoft — WebView2 performance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance).
- [Google — content-visibility](https://web.dev/articles/content-visibility).
- [OpenAI — Codex app-server, thread state và authentication](https://learn.chatgpt.com/docs/app-server).
- [OpenAI — Codex CLI commands](https://learn.chatgpt.com/docs/developer-commands?surface=cli).

Các tài liệu trên hỗ trợ lựa chọn công nghệ. Những số đo trong báo cáo là kết quả của fixture của dự án, không được suy ra từ benchmark của nhà cung cấp.
