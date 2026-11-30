# ChatGPT trong DNMINH AI Workspace 1.1.0

Ngày đối chiếu: 30/11/2026. Trạng thái: **preview Windows, chờ nghiệm thu tài khoản thật**. [Thiết kế 1.0.0](AI_BROWSER_DESIGN_1.0.0.md) được giữ làm lịch sử, không mô tả hành vi mặc định của bản mới.

## 1. Quyết định kiến trúc

Giữ Tauri/Rust/React và các module AI hiện có. Phần ChatGPT dùng **WRY native child WebView2 trong cửa sổ chính**, tải `https://chatgpt.com/` trực tiếp. Đây không phải iframe, một cửa sổ Chrome được reparent, hay giao diện chat API do DNMINH tự dựng.

Các phiên bản thực tế trong lockfile: Tauri `2.10.3`, WRY `0.54.4`, webview2-com `0.38.2`. WRY được vendor với một bản vá nhỏ có [provenance và diff rõ ràng](../vendor/wry/DNMINH-PATCH.md). Không nâng toàn bộ framework chỉ để có API profile mới.

| Phương án | Tách phiên và render | Tác động lên app hiện có | Quyết định / giới hạn |
| --- | --- | --- | --- |
| Tauri/Rust + WRY/WebView2 | UDF riêng theo UUID; controller native, website thật | Dùng lại shell, provider và Rust hiện có; không đóng gói một Chromium riêng cho tính năng này | Đã triển khai. Mỗi UDF có thể có nhóm browser process riêng; RAM thực cần đo |
| Electron + WebContentsView | Persistent `session` partition; Chromium do app phân phối | Cần thêm runtime hoặc chuyển host, thiết kế lại ranh giới IPC và đóng gói/cập nhật | Giữ làm phương án dự phòng; chưa triển khai PoC tài khoản thật. Không tự giải quyết được Google OAuth bị chặn |
| Chrome/Edge bên ngoài | Browser đã cài, UDF riêng như 1.0.0 | Giữ launcher và dữ liệu hiện có | Lựa chọn tương thích rõ ràng; không phải hoàn thành yêu cầu chat trong cửa sổ app |

