# Giao diện Lụa cho Workspace 3.0 — bản thiết kế (Gói 4)

Chủ chọn "Hướng 2 Lụa" ngày 26/12/2026 sau khi xem bản thử. Bản mẫu bấm thử được, là nguồn đúng về màu, cỡ và chuyển động: `2026-12-26-giao-dien-lua-mau.dc.html` (đọc các khối `[data-kieu=lua]`). Chỗ ghi **[Claude quyết]** chủ có thể đổi.

## Mục tiêu

- Một bộ giao diện duy nhất cho mọi màn giữ lại: kính than khói, dải lụa, mỗi khối một việc, làm ngay tại dòng.
- Hết tình trạng lẫn hai bộ màu: hộp thoại và menu dùng đúng bộ màu của khung.
- Nhẹ: chủ đã được báo hướng này nặng hơn, nên giới hạn hiệu năng dưới đây là điều kiện để coi là xong.

Ngoài phạm vi: đổi cách Agent Hub, Codex, Claude hoạt động.

## Bố cục

Thanh bên 92 px, 5 mục và Cài đặt ở đáy. Mỗi màn cũ có một chỗ mới, không mất dữ liệu nào:

| Mục mới | Nhận từ |
|---|---|
| Phiên | Agent Hub "Phiên làm việc", cây Dự án |
| Việc | Agent Hub "Điều hành", "Hoạt động", "Kết quả", "Bảng việc" |
| Tài khoản | Claude Desktop, Claude Code, Codex, Antigravity, nhiều phiên bản, "Hạn mức", Dịch vụ API Codex |
| Trình duyệt | Trình duyệt AI |
| Tiện ích | "Tiện ích và MCP" |
| Cài đặt | Cài đặt, Nhật ký, sao lưu, Giới thiệu |

Chi tiết ít dùng của tài khoản (nhãn, ghi chú, đường dẫn, khoá API) nằm trong ngăn kéo mở từ thẻ, không bày sẵn. **[Claude quyết]**

## Hình thức

- Biến CSS tiền tố `--l-`, đặt ở `:root` để lớp portal ra `document.body` cũng nhận. Giá trị theo bản mẫu, kiểu `lua`, đủ tối và sáng; mặc định tối. Chọn sáng/tối theo thuộc tính `data-theme` sẵn có trên `<html>`.
- Chữ: Segoe UI Variable, chỉ 400 và 600. Thang: 12, 12.5, 14, 15, 20, 28 px. Không nhỏ hơn 12 px.
- Bo góc: thẻ 16, bảng nổi 20, nút 11, hàng 11. Vùng bấm cao tối thiểu 36 px.
- Dải lụa `#7A4DF0 → #D65CC6 → #FF8A70` chỉ cho hai việc: AI đang làm, và thanh hạn mức. Không tô nền nút hay tiêu đề.
- Cam và đỏ chỉ khi cần người dùng. Không truyền ý bằng riêng màu: luôn có chữ.
- Tương phản: chữ thường ≥ 4,5:1 trên nền thật của nó.

## Chuyển động

- `--l-spring: cubic-bezier(.2,.88,.24,1)`, `--l-out: cubic-bezier(.16,1,.3,1)`.
- Phản hồi khi bấm 120–140 ms, công tắc và viên trượt 240–280 ms, mở bảng nổi 300 ms (đóng 160 ms), chuyển trang 220 ms trồi 10 px.
- Đứng yên là dừng hẳn: chỉ dải lụa "đang làm" chạy lặp, và dừng khi xong việc hoặc khi cửa sổ bị ẩn.
- "Giảm chuyển động" (`html[data-reduced-motion=true]`) và `prefers-reduced-motion` tắt chuyển động nhưng giữ bóng và kính. Quy tắc cũ ở `src/styles/base.css:247-322` tắt cả bóng lẫn mờ, phải thu lại khi ghép.

## Giới hạn hiệu năng

- `backdrop-filter` chỉ ở bảng nổi, hộp thoại và ô tìm nhanh; tối đa 2 lớp mờ cùng lúc. Thẻ, cột phiên, khung hội thoại chỉ dùng màu trong suốt, không làm mờ.
- Chỉ chạy hiệu ứng trên `transform` và `opacity`.
- `prefers-reduced-transparency`: thay kính bằng nền đặc.
- Khi ghép xong, đo trên bản cài: đứng yên không có khung nào được vẽ, CPU của app khi nghỉ không cao hơn bản 2.x.

## Bộ thành phần nền

Thư mục mới `src/ui/`, mỗi thành phần một tệp, tên tiếng Anh theo mã sẵn có, chữ hiển thị do nơi gọi truyền vào. Không có phụ thuộc mới.

`Button` (primary, soft, quiet, danger), `Switch`, `Segmented`, `Card`, `Row`, `Meter`, `SilkStrip`, `Popover`, `Dialog`, `Drawer`, `Toast`, `Rail`, `CommandPalette`.

- `Popover`, `Dialog`, `Drawer`, `CommandPalette`: đóng bằng Esc và bấm ngoài, trả tiêu điểm về nút đã mở, giữ tiêu điểm bên trong khi là hộp thoại.
- `Segmented`, `Switch`, `Rail`: dùng được bằng bàn phím, có vai trò ARIA đúng.

## Thứ tự làm

1. Bộ nền `src/ui/`, toàn tệp mới. Làm được ngay, song song Gói 1 và 2.
2. Khung app: `App.tsx`, thanh bên, tiêu đề, ô tìm nhanh. Sau khi Gói 2 đợt 2.3 xong.
3. Phiên và Việc. 4. Tài khoản. 5. Trình duyệt, Tiện ích, Cài đặt.
6. Gỡ CSS cũ không còn ai dùng.

Mỗi bước 2–5: ảnh trước/sau cho chủ xem rồi mới gộp.
