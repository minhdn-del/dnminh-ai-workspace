# DNMINH Care

App giữ cho laptop Windows nhẹ và gọn. Một file `.exe` khoảng 2 MB, viết hoàn toàn bằng Rust, không dùng trình duyệt nhúng, không kết nối mạng, không quảng cáo.

## Cài

Mở `DNMINH-Care-Setup.exe`, bấm **Cài đặt**. Không cần quyền quản trị. File chưa ký số nên Windows có thể hỏi: chọn **More info** rồi **Run anyway**.

Gỡ trong **Settings › Apps** của Windows, hoặc trong mục Ứng dụng của chính app.

## Làm được gì

| Mục | Việc |
| --- | --- |
| **Tổng quan** | RAM, ổ đĩa, pin, CPU và vài việc nên làm ngay |
| **Bộ nhớ** | Trả lại RAM từ app đang nghỉ, tự làm khi vượt ngưỡng, chỉ ra app ngốn RAM tăng dần |
| **Chạy ngầm** | App nền không cần thiết, tắt một lần hoặc bỏ khỏi khởi động cùng Windows |
| **Dung lượng** | File và thư mục đang phình dần, file rác, file lớn, ngày ổ đĩa sẽ đầy |
| **Sắp xếp** | Phân loại Downloads và Desktop, gom bản trùng và file không còn cần, hoàn tác được |
| **Ứng dụng** | App lâu không dùng và dung lượng từng app |
| **Pin** | Sức khỏe pin, app tốn điện, chế độ nguồn |

## Nguyên tắc

- File cá nhân chỉ vào Thùng rác, không bao giờ bị xóa hẳn. Mỗi lần sắp xếp đều được ghi lại từng bước để hoàn tác.
- Không đụng vào Windows, driver, bảo mật và bộ gõ.
- Chỉ trả lại RAM của app đang nghỉ và báo đúng số đo được. Không xóa bộ nhớ đệm của Windows, vì làm vậy máy chậm hơn.
- App nền đang nghỉ chạy ở chế độ tiết kiệm điện của Windows và trở lại bình thường ngay khi được mở.
- Chạy với quyền thường. Chỉ hỏi quyền quản trị cho đúng một thao tác khi cần.

Dữ liệu của app nằm trong `%LOCALAPPDATA%\DNMINH Care`.

## Phát triển

```sh
cargo test                                          # phần lõi, chạy trên mọi hệ điều hành
cargo build --release                               # trên Windows
cargo build --target x86_64-pc-windows-gnu          # từ Linux, cần mingw-w64
cargo run --features demo                           # dữ liệu mẫu để xem giao diện
```

File cài chính là app với tên có chữ `setup`. `tests/smoke.ps1` cài, mở từng trang, đo RAM và CPU, sắp xếp thử rồi gỡ; GitHub Actions chạy nó trên Windows thật mỗi khi mã thay đổi.

```
src/core   luật phân loại, sắp xếp, đánh giá app, theo dõi file phình (không phụ thuộc Windows)
src/sys    lớp gọi Windows
src/ui     bộ công cụ giao diện Direct2D
src/app    cửa sổ, các trang, khay hệ thống, bộ cài
```
