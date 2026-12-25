# DNMINH Care

App giữ cho laptop Windows nhẹ và gọn. Một file `.exe` khoảng 2 MB, viết hoàn toàn bằng Rust, không dùng trình duyệt nhúng, không kết nối mạng, không quảng cáo.

## Cài

Mở `DNMINH-Care-Setup.exe`, bấm **Cài đặt**. Không cần quyền quản trị. File chưa ký số nên Windows có thể hỏi: chọn **More info** rồi **Run anyway**.

Gỡ trong **Settings › Apps** của Windows. File đã sắp xếp vẫn ở nguyên chỗ mới.

## Làm được gì

| Mục | Việc |
| --- | --- |
| **Tổng quan** | RAM, ổ đĩa, pin, CPU và vài việc nên làm ngay |
| **Hiệu năng** | Số đo từng giây: tải và xung nhịp CPU, tải, bộ nhớ và nhiệt độ từng card đồ họa, RAM, tốc độ đọc ghi ổ đĩa, tốc độ mạng, nhiệt độ CPU và SSD. Thẻ Pin và nguồn điện: sức khỏe pin và ổ SSD, chế độ nguồn, app dùng CPU nhiều nhất |
| **Bộ nhớ** | Theo dõi mức dùng RAM và tín hiệu thiếu bộ nhớ từ Windows. Ưu tiên app nền đang nghỉ và đo lại RAM sau khi thu gọn. |
| **Chạy ngầm** | App nền không cần thiết và app nền ngốn CPU kéo dài; mỗi app tốn bao nhiêu giây CPU lúc mở máy, tắt một lần hoặc bỏ khỏi khởi động cùng Windows |
| **Dung lượng** | Bản đồ và danh sách theo ổ, tăng trưởng, file lớn và file trùng, dọn rác. Có thể so trong một ổ hoặc giữa các ổ cục bộ. |
| **Sắp xếp** | Xếp thư mục tải về theo việc, không theo loại tệp: tám thư mục lớn có màu riêng, bên trong chia theo cont, theo sản phẩm, theo hạng mục. Xem trước từng mục kèm lí do, không chắc thì để ở Chờ xếp. Có lịch sử hoàn tác. |
| **Ứng dụng** | App lâu không dùng, app chiếm nhiều chỗ nhất và dung lượng từng app |
| **Dock** | Lụa Dock đang chạy thế nào và các cài đặt hay dùng của nó: kính cho menu Start, tông và độ đậm của kính, ô CPU và RAM, tự lặn |

Khi đã thu xuống khay, app chỉ nhắc khi có chuyện đáng biết: ổ sắp đầy hoặc báo sắp hỏng, một app phình nhanh bất thường, một app nền ngốn CPU suốt mười lăm phút, hoặc có app vừa tự thêm mình vào khởi động cùng Windows. Tắt được trong Cài đặt.

## Thay đổi trong 1.6.1

- **Không còn nhiệt độ CPU sai.** Có máy báo cho Windows mãi một số cố định (10°C), nghỉ hay chạy nặng đều vậy. App nay bỏ số đó và trang Hiệu năng ghi rõ máy không báo nhiệt độ CPU.

## Thay đổi trong 1.6.0

- **Trang Dock.** Xem Lụa Dock đang chạy bản nào, tốn bao nhiêu RAM, kính menu Start bật hay đang tạm tắt vì sao, và đổi ngay các cài đặt hay dùng. Care hỏi Dock qua lệnh của chính nó, chỉ khi trang đang mở; máy không có Lụa Dock thì trang nói rõ như vậy.
- **Làm ngay ở Tổng quan.** Dọn rác, đóng app nền không cần và khởi động lại làm được ngay trên dòng gợi ý. Việc cần xem trước vẫn dẫn tới đúng trang.
- **Pin nằm trong Hiệu năng**, thành thẻ Pin và nguồn điện. `--page power` vẫn mở đúng chỗ.
- **Trang Hiệu năng không còn khựng trên máy hai card.** Hỏi số của card rời đúng lúc nó vừa bật dậy từng làm cửa sổ đứng tới gần một giây. App nay chỉ hỏi khi card đã thức hẳn, không tự đánh thức nó, và ghi "đang ngủ" khi card tắt.
- **Sắp xếp chừa đúng thứ đang dùng.** App hỏi lại "đang được dùng làm app" ngay trước khi dời từng mục, không chỉ lúc lập kế hoạch. Nhóm Để yên cho xem từng mục được chừa lại và lí do.

## Thay đổi trong 1.5.1

- **Xếp không cần mở cửa sổ.** `--sort-apply [--all] [--keep-dupes] [--report <tệp.json>]` làm đúng việc của nút Xếp và in ra bản tóm tắt JSON; `--sort-undo <mã nhật ký | last>` trả trọn một lượt về chỗ cũ. Cả hai và `--sort-plan` nhận `--sort-root <thư mục>` để làm trên một thư mục khác thay cho Downloads (khi đó không hỏi trình duyệt, chỉ mở các hộp đến nêu bằng `--inbox <thư mục>`, lặp được). Mã thoát 0 là xong, 1 là có bước lỗi, 2 là thiếu tham số.
- **Lượt xếp không cửa sổ không xoá gì.** Bản trùng hẳn nội dung vào `Chờ xếp\Bản trùng`, bộ cài của app đã cài vào `Chờ xếp\Bộ cài đã cài`, giữ nguyên tên; tệp tải dở, tệp rỗng để nguyên chỗ. Gặp bước Windows từ chối (không phải vì tệp đang mở) thì dừng, phần đã làm hoàn tác được.
- **Luật chặt hơn.** Bảng tính không có chữ nào nói về việc thì vào Chờ xếp kèm gợi ý, không còn bị đoán là báo cáo; chữ quá chung như "kế hoạch", "danh sách" cũng vậy. Ảnh có chữ manifest không còn là chứng từ; phần mềm tải từ trang hải quan về đúng Phần mềm cài máy; trang cơ quan nhà nước chỉ tính cho giấy tờ.

