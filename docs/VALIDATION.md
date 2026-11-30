# Kiểm chứng DNMINH AI Workspace 1.1.0 preview

Ngày thực hiện: 30/11/2026. Baseline repo độc lập: `c17dc1804b8690ef780f0287a21ee0a343db52ca`. Mã mới phát triển trên `feat/embedded-chatgpt`; repo fork `dnminh-ai-desktop` không được sửa. Kết quả bản 1.0.0 được lưu tại [VALIDATION_1.0.0.md](VALIDATION_1.0.0.md) và không được dùng để xác nhận tính năng nhúng mới.

## Trạng thái trước lượt CI Windows

| Phạm vi thực chạy trong môi trường Linux | Kết quả |
| --- | --- |
| TypeScript | Đạt với UI và contract native mới |
| Build frontend production | Đạt; AI Browser được tải qua chunk riêng |
| Toàn bộ test TypeScript trong vòng kiểm tra đầu | 2.557 đạt, 0 lỗi, 0 bỏ qua; guard bổ sung tiếp tục chạy riêng và toàn bộ suite sẽ chạy lại ở CI |
| Chromium UI với React/CSS thật, biên native giả lập | 20 nhóm đạt, gồm tạo/sửa/ghim/archive, fallback, warm switch intent, LightSession, overlay, release/retry, chuyển nhanh, unmount, xác nhận origin, sidebar và Ctrl+K; thử CPU throttle 4×; không lỗi runtime |
| LightSession Node safety | 13 đạt |
| LightSession Chromium offline DOM | 12 nhóm đạt; không request ngoài fixture hoặc lỗi runtime; draft/caret/scroll/editor/streaming/toggle được giữ |
| Rust production registry/policy harness | 28 đạt, không lỗi |
| WRY vendor Windows-target compile | Đạt; chỉ một thay đổi runtime so với archive upstream có checksum xác minh |
| Native WRY security/controller fixture Windows-target compile | Đạt; **chưa phải chạy binary Windows** |
| Manager/commands production trong harness Tauri tối giản, Windows target | Đạt; dùng mã production và đúng dependency khóa, không thay bằng mock COM |
| Full application cross-check Windows từ Linux | Bị chặn ở C toolchain: thiếu MSVC `lib.exe`; chưa đi tới full app Rust gate. CI Windows là gate chính thức |

Các trạng thái này là bằng chứng phát triển trước CI, không phải bằng chứng tài khoản ChatGPT thật. Thông tin CI/bộ cài sẽ được cập nhật sau khi có run hoàn tất và artifact thực tế.

## Lượt Windows đầu tiên của bản nhúng

