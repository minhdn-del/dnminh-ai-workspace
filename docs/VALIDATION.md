# Kiểm chứng bản đầu DNMINH AI Workspace

Ngày thực hiện: 30/11/2026. Baseline kế thừa: `8908720b345e8a4395b02c91c353b672e141293d` của DNMINH AI Desktop. Phiên bản sản phẩm mới: `1.0.0`.

## Đã chạy trong môi trường phát triển

| Phạm vi | Kết quả |
| --- | --- |
| `npm run typecheck` | Đạt |
| `npm test` | 2.532 test đạt, 0 lỗi |
| `npm run build` | Đạt; AI Browser được tách thành chunk tải khi mở trang |
| `cargo test --locked --manifest-path tests/ai-browser-core/Cargo.toml` | 19 test đạt, 0 lỗi; 10 test mới và 9 test atomic-write kế thừa |
| `cargo check --locked --tests --target x86_64-pc-windows-msvc --manifest-path tests/ai-browser-core/Cargo.toml` | Đạt; kiểm tra biên dịch mã Windows thực với `windows 0.58` và `sysinfo 0.33` |
| `cargo test --locked -p cockpit-core --no-default-features modules::oauth -- --test-threads=1` | 12 test đạt, 0 lỗi; biên dịch target test của core thật |
| `cargo test --locked --manifest-path tests/google-oauth-core/Cargo.toml -- --test-threads=1` | 26 test đạt, 0 lỗi; kiểm tra mã OAuth core và desktop thật với dữ liệu giả lập, không dùng thông tin đăng nhập |
| `node scripts/test-ai-browser-ui.cjs` với Chromium tạm thời | Đạt; không có lỗi runtime chưa xử lý |
| `git diff --check` và áp patch lên đúng baseline | Đạt |

Fixture giao diện dùng trang React và CSS thật, chỉ giả lập biên command native. Các thao tác đã chạy gồm tạo/sửa hồ sơ, cố định loại trình duyệt, ghim/bỏ ghim, bấm mở liên tiếp, chuyển mode mở, lỗi và thử lại, lưu trữ/khôi phục, kiểm tra URL, chống kết quả bất đồng bộ ảnh hưởng draft của hồ sơ khác, retry danh sách và layout 900px. Hồ sơ trên ảnh README là dữ liệu minh họa của fixture.

## Windows CI

[Workflow của repository](https://github.com/minhdn-del/dnminh-ai-workspace/actions/workflows/dnminh-windows.yml) kiểm tra toàn app và tạo bộ cài Windows x64. Khi tải bộ cài, kiểm tra trạng thái của đúng commit trên GitHub Actions. Kết quả phát triển phía trên không thay thế trạng thái của lượt CI đó.

## Chưa được xác nhận bằng tài khoản thật

Các bước sau vẫn thuộc nghiệm thu tương tác trên Windows: đăng nhập email/Google/SSO; hai tài khoản giữ đúng session sau restart; upload/download/clipboard; microphone và voice; Projects/GPTs; xử lý popup; focus cửa sổ khi có nhiều màn hình; streaming khi chuyển tài khoản; đo cold launch, warm switching p50/p95 và RAM/CPU ở 1/3/5 hồ sơ.

Chưa công bố số đo chứng minh tốc độ ngang Chrome. Mục tiêu p95 dưới 200ms cho chuyển cửa sổ trong tài liệu thiết kế là mục tiêu, không phải kết quả đã đo. Thông báo `opened` chỉ xác nhận yêu cầu mở và cửa sổ thuộc profile, không xác nhận đăng nhập hay URL tải xong.
