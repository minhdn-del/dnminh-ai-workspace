# DNMINH AI Workspace

Ứng dụng Windows của DNMINH để quản lý tài khoản AI và các phiên ChatGPT trong một nơi. Repository này được tạo độc lập cho sản phẩm DNMINH AI Workspace, với tên ứng dụng, định danh trình cài đặt và quy trình build riêng.

## AI Browser

![AI Browser với hồ sơ minh họa từ bộ kiểm thử giao diện](docs/images/ai-browser-preview.png)

AI Browser quản lý các hồ sơ ChatGPT và mở **Chrome hoặc Microsoft Edge đã cài trên máy** bằng thư mục dữ liệu riêng cho từng hồ sơ.

- Tạo hồ sơ với tên, màu nhận diện và trình duyệt riêng.
- Đăng nhập ChatGPT trực tiếp trong cửa sổ trình duyệt; trình duyệt giữ phiên trên máy nếu phiên còn hiệu lực.
- Mở hoặc đưa cửa sổ hồ sơ đang chạy lên trước, tránh tải lại cuộc trò chuyện khi có thể xác minh và tái sử dụng cửa sổ.
- Mở bằng cửa sổ ứng dụng gọn hoặc cửa sổ trình duyệt đầy đủ.
- Ghim đường dẫn cuộc trò chuyện, GPT và Project theo đúng hồ sơ.
- Lưu trữ hoặc khôi phục hồ sơ trong danh sách; thao tác lưu trữ không xóa dữ liệu đăng nhập.

**Bản đầu dùng cửa sổ Chrome/Edge riêng, không phải chat nhúng trong vùng nội dung của app.** Mục tiêu là tận dụng trình duyệt thật cho đăng nhập và các chức năng ChatGPT. Trang web kết nối trực tiếp đến dịch vụ; AI Browser không dựng lại giao diện chat hoặc chuyển nội dung chat qua proxy của app.

Hồ sơ mới cần đăng nhập lần đầu. Tài khoản Codex/API đã có trong app không tự trở thành phiên đăng nhập ChatGPT web. Danh sách ghim là các đường dẫn do người dùng lưu, không phải bản sao đồng bộ toàn bộ lịch sử chat.

## Bắt đầu sử dụng

1. Cài Google Chrome hoặc Microsoft Edge trên Windows.
2. Mở **AI Browser** trong thanh điều hướng hoặc tìm bằng `Ctrl+K`.
3. Chọn **Thêm hồ sơ**, nhập tên và chọn trình duyệt.
4. Mở ChatGPT và đăng nhập tài khoản tương ứng. Lặp lại với tài khoản khác khi cần.
5. Chọn hồ sơ để quay lại cửa sổ đang dùng; thêm đường dẫn ghim cho các cuộc trò chuyện thường mở.

Phiên đăng nhập của AI Browser được lưu dưới thư mục dữ liệu cục bộ của ứng dụng có định danh `com.dnminh.ai-workspace`, tách theo UUID của hồ sơ. App không sao chép cookie, đọc mật khẩu hay mở cổng điều khiển trình duyệt từ xa. Phần quản lý tài khoản AI kế thừa vẫn sử dụng quy tắc dữ liệu tương thích của bản desktop; khi dùng song song hai ứng dụng, tránh thay đổi cùng một tài khoản ở cả hai nơi.

### Cấu hình Google OAuth của module kế thừa

Thông tin Google OAuth gắn sẵn trong mã gốc đã được loại khỏi sản phẩm độc lập. Những thao tác Google OAuth của Antigravity/T3 Code cần cấu hình client hợp lệ do người triển khai quản lý qua `DNMINH_GOOGLE_OAUTH_CLIENT_ID` và, nếu luồng đó yêu cầu, `DNMINH_GOOGLE_OAUTH_CLIENT_SECRET`. Không đưa giá trị thật vào Git. Token được cấp cho client cũ có thể cần đăng nhập lại với client tương ứng; quyền dịch vụ còn phụ thuộc cấu hình và chính sách của nhà cung cấp.

Đăng nhập ChatGPT bằng Google trong **AI Browser** diễn ra trên website chính thức và không cần các biến cấu hình này. Luồng đăng nhập Codex và GitHub được giữ riêng.

### Giao thức mở ứng dụng

