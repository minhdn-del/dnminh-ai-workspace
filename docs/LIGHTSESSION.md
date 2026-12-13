# LightSession trong DNMINH AI Workspace

## Phạm vi bản này

Nút **LightSession · an toàn** bật/tắt một bộ tối ưu kết xuất do DNMINH viết cho trang ChatGPT nhúng. **Đây không phải tiện ích Chrome LightSession nguyên bản được cài vào app.** Không công bố nó tương đương đầy đủ với extension, không dùng số liệu của extension để quảng cáo hiệu năng của app.

Chế độ mặc định **tắt** và lưu lựa chọn riêng theo hồ sơ. Người dùng có thể bật hoặc tắt ngay trên thanh công cụ. Tắt khôi phục CSS mà chế độ này đã thay đổi, dừng observer và tác vụ đang chờ; không tải lại trang. Khi trang tự điều hướng hoặc người dùng bấm tải lại, host áp dụng lại lựa chọn của hồ sơ sau khi trang hoàn thành tải.

## Vì sao không đóng gói extension nguyên bản

Đã xác minh ngày 30/11/2026:

| Dự án được kiểm tra | Bằng chứng | Quyết định |
| --- | --- | --- |
| [11me/light-session](https://github.com/11me/light-session), LightSession Pro | Source được kiểm tra ở commit [`300aade18bff188749d062ac2fad7216c7bc36ca`](https://github.com/11me/light-session/tree/300aade18bff188749d062ac2fad7216c7bc36ca). `package.json` ghi `1.7.4`, MIT, LightSession Contributors. [Chrome Web Store](https://chromewebstore.google.com/detail/lightsession-pro-for-chat/cenmillohidhjjjjiocmddkgmlonaigp) công bố bản `1.7.5`; không giả định hai bản build giống nhau. | Không đóng gói code upstream. |
| [Page script của upstream](https://github.com/11me/light-session/blob/300aade18bff188749d062ac2fad7216c7bc36ca/extension/src/page/page-script.ts) | Thay `window.fetch`, đọc/chỉnh JSON hội thoại ở `/backend-api/`, tạo `Response` thay thế; có luồng lấy lại hội thoại qua endpoint đó. README cũng mô tả kiến trúc Fetch Proxy. | Không phù hợp ràng buộc bản bàn giao: không can thiệp private API, không lấy nội dung hội thoại vào lớp quản lý app. |
| [LightSession của Sebastian Tirelli](https://chromewebstore.google.com/detail/chatgpt-lightsession/fmomjhjnmgpknbabfpojgifokaibeoje) | Store ID khác với LightSession Pro của 11me. | Không âm thầm coi hai sản phẩm trùng nhau hoặc tuyên bố đã cài extension này. |

WebView2 có [API nạp extension unpacked](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile7), nhưng cần bật khả năng extension khi tạo môi trường và giao diện toolbar/popup không tự xuất hiện như Chrome. Khả năng đó không làm thay đổi các yêu cầu về quyền, dữ liệu và kiểm chứng tương thích. Bản này không bật một kho extension tùy ý và không tải mã thực thi từ mạng.

## Cách chế độ an toàn hoạt động

Mã nguồn: [`src-tauri/resources/lightsession-safe.js`](../src-tauri/resources/lightsession-safe.js).

Chế độ chỉ hoạt động ở frame chính trên `https://chatgpt.com` hoặc `https://chat.openai.com`, với origin chính xác và cổng HTTPS mặc định. Nó không chạy trên trang đăng nhập Google/Microsoft/OpenAI, trang bên ngoài hay iframe.

Nó nhận diện các phần tử `article` của lượt hội thoại bằng thuộc tính giao diện `data-testid="conversation-turn-…"`, để nguyên 12 lượt mới nhất, và cho phép browser bỏ qua công việc kết xuất của lượt cũ đang ở ngoài vùng nhìn bằng CSS `content-visibility: auto`. Toàn bộ DOM vẫn tồn tại.

### Cơ chế phiên bản 2

- Chỉ lập lại danh sách hội thoại khi bật, khi danh sách lượt thay đổi, hoặc khi trang được khôi phục. Token và thay đổi thuộc tính bên trong lượt đang trả lời không quét lại toàn bộ lịch sử.
- Giữ tập các lượt đủ điều kiện và một hàng đợi lượt vừa thay đổi. Khi thêm 12 lượt, chỉ những lượt vừa rời nhóm mới nhất cần đo; không kiểm tra lại mọi widget của tất cả lượt cũ.
- Mỗi frame xử lý tối đa 16 lượt và nhường lại sau ngân sách khoảng 4 ms; đọc kích thước theo nhóm trước khi ghi CSS. Ngân sách này là mốc nhường sau mỗi lượt, không phải bảo đảm một phép layout của browser luôn hoàn tất trong 4 ms.
- Không dò cây markdown/code của 12 lượt mới nhất khi streaming. Observer không theo dõi thay đổi ký tự hoặc thuộc tính `style` do helper ghi.
- Khi `document.hidden` là `true`, không đo layout. Các thay đổi cấu trúc vẫn được theo dõi để giải phóng tham chiếu tới node đã tháo; hàng đợi xử lý khi trang hiện lại. Không ngủ tab, ngắt mạng hay dừng model.
- `pagehide` hủy công việc chờ và ngắt observer; `pageshow` kiểm tra lại sau khi trang trở về từ bộ nhớ điều hướng. Tắt hoặc `dispose()` khôi phục CSS và tháo toàn bộ listener/observer; không còn vòng lặp nền.

Thay đổi này xử lý điểm nghẽn trong bản 1: một thuộc tính UI thay đổi có thể kích hoạt tìm kiếm toàn bộ hội thoại rồi kiểm tra widget ở mọi lượt cũ. Với hội thoại dài, việc đó lặp lại dù không có lượt nào mới và không cần đo lại kích thước.

Chế độ bỏ qua lượt chứa input, select, editor, audio/video, canvas, iframe, live region hoặc trạng thái busy/streaming được đánh dấu. Nếu một lượt cũ chuyển sang sửa nội dung, mở widget trực tiếp hoặc nhận focus bàn phím, script khôi phục CSS của lượt đó trước lượt vẽ tiếp theo. Sau khi bỏ focus hoặc widget kết thúc, chỉ lượt liên quan được xét lại. Khi ChatGPT đã có cơ chế `content-visibility` riêng, script để cơ chế của website điều khiển. Nếu selector/CSS không còn được hỗ trợ, nó ngừng tối ưu phần không nhận diện được và để trang hoạt động bình thường.

Các đặc tính CSS trên dựa vào [đặc tả CSS Containment](https://drafts.csswg.org/css-contain/#content-visibility) và [hướng dẫn MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/content-visibility): giá trị `auto` giữ nội dung trong DOM và các tính năng truy cập của browser, khác với xóa phần tử hoặc ẩn bằng `display: none`.

## Ranh giới dữ liệu

- Không đọc nội dung văn bản, HTML, giá trị input, cookie, token, mật khẩu hoặc header xác thực.
- Không sửa `fetch`, XHR, WebSocket hay phản hồi mạng; không gọi API ChatGPT.
- Không sử dụng localStorage, IndexedDB, telemetry, clipboard, `postMessage` hoặc Tauri IPC.
- Chỉ đọc cấu trúc phần tử, thuộc tính UI, kích thước và CSS; không truyền những dữ liệu đó về Rust hay ra mạng.
- Không xóa node hội thoại, không sửa lịch sử trên máy chủ, không rút ngắn context của model.
- Tắt sẽ chỉ khôi phục các giá trị CSS vẫn còn thuộc script; thay đổi CSS mới do website ghi được giữ lại.

API nội bộ trang giữ nguyên `window.__DNMINH_LIGHTSESSION__.setEnabled(boolean)` và `dispose()`, với trường `version: 2`. Đối tượng được đóng băng, khởi tạo lặp không tạo thêm observer; nó không có đường gọi ngược vào host.

## Hiệu năng và giới hạn

Mục tiêu là giảm chi phí layout/paint và công việc JavaScript lặp trên lịch sử dài. Chế độ **không giảm số node DOM**, không giải phóng dữ liệu hội thoại của React, và không cam kết tiết kiệm RAM như một extension cắt dữ liệu. Nó không làm máy chủ ChatGPT trả lời nhanh hơn. Tương tác với CSS/markup ChatGPT có thể thay đổi khi website cập nhật; người dùng có thể tắt tức thì nếu thấy layout khác thường.

Số lượt quét/đo trong fixture chứng minh công việc dư thừa đã được loại bỏ ở tình huống cụ thể, không phải phần trăm tăng tốc toàn bộ ChatGPT hoặc phần trăm tiết kiệm RAM. Không dùng kết quả fixture làm bằng chứng rằng ChatGPT thật nhanh hơn, đăng nhập được hoặc dùng ít RAM hơn. Cần benchmark bản Windows release và phiên ChatGPT thật theo [báo cáo nghiệm thu](VALIDATION.md) và checklist nghiệm thu chính.

## Kiểm chứng có thể lặp lại

```sh
node --import tsx --test tests/lightsessionSafety.test.ts
node scripts/test-lightsession-browser.cjs
```

Lệnh thứ hai dùng Chromium/Chrome/Edge cài sẵn, có thể chỉ định đường dẫn bằng `LIGHTSESSION_TEST_EXECUTABLE`; báo cáo tùy chọn qua `LIGHTSESSION_TEST_REPORT`. `LIGHTSESSION_TEST_SOURCE` chọn tệp helper để so sánh; `LIGHTSESSION_TEST_BASELINE=1` bỏ riêng các yêu cầu mới của phiên bản 2 khi đo bản 1, không bỏ kiểm tra bảo toàn nội dung gốc. Tất cả các phép đo chỉ nằm trong harness thử, không được đưa vào helper sản xuất. Mọi request của trang thử bị chặn/đáp lại bằng HTML fixture trước khi ra mạng. Không sử dụng tài khoản hay hội thoại ChatGPT thật.

Bộ kiểm tra bao gồm origin/frame, chế độ mặc định tắt, CSS không hỗ trợ, idempotency, composer/bản nháp/caret/cuộn, giữ các lượt mới, streaming, tắt/khôi phục CSS, website đổi CSS, bật/tắt liên tiếp, SPA, inline editor, selector không còn khớp, không phát sinh request và lỗi runtime. Có thêm fixture 1.200 lượt, kiểm tra thay đổi thuộc tính khi streaming, widget cũ, thêm lượt mới, trang bị ẩn, focus bàn phím, vòng đời trang và tắt hoàn toàn. Báo cáo ghi số lần quét toàn lịch sử, kiểm tra widget, đo hình học và thời gian callback observer. Thời gian phụ thuộc máy; các ngưỡng hồi quy dùng số thao tác thực tế. Kết quả thực chạy được ghi trong báo cáo nghiệm thu của commit, không lấy kết quả của bản trước thay cho bản này.

## Ghi nhận

LightSession của [11me và các cộng tác viên](https://github.com/11me/light-session) là nguồn tham khảo về bài toán hiệu năng hội thoại dài; upstream dùng MIT. DNMINH không sao chép hoặc phân phối mã extension đó trong chế độ này. Mã helper mới tuân theo giấy phép của repo DNMINH AI Workspace. Không có tuyên bố liên kết hoặc bảo trợ của tác giả LightSession hay OpenAI.

## Kết quả fixture phiên bản 2

Đã chạy trên `HeadlessChrome/158.0.8127.0`, fixture 1.200 lượt; mã cũ và mã mới dùng cùng harness. [Báo cáo JSON](evidence/lightsession-v2-fixture.json) chứa kết quả đầy đủ và SHA-256 của hai helper.

| Tình huống | Chỉ số | Bản 1 | Bản 2 |
| --- | --- | ---: | ---: |
| 12 đợt đổi thuộc tính UI khi streaming | Quét toàn bộ lịch sử | 12 | 0 |
| 12 đợt đổi thuộc tính UI khi streaming | Kiểm tra widget ở lượt cũ | 14.256 | 0 |
| Bật/tắt live widget của một lượt cũ | Quét toàn bộ lịch sử | 2 | 0 |
| Bật/tắt live widget của một lượt cũ | Kiểm tra widget | 2.376 | 1 |
| Thêm 12 lượt | Kiểm tra widget | 1.212 | 12 |
| Thêm 12 lượt | Đo kích thước lượt | 12 | 12 |

Bản 2 đạt 20 kiểm tra trình duyệt và 13 kiểm tra an toàn của helper. Chạy mã bản 1 với yêu cầu hồi quy mới thất bại đúng tại kiểm tra `streaming attributes must not rescan all history` (12 thay vì 0). Các tính năng mới được thử gồm deferred layout khi ẩn, focus, busy widget, khôi phục trang, không tạo observer trùng, selector thay đổi và `dispose()`.

Bảng này chứng minh giảm công việc JavaScript dư thừa trong fixture, không phải đo FPS ChatGPT thật, tổng mức dùng RAM hoặc cam kết không bao giờ giật. Cần đo Windows release với tài khoản và hội thoại thật theo checklist chung trước khi công bố các con số đó.

## Tài liệu kỹ thuật đã đối chiếu cho phiên bản 2

- [Google: content-visibility](https://web.dev/articles/content-visibility) giải thích bỏ layout/paint ở phần ngoài vùng nhìn và `contain-intrinsic-size: auto` giữ kích thước đã render. Helper không đọc hình học của các lượt đã tối ưu trên từng token.
- [Chrome: sử dụng content script](https://developer.chrome.com/docs/extensions/get-started/tutorial/scripts-on-every-tab) lưu ý chi phí của `MutationObserver`; bản 2 giới hạn các thay đổi quan sát và xử lý theo lượt.
- [MDN: requestAnimationFrame](https://developer.mozilla.org/en-US/docs/Web/API/Window/requestAnimationFrame) và [MutationObserver.disconnect](https://developer.mozilla.org/en-US/docs/Web/API/MutationObserver/disconnect) mô tả lịch xử lý và việc dừng observer.
- [MDN: pageshow](https://developer.mozilla.org/en-US/docs/Web/API/Window/pageshow_event) phân biệt khôi phục trang với chuyển trạng thái hiển thị; helper xử lý cả `pageshow` và `visibilitychange`.
