# DNMINH AI Workspace

## Bản Windows 2.0.0

Mở **Agent Hub → Điều hành** để xem các phiên, yêu cầu duyệt, hạn mức, CPU và RAM. Nhấn **Ctrl+Shift+K** để tìm phiên theo tên, dự án hoặc hội thoại, kể cả khi gõ tiếng Việt không dấu. **Ctrl+K** vẫn mở tìm kiếm toàn ứng dụng.

- **Tài nguyên và quyền** cho phép bật toàn quyền cho phiên mới, chọn gợi ý ưu tiên cho AI, số phiên con chạy cùng lúc và hai công tắc khóa do bạn tự bật. Workspace chỉ thử kết nối lại khi chắc chắn chưa gửi yêu cầu cho mô hình.
- **Ghi nhớ** lưu ghi chú chung cho đúng các thư mục bạn chọn. Dữ liệu bảng việc được mã hóa trong hồ sơ ứng dụng. Dùng **Sao lưu** trước khi thay đổi lớn. Khôi phục sẽ dừng lịch và hàng đợi. Bản sao trong hồ sơ không thay thế bản sao lưu toàn máy.
- **Mộc Sinh** dùng một hồ sơ Codex CLI đã đăng nhập. Chọn máy chủ đáng tin cậy, bấm **Đọc quyền và danh mục** rồi chọn loại tra cứu hoặc tìm báo cáo kế toán. Máy chủ quyết định phạm vi. Màn này chỉ tra cứu và xem điều kiện nghiệp vụ, không tự gửi giao dịch.
- Soạn nội dung rồi vào **Cách gửi** để đặt lịch. Lịch chạy với quyền của phiên. Với Codex CLI, có thể bật **Tiếp tục khi mở lại Workspace** cho lịch định kỳ. Mỗi lượt tự tiếp tục dùng một phiên tạm và giữ tối đa 12.000 ký tự kết quả gần nhất trong bảng việc. Workspace phải đang mở và máy phải thức để chạy. Khi mở lại, các kỳ đã lỡ được bỏ qua. Lượt bị ngắt giữa chừng cần kiểm tra trước khi bật lại.
- Dùng **Dừng nhận việc và lịch mới** để ngừng giao thêm việc. Các lượt đã chạy có nút dừng trong từng phiên.

## Agent Hub: làm việc như trên Codex CLI và Claude Code

Mở Agent Hub, bấm **Mở phiên**, chọn tài khoản rồi nhắn như khi dùng CLI. Tin nhắn được gửi nguyên văn cho AI. Phiên dùng đúng công cụ, MCP, plugin, skill và tệp hướng dẫn của CLI trong thư mục đang chọn. Lệnh đã chạy, tệp đã sửa, lượt tìm kiếm và tóm tắt suy luận hiện ngay dưới tin nhắn.

