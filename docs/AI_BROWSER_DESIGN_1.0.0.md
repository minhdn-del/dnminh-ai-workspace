# AI Browser — thiết kế và nghiệm thu

Ngày đối chiếu source và tài liệu: **30/11/2026**.

## 1. Quyết định triển khai

DNMINH AI Workspace quản lý tập trung các hồ sơ ChatGPT, rồi mở ChatGPT bằng **Chrome hoặc Edge đã cài trên Windows**, trong cửa sổ ứng dụng riêng của trình duyệt. Người dùng chọn tài khoản trong DNMINH và sử dụng giao diện gốc tại `https://chatgpt.com/`.

Đây là phạm vi phiên bản đầu: **quản lý trong DNMINH, trò chuyện trong cửa sổ trình duyệt riêng**. Nội dung chat chưa nằm trong một panel nhúng của cửa sổ Tauri. Chế độ nhúng là một hạng mục tiếp theo, có điều kiện nghiệm thu riêng; không nên trình bày màn hình mô phỏng panel nhúng như chức năng đã có.

Lựa chọn này phù hợp với ưu tiên sử dụng đầy đủ ChatGPT và giữ cách hoạt động gần với Chrome thông thường: trình duyệt thực tế chịu trách nhiệm render trang, đăng nhập, cookies, tải tệp, media và kết nối trực tiếp tới dịch vụ. DNMINH không dựng lại giao diện chat, không chuyển từng token phản hồi qua React/Rust và không đặt một proxy chat mới trên đường truyền. Đây là cơ sở thiết kế để giảm phần việc phát sinh, **chưa phải kết quả đo hiệu năng hay cam kết mọi tính năng đều tương thích**.

Các khác biệt cần nói rõ trong giao diện và tài liệu:

- Một hồ sơ trong DNMINH là một môi trường trình duyệt có tên; nó không tự chứng minh người dùng đã đăng nhập đúng email ChatGPT.
- Trạng thái cửa sổ đang mở không đồng nghĩa với trạng thái đã đăng nhập, gói Plus/Pro/Business hay hạn mức còn lại.
- Kết quả mở bookmark báo yêu cầu đã gửi tới browser và có cửa sổ thuộc profile, không xác nhận URL đã tải xong. DNMINH không đọc nội dung trang để kiểm tra kết quả tải.
- Lần đầu mở hồ sơ mới, người dùng đăng nhập trực tiếp trên trang ChatGPT. Hồ sơ không tự lấy phiên đăng nhập từ các hồ sơ Chrome cũ.
- Phiên có thể được giữ qua lần khởi động nếu cookie còn hiệu lực. ChatGPT hoặc nhà cung cấp đăng nhập có thể yêu cầu xác thực lại.
- Tốc độ sinh câu trả lời phụ thuộc cả mạng, model và dịch vụ. Ứng dụng chỉ kiểm soát phần mở, chọn và quản lý cửa sổ trên máy.

## 2. Nguồn gốc repository và kết quả kiểm tra nền tảng

