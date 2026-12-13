# DNMINH AI Workspace

Ứng dụng Windows của DNMINH để quản lý tài khoản AI và các phiên ChatGPT trong một nơi. Repository này được tạo độc lập cho sản phẩm DNMINH AI Workspace, với tên ứng dụng, định danh trình cài đặt và quy trình build riêng.

## Tối ưu 1.1.1 preview

Bản này bổ sung bảo vệ phiên Codex khi chuyển tài khoản, bảng tải xuống có đường dẫn thật, mức bộ nhớ thấp cho hồ sơ web bị ẩn và LightSession 2 cho hội thoại dài. Màn thống kê API chỉ nạp khi truy cập và các lượt đọc UI tạm dừng khi màn bị ẩn. Xem [cơ chế, bằng chứng và giới hạn của bản tối ưu](docs/OPTIMIZATION-1.1.1.md).

Chuyển Codex chờ công việc rảnh hoặc cho phép hủy; không chuyển một lượt đang chạy giữa hai tài khoản. Muốn hai tài khoản chạy đồng thời, dùng hai instance riêng. Với file đã tải bằng bản cũ, bắt đầu tìm ở Downloads của Windows; bản mới thêm nút **Tải xuống** và **Hiện trong thư mục**.

## ChatGPT ngay trong cửa sổ ứng dụng — bản 1.1.1 preview

Mục **ChatGPT** (AI Browser) mở **website ChatGPT thật trong một WebView2 native nằm ở vùng nội dung của DNMINH AI Workspace trên Windows**. Không dùng iframe, không dựng lại giao diện chat qua API và không cần API key cho phần ChatGPT web.

