# DNMINH Care

App giữ cho laptop Windows nhẹ và gọn. Một file `.exe` khoảng 2 MB, viết hoàn toàn bằng Rust, không dùng trình duyệt nhúng, không kết nối mạng, không quảng cáo.

## Cài

Mở `DNMINH-Care-Setup.exe`, bấm **Cài đặt**. Không cần quyền quản trị. File chưa ký số nên Windows có thể hỏi: chọn **More info** rồi **Run anyway**.

Gỡ trong **Settings › Apps** của Windows. File đã sắp xếp vẫn ở nguyên chỗ mới.

## Làm được gì

| Mục | Việc |
| --- | --- |
| **Tổng quan** | RAM, ổ đĩa, pin, CPU và vài việc nên làm ngay |
| **Hiệu năng** | Số đo từng giây: tải và xung nhịp CPU, tải, bộ nhớ và nhiệt độ từng card đồ họa, RAM, tốc độ đọc ghi ổ đĩa, tốc độ mạng, nhiệt độ CPU và SSD |
| **Bộ nhớ** | Trả lại RAM từ app đang nghỉ, tự làm khi vượt ngưỡng, chỉ ra app ngốn RAM tăng dần; nói thẳng khi máy thường xuyên thiếu RAM |
| **Chạy ngầm** | App nền không cần thiết và app nền ngốn CPU kéo dài; mỗi app tốn bao nhiêu giây CPU lúc mở máy, tắt một lần hoặc bỏ khỏi khởi động cùng Windows |
| **Dung lượng** | File và thư mục đang phình dần, bản đồ ổ đĩa, file lớn và bản trùng của chúng, file rác, ngày ổ đĩa sẽ đầy; đo nhanh cả ổ trong vài giây bằng cách đọc thẳng bảng file của ổ |
| **Sắp xếp** | Phân loại Downloads, Desktop và thư mục Zalo, Telegram khi chúng bừa; gom bản trùng và file không còn cần; hoàn tác được |
| **Ứng dụng** | App lâu không dùng và dung lượng từng app |
| **Pin** | Sức khỏe pin và ổ SSD, app tốn điện, chế độ nguồn |

Khi đã thu xuống khay, app chỉ nhắc khi có chuyện đáng biết: ổ sắp đầy hoặc báo sắp hỏng, một app phình nhanh bất thường, một app nền ngốn CPU suốt mười lăm phút, hoặc có app vừa tự thêm mình vào khởi động cùng Windows. Tắt được trong Cài đặt.

## Nguyên tắc

- Hai file chỉ bị coi là trùng khi toàn bộ nội dung khớp nhau, không chỉ tên và kích thước; bản thừa chỉ được bỏ khi bản kia vẫn còn nguyên.
- File cá nhân chỉ vào Thùng rác, không bao giờ bị xóa hẳn. Mỗi lần sắp xếp đều được ghi lại từng bước để hoàn tác.
- Không đụng vào Windows, driver, bảo mật và bộ gõ.
- Chỉ thu gọn RAM của app đang nghỉ. Windows nén phần đó trong khoảng hai giây; app đợi xong rồi mới báo số đo được. Không xóa bộ nhớ đệm của Windows, vì làm vậy máy chậm hơn.
- App nền đang nghỉ chạy ở chế độ tiết kiệm điện của Windows và trở lại bình thường ngay khi được mở.
- Chạy với quyền thường. Chỉ hỏi quyền quản trị cho đúng một thao tác khi cần.
- Nhiệt độ và các số đo được đọc theo cách Task Manager đọc, không cài driver. Máy không công bố số nào thì app không hiện số đó, không đoán.
- Đo nhanh đọc bảng file (MFT) của ổ NTFS, việc Windows chỉ cho phép khi có quyền quản trị. Phần chạy với quyền đó chỉ mở ổ để đọc, và chỉ trả về những gì chính người dùng xem được khi tự mở từng thư mục.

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
