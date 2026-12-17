# DNMINH Chat mượt — tiện ích Chrome/Edge

Tiện ích riêng của DNMINH giúp giảm việc hiển thị các lượt cũ khi hội thoại ChatGPT dài. Mã tối ưu dùng chung với nút **Chat mượt** trong DNMINH AI Workspace. Đây không phải LightSession của bên thứ ba.

## Cài trên Chrome hoặc Edge

1. Giải nén thư mục `dnminh-chat-muot`; bên trong phải có `manifest.json`.
2. Mở `chrome://extensions` (Chrome) hoặc `edge://extensions` (Edge).
3. Bật **Chế độ dành cho nhà phát triển** → **Tải tiện ích đã giải nén** → chọn thư mục đó.
4. Mở lại tab ChatGPT đang có, hoặc tải lại **một lần khi vừa cài** để trình duyệt gắn tiện ích. Sau đó bật/tắt tối ưu không tải lại trang.
5. Ghim **DNMINH Chat mượt** lên thanh tiện ích. Bấm biểu tượng để bật/tắt hoặc xem số lượt được tối ưu.

Sau khi cài, tối ưu mặc định bật trên các tab ChatGPT. Lựa chọn bật/tắt lưu trong kho cài đặt riêng của tiện ích. Chế độ tích hợp trong app vẫn theo lựa chọn riêng của từng hồ sơ; hai nơi không tự chia sẻ cài đặt.

## Xuất ước tính token để xem trong app

1. Mở popup tiện ích, bật **Ước tính token nội dung đã tải**. Lựa chọn này mặc định tắt và áp dụng cho các tab ChatGPT có tiện ích; có thể tắt riêng mà vẫn giữ tối ưu hiển thị.
2. Mở một cuộc trò chuyện ChatGPT đã có mã trong địa chỉ (`/c/…`). Tiện ích đếm riêng lời bạn gửi và lời AI trả lời đang được tải trên trang. Trang chủ/cuộc trò chuyện chưa có mã chưa được lưu thành báo cáo.
3. Bấm **Xuất số liệu ước tính**. Popup yêu cầu cập nhật tab hiện tại và tạo tệp `DNMINH-uoc-tinh-noi-dung-YYYY-MM-DD.json`. Nếu tab hiện tại không có bản chụp hợp lệ, popup nói rõ rằng tệp dùng các số đã lưu trước đó.
4. Trong app, mở **Codex → Quản lý phiên → Tổng hợp token đa nền tảng → Số liệu trò chuyện web → Nhập báo cáo JSON** rồi chọn tệp vừa tải. Bảng này cũng có ở trang tài khoản Claude và Thống kê Antigravity.
5. Đọc mục **Token nội dung đã tải · ước tính**. Nhập lại bản mới của cùng cuộc trò chuyện sẽ thay snapshot cũ, không cộng lặp.

**Cách tính:** tổng ký tự Unicode của từng vai trò chia 4, làm tròn lên. Đây chỉ là ước tính kích thước văn bản đã tải; không phải token máy chủ hoặc token tính phí. Phương pháp có thể sai đáng kể với tiếng Việt, mã nguồn và ký hiệu. Nó không tính phần ngữ cảnh được gửi lại mỗi lượt, lời nhắc hệ thống, công cụ ẩn, hình ảnh, âm thanh hoặc cache. Số có thể giảm khi đổi nhánh hoặc khi trang bỏ bớt nội dung. App giữ loại số liệu này riêng, không cộng vào mức sử dụng yêu cầu hay chi phí.

**Dữ liệu lưu trên máy:** chỉ số lượng, thời điểm, phương pháp và mã hội thoại đã băm SHA-256; tối đa 200 cuộc trò chuyện gần nhất. Không lưu nội dung lời nhắn, tiêu đề, URL gốc, mật khẩu/cookie/token hay danh tính tài khoản; không gửi dữ liệu lên máy chủ nào. Nội dung được đọc tạm để đếm chỉ sau khi bạn bật lựa chọn này. Phần tối ưu hiển thị tự nó không đọc văn bản. Nút **Xóa số liệu đã lưu trên máy** tắt ước tính rồi xóa các metadata đó, giữ nguyên lịch sử ChatGPT.