- Tạo nhiều hồ sơ với tên và màu nhận diện; chọn hồ sơ ở sidebar để chuyển phiên.
- Mỗi hồ sơ có thư mục WebView2 riêng theo UUID. Cookie, localStorage, IndexedDB và cache do browser engine quản lý; app không trích xuất dữ liệu đăng nhập.
- Khởi tạo khi cần. Quay lại một phiên còn mở dùng lại renderer, không tự tải lại trang. Đổi tên hoặc màu không đổi kho phiên.
- Giữ tối đa **12 phiên đang mở** để chuyển nhanh; đây không phải giới hạn số hồ sơ đã lưu. Muốn mở thêm khi đủ 12 phiên, hãy chủ động đóng trang của hồ sơ không còn dùng. Phiên ở nền vẫn có thể tiêu thụ RAM; app không tự loại bỏ phiên cũ.
- Thanh công cụ có quay lại/tiếp, trang chủ, tải lại chủ động, zoom, ghim liên kết và mở Chrome/Edge khi cần tương thích.
- Nút **Tải xuống** hiển thị tiến độ, đường dẫn lưu thực và mở thư mục. Mặc định lưu dưới Downloads của Windows trong thư mục `DNMINH AI Workspace`; Save As có thể chọn chỗ khác. Lịch sử hiển thị giới hạn trong lần mở app hiện tại.
- Nút **LightSession · an toàn** bật/tắt tối ưu kết xuất cục bộ. Đây là chế độ tương thích do DNMINH viết, **chưa phải cài extension LightSession nguyên bản**. Không can thiệp API nội bộ hoặc cắt nội dung hội thoại; xem [phạm vi chính xác](docs/LIGHTSESSION.md).
- Giải phóng một phiên là thao tác chủ động có cảnh báo về bản nháp, upload và voice. App không tự hủy phiên để đạt một con số RAM đẹp.
- Hồ sơ ở nền nhận mức bộ nhớ Low, quay lại nhận Normal; không ngủ phiên hoặc ngắt script. LightSession vẫn theo lựa chọn của từng hồ sơ; bật công tắc để dùng tối ưu chat dài.
- Giao diện quản lý dùng bảng màu sáng của [DNMINH](https://hosonhapkhau.web.app/), với Inter/Fraunces. Cấu hình mới mặc định tiếng Việt và theme sáng; lựa chọn đã lưu của người dùng vẫn được tôn trọng.

**Trạng thái phát hành: preview để nghiệm thu Windows.** Có mã chạy native và bộ kiểm thử tự động; chưa đánh dấu đăng nhập ChatGPT bằng tài khoản thật, voice, passkey/SSO hoặc tốc độ ngang Chrome là đã đạt. Xem [kết quả thực chạy](docs/VALIDATION.md) và [checklist Windows](docs/WINDOWS_ACCEPTANCE.md). Trang tải xong chỉ có nghĩa renderer sẵn sàng, không chứng minh đã đăng nhập hay còn hạn mức.

## Bắt đầu sử dụng

1. Cài bộ NSIS `.exe` hoặc MSI `.msi` từ workflow thành công của repo này. Windows cần Microsoft Edge WebView2 Runtime; trình cài Tauri xử lý runtime theo cấu hình bundle.
2. Vào **ChatGPT** trên thanh điều hướng, chọn **Thêm hồ sơ**, đặt tên dễ nhận biết. Chrome/Edge được chọn trong hồ sơ là trình duyệt dự phòng; phần nhúng dùng WebView2.
3. Chọn hồ sơ. ChatGPT mở trong app; đăng nhập trực tiếp trên website chính thức bằng phương thức được dịch vụ cho phép.
4. Tạo hồ sơ thứ hai và chọn qua lại. Chỉ những hồ sơ đã mở mới tiêu thụ tài nguyên browser. Nhận diện email/workspace trong chính ChatGPT trước khi gửi dữ liệu.
5. Có thể bật/tắt LightSession cho từng hồ sơ. Khi muốn giảm RAM, bấm biểu tượng **X trên thanh công cụ ChatGPT**, cạnh nút zoom, có tooltip **Giải phóng bộ nhớ của hồ sơ này**; đọc cảnh báo rồi chọn **Đóng trang, giữ đăng nhập** sau khi đã xử lý bản nháp, voice hoặc upload.
6. Nếu phương thức đăng nhập hoặc tính năng web không hoạt động trong WebView2, chọn **Mở ngoài** và tiếp tục bằng Chrome/Edge.

Để thoát hoàn toàn, xử lý công việc chưa lưu. Với cài đặt mặc định, bấm **X cửa sổ** rồi chọn **Thoát ứng dụng** trong hộp thoại; cũng có thể nhấp chuột phải biểu tượng DNMINH ở khay hệ thống và chọn **Quit** (Thoát). Nút X của cửa sổ có thể chỉ ẩn ứng dụng về khay, giữ các phiên đang mở. Khi kiểm tra khả năng giữ đăng nhập sau restart, ghi PID của ứng dụng trong Task Manager và xác nhận tiến trình đó đã kết thúc trước khi mở lại; xem [quy trình restart đầy đủ](docs/WINDOWS_ACCEPTANCE.md#kiểm-tra-restart-thật).

**Phiên nhúng và Chrome/Edge là hai kho dữ liệu khác nhau.** Đăng nhập bên ngoài không tự đăng nhập bên trong. Google hoặc SSO có thể từ chối browser nhúng; app không giả danh Chrome, không vượt CAPTCHA và không chuyển cookie giữa hai chế độ. Tài khoản Codex/API trong app cũng không tự trở thành phiên ChatGPT web.

Dữ liệu AI Browser nằm dưới thư mục local data của `com.dnminh.ai-workspace`, với registry `ai-browser/profiles.json` và kho riêng `ai-browser/profiles/<UUID>/webview2/`. Các thư mục Chrome/Edge cũ được giữ nguyên. Lưu trữ hồ sơ chỉ đổi metadata, không xóa cookie. Các module AI kế thừa giữ quy tắc dữ liệu tương thích hiện có; tránh thay đổi cùng một tài khoản bằng hai ứng dụng cùng lúc.

### Cấu hình Google OAuth của module kế thừa

Thông tin Google OAuth gắn sẵn trong mã gốc đã được loại khỏi sản phẩm độc lập. Những thao tác Google OAuth của Antigravity/T3 Code cần cấu hình client hợp lệ do người triển khai quản lý qua `DNMINH_GOOGLE_OAUTH_CLIENT_ID` và, nếu luồng đó yêu cầu, `DNMINH_GOOGLE_OAUTH_CLIENT_SECRET`. Không đưa giá trị thật vào Git. Token được cấp cho client cũ có thể cần đăng nhập lại với client tương ứng; quyền dịch vụ còn phụ thuộc cấu hình và chính sách của nhà cung cấp.

Đăng nhập ChatGPT bằng Google trong mục **ChatGPT** diễn ra trên website chính thức và không cần các biến cấu hình này. Luồng đăng nhập Codex và GitHub được giữ riêng.

### Giao thức mở ứng dụng

Bản cài chỉ đăng ký giao thức `dnminh-ai-workspace://` cho liên kết nhập tài khoản; bản phát triển dùng `dnminh-ai-workspace-dev://` riêng. Các dạng liên kết `import`, `provider-import` và `account-import` giữ cấu trúc tham số của module kế thừa. App vẫn đọc được liên kết `cockpit-tools://` hoặc `cockpittools://` nếu được chuyển trực tiếp vào ứng dụng, nhưng không giành đăng ký giao thức của app cũ.

ZCode dùng callback cố định `zcode://oauth/callback` do nhà cung cấp quy định. Workspace giữ nguyên callback này trong cửa sổ xác thực nhúng và hỗ trợ dán callback thủ công; không đăng ký `zcode://` ở cấp hệ điều hành. Nếu bạn tự mở luồng ZCode trong trình duyệt ngoài, callback không tự chuyển về Workspace qua hệ điều hành. Đăng nhập Codex, GitHub và website trong mục ChatGPT không dùng giao thức nhập tài khoản này.

## Build Windows x64

Mở [GitHub Actions của repo độc lập](https://github.com/minhdn-del/dnminh-ai-workspace/actions/workflows/dnminh-windows.yml). Tải artifact **DNMINH-AI-Workspace-Windows-x64-unsigned** của đúng commit và lượt chạy xanh. Nó chứa `.exe`, `.msi`, `SHA256SUMS.txt`, `BUILD-INFO.json`, NOTICE và giấy phép. Bộ cài hiện chưa ký số; không có updater tự động hoặc feed phát hành từ repo cũ.

Workflow chạy TypeScript, toàn bộ test frontend, Chromium UI/LightSession fixtures, policy/registry tests, WebView2 native fixture qua hai process độc lập, Rust core/OAuth và các hồi quy desktop Windows. Biên dịch bộ cài chạy song song để giảm thời gian chờ, nhưng bước công bố artifact phải xác nhận job kiểm tra của cùng lượt chạy đã đạt. Artifact **DNMINH-AI-Workspace-Test-Evidence** ghi kết quả fixture. Sau đóng gói, workflow cài đúng bộ NSIS vừa tạo và kiểm tra vòng đời ứng dụng thật; artifact **DNMINH-AI-Workspace-Install-Smoke-Evidence** lưu kết quả cùng ảnh. Chỉ dùng run xanh sau cả bước cài thử. Các bài thử dùng hồ sơ tổng hợp chưa đăng nhập, không chứa tài khoản thật.

### Phát triển cục bộ

Yêu cầu Node.js 22+, npm, Rust và môi trường build Tauri của Windows.

```sh
npm ci
npm run typecheck
npm test
npm run build
cargo check --locked -p cockpit-tools
cargo test --locked --manifest-path tests/ai-browser-core/Cargo.toml
node scripts/test-ai-browser-ui.cjs
node scripts/test-lightsession-browser.cjs
cargo build --locked --manifest-path tests/ai-browser-native/Cargo.toml
node scripts/test-embedded-native.cjs
npm run tauri:dev
```

Harness native cuối yêu cầu Windows và WebView2; nó báo lỗi trên nền tảng khác, không coi một mock là native test. Tên crate nội bộ `cockpit-tools` giữ để tương thích với mã kế thừa. Sản phẩm cài đặt vẫn là DNMINH AI Workspace.

## Hiệu năng và tương thích

Rust quản lý registry, lifecycle và các chức năng AI; WebView2 chịu chi phí render website. Dùng Rust không đảm bảo mọi cấu hình ít RAM hơn Chrome. Mỗi UDF riêng có thể tạo nhóm process riêng. Bản này chọn cách ly phiên rõ ràng, khởi tạo theo nhu cầu, giữ renderer khi chuyển và cho phép giải phóng chủ động. Không thêm proxy vào đường truyền ChatGPT.

Mục tiêu warm switch p95 dưới 200 ms là **mục tiêu nghiệm thu**, chưa phải số đo ChatGPT thật. Các thời gian native dispatch trong fixture không gồm tải mạng hoặc thời gian đến khi người dùng tương tác được. [Quy trình Windows](docs/WINDOWS_ACCEPTANCE.md) có cách so sánh cùng máy với Chrome/Edge và script đo tổng process. Không công bố mức tiết kiệm RAM hoặc tốc độ model khi chưa đo.

Thiết kế hiện tại và so sánh WebView2/Electron nằm trong [AI Browser Design](docs/AI_BROWSER_DESIGN.md). Bản [thiết kế 1.0.0](docs/AI_BROWSER_DESIGN_1.0.0.md) và [kết quả 1.0.0](docs/VALIDATION_1.0.0.md) được lưu riêng, không dùng làm bằng chứng cho tính năng nhúng mới.

## Nguồn kế thừa và giấy phép

Sản phẩm bắt đầu từ [bản DNMINH AI Desktop đã build Windows](https://github.com/minhdn-del/dnminh-ai-desktop/tree/8908720b345e8a4395b02c91c353b672e141293d), dựa trên [Cockpit Tools v1.5.5](https://github.com/jlcodes99/cockpit-tools/tree/v1.5.5) của jlcodes99 và những người đóng góp. Repository độc lập không thay đổi giấy phép của mã kế thừa: dự án tiếp tục được phân phối theo **CC BY-NC-SA 4.0**, cùng các giấy phép riêng của thành phần bên thứ ba.

Xem [NOTICE.md](NOTICE.md), [LICENSE.md](LICENSE.md) và [README gốc được lưu lại](README.upstream.md).
