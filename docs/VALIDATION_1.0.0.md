# Kiểm chứng bản đầu DNMINH AI Workspace

Ngày thực hiện: 30/11/2026. Baseline kế thừa: `8908720b345e8a4395b02c91c353b672e141293d` của DNMINH AI Desktop. Phiên bản sản phẩm mới: `1.0.0`.

## Kiểm tra ban đầu trong môi trường phát triển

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

Mã ứng dụng đã được kiểm tra tại commit [`0f4eba6fafc59210a388127ea517820058fe1f3d`](https://github.com/minhdn-del/dnminh-ai-workspace/commit/0f4eba6fafc59210a388127ea517820058fe1f3d), trong [lượt CI Windows 46406524535](https://github.com/minhdn-del/dnminh-ai-workspace/actions/runs/46406524535), ngày 30/11/2026.

| Phạm vi trên Windows x64 | Kết quả đã xác nhận |
| --- | --- |
| TypeScript | Đạt |
| Toàn bộ test frontend | 2.537 đạt, 0 lỗi, 0 bỏ qua |
| Build giao diện production | Đạt |
| Giao diện AI Browser trong Chromium | 10 nhóm tình huống đạt, 0 lỗi runtime chưa xử lý |
| `cargo check --locked -p cockpit-tools` | Đạt với toàn bộ mã ứng dụng Windows |
| Rust core | 268 đạt, 0 lỗi, 1 bài kiểm tra thủ công được bỏ qua |
| Harness OAuth Google core/desktop | 26 đạt, 0 lỗi |
| Nhóm hồi quy desktop Windows đã chọn | 107 đạt, 0 lỗi, 0 bỏ qua; gồm 11 test AI Browser |

Bài core được bỏ qua là smoke test sửa chỉ mục Codex cục bộ vốn dành cho chạy thủ công. Không cộng lặp một test subprocess của phép kiểm tra khóa tiến trình vào tổng 268. Các test desktop bao gồm đối số khởi chạy, nhận diện tiến trình/cửa sổ, UUID và cách ly đường dẫn, lưu trữ, thao tác đồng thời, URL, archive, phiên bản registry và xử lý dữ liệu hỏng; đồng thời kiểm tra giao thức mở app và vùng dữ liệu updater riêng.

Bài UI dùng Chromium thật trên Windows, nhưng command native được giả lập và không đăng nhập ChatGPT. Một lỗi chờ giao diện của lượt CI trước đã được sửa bằng điều kiện chờ hồ sơ được chọn và form đã đóng; toàn bộ kiểm tra cách ly dữ liệu vẫn được giữ. Bài UI cũng đã đạt trong môi trường phát triển ở tốc độ CPU bình thường và khi giả lập CPU chậm gấp 4 lần.

[Workflow của repository](https://github.com/minhdn-del/dnminh-ai-workspace/actions/workflows/dnminh-windows.yml) đã hoàn tất thành công cả hai job kiểm thử và đóng gói cho commit trên. Job đóng gói xác nhận có đúng một bộ cài NSIS `.exe` và một bộ cài MSI `.msi`, cả hai không rỗng, rồi tạo `SHA256SUMS.txt` và upload artifact.

### Bộ cài đã tạo

- Artifact: **DNMINH-AI-Workspace-Windows-x64-unsigned** — ID `15375611796`.
- Kích thước ZIP: **98.388.731 byte**; được tạo ngày 30/11/2026. Thời hạn lưu artifact hiện tại: 28/02/2027.
- NSIS: `DNMINH AI Workspace_1.0.0_x64-setup.exe`.
- MSI: `DNMINH AI Workspace_1.0.0_x64_en-US.msi`.
- Các bộ cài nằm dưới `target/x86_64-pc-windows-msvc/release/bundle/nsis/` và `msi/` trong artifact; `SHA256SUMS.txt` nằm trong thư mục `bundle/`.
- Artifact cũng đi kèm `NOTICE.md` và giấy phép font. Đây là bộ cài chưa ký số; chưa kiểm chứng thao tác cài đặt và đăng nhập bằng tài khoản thật.

Mở [lượt build thành công](https://github.com/minhdn-del/dnminh-ai-workspace/actions/runs/46406524535), chọn artifact có tên trên để tải. SHA-256 của toàn bộ archive do GitHub trả về là:

```text
ab5ae9719133a17bb2b50042f4fe746a6690d5be2516163c047c823c389c322e
```

Digest này xác nhận toàn bộ ZIP, khác với các hash riêng của `.exe` và `.msi` trong `SHA256SUMS.txt`. Báo cáo này được cập nhật sau CI; mã ứng dụng và bộ cài đã kiểm chứng vẫn là commit `0f4eba6fafc59210a388127ea517820058fe1f3d`.

## Chưa được xác nhận bằng tài khoản thật

Các bước sau vẫn thuộc nghiệm thu tương tác trên Windows: đăng nhập email/Google/SSO; hai tài khoản giữ đúng session sau restart; upload/download/clipboard; microphone và voice; Projects/GPTs; xử lý popup; focus cửa sổ khi có nhiều màn hình; streaming khi chuyển tài khoản; đo cold launch, warm switching p50/p95 và RAM/CPU ở 1/3/5 hồ sơ.

Chưa công bố số đo chứng minh tốc độ ngang Chrome. Mục tiêu p95 dưới 200ms cho chuyển cửa sổ trong tài liệu thiết kế là mục tiêu, không phải kết quả đã đo. Thông báo `opened` chỉ xác nhận yêu cầu mở và cửa sổ thuộc profile, không xác nhận đăng nhập hay URL tải xong.
