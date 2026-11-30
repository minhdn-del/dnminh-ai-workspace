# Kiểm chứng DNMINH AI Workspace 1.1.0 preview

Ngày thực hiện: 30/11/2026. Baseline repo độc lập: `c17dc1804b8690ef780f0287a21ee0a343db52ca`. Mã mới phát triển trên `feat/embedded-chatgpt`; repo fork `dnminh-ai-desktop` không được sửa. Kết quả bản 1.0.0 được lưu tại [VALIDATION_1.0.0.md](VALIDATION_1.0.0.md) và không được dùng để xác nhận tính năng nhúng mới.

## Tiếp quản và sửa độ ổn định ngày 30/11/2026

Đã phục hồi commit `089e30a8b49e20830150ba01d9bc31c7b358f107` từ nhánh `dnminh/warm-switch` cùng tài liệu/bằng chứng chưa commit của phiên trước. Các thay đổi tiếp theo gồm dispatcher native tránh giữ callback Tao trong lúc WRY khởi tạo, retry warm không reload, đối chiếu lại viewport sau activation và xử lý hộp thoại thoát ứng dụng.

- Bộ test TypeScript toàn dự án sau hai sửa đổi hook: **2.557 đạt, 0 lỗi, 0 bỏ qua**; khoảng 90,6 giây trong môi trường phát triển. Hộp thoại thoát được kiểm tra thêm riêng, toàn bộ suite tiếp tục là gate Windows CI.
- Ba bài hồi quy Chromium mới đã tái hiện lỗi trên mã cũ: retry giữ trang ẩn, kích thước native bị ghi đè bằng bounds cũ và hộp thoại thoát bị native view che. Sau bản sửa, **23 nhóm Chromium UI đạt, 0 lỗi runtime**; **31 test TypeScript liên quan đạt**. Typecheck riêng dependency của hook/page đạt; typecheck toàn dự án ở máy phát triển bị hệ điều hành dừng do tài nguyên, nên gate Windows CI vẫn là kết quả biên dịch toàn dự án chính thức.
- Rust registry/policy/scheduling harness ở mốc `089e30a`: **32 đạt**. Windows CI phải xác nhận lại dispatcher/controller với binary native.
- Native fixture và harness dùng trực tiếp production manager/commands ở bản sửa cuối đều qua **Windows-target cargo check** với dependency đã khóa; đây là kiểm tra biên dịch, chưa phải chạy trên Windows. Lockfile chỉ thêm nhóm Windows API 0.58 cần cho harness, không nâng hoặc bỏ dependency hiện có.
- Workflow mới thêm bước **cài đúng artifact vừa build**, kiểm tra hai hồ sơ thử, chuyển warm, modal, release/reopen, Quit và gỡ cài đặt. SHA nguồn trong `BUILD-INFO.json` cùng SHA-256 của hai installer phải khớp trước khi cài. Việc thêm workflow không tự chứng minh bài thử đã đạt; kết quả run thực tế được ghi sau CI.

### Bằng chứng ứng dụng đã cài của bản trước