## Thay đổi trong 1.5.0

- **Xếp theo mảng việc.** Thay cho các thư mục theo loại tệp là một cây cố định: Hồ sơ nhập khẩu, Hệ thống & App, AI, Công ty & giấy tờ, Phần mềm cài máy, Ảnh, Video, Cá nhân và Chờ xếp. Mỗi quyết định có một dòng "vì sao"; luật nào không đủ chắc thì mục đó vào Chờ xếp chứ không đoán.
- **Bộ luật là dữ liệu.** Luật chung nằm sẵn trong app (số cont đúng số kiểm tra ISO 6346, từ khoá chứng từ, ký hiệu hoá đơn điện tử, trang đã tải, đuôi tệp, ruột gói nén). Tên riêng của bạn (cửa hàng, sản phẩm tự làm, nhà cung cấp, trang nội bộ) đặt trong `areas.json` ở thư mục dữ liệu; mẫu có ở `tests/areas-mau.json`.
- **Thư mục đi cả khối.** Thư mục được xếp theo tên, tên không đủ thì theo đa số mục bên trong, và không bao giờ bị xé lẻ. Gói nén đi cùng thư mục đã giải nén và tệp mã kiểm của nó; hoá đơn PDF đi cùng tệp XML.
- **Gom phiên bản.** Mỗi sản phẩm giữ ba bản cài mới nhất ở "Bản cài", bản cũ hơn sang "Bản cũ". Không xoá gì.
- **Nhiều nơi tải về, một cây.** Thư mục tải về của Chrome, Edge, Cốc Cốc, Brave (đọc từ cài đặt của từng profile) và các thư mục do bản trước tạo được mở ra xếp vào cùng một cây; thư mục cũ rỗng thì vào Thùng rác.
- **Icon màu.** Mỗi thư mục lớn một màu và một hình, thư mục con cùng màu; icon nằm ngay trong thư mục nên vẫn còn khi gỡ app. Đặt icon là một bước có ghi nhật ký và hoàn tác được.
- **Thư mục của app chat** (Telegram Desktop, Zalo Received Files...) không bao giờ được mở, kể cả để đếm.
- **Chạy khô.** `dnminh-care.exe --sort-plan <tệp.json> [--all]` ghi bảng "từ đâu, về đâu, vì sao" của thư mục Downloads ra tệp, không mở cửa sổ và không chuyển gì. `--all` tính cả tệp mới tải.

## Thay đổi trong 1.4.1

- Lụa Dock (`LuaDock.exe`) được coi là công cụ thường trú: Care không ghìm nó ở chế độ tiết kiệm điện, không thu gọn RAM của nó và không gợi ý đóng. Vẫn đóng tay được, và vẫn báo nếu nó chạy nền ngốn CPU kéo dài.

## Thay đổi trong 1.4.0

- Sắp xếp thủ công trong Downloads còn xem một cấp thư mục nén và thư mục tải về như File nén, Compressed, Chrome Download. Các đề xuất từ đây chỉ di chuyển file. Duyệt lại trước khi áp dụng. Mặc định file mới có một ngày chờ.
- Care đọc tên thành viên ZIP và RAR 4/5 tại máy, không giải nén. Nếu thiếu dấu hiệu rõ, Care dựa vào tên ngoài và quy tắc sẵn có. Khoá tên thành viên bằng mật khẩu hoặc gói vượt giới hạn đọc có thể làm giảm độ chính xác.
- Dung lượng tạo lịch sử mới cho ổ cục bộ trong growth-local.json. Bản đồ và Danh sách dùng cùng kết quả. Danh sách hiện file từ 16 MB và thư mục từ 48 MB theo dung lượng đo được.
- File lớn & trùng lưu lựa chọn ổ. Bộ so sánh lọc phạm vi trước khi đọc nội dung. Các bản trùng được so lại từng byte trước khi chuyển bản thừa vào Thùng rác.

## Nguyên tắc

- Hai file chỉ bị coi là trùng khi toàn bộ nội dung khớp nhau, không chỉ tên và kích thước; bản thừa chỉ được bỏ khi bản kia vẫn còn nguyên.
- File cá nhân chỉ vào Thùng rác, không bao giờ bị xóa hẳn. Mỗi lần sắp xếp đều được ghi lại từng bước để hoàn tác.
- Không đụng vào Windows, driver, bảo mật và bộ gõ.
- Nút Tối ưu chỉ thu gọn ứng dụng đang nghỉ. Mức RAM ước tính được giới hạn bởi cả độ tăng bộ nhớ khả dụng toàn máy và mức giảm ở các tiến trình đã xử lý.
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