Tiện ích hiện **chỉ thu thập ước tính từ ChatGPT**. Bảng tổng hợp trong app nhận báo cáo ChatGPT/Claude web theo schema hỗ trợ và đọc Antigravity từ bộ quét riêng trên máy; tiện ích này chưa tự đọc hoặc thu thập trên Claude/Antigravity. Ước tính của tiện ích cũng chưa tự đồng bộ vào trình duyệt WebView2 trong app: luồng hiện tại là xuất và nhập tệp JSON.

## Cách dùng và phạm vi

- Áp dụng cho `https://chatgpt.com` và `https://chat.openai.com`, ở khung trang chính. Chưa áp dụng cho Claude/Antigravity hoặc trang đăng nhập.
- Giữ 12 lượt mới nhất nguyên trạng, bỏ qua lượt có trình sửa, âm thanh, video, canvas hoặc thành phần tương tác cần bảo vệ.
- Khi có thêm văn bản ở lượt đang trả lời, engine không quét lại toàn bộ lịch sử hoặc đo kích thước các lượt cũ. Mỗi lượt cũ được xem xét khi nó thực sự thay đổi.
- Không xóa tin nhắn, không rút ngắn ngữ cảnh gửi đến AI, không sửa API hay dữ liệu mạng, không đọc mật khẩu/cookie/token. Toàn bộ DOM hội thoại vẫn còn để tìm kiếm và sao chép.
- Tiện ích chỉ xin quyền lưu cài đặt `storage` và chạy content script trên đúng hai tên miền trên. Không có tiến trình nền, mã tải từ mạng hoặc dữ liệu gửi đi.
- Bấm tắt sẽ khôi phục phần CSS do engine sở hữu. Có thể gỡ tiện ích bình thường mà không ảnh hưởng lịch sử chat.

## Giới hạn cần hiểu

Giảm công việc hiển thị không loại bỏ mọi nguyên nhân lag. Một hội thoại quá nặng có thể vẫn tốn RAM vì React và dữ liệu trang còn tồn tại; mạng, máy chủ và tiện ích khác cũng có ảnh hưởng. Không có cam kết tuyệt đối “không lag” hay tỷ lệ tiết kiệm RAM chưa đo. Nếu giao diện ChatGPT đổi khiến engine không nhận diện được lượt chat, nó để nguyên trang.

Đã kiểm thử engine bằng fixture Chromium ngoại tuyến và kiểm thử hồi quy, không dùng tài khoản ChatGPT thật. Chạy smoke trên Chrome/Edge Windows với tài khoản của bạn trước khi dùng rộng rãi. Đây là gói tiện ích giải nén, chưa phát hành trên Chrome Web Store hay Edge Add-ons.

## Dành cho người phát triển

Nguồn engine chuẩn: `src-tauri/resources/lightsession-safe.js`. Chạy `node scripts/build-smooth-chat-extension.cjs` sau khi sửa engine; chạy thêm `--check` để phát hiện gói tiện ích cũ. Module `usage-estimate.js` riêng cho tiện ích, không được chèn vào app. Kiểm thử: `node --test tests/lightsessionIncremental.test.cjs`, `node --import tsx --test tests/smoothChatExtension.test.ts tests/smoothChatUsage.test.ts tests/lightsessionSafety.test.ts`, `node scripts/test-lightsession-browser.cjs`. Chế độ `LIGHTSESSION_TEST_EXTENSION=1` cùng `LIGHTSESSION_TEST_ELECTRON=1` kiểm thử manifest MV3 thực bằng Electron Chromium trên trang HTML fixture ngoại tuyến, không đăng nhập tài khoản thật.