Workspace được khởi tạo thành repository độc lập từ bản DNMINH AI Desktop tại commit [`8908720b345e8a4395b02c91c353b672e141293d`](https://github.com/minhdn-del/dnminh-ai-desktop/tree/8908720b345e8a4395b02c91c353b672e141293d), nhánh `dnminh/windows-build`. Repository độc lập không đồng nghĩa toàn bộ mã được viết mới: bản nền tiếp tục kế thừa Cockpit Tools v1.5.5 cùng những thay đổi DNMINH trước đó. Giữ thông tin tác giả, giấy phép và ghi nhận nguồn trong [`NOTICE.md`](../NOTICE.md), cũng như các notice thành phần đi kèm.

Source nền đã có React, TypeScript, Tauri/Rust, Zustand và các module tài khoản/model. Chức năng AI Browser bổ sung một luồng riêng; cookie của trình duyệt không được đưa vào kho token Codex, Claude hoặc GitHub của các module kế thừa.

| Điểm kiểm tra trong source nền | Kết quả | Hệ quả đối với AI Browser |
| --- | --- | --- |
| `Cargo.toml` tại gốc | Rust workspace chứa `src-tauri`, `cockpit-core`, `cockpit-cli` | Lệnh Cargo chạy từ workspace dùng lockfile ở gốc |
| `Cargo.lock` tại gốc | `tauri = 2.10.3`, `wry = 0.54.4` | Dùng các phiên bản đã khóa khi build; không suy luận API từ tài liệu `latest` |
| `src-tauri/Cargo.toml` | Tauri đã bật `unstable`; có dependency Wry trực tiếp | Việc có feature không chứng minh luồng đăng nhập ChatGPT nhúng hoạt động |
| `src-tauri/src/modules/codex_pelican_preview.rs` | Có cách tạo Wry WebView cho preview | Là ví dụ nội bộ để tham khảo về lifecycle; chưa phải trình duyệt ChatGPT nhiều tài khoản |
| `src-tauri/capabilities/default.json` | Capabilities hiện chọn theo nhãn cửa sổ | Nếu thêm remote child webview, phải xem lại ranh giới quyền trước khi sử dụng chung cửa sổ |
| `package.json` | Có Electron trong devDependencies | Điều này không có nghĩa desktop runtime hiện tại là Electron |

Các giá trị trên ghi lại **bản nền đã kiểm tra**. Nếu sau này nâng dependency, cần cập nhật cả quyết định kỹ thuật và các kết quả nghiệm thu, không chỉ sửa số phiên bản trong bảng.

### Tauri 2.13 khác gì bản đang khóa?

[Tài liệu Tauri, đang hiển thị 2.13.0 tại thời điểm đối chiếu](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewBuilder.html) bổ sung hỗ trợ Windows cho `profile_identifier`: nhiều profile có dữ liệu riêng có thể dùng chung một data directory và browser process. Tài liệu yêu cầu WebView2 Runtime 101 trở lên; runtime cũ có thể bỏ qua cấu hình profile. `data_store_identifier` được ghi deprecated từ 2.13 và trước đó phục vụ macOS/iOS, không phải cách tách profile Windows có thể tự động áp vào source 2.10.3.

[API multiwebview](https://docs.rs/tauri/latest/x86_64-pc-windows-msvc/tauri/window/struct.Window.html#method.add_child) vẫn thuộc feature `unstable`. Tài liệu còn cảnh báo tạo webview trong command đồng bộ hoặc event handler trên Windows có thể deadlock; phải thiết kế phần tạo bất đồng bộ và quản lý bounds/lifecycle đúng cách. Vì vậy, phiên bản đầu không nâng toàn bộ Tauri chỉ để có profile nhúng.

## 3. Luồng sử dụng phiên bản đầu

1. Vào **AI Browser** trong DNMINH.
2. Tạo hồ sơ: đặt tên dễ nhớ, chọn Chrome hoặc Edge đã tìm thấy trên máy. Mỗi hồ sơ có một ID do backend sinh.
3. Mở hồ sơ. Ứng dụng khởi chạy browser với thư mục dữ liệu dành riêng cho hồ sơ và URL ChatGPT cố định.
4. Đăng nhập bằng phương thức được tài khoản hỗ trợ. Người dùng thao tác trực tiếp với trang đăng nhập chính thức.
5. Quay lại DNMINH để chọn hồ sơ khác. Với cửa sổ hợp lệ đang tồn tại, thao tác mở hồ sơ ưu tiên đưa cửa sổ đó ra trước; không tải lại trang chỉ vì người dùng chuyển tài khoản.
6. Có thể đặt bookmark gồm tên, URL cuộc trò chuyện và hồ sơ tương ứng. Bookmark chỉ lưu đường dẫn, không sao chép nội dung lịch sử chat.
7. Khi không dùng một hồ sơ nữa, chọn lưu trữ. Khi cần lại, khôi phục hồ sơ và mở lại.

Hồ sơ và bookmark thuộc cùng một registry metadata. Tên và màu chỉ giúp nhận diện; trước khi gửi thông tin nhạy cảm, email/workspace đang hiển thị trong chính ChatGPT mới là thông tin xác nhận tài khoản thực tế.

Ngoài cửa sổ app, UI có lựa chọn mở cửa sổ browser thông thường cho trường hợp cần thanh địa chỉ và điều khiển trình duyệt. Lựa chọn mode áp khi tạo cửa sổ mới. Khi đã có cửa sổ profile hợp lệ và không chỉ định URL mới, thao tác mở ưu tiên focus cửa sổ đang dùng, không đổi mode bằng cách đóng hoặc tải lại cửa sổ đó. Mở bookmark là yêu cầu URL rõ ràng và có thể tạo thêm cửa sổ thuộc cùng profile.

### Ý nghĩa của lưu trữ

**Lưu trữ hồ sơ là thay đổi metadata, không xóa dữ liệu trình duyệt.** Thao tác này đưa hồ sơ ra khỏi danh sách hoạt động và cho phép khôi phục. Cookies, cache, storage, bookmark và ID hồ sơ được giữ. Lưu trữ không phải đăng xuất và không được gọi là xóa vĩnh viễn.

Thao tác lưu trữ không ép đóng cửa sổ hoặc dừng câu trả lời đang chạy. Người dùng đóng cửa sổ từ chính trình duyệt khi muốn. Bản đầu không có lệnh tự xóa thư mục hồ sơ, kill toàn bộ Chrome/Edge hay đăng xuất tất cả tài khoản.

## 4. Cấu trúc triển khai

Các phần mới được tách theo trách nhiệm để có thể thay browser adapter sau này mà vẫn giữ metadata và giao diện quản lý.

| Đường dẫn | Trách nhiệm |
| --- | --- |
| `src-tauri/src/models/ai_browser.rs` | Kiểu dữ liệu profile, bookmark, browser và kết quả launch |
| `src-tauri/src/modules/ai_browser_profiles.rs` | Registry metadata, xác thực dữ liệu, tạo/cập nhật/lưu trữ/khôi phục hồ sơ |
| `src-tauri/src/modules/ai_browser_launcher.rs` | Tìm Chrome/Edge, tạo argument vector, mở và tái sử dụng cửa sổ hợp lệ |
| `src-tauri/src/modules/ai_browser_windows.rs` | Adapter Windows: tìm process, xác thực HWND và đưa cửa sổ profile ra trước |
| `src-tauri/src/commands/ai_browser.rs` | Các command Tauri cho UI nội bộ |
| `src-tauri/src/modules/mod.rs`, `models/mod.rs`, `commands/mod.rs`, `lib.rs` | Đăng ký module/command vào ứng dụng |
| `src/pages/AiBrowserPage.tsx` | Màn hình quản lý và mở hồ sơ |
| `src/pages/AiBrowserPage.css` | Kiểu trình bày theo hệ thống giao diện DNMINH |
| `src/services/aiBrowserService.ts` | Gọi các command có kiểu dữ liệu rõ ràng |
| `src/types/aiBrowser.ts` | Contract TypeScript của dữ liệu và phản hồi |
| `src/utils/aiBrowser.ts` | Chuẩn hóa dữ liệu đầu vào, kiểm tra bookmark và ánh xạ mã lỗi |
| `src/stores/createAiBrowserStore.ts`, `src/stores/useAiBrowserStore.ts` | Metadata trong bộ nhớ UI, chống thao tác mở trùng và snapshot cũ ghi đè kết quả mới |
| `src/locales/vi.json`, `src/locales/en.json` | Nội dung UI AI Browser và giải thích trạng thái/lỗi |
| `src/App.tsx` và cấu hình điều hướng | Thêm mục AI Browser và tải trang theo nhu cầu |
| `src-tauri/src/modules/ai_browser_profiles_tests.rs` | Test persistence, isolation metadata, URL/ID, archive và lỗi registry |
| `src/utils/aiBrowser.test.ts`, `src/stores/createAiBrowserStore.test.ts` | Test validation và các tình huống bất đồng bộ của store |
| `docs/AI_BROWSER_DESIGN.md` | Quyết định kỹ thuật, giới hạn và tiêu chí nghiệm thu |

Các command được đăng ký là `ai_browser_list_profiles`, `ai_browser_detect_browsers`, `ai_browser_create_profile`, `ai_browser_update_profile`, `ai_browser_open_profile`, `ai_browser_save_bookmark` và `ai_browser_remove_bookmark`. Update cho phép đổi tên, màu và trạng thái lưu trữ; browser không đổi. Mốc `created_at` và `last_opened_at` dùng Unix seconds. `last_opened_at` cũng cập nhật khi focus lại một cửa sổ; đó là lần sử dụng hồ sơ từ manager, không phải timestamp tin nhắn ChatGPT.

### Dữ liệu trên máy

Backend lấy gốc từ `app.path().app_local_data_dir()` của app identifier mới `com.dnminh.ai-workspace`, rồi tạo nhánh `ai-browser`. Registry nằm tại `ai-browser/profiles.json`; profile trình duyệt nằm tại `ai-browser/profiles/<profile-id>/<chrome|edge>/`. Đường dẫn dùng UUID canonical do app quản lý, không dùng tên hồ sơ người dùng nhập để ghép đường dẫn. Registry có khóa liên process, giới hạn đọc 8 MiB và ghi atomic; dữ liệu lỗi không được âm thầm thay bằng registry trống.

Mỗi hồ sơ gắn với một browser không đổi sau khi tạo; không dùng cùng một UDF cho cả Chrome và Edge. Registry v1 giới hạn 200 profile, 200 bookmark mỗi profile và dung lượng metadata 8 MiB; đây là giới hạn dữ liệu, không phải cam kết có thể mở đồng thời 200 browser trên một máy. Không ghi dữ liệu này vào repository hay thư mục source. Việc sao lưu metadata khác với sao lưu toàn bộ profile trình duyệt: metadata không chứa cookie, nhưng profile trên đĩa có thể chứa phiên đăng nhập và cần được bảo vệ như dữ liệu tài khoản.

V1 chọn UDF riêng cho từng hồ sơ để tách quyền sở hữu process/window rõ ràng và tránh đụng dữ liệu Chrome cá nhân. Đây có thể tốn RAM và thời gian khởi động hơn nhiều profile trong chung một browser process. [Microsoft mô tả sự khác biệt này đối với WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/multi-profile-support); không dùng một con số tiết kiệm RAM chưa đo để quảng bá v1. Nếu sau này chuyển sang shared UDF, phải giải quyết nhận diện cửa sổ theo profile và migration dữ liệu trước.

## 5. Đăng nhập và ranh giới quyền

### Không chuyển token hoặc cookie

AI Browser để trình duyệt tự quản lý phiên. Không đọc cơ sở dữ liệu cookies, không giải mã credential Chrome, không copy profile đang chạy, không lấy access token từ DOM và không đồng bộ session lên server. Tên hồ sơ DNMINH không thay thế danh tính trong ChatGPT.

Một phiên Chrome và một WebView2 có kho dữ liệu riêng. Mở Chrome để đăng nhập **không tự đăng nhập WebView2**. DNMINH không sở hữu callback OAuth của ChatGPT để nhận rồi phát lại phiên đăng nhập. Nếu embedded login bị chặn, fallback đúng là tiếp tục dùng tài khoản trong cửa sổ Chrome/Edge đó.

[Chính sách OAuth của Google](https://developers.google.com/identity/protocols/oauth2/policies#secure-browsers) không cho hướng yêu cầu OAuth vào embedded user-agent do developer kiểm soát; [hướng dẫn desktop của Google](https://developers.google.com/identity/protocols/oauth2/native-app#disallowed_useragent) mô tả lỗi `disallowed_useragent`. Việc đổi từ Tauri sang Electron không tự loại bỏ điều kiện này. Không giả mạo user-agent hay tắt bảo vệ trình duyệt để biến một trường hợp lỗi đăng nhập thành thành công giả.

OpenAI cũng ghi nhận JavaScript, cookies, phương thức xác thực và kiểm tra Cloudflare có thể ảnh hưởng đăng nhập trong [hướng dẫn đăng nhập ChatGPT](https://help.openai.com/en/articles/7426629-why-cant-i-log-in-to-chatgpt). Mở được landing page chưa phải test đăng nhập thành công.

### Client OAuth của những module kế thừa

Source nền có module Antigravity/Google tự thực hiện OAuth. Bản phân phối độc lập không được dùng client secret nhúng của tác giả cũ: các giá trị đó được gỡ khỏi snapshot xuất bản và luồng tương ứng cần cấu hình client do chủ sản phẩm quản lý. Module đọc `DNMINH_GOOGLE_OAUTH_CLIENT_ID`; `DNMINH_GOOGLE_OAUTH_CLIENT_SECRET` là tùy chọn cho luồng desktop và được bỏ khỏi token form nếu không có. Chỉ khi gọi một thao tác thuộc module này mà thiếu client ID, module trả lỗi `DNMINH_GOOGLE_OAUTH_NOT_CONFIGURED`; không tự chuyển về credential cũ và không chặn việc dùng AI Browser.

Định danh client nội bộ được suy ra từ client ID đã cấu hình. Token/metadata thuộc client khác hoặc client cũ cần xác thực lại, với lỗi `DNMINH_GOOGLE_OAUTH_REAUTHORIZE`; thay tên sản phẩm không biến refresh token của client cũ thành token của client mới. Các scope chuyên biệt của module có thể đòi hỏi nhà cung cấp cho phép hoặc bật quyền cho client riêng. Tạo một client trong Google Cloud không tự bảo đảm tài khoản mới được dùng tất cả API của module kế thừa; cần xác minh quyền và thực hiện OAuth thành công với client của chủ sản phẩm.

Điều này **khác với nút Continue with Google trên ChatGPT Web**: người dùng AI Browser đăng nhập trên website chính thức bằng Chrome/Edge; DNMINH không cần một Google OAuth client riêng cho thao tác đó. Thay đổi credential kế thừa không phải thay client đăng nhập ChatGPT, Codex hoặc GitHub. Khi xuất bản snapshot và diff, phần context hoặc dòng bị xóa cũng phải được kiểm tra để không vô tình đưa lại secret đã gỡ vào lịch sử repository mới.

### Luồng native chỉ nhận dữ liệu giới hạn

- Browser được chọn từ các cài đặt Chrome/Edge đã kiểm tra, không nhận đường dẫn executable hoặc chuỗi lệnh tùy ý từ tên profile.
- Dùng `Command` với từng argument, không ghép shell script. Tên có khoảng trắng hoặc ký tự đặc biệt chỉ là dữ liệu.
- URL mở từ metadata phải được parse rồi kiểm tra scheme và hostname. V1 chỉ quản lý URL HTTPS của ChatGPT; kiểm tra hostname chính xác để loại `chatgpt.com.example.org`, userinfo đánh lừa và scheme thực thi.
- Không bật remote debugging/CDP để thu thập dữ liệu chat hay điều khiển session. Không tắt sandbox, kiểm tra chứng chỉ hoặc bảo vệ web của trình duyệt.
- Chỉ focus cửa sổ khi xác nhận process đúng hồ sơ: PID/start time, executable và UDF phải khớp. PID có thể được hệ điều hành tái sử dụng; ID cửa sổ cũ không đủ chứng minh quyền sở hữu.
- I/O hoặc duyệt process chậm không chạy trực tiếp trên UI thread. Không giữ mutex registry trong khi chờ browser khởi động.

V1 dùng browser bên ngoài nên trang ChatGPT không có cầu gọi native command Tauri. Nếu phát triển embedded mode, phải xem lại [capabilities của Tauri](https://v2.tauri.app/security/capabilities/) và [quy tắc window/webview](https://v2.tauri.app/reference/config/#capability): quyền gán cho `windows: ["main"]` có thể áp cho mọi child webview của cửa sổ. UI nội bộ cần capability riêng; remote chat/auth content không được thừa hưởng quyền đọc file, shell, token hoặc credential của app.

### ChatGPT Web và API là hai loại tích hợp

[OpenAI tách billing ChatGPT và API](https://help.openai.com/en/articles/9039756-managing-billing-for-chatgpt-and-the-api-platform). [Conversations API](https://developers.openai.com/api/docs/guides/conversation-state) quản lý hội thoại tạo qua API; tài liệu này không cung cấp cầu truy cập lịch sử ChatGPT Web của người dùng. V1 mở website gốc để người dùng truy cập lịch sử, Projects và chức năng được tài khoản của họ hỗ trợ. Bookmark trong DNMINH không đồng nghĩa đồng bộ toàn bộ lịch sử.

## 6. Hiệu năng: mục tiêu và cách đo

Các số dưới đây là **mục tiêu đề xuất, chưa phải số đo**. Kết quả chỉ được ghi là đạt khi có bản build, cấu hình máy, phiên bản browser và log test tương ứng.

| Luồng | Mục tiêu thiết kế | Cách nghiệm thu |
| --- | --- | --- |
| Mở lại profile có cửa sổ hợp lệ | Focus cửa sổ, không reload/navigate | Đo từ click đến cửa sổ nhận focus; mục tiêu p95 dưới 200 ms trên máy chuẩn |
| Mở profile lạnh | Chi phí của app nhỏ so với chạy chính lệnh Chrome/Edge tương đương | So sánh median/p95 với baseline cùng máy, cùng UDF, cùng browser và URL; báo chênh lệch, không hứa một số giây cố định |
| Chuyển giữa profile | Giữ draft, vị trí cuộn và cuộc trò chuyện của cửa sổ cũ | Chuyển qua lại trong lúc nhập và lúc streaming; đối chiếu với browser bình thường |
| Đang chat/nhập/scroll | Browser render trực tiếp, không truyền nội dung qua UI DNMINH | Đo hoặc quan sát cùng bài test dài; nếu có giật phải tách chi phí browser và chi phí app |
| 1, 3, 5 tài khoản | Không khởi chạy mọi profile chỉ vì mở trang quản lý | Ghi tổng RAM/CPU của app và các process browser thuộc bài test |

### Protocol đo tối thiểu

1. Ghi OS build, CPU, RAM, màn hình/DPI, phiên bản Chrome/Edge, WebView2, bản build DNMINH và source commit. Dùng release build khi đánh giá trải nghiệm; không suy ra từ dev server.
2. Chạy baseline browser thông thường và bản app trên cùng máy, cùng đường mạng. Luân phiên thứ tự để giảm ảnh hưởng cache và thời điểm dịch vụ.
3. Tách lần mở đầu tiên, lần mở với disk cache đã có, và lần focus cửa sổ còn sống. Không trộn ba loại rồi gọi chung là tốc độ mở.
4. Dùng ít nhất 30 lần chuyển ấm cho mỗi cấu hình 1/3/5 tài khoản; báo median, p95 và số thất bại. Thử cold launch riêng, ghi rõ cỡ mẫu và độ dao động.
5. RAM/CPU tính toàn bộ cây process liên quan, không chỉ process Tauri. Ghi cả idle và khi có một câu trả lời đang stream.
6. Thời gian nhận token đầu tiên và token/giây chỉ là dữ liệu quan sát mạng/dịch vụ; không lấy một mẫu để kết luận shell làm model nhanh hơn.

V1 không tự sleep/hibernate hoặc đóng browser để giảm RAM. Browser có chính sách background riêng. Tương lai nếu có chế độ nhúng, [WebView2 `IsVisible`](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2controller.isvisible) và [`TrySuspend`](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_3#trysuspend) có thể giảm tài nguyên, nhưng suspend dừng timers/animation và không nên áp khi người dùng đang upload, dùng voice hoặc cần tác vụ tiếp tục. Cần bảo vệ trạng thái công việc trước khi tối ưu RAM.

## 7. Checklist nghiệm thu Windows thật

Đánh dấu kết quả theo **build và browser**, kèm lỗi hoặc bằng chứng. Các mục bên dưới là checklist chờ thực thi; một CI build xanh không tự biến chúng thành đã kiểm chứng.

| Nhóm | Bài test | Điều kiện đạt |
| --- | --- | --- |
| Cài đặt | Cài bản Windows sạch; thử máy có Chrome, chỉ Edge, không có browser hỗ trợ | Chọn đúng browser hoặc báo thiếu rõ ràng; không dùng nhầm runtime |
| Mở profile | Tạo tên tiếng Việt, khoảng trắng, emoji | Lưu/mở đúng; tên không làm thay đổi path/arguments |
| 1/3/5 tài khoản | Tạo và lần lượt mở 1, 3, 5 profile | Đúng account từng cửa sổ, không rò session, không tự mở các profile còn lại |
| Email login | Đăng nhập tài khoản có phương thức email phù hợp; hoàn thành bước xác thực nếu được yêu cầu | Flow hoàn tất trên trang chính thức; app không thu mật khẩu/OTP |
| Google login | Continue with Google, popup/redirect, trở về ChatGPT | Dùng đúng browser profile; không giả mạo UA hoặc chuyển cookie |
| Provider khác | Microsoft/Apple/SSO nếu tài khoản sử dụng | Ghi kết quả thực tế, không suy ra từ Google |
| Session | Đóng app, đóng browser, mở lại; sau đó khởi động lại Windows | Phiên còn hiệu lực được browser giữ; nếu hết hạn hiện login bình thường |
| Chọn tài khoản | Mở A, nhập draft/scroll, mở B, quay lại A | Cửa sổ A được focus, không reload, draft/scroll giữ nguyên trong khả năng của website |
| Streaming | Cho A stream câu trả lời, chuyển sang B rồi quay lại | Không có lệnh của app đóng/navigate A; ghi nhận hành vi browser/dịch vụ |
| Upload | Tệp, ảnh, clipboard ảnh, drag/drop nếu website hỗ trợ | Dialog và quyền đúng profile; tệp hoàn tất, không mắc focus |
| Download | Tải tệp được tạo trong chat | File tải được, app không nhầm đường dẫn hoặc chặn prompt browser |
| Voice | Cấp/từ chối microphone, bắt đầu/dừng voice, chuyển cửa sổ | Quyền và audio theo browser; ghi rõ tính năng nào khả dụng cho tài khoản |
| Projects | Mở project có sẵn, chat trong project, quay lại sau khi chuyển hồ sơ | Nội dung đúng workspace/account |
| Bookmark | Lưu URL chat, mở từ profile tương ứng, thử URL sai scheme/hostname | URL hợp lệ mở trong đúng profile; URL không hợp lệ bị từ chối |
| Nhiều cửa sổ | Mở bookmark khi profile đã mở | Hành vi mở thêm/focus được giải thích; không điều hướng mất draft của cửa sổ đang dùng |
| Archive | Lưu trữ profile đang mở, hiển thị archived, khôi phục | Registry thay đổi; dữ liệu còn; không kill cửa sổ; restore đúng ID/profile |
| Đóng/crash | Đóng browser trực tiếp; kết thúc process thử nghiệm; mở lại từ app | Không focus PID/window cũ; có thể khởi chạy lại profile |
| Quyền riêng tư | Kiểm tra metadata và log với dữ liệu thử | Không ghi cookie, token, password, nội dung chat hoặc đường dẫn có bí mật không cần thiết |
| Hiệu năng | Chạy protocol 1/3/5 tài khoản | Có số đo baseline, median/p95, RAM/CPU; chưa đo thì ghi chưa đo |

Các bài test không cần người dùng thật có thể tự động hóa bằng fixture: validation ID/URL, argument vector, schema metadata, archive/restore và xác thực process/window. Test có tài khoản và tính năng phụ thuộc gói phải được chạy có chủ đích, không đưa cookie hoặc tài khoản thật vào CI public.

## 8. Lộ trình có điều kiện

### Giai đoạn 1 — cửa sổ trình duyệt thật

Hoàn thiện registry profile/bookmark, tìm Chrome/Edge, launch/focus, lưu trữ/khôi phục, thông báo trạng thái và CI Windows. Chỉ đánh dấu dùng được trên Windows sau khi kiểm thử binary và các luồng ở mục 7. Giữ danh sách hồ sơ lớn là metadata; không tải trước toàn bộ tài khoản.

### Giai đoạn 2 — tinh chỉnh trải nghiệm và tài nguyên

Sau khi có đo đạc, cải thiện focus/reuse, phím tắt, tìm kiếm metadata, nhóm theo dự án và các tình huống nhiều cửa sổ. Xem xét shared UDF với profile riêng nếu RAM của nhiều runtime là vấn đề đã đo được; việc này cần nhận diện profile/window chính xác và kế hoạch migration có thể khôi phục.

### Giai đoạn 3 — thử nghiệm panel nhúng

Đánh giá WebView2 với phiên bản Tauri/Wry xác định, cơ chế profile được chứng minh và quyền IPC cô lập. Thực hiện toàn bộ test login, popup, upload, voice và streaming trước khi bật mặc định. Nếu provider từ chối embedded login, giữ browser mode cho profile đó; không biến việc chuyển sang embedded thành yêu cầu người dùng xuất cookie. API profile mới của Tauri 2.13 là một lựa chọn nghiên cứu, không phải chức năng có sẵn của binary 2.10.3.

### Ngoài phạm vi phiên bản đầu

Không đồng bộ tập trung toàn bộ nội dung hội thoại bằng API nội bộ ChatGPT; không gom gói đăng ký giữa tài khoản; không tự chuyển tài khoản để tránh giới hạn; không sửa endpoint của các module AI đang có để dẫn chat qua proxy. Mở rộng sang website AI khác chỉ thực hiện sau khi xác nhận host allowlist, đăng nhập và quyền riêng của dịch vụ đó.

## 9. Tài liệu gốc để đối chiếu khi nâng cấp

- [Chromium: tạo và dùng profile riêng](https://www.chromium.org/developers/creating-and-using-profiles/).
- [Chromium: user data directory](https://github.com/chromium/chromium/blob/main/docs/user_data_dir.md).
- [Chromium: khai báo các switch, gồm profile-directory](https://github.com/chromium/chromium/blob/main/chrome/common/chrome_switches.h).
- [Chromium: switch app mode trong source](https://chromium.googlesource.com/chromium/src/%2B/e8f9fdc8a3850c834b6994595c348f5fa3a2a6e5/chrome/common/chrome_switches.cc).
- [Microsoft: nhiều profile WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/multi-profile-support).
- [Tauri: WebviewBuilder, đối chiếu khi trang hiển thị 2.13.0](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewBuilder.html).
- [Google: chính sách OAuth](https://developers.google.com/identity/protocols/oauth2/policies).
- [OpenAI: xử lý đăng nhập ChatGPT](https://help.openai.com/en/articles/7426629-why-cant-i-log-in-to-chatgpt).

Các tài liệu trực tuyến có thể thay đổi sau ngày đối chiếu. Mọi tuyên bố về bản phát hành DNMINH phải dựa trên source và binary thực tế của bản đó.