Lựa chọn dựa trên source phiên bản khóa, khả năng compile Windows, native fixture, PoC đã hiển thị trang ChatGPT công khai thật trong WebView2 và việc giữ nguyên chức năng kế thừa. PoC public chưa đăng nhập hoặc gửi chat; [bằng chứng ảnh và report](VALIDATION.md#trang-chatgpt-công-khai-trong-native-webview2-thật) được ghi riêng. Chưa có phép đo để kết luận Rust/WebView2 dùng ít RAM nhất hoặc nhanh hơn Electron/Chrome. [Microsoft mô tả overhead theo nhóm process/UDF](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model), [cách giảm tạo WebView thừa](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance); [Electron mô tả persistent partition](https://www.electronjs.org/docs/latest/api/session) và [WebContentsView](https://www.electronjs.org/docs/latest/api/web-contents-view).

## 2. Ownership, dữ liệu và lifecycle

`ProfileStore` là registry duy nhất. Dữ liệu mới dùng `app_local_data_dir()/ai-browser/profiles/<UUID>/webview2/`; `chrome/` và `edge/` cũ giữ nguyên. UUID canonical được kiểm tra; tên/email không được dùng làm đường dẫn. Thêm `light_session_enabled` với mặc định `false` để registry 1.0.0 đọc được mà không đổi identity hoặc xóa session. Ghi metadata giữ atomic-write và khóa liên process.

Một session giữ cả `wry::WebView` và `WebContext`. Đối tượng COM/WRY nằm trên GUI thread; worker chỉ xử lý metadata. Renderer được drop trước context. Session map dùng UUID nhưng mỗi lần tạo renderer có generation riêng để bỏ callback của renderer đã đóng. Event có thứ tự và NavigationId; kết quả tải cũ không được ghi đè trang mới.

- Khi chưa chọn hồ sơ, không tạo browser cho toàn bộ danh sách.
- Cold activate đọc registry, tạo UDF, tạo child ẩn chưa có remote URL, cấu hình bảo mật/events rồi mới tải URL.
- Chuyển sang hồ sơ khác ẩn nội dung cũ trước khi khởi tạo nội dung mới, tránh nhãn B nhưng trang A còn nhận nhập liệu.
- Warm activate không gọi navigate/reload nếu người dùng không yêu cầu URL mới. Chỉ đặt bounds, show và focus renderer hiện có. Từ commit `089e30a`, đường warm được thử trước mutex khởi tạo để không phải xếp hàng sau một thao tác cold không liên quan.
- Request ID tăng dần, mutex cho thao tác tạo và kiểm tra hủy sau các bước có thể bơm event loop. Hide của overlay không lấy mutex khởi tạo. Thao tác tạo WRY được đăng qua một message-only window trên cùng GUI thread, sau khi callback Tao đã trả về; vòng bơm Win32 của WRY nhờ đó có thể xử lý show/hide và yêu cầu hủy của shell. Không chuyển đối tượng COM sang worker. Khởi tạo bị hủy nếu shell đã đóng; callback xác thực luôn hoàn tất deferral cả khi lỗi. Độ trễ tương tác thực vẫn phải đo trên Windows.
- Release đăng ký trạng thái đang đóng trước khi chờ mutex. Bộ đếm theo hồ sơ và guard sống tới callback GUI thực sự ngăn một warm activation dùng renderer sắp bị đóng, kể cả request chờ đã timeout; các hồ sơ khác không bị khóa vì trạng thái này.
- Resize gắn với hồ sơ và revision để bounds từ layout cũ không tác động nhầm phiên vừa được chọn. Khi activation hoàn tất, hook đối chiếu lại kích thước viewport để áp dụng thay đổi sidebar/window xảy ra trong lúc khởi tạo.
- Thử lại một warm activation thất bại sẽ hiện lại renderer đang giữ, không reload làm mất bản nháp.
- Khi chuyển module hoặc mở dialog/menu (kể cả hộp thoại thoát app), child bị ẩn; session vẫn sống. Shell tính bounds từ viewport, OS scale factor và devicePixelRatio để tính cả zoom của shell.
- Không tự suspend hay evict theo suy đoán DOM. Giới hạn 12 session mở là một chốt tài nguyên có lỗi rõ ràng; người dùng chủ động giải phóng sau cảnh báo mất trạng thái trang.
- Archive chỉ thay metadata. Release hủy controller/popup nhưng giữ UDF. Đổi tên hoặc màu không đổi UDF.
- Minimize/tray giữ cửa sổ chứa native children khi có phiên đang mở, thay vì hủy main shell và làm mất draft.

Bài thử dispatcher dùng đúng Tao đã khóa và `webview2_com::wait_with_pump`: đối chứng phải tái hiện việc Tao giữ sự kiện khi callback cũ còn chạy, rồi cùng sự kiện phải đến được khi dùng dispatcher mới. Bài thử này không đo tốc độ ChatGPT. Cách điều phối tuân theo [mô hình thread và tránh reentrancy của WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/threading-model) và [message-only window của Win32](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#message-only-windows).

Thông tin UI gồm trạng thái tải/error, visibility, zoom, thời gian vận hành và origin đã làm sạch. Không có nội dung chat, email đăng nhập, tên hội thoại, token hoặc query OAuth. `ready` nghĩa là engine báo tải thành công; nó không có nghĩa đã đăng nhập ChatGPT.

## 3. Ranh giới bảo mật

Remote child là raw WRY, không được đăng ký làm Tauri Webview. Nó không có Tauri initialization/command handler, plugin filesystem/shell hay credential API. Capabilities của app chọn **webview label của shell tin cậy**, thay vì cấp cho mọi webview con của `main`.

Helper native tắt `IsWebMessageEnabled` và `AreHostObjectsAllowed` trước navigation. WRY 0.54.4 vẫn chèn một hàm `window.ipc.postMessage` ở JavaScript ngay cả khi không gắn handler; hàm đó **không phải cầu native hoạt động**: message bị engine tắt và không có Tauri command receiver. Native fixture kiểm tra trực tiếp message không tới receiver, có đối chứng bật transport trong fixture để xác minh phép đo; đồng thời không có `__TAURI__`/`__TAURI_INTERNALS__`. Không dựa vào việc JavaScript có ném exception, vì runtime thực tế đã cho thấy hành vi đó khác giả định ban đầu. Receiver đối chứng chỉ tồn tại trong binary test, không nằm trong app.

Mọi command điều khiển host kiểm tra main shell có origin nội bộ hợp lệ. URL từ remote không được trở thành command. Chính sách navigation dùng scheme/hostname đã parse, từ chối userinfo, port tùy ý, backslash, URL có ký tự điều khiển, địa chỉ local và scheme thực thi. ChatGPT và các origin xác thực đã liệt kê được phép đi trong host; origin khác phải qua xác nhận ở shell trước khi mở browser hệ thống. Toàn bộ URL chỉ tồn tại tạm trong native memory với hạn dùng; UI chỉ nhận origin và request ID.

Popup xác thực dùng cùng WebView2 environment của hồ sơ nguồn, giới hạn số popup và kiểm tra thao tác người dùng. Deferred popup phải còn đúng generation khi tạo xong; release đóng cả popup. `window.close()` cũng dọn top-level popup thay vì để một cửa sổ trống. Không tạo một kho session mới để xử lý popup.

Microphone/camera/đọc clipboard chỉ đi qua cơ chế hỏi quyền của engine tại ChatGPT; không blanket-grant. Origin khác và quyền không cần thiết bị từ chối. Không gọi `.with_clipboard(true)` vì WRY 0.54.4 tự cấp quyền đọc clipboard khi bật lựa chọn đó. File picker/copy/paste thông thường tiếp tục do engine xử lý. Download dùng native event và UI chuẩn, kiểm tra nguồn cho phép, không tự mở executable tải về.

### Hai lỗi engine đã xử lý

1. WRY 0.54.4 mặc định thêm cờ tắt `msSmartScreenProtection`. Host mới đặt `with_additional_browser_args("")` để **không kế thừa các cờ đó**. Không đổi user-agent, không tắt sandbox/TLS, không bật remote debugging cho phiên thật.
2. Destructor của WRY 0.54.4 gỡ parent-window subclass kể cả khi đối tượng là child, dù child không sở hữu subclass đó. Trong cửa sổ Tauri có thể làm hỏng resize/focus của shell sau release. Bản vá vendor chỉ detach khi `!self.is_child`; native smoke kiểm tra resize parent sau khi hủy child.

Giữ NOTICE/LICENSE, font licenses và license WRY trong source/bundle. Không trích xuất hoặc đồng bộ cookie, không đưa hồ sơ/secret vào GitHub, không thu nội dung chat vào diagnostics, không tự xoay tài khoản để né quota.

## 4. LightSession và thiết kế giao diện

Nút **LightSession · an toàn** là bộ tối ưu render cục bộ DNMINH, chưa phải extension upstream. Nó dùng CSS `content-visibility: auto` trên lượt cũ, giữ DOM và context, mặc định tắt, lưu lựa chọn theo hồ sơ và tắt không reload. Không intercept fetch/XHR, không dùng API nội bộ ChatGPT. Phân biệt nguồn upstream, phương án hiện tại và giới hạn RAM được ghi đầy đủ ở [LIGHTSESSION.md](LIGHTSESSION.md).

Bảng màu lấy trực tiếp ngày 30/11/2026 từ CSS live `https://hosonhapkhau.web.app/assets/index-C1xgjmKq.css`:

| Token | Giá trị |
| --- | --- |
| Brand / hover | `#1f5a43` / `#194b38` |
| Brand soft | `#e6eee8` |
| Page / surface / panel | `#f7f4ee` / `#ffffff` / `#f3efe7` |
| Ink / body / muted | `#1f1e1b` / `#48443d` / `#6b655b` |
| Border / subtle border | `#e4ded2` / `#eee9df` |
| Focus | `#2d5fae` |
| Typography | Inter / Fraunces, font cục bộ |

Sidebar gọn và có thể thu nhỏ. Toolbar/chat chiếm vùng chính, không thêm một dashboard marketing vào khu vực trò chuyện. Giao diện thật của ChatGPT do website điều khiển. Cấu hình mới mặc định sáng/tiếng Việt; không sửa cấu hình đã lưu của người dùng chỉ để đổi theme. Ctrl+K được dành cho palette của Workspace và chuyển từ accelerator native về shell; các phím nhập liệu còn lại do website xử lý.

## 5. Cấu trúc source

| Phần | Nguồn |
| --- | --- |
| Registry / migration / profile paths | `models/ai_browser.rs`, `modules/ai_browser_profiles.rs` |
| IPC nội bộ có kiểm tra shell | `commands/ai_browser_embedded.rs` |
| Lifecycle / controller / popup / scheduling | `modules/ai_browser_embedded.rs`, `ai_browser_embedded_windows.rs`, `ai_browser_embedded_scheduling.rs`, `ai_browser_native_dispatch_windows.rs` |
| Chính sách URL/bounds và native security | `ai_browser_embedded_policy.rs`, `ai_browser_embedded_security_windows.rs` |
| Trang, vị trí native, hợp đồng typed | `src/pages/AiBrowserPage.*`, `src/hooks/useEmbeddedBrowser.ts`, `src/services/embeddedBrowserService.ts`, `src/types/embeddedBrowser.ts` |
| Adapter render tùy chọn | `src-tauri/resources/lightsession-safe.js` |
| Fixture thực Windows / dispatcher | `tests/ai-browser-native/`, `scripts/test-embedded-native.cjs` |
| Ứng dụng đã cài thực tế | `scripts/test-windows-install-smoke.ps1`, `scripts/windows-install-smoke-uia.ps1`, `.github/workflows/windows-install-smoke.yml` |
| Regression / UI fixture | `tests/ai-browser-core/`, `tests/ai-browser-ui/`, `scripts/test-ai-browser-ui.cjs` |
| WRY fix có giới hạn | `vendor/wry/DNMINH-PATCH.md` |

## 6. Phạm vi chứng minh và phần cần nghiệm thu

Native fixture dùng WebView2 thật với hai UDF và một trang loopback dùng một lần; có kiểm tra localStorage/cookie thử, hai process seed/restore, draft khi show/hide, resize, release và bridge bị tắt. Nó **không phải tài khoản ChatGPT, không phải kiểm thử toàn bộ session manager**, và không chứng minh OAuth/voice/Project được dịch vụ chấp nhận. Chromium fixture dùng UI React/CSS thật với command boundary giả lập; không thay thế native Windows.

Google quy định không chuyển OAuth vào embedded user-agent do developer kiểm soát ([chính sách hiện hành](https://developers.google.com/identity/protocols/oauth2/policies#secure-browsers)). App không tìm cách né chính sách; fallback tiếp tục dùng Chrome/Edge. Fallback không chuyển phiên ngược lại WebView2. SSO ngoài allowlist cần đánh giá theo đúng provider, không mở wildcard chỉ để đăng nhập.

Toàn bộ kết quả, commit, CI và artifact phải ghi trong [VALIDATION.md](VALIDATION.md). Các hạng mục thật còn thiếu, cách kiểm thử và đo cold/warm/RAM/CPU ở 1/3/5/10 phiên nằm trong [WINDOWS_ACCEPTANCE.md](WINDOWS_ACCEPTANCE.md). Chưa công bố mức RAM tối thiểu hay tốc độ ngang Chrome trước khi hoàn thành phép đo trên cùng máy.