Bản cài chỉ đăng ký giao thức `dnminh-ai-workspace://` cho liên kết nhập tài khoản; bản phát triển dùng `dnminh-ai-workspace-dev://` riêng. Các dạng liên kết `import`, `provider-import` và `account-import` giữ cấu trúc tham số của module kế thừa. App vẫn đọc được liên kết `cockpit-tools://` hoặc `cockpittools://` nếu được chuyển trực tiếp vào ứng dụng, nhưng không giành đăng ký giao thức của app cũ.

ZCode dùng callback cố định `zcode://oauth/callback` do nhà cung cấp quy định. Workspace giữ nguyên callback này trong cửa sổ xác thực nhúng và hỗ trợ dán callback thủ công; không đăng ký `zcode://` ở cấp hệ điều hành. Nếu bạn tự mở luồng ZCode trong trình duyệt ngoài, callback không tự chuyển về Workspace qua hệ điều hành. Đăng nhập Codex, GitHub và ChatGPT trong AI Browser không dùng giao thức nhập tài khoản này.

## Build Windows x64

Mở [GitHub Actions của repository này](https://github.com/minhdn-del/dnminh-ai-workspace/actions/workflows/dnminh-windows.yml). Chọn lượt chạy thành công và tải artifact **DNMINH-AI-Workspace-Windows-x64-unsigned**. Artifact chứa NSIS, MSI và `SHA256SUMS.txt`. Bộ cài hiện chưa ký số.

Tự động cập nhật và cài đặt đã tắt trong bản chưa ký số. Hãy tải bản mới từ workflow của repository này; app không dùng feed cập nhật của Cockpit Tools hoặc DNMINH AI Desktop.

CI kiểm tra TypeScript, test frontend, build frontend, kiểm tra Rust, chạy test core và các hồi quy Windows, đồng thời đóng gói bộ cài. Trạng thái xanh của CI không thay thế kiểm thử đăng nhập ChatGPT và đo tốc độ trên máy Windows thực.

### Phát triển cục bộ

Yêu cầu Node.js 22+, npm và toolchain Rust/Tauri cho Windows.

```sh
npm ci
npm run typecheck
npm test
npm run build
cargo check --locked -p cockpit-tools
npm run tauri:dev
```

Tên crate Rust nội bộ `cockpit-tools` được giữ để tương thích với những thành phần kế thừa. Tên hiển thị và định danh cài đặt của sản phẩm là DNMINH AI Workspace.

## Hiệu năng và phạm vi

Chỉ mở hồ sơ khi người dùng yêu cầu. Những cửa sổ còn mở giữ trạng thái để chuyển nhanh; mở nhiều tài khoản đồng thời vẫn sử dụng RAM của các tiến trình trình duyệt. App không tự đóng hoặc tạm dừng phiên đang tạo câu trả lời, tải tệp hay gọi thoại.

Mục tiêu kỹ thuật là giảm chi phí mở/chuyển cửa sổ và giữ đường truyền ChatGPT trực tiếp. **Chưa có số đo chứng minh tốc độ ngang Chrome trên máy người dùng.** Thời gian phản hồi của mô hình còn phụ thuộc tài khoản, model, máy chủ và mạng.

Thiết kế, giới hạn, tiêu chí đo tốc độ và danh sách kiểm thử Windows nằm trong [AI Browser Design](docs/AI_BROWSER_DESIGN.md). Chế độ WebView2 nhúng là hướng phát triển tiếp theo, sau kiểm chứng đăng nhập, quyền microphone, upload/download và độ cách ly phiên.

## Nguồn kế thừa và giấy phép

Sản phẩm bắt đầu từ [bản DNMINH AI Desktop đã build Windows](https://github.com/minhdn-del/dnminh-ai-desktop/tree/8908720b345e8a4395b02c91c353b672e141293d), dựa trên [Cockpit Tools v1.5.5](https://github.com/jlcodes99/cockpit-tools/tree/v1.5.5) của jlcodes99 và những người đóng góp. Repository độc lập không thay đổi giấy phép của mã kế thừa: dự án tiếp tục được phân phối theo **CC BY-NC-SA 4.0**, cùng các giấy phép riêng của thành phần bên thứ ba.

Xem [NOTICE.md](NOTICE.md), [LICENSE.md](LICENSE.md) và [README gốc được lưu lại](README.upstream.md).