- **Quyền.** Phiên bạn làm việc không còn mức chỉ đọc. AI tự đọc, sửa tệp và chạy lệnh trong thư mục dự án, và xin phép khi cần vượt ra ngoài. Khi AI xin phép, chọn **Từ chối**, **Cho phép một lần** hoặc **Không hỏi lại**. Khi AI hỏi lại bạn, chọn một phương án hoặc gõ câu trả lời. Muốn AI không hỏi nữa thì bật **Toàn quyền** ở nút hình khiên trong khung chat; ứng dụng xác nhận một lần. Quyền của từng phần việc chia cho tài khoản khác do AI chọn (chỉ đọc cho việc phân tích, đọc và sửa cho việc cần thay đổi) và không vượt quyền của phiên giao việc.
- **Nhiều tài khoản.** Nêu ngay trong prompt, ví dụ “chia việc này cho các tài khoản khác” hoặc “nhờ Claude rà soát”. AI tự quyết định chia thế nào và dùng tài khoản nào. Workspace mở phiên con, chạy song song rồi trả kết quả về đúng cuộc trò chuyện, kèm hạn mức mới nhất của từng tài khoản để AI chia tiếp cho hợp lý. AI cũng biết mỗi tài khoản có những mô hình nào để chọn mô hình cho từng phần việc. Khi một tài khoản hết hạn mức, cuộc trò chuyện chuyển sang tài khoản còn hạn mức và có ghi chú trong khung chat. Khi mọi tài khoản đều hết, Workspace báo tài khoản nào hồi lại sớm nhất và bạn bấm một lần để hẹn làm tiếp vào lúc đó.
- **Tìm và mở dự án.** Nhắn “mở repo shop” hoặc “tìm dự án …”. Workspace tìm theo tên thư mục và địa chỉ Git remote trong các thư mục mã nguồn thường dùng và những thư mục Codex đã làm việc gần đây, rồi chuyển phiên sang thư mục AI chọn.
- **Nhắn thêm khi AI đang làm.** Gõ và gửi như trong CLI: AI nhận tin ở bước kế tiếp của lượt đang chạy, không phải dừng lại. Nếu AI chính đang chờ các phiên con, tin của bạn đến AI cùng lúc với kết quả của chúng. Nút cách gửi cạnh nút gửi cho đổi sang **Xếp hàng** (đợi lượt xong) hoặc **Ngắt và gửi**.
- **Thấy đủ việc AI làm.** Mỗi lượt hiện ngay trong khung chat, đúng thứ tự và ngay khi diễn ra: lời AI nói giữa chừng, phần suy nghĩ, kế hoạch dạng danh sách đánh dấu, từng lệnh cùng kết quả đang in ra, từng lần sửa tệp dạng diff kèm số dòng thêm bớt, yêu cầu xin phép và câu trả lời của bạn. Các bước ở lại sau khi AI trả lời. Nhấn **Ctrl+O** để đổi giữa bản đầy đủ và bản gọn; lựa chọn này cũng có trong **Thiết lập phiên**.
- **Ô soạn tin như trong CLI.** Gõ `/` để xem các lệnh, gồm cả lệnh riêng mà CLI của tài khoản đó báo về; lệnh không có trong danh sách vẫn được gửi nguyên văn cho CLI. Gõ `@` để tìm tệp và thư mục trong dự án rồi chèn đường dẫn. Khi ô soạn đang trống, **↑** và **↓** lấy lại các tin đã gửi. Nhấn **Esc** hai lần để dừng lượt đang chạy. Gõ `/help` để xem mọi lệnh và phím tắt.
- **Lệnh của Workspace.** `/compact` tóm tắt hội thoại và giải phóng ngữ cảnh. `/new` hoặc `/clear` bắt đầu hội thoại trống trong cùng phiên, tài khoản và thư mục. `/resume` liệt kê các hội thoại mà Codex hoặc Claude Code đã lưu cho thư mục đang chọn, kể cả hội thoại bạn tạo từ terminal, và mở lại hội thoại bạn chọn cùng nội dung cũ. `/rewind` (Codex) bỏ lượt cuối khỏi hội thoại và trả tin nhắn về ô soạn để sửa; nút **Sửa từ đây** trên một tin nhắn làm việc đó từ tin ấy. Thao tác này không hoàn tác thay đổi tệp. `/export`, hoặc nút **.md** trên đầu phiên, xuất hội thoại cùng các bước ra tệp Markdown (.md) ở nơi bạn chọn. `/model` mở thiết lập mô hình, mức suy luận và quyền.
- **Không mất hội thoại.** Hội thoại và các bước của từng lượt được giữ trên máy và hiện lại khi mở lại ứng dụng. Khi cửa sổ không ở phía trước, Workspace báo bằng thông báo hệ thống lúc một lượt xong hoặc AI cần bạn duyệt; tắt được trong **Điều hành → Tài nguyên và quyền**.
- **Trang Hoạt động** cho thấy từng phiên đang ở đâu: yêu cầu gần nhất, các bước AI vừa làm và câu trả lời. Lọc theo phiên đang làm, phiên cần bạn hoặc phiên đã xong.
- **Hồ sơ Codex dùng API key hoặc nhà cung cấp mô hình riêng** trong `config.toml` cũng dùng được, không cần đăng nhập ChatGPT. Loại hồ sơ này không có số liệu hạn mức.
- Workspace không tự đặt luật. Thứ AI nhận từ Workspace chỉ là thông tin: thư mục, tài khoản, mô hình, hạn mức và cách nhờ Workspace làm việc; không có câu nào chỉ dẫn AI cách trả lời hay báo cáo. Hai công tắc trong **Điều hành → Tài nguyên và quyền** (không cho dùng toàn quyền, không cho đổi cấu hình MCP) và giới hạn lượt mỗi ngày chỉ có hiệu lực khi bạn bật. Cũng ở đó, bạn chọn khi nào việc được chuyển sang tài khoản khác (trước khi hết hạn mức, khi đã hết, hoặc không bao giờ) và có giới hạn số vòng AI giao việc cho một tin nhắn hay không; mặc định là không giới hạn. Mỗi lần AI giao được tối đa 24 phần việc, bằng số phiên mở được cùng lúc. Phiên con không tự giao việc tiếp.