[Run 46422569157](https://github.com/minhdn-del/dnminh-ai-workspace/actions/runs/46422569157), source `94628848c1de796bd310c0ca696666c3aba32b3b`: TypeScript, build frontend, **2.557/2.557 test frontend**, **20 nhóm UI**, **12 nhóm LightSession** đều đạt trên Windows (Edge 158.0.4370.33). Không có test frontend bị bỏ qua hoặc lỗi runtime UI.

Native fixture đã biên dịch và chạy nhưng thất bại ở giả định `window.ipc.postMessage` phải ném exception khi transport bị tắt. Các kiểm tra native settings trước đó đã xác nhận WebMessage và host objects tắt; chưa thể suy ra kết quả nhận message chỉ từ hành vi exception. Đã thay phép kiểm bằng receiver native chỉ có trong test, thêm đối chứng bật transport để chứng minh receiver hoạt động, sau đó tắt lại và yêu cầu **không có message nào được giao**. Các gate Rust tiếp theo và bộ cài của run này không được công bố là đạt. Lượt chạy mới phải xác nhận kết quả thực tế.

## Sửa điều kiện hiển thị của bài thử quyền native

[Run 46424607594](https://github.com/minhdn-del/dnminh-ai-workspace/actions/runs/46424607594), source `52785ca2a1c5412f2a5b9466a19275c5f39b2542`: phép đo nhận message với đối chứng đã đi qua; fixture tiếp tục tới geolocation và timeout do controller thử nghiệm đang ẩn. Đây không phải bằng chứng quyền được cấp. Theo [W3C Geolocation, Request a position](https://www.w3.org/TR/geolocation/#request-a-position), tài liệu ẩn chờ hiển thị trước bước xin quyền. Đã sửa fixture để show/focus và chờ `document.visibilityState` là `visible`, giữ nguyên assertion phải nhận `PERMISSION_DENIED`, rồi ẩn controller trở lại. Mã bảo vệ production không đổi. Full native suite và các gate tiếp theo vẫn cần lượt CI mới xác nhận.

## Phân biệt các loại bằng chứng

1. **Unit/policy tests:** chạy code validation, registry, migration, lưu trữ, boundary và logic thuần; không tự chứng minh phiên đăng nhập web.
2. **Chromium UI fixture:** React/CSS thật; IPC native giả lập. Nó kiểm tra thao tác người dùng, request, race và bố cục, không chứng minh WebView2 đã chat được.
3. **Native WebView2 fixture trên Windows:** dùng engine/controller thật, production security helper, dữ liệu loopback dùng một lần và hai process seed/restore. Kiểm tra hai UDF độc lập, cookie/localStorage giả lập, draft/document không đổi qua show/hide, resize, release/reopen, parent shell resize sau release, messaging/host objects bị tắt và quyền origin lạ bị từ chối. Không phải test toàn bộ Tauri session manager hoặc tài khoản thật.
4. **ChatGPT thực tế:** chưa thực hiện với tài khoản người dùng trong môi trường này. Không đánh dấu nghiệm thu dựa trên ba nhóm trên.

## Checklist còn cần Windows tương tác/tài khoản thật

| Yêu cầu | Trạng thái |
| --- | --- |
| Mã tải website ChatGPT trong native child thay vì launcher ngoài mặc định | Đã triển khai; cần quan sát trên bản cài và tài khoản thật |
| Hai tài khoản thực độc lập và giữ session sau restart | Chưa nghiệm thu tài khoản thật |
| Email/Google/Microsoft/SSO, CAPTCHA/2FA/passkey | Chưa nghiệm thu; Google có ràng buộc embedded OAuth; fallback Chrome/Edge được giữ |
| Draft/scroll và streaming của ChatGPT khi chuyển | Fixture đạt phần host; ChatGPT thật chưa nghiệm thu |
| Model, lịch sử, Project, GPT | Chưa nghiệm thu theo quyền tài khoản |
| Upload/download/clipboard/voice/microphone | Native handlers được triển khai; chưa nghiệm thu dịch vụ thật |
| Modal/resize/chuyển module | UI fixture và native fixture tách biệt; đa màn hình/DPI thực chưa nghiệm thu |
| RAM/CPU, cold/warm tương tác p50/p95 so với Chrome/Edge | Chưa đo bằng release và ChatGPT thật; không công bố con số tiết kiệm |
| Codex/Claude/GitHub/provider/model | Giữ source/luồng cũ và chạy regression; đăng nhập dịch vụ thật cần người dùng kiểm chứng |
| LightSession nguyên bản | Chưa cài; bản này có chế độ render an toàn DNMINH, bật/tắt theo hồ sơ |

Theo [WINDOWS_ACCEPTANCE.md](WINDOWS_ACCEPTANCE.md) để ghi kết quả thực tế. `scripts/measure-workspace.ps1` thu counters process tổng; nó không đo tốc độ token hoặc thời gian tương tác của trang. Các số native dispatch trong fixture phải giữ nhãn phạm vi, không được đổi thành tốc độ warm switch ChatGPT.

## Ảnh kiểm tra giao diện

Ảnh dưới là UI React/CSS thật với **biên lệnh native giả lập** và dữ liệu thử; không phải ảnh ChatGPT đã đăng nhập. Vùng giữa được đánh nhãn rõ trong fixture.

![Giao diện sáng DNMINH, fixture IPC native](images/embedded-chatgpt-ui-fixture.png)