[Run 46434341462](https://github.com/minhdn-del/dnminh-ai-workspace/actions/runs/46434341462) kiểm tra **bộ cài commit `16f547f44ec2a0a654ba4281383e4e0ddca13e49`**, do [run 46426119247](https://github.com/minhdn-del/dnminh-ai-workspace/actions/runs/46426119247) tạo. NSIS cài, khởi chạy cửa sổ thật và gỡ cài thành công; metadata MSI được xác minh nhưng không cài MSI. Ảnh đã được xem lại: trang ChatGPT công khai xuất hiện trong DNMINH shell sáng. Bộ kiểm tra cũ chỉ tạo một hồ sơ, không chuyển warm; cleanup buộc dừng process nên không chứng minh Quit bình thường. Kiểm tra metadata ô nhập không xác định được composer. Không dùng bằng chứng này để xác nhận bản sửa mới hoặc đăng nhập/gửi chat.

### CI phát hiện thêm race khi đóng nhanh Ctrl+K

[Run 46437242710](https://github.com/minhdn-del/dnminh-ai-workspace/actions/runs/46437242710), commit `38856dd53449f886638aa2917c10c47c38719dac`: TypeScript toàn dự án, **2.557 test** và build frontend production đã đạt. Chromium UI thất bại ở việc hiện lại ChatGPT sau khi đóng bảng tìm kiếm. Native accelerator đã ẩn view trước khi gửi sự kiện, nhưng hook chỉ cập nhật ý định hiển thị khi frame tiếp theo nhìn thấy dialog; mở/đóng dialog trước frame đó có thể bỏ lỡ trạng thái ẩn. Bản sửa vô hiệu trạng thái hiển thị ngay khi nhận sự kiện Ctrl+K, cùng bài hồi quy mở/đóng trong một tác vụ. Run lỗi chưa chạy các gate native/Rust tiếp theo và không công bố bộ cài đạt kiểm chứng. Sau bản sửa Ctrl+K, **24 nhóm Chromium UI và 31 test TypeScript liên quan đạt** ở máy phát triển; bài mở/đóng cùng tác vụ đã thất bại đúng dự kiến khi trả về hook cũ. Script UI giờ lưu báo cáo/ảnh lỗi trước cleanup để CI thất bại vẫn có bằng chứng chẩn đoán.

## Lịch sử vòng triển khai đầu, trước run 46422569157

Bảng dưới là bằng chứng lịch sử của vòng triển khai đầu, trước các bản sửa tiếp quản. Không dùng những con số này thay cho kết quả của commit hiện tại.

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

## Trang ChatGPT công khai trong native WebView2 thật

[Run 46426266338](https://github.com/minhdn-del/dnminh-ai-workspace/actions/runs/46426266338) **đạt**, trên nhánh thử riêng `test/chatgpt-live-native`, commit [`f2df39e95ae963908e242f893080a9d6de486f69`](https://github.com/minhdn-del/dnminh-ai-workspace/commit/f2df39e95ae963908e242f893080a9d6de486f69). Probe dùng security helper, navigation policy và WRY vendor của source base `52785ca`; các thành phần production đó giống hệt bản ứng dụng `16f547f`. Nhánh quan sát không thay mã của bộ cài.

- WebView2 `157.0.4341.60` tải `https://chatgpt.com`: navigation thành công, HTTP `200`, WebErrorStatus `0`, không ghi nhận process failure.
- Ảnh native CapturePreview đã được xem trực tiếp: **trang chủ ChatGPT chưa đăng nhập hiển thị đầy đủ**, có sidebar, composer và nút đăng nhập/đăng ký; không thấy challenge, lỗi hoặc màn hình trắng trong lần quan sát này.
- UDF trống mới đã được kiểm tra và xóa sau probe. Web messaging, host objects và DevTools tắt trước/sau điều hướng. Không thay UA, không tắt bảo vệ browser, không thực thi JavaScript trên trang, không đọc DOM/cookie/token/response body.
- Khoảng quan sát `13.029 giây` gồm **12 giây chờ sau navigation**; không phải benchmark thời gian tải trang hoặc tốc độ chat.
- **Chưa đăng nhập hoặc gửi/nhận chat.** Probe là raw native parent/child, chưa phải nghiệm thu toàn bộ ứng dụng đã cài. Các cờ auth, chat, persistence và performance trong JSON giữ `false`.

[Report nguyên bản](evidence/chatgpt-public-native-46426266338.json) được giữ không sửa; trường `visualClassification: pending_human_review` là trạng thái tự động trước khi xem ảnh. Kết luận từ lần xem ảnh là `anonymous_public_home_rendered` và được ghi tại đây. [Artifact gốc](https://github.com/minhdn-del/dnminh-ai-workspace/actions/runs/46426266338/artifacts/15381282270) có SHA-256 ZIP `3130c5a336e475c4ec168c2f0ba87c7a4f90fb5936864b3948a14b5e067fa49e`, hết hạn 30/12/2026; report và ảnh bên dưới được lưu cùng source để giữ bằng chứng.

Ảnh này là **vùng website công khai của native child**, không phải ảnh toàn bộ DNMINH shell:

![Trang chủ ChatGPT công khai, chụp trực tiếp native WebView2, chưa đăng nhập](images/chatgpt-native-public-observation.png)

## Phân biệt các loại bằng chứng

1. **Unit/policy tests:** chạy code validation, registry, migration, lưu trữ, boundary và logic thuần; không tự chứng minh phiên đăng nhập web.
2. **Chromium UI fixture:** React/CSS thật; IPC native giả lập. Nó kiểm tra thao tác người dùng, request, race và bố cục, không chứng minh WebView2 đã chat được.
3. **Native WebView2 fixture trên Windows:** dùng engine/controller thật, production security helper, dữ liệu loopback dùng một lần và hai process seed/restore. Kiểm tra hai UDF độc lập, cookie/localStorage giả lập, draft/document không đổi qua show/hide, resize, release/reopen, parent shell resize sau release, messaging/host objects bị tắt và quyền origin lạ bị từ chối. Không phải test toàn bộ Tauri session manager hoặc tài khoản thật.
4. **Website ChatGPT công khai:** đã quan sát trang chủ chưa đăng nhập trong raw native WebView2; lần kiểm tra riêng commit `16f547f` cũng có ảnh trang này trong toàn bộ app đã cài. Không gửi/nhận chat hoặc đăng nhập.
5. **Ứng dụng đã cài:** báo cáo phải ghi đúng installer/source SHA, kết quả cài/khởi chạy, chuyển native controller, modal, release/reopen, thoát và gỡ cài. Bằng chứng của một bộ cài cũ không xác nhận các sửa đổi mới.
6. **ChatGPT với tài khoản thật:** chưa thực hiện với tài khoản người dùng trong môi trường này. Không đánh dấu nghiệm thu dựa trên các nhóm trên.

## Checklist còn cần Windows tương tác/tài khoản thật

| Yêu cầu | Trạng thái |
| --- | --- |
| Mã tải website ChatGPT trong native child thay vì launcher ngoài mặc định | Đã triển khai; PoC native hiển thị trang công khai thật. Bản cài và tài khoản thật cần nghiệm thu riêng |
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