Đăng nhập các hồ sơ Codex CLI và tài khoản Claude cần dùng. Không cần mở ứng dụng Desktop của từng hãng.

Dành cho người phát triển: `node scripts/agent-hub-e2e/run.cjs` chạy phần backend của Agent Hub với Codex CLI thật và một mô hình giả trên máy (Linux hoặc macOS), không cần tài khoản và không gọi ra ngoài. Thêm `--claude` để chạy một lượt ngắn trên Claude Code đang đăng nhập.

Ứng dụng Windows của DNMINH để quản lý tài khoản AI và các phiên ChatGPT trong một nơi. Repository này được tạo độc lập cho sản phẩm DNMINH AI Workspace, với tên ứng dụng, định danh trình cài đặt và quy trình build riêng.

## ChatGPT ngay trong cửa sổ ứng dụng — bản 1.1.0 preview

Mục **ChatGPT** (AI Browser) mở **website ChatGPT thật trong một WebView2 native nằm ở vùng nội dung của DNMINH AI Workspace trên Windows**. Không dùng iframe, không dựng lại giao diện chat qua API và không cần API key cho phần ChatGPT web.

- Tạo nhiều hồ sơ với tên và màu nhận diện; chọn hồ sơ ở sidebar để chuyển phiên.
- Mỗi hồ sơ có thư mục WebView2 riêng theo UUID. Cookie, localStorage, IndexedDB và cache do browser engine quản lý; app không trích xuất dữ liệu đăng nhập.
- Khởi tạo khi cần. Quay lại một phiên còn mở dùng lại renderer, không tự tải lại trang. Đổi tên hoặc màu không đổi kho phiên.
- Giữ tối đa **12 phiên đang mở** để chuyển nhanh; đây không phải giới hạn số hồ sơ đã lưu. Muốn mở thêm khi đủ 12 phiên, hãy chủ động đóng trang của hồ sơ không còn dùng. Phiên ở nền vẫn có thể tiêu thụ RAM; app không tự loại bỏ phiên cũ.
- Thanh công cụ có quay lại/tiếp, trang chủ, tải lại chủ động, zoom, ghim liên kết và mở Chrome/Edge khi cần tương thích.
- Nút **LightSession · an toàn** bật/tắt tối ưu kết xuất cục bộ. Đây là chế độ tương thích do DNMINH viết, **chưa phải cài extension LightSession nguyên bản**. Không can thiệp API nội bộ hoặc cắt nội dung hội thoại; xem [phạm vi chính xác](docs/LIGHTSESSION.md).
- Giải phóng một phiên là thao tác chủ động có cảnh báo về bản nháp, upload và voice. App không tự hủy phiên để đạt một con số RAM đẹp.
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

Mở [GitHub Actions](https://github.com/minhdn-del/dnminh-ai-workspace/actions/workflows/dnminh-windows.yml) để xem kết quả theo mã commit. Gói Windows chưa ký số, được mã hóa trước khi tải lên dưới tên **Workspace-Windows-sealed**. Chỉ máy có khóa riêng tương ứng mới mở được. Không lưu khóa riêng trong kho mã hoặc trên máy chạy CI.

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
