# Lịch sử cập nhật DNMINH AI Workspace

## [Unreleased]

### Điểm nổi bật

- Agent Hub làm việc như chính Codex CLI và Claude Code. Prompt của bạn đến AI nguyên văn, cùng đầy đủ công cụ, MCP, skill và cơ chế xin phép của CLI. Lệnh, chỉnh sửa tệp, tìm kiếm và tóm tắt suy luận hiện trực tiếp.
- Phiên bạn làm việc không còn mức chỉ đọc. AI tự làm trong thư mục dự án và hỏi trước khi vượt ra ngoài, hoặc bạn bật Toàn quyền. Trả lời yêu cầu cấp phép bằng Từ chối, Cho phép một lần hoặc Không hỏi lại. Khi AI hỏi lại, chọn một phương án hoặc gõ câu trả lời.
- AI tự quyết định khi nào chia việc cho các tài khoản của bạn, mỗi phần việc dùng quyền và mô hình nào, khi nào tìm hoặc mở thư mục dự án và đặt tên phiên. Workspace thực hiện, và trả kết quả kèm hạn mức mới nhất của từng tài khoản.
- Tự đổi tài khoản mặc định tắt, bật riêng cho từng phiên: tích ô "Tự đổi tk" dưới ô soạn tin, hoặc nói trong tin nhắn (ví dụ "tự động đổi tk"). Dùng cho việc chạy lâu hay qua đêm: hội thoại chuyển sang tài khoản kế tiếp khi hạn mức 5 giờ còn 5% hoặc khi đã hết một hạn mức; riêng hạn mức tuần gần cạn thì chưa chuyển. Khi tắt, phiên và mọi phiên con ở nguyên tài khoản bạn chọn.
- Khi các tài khoản mà phiên được dùng đã hết hạn mức, Workspace báo lúc nào làm tiếp được. Bấm một lần để hẹn làm tiếp vào lúc đó.
- Tin nhắn gửi khi AI đang làm được đưa vào lượt đang chạy, như trong CLI. Nếu AI chính đang chờ các phiên con, tin của bạn đến AI cùng với kết quả của chúng. Xếp hàng và Ngắt và gửi vẫn có trong nút cách gửi.
- Gõ `/compact` để tóm tắt hội thoại và giải phóng ngữ cảnh, `/new` hoặc `/clear` để bắt đầu hội thoại trống trong cùng phiên. Hai lệnh này cũng có ở nút Ngữ cảnh.
- Hồ sơ Codex dùng API key hoặc nhà cung cấp mô hình riêng dùng được mà không cần đăng nhập ChatGPT.
- Bỏ luật điều phối CEO, kế hoạch bắt buộc, biểu mẫu tự chia việc cho nhóm, danh sách công cụ cho phép, khóa chỉ đọc và khóa một phiên ghi. Hai công tắc và giới hạn lượt mỗi ngày trong Điều hành do bạn tự bật, mặc định đều tắt.
- Mọi việc AI làm trong một lượt hiện đầy đủ ngay trong khung chat, đúng thứ tự và ngay khi diễn ra: lời AI nói giữa chừng, phần suy nghĩ, kế hoạch dạng danh sách đánh dấu, từng lệnh cùng kết quả đang in ra, từng lần sửa tệp dạng diff kèm số dòng thêm bớt, yêu cầu xin phép và câu trả lời của bạn. Các bước ở lại sau khi AI trả lời. Nhấn Ctrl+O để đổi giữa bản đầy đủ và bản gọn.
- Ô soạn tin làm việc như trong CLI: gõ `/` để xem các lệnh (gồm cả lệnh riêng của CLI), gõ `@` để tìm tệp trong dự án, ↑ và ↓ lấy lại tin đã gửi, nhấn Esc hai lần để dừng lượt đang chạy.
- `/resume` tiếp tục một hội thoại mà Codex hoặc Claude Code đã lưu cho thư mục đang chọn. `/rewind` (Codex) đưa hội thoại về trước một tin nhắn để sửa và gửi lại. `/export`, hoặc nút **.md** trên đầu phiên, xuất hội thoại cùng các bước ra tệp Markdown (.md).
- Hội thoại và các bước được giữ lại khi mở lại ứng dụng. Khi cửa sổ không ở phía trước, Workspace báo bằng thông báo hệ thống lúc một lượt xong hoặc AI cần bạn duyệt.
- Giao diện được thiết kế lại: một bảng màu cho mọi trang, khung chat chiếm phần lớn màn hình (phần khung phía trên còn khoảng 98 px thay vì 236 px ở cửa sổ 1440×900), ô soạn tin nổi, và trang Hoạt động cho thấy từng phiên đang làm gì.
- Bớt giới hạn do Workspace đặt: không còn số vòng giao việc cố định (bạn tự đặt nếu muốn), mỗi lần AI giao được tối đa 24 phần việc thay vì 8, và Workspace không còn thêm câu chỉ dẫn AI cách trả lời hay báo cáo.

## [3.3.3] - 2026-12-28

### Điểm nổi bật

- Đổi AI bằng một câu nhắn, việc vẫn chạy tiếp. Nhắn "chuyển sang Claude Opus 5.6 mức cao": AI đang làm xong bước dở, ghi lại chỗ đang làm, rồi AI mới làm tiếp. Thêm chữ "ngay" để chuyển liền.
- Đổi giữa hai tài khoản cùng hãng thì phiên đi tiếp trong chính hội thoại cũ. Đổi sang hãng khác thì AI cũ đọc lại toàn bộ và viết bản bàn giao đầy đủ cho AI mới.
- Phiên con do AI tự mở nay hiện ở đầu bảng bên phải: tên việc, đang làm gì, xong hay chưa. Bấm vào để đọc báo cáo.
- Mọi chỗ hiện hạn mức giờ nói đã dùng bao nhiêu phần trăm, thanh đầy dần theo mức dùng.

### Bổ sung

- Gọi đúng tài khoản bằng hãng, tên và mô hình: "chuyển sang Codex TK2", "chuyển sang Claude khoa Opus 5.6", "chuyển sang anti". Tên tài khoản Claude là phần trước dấu @ của email. "Claude khác" là tài khoản Claude khác, "chuyển lại sang TK1" là quay về.
- Có từ hai tài khoản Claude trở lên thì mỗi tài khoản hiện kèm tên riêng ở bảng chọn, ô nhắn và ghi chú chuyển phiên.
- Chọn được tài khoản khác trong bảng mô hình cả khi AI đang làm. Trên ô nhắn hiện "Sắp chuyển sang…" kèm hai nút Chuyển ngay và Thôi.
- Nếu bạn nói đổi AI theo cách khác, chính AI đang làm sẽ nhờ Workspace chuyển. Workspace chỉ tự chuyển khi bạn đã nhắc tên AI đó, còn không thì hỏi lại bạn.
- AI mới nhận thêm danh sách tệp phiên đã sửa và danh sách việc còn dở, bên cạnh mục tiêu, các lượt gần nhất và tệp ghi toàn bộ hội thoại. Tệp đó giờ có cả lệnh đã chạy và kết quả.

### Thay đổi

- Bỏ mục chọn "% còn lại" hay "% đã dùng" riêng cho Claude, vì mọi nơi đều hiện đã dùng. Ngưỡng tự đổi tài khoản và ngưỡng cảnh báo giữ nguyên ý nghĩa cũ.

### Sửa lỗi

- Khi AI đã trả lời nhưng phiên con còn chạy, tin bạn nhắn thêm bị kẹt ở "Đang đưa vào lượt đang chạy…" tới lúc mọi thứ xong. Giờ AI nhận tin ngay.
- Phiên cũ chưa nạp lại hội thoại mà đổi AI thì AI mới không biết chuyện trước đó. Giờ hội thoại được nạp trước rồi mới đổi.

## [3.3.2] - 2026-12-28

### Điểm nổi bật

- Hết cảnh phiên AI thỉnh thoảng đứng chờ rồi báo AI chưa trả lời dù máy vẫn bình thường.

### Sửa lỗi

- Thỉnh thoảng câu hỏi nằm lại trong máy, chưa tới được AI, nên phiên đứng chờ tới hết giờ rồi báo AI chưa trả lời. Lỗi nằm ở một thư viện nền và đã được thay bằng bản đã sửa.

## [3.3.1] - 2026-12-28

### Điểm nổi bật

- Bảng của phiên có mục Môi trường: AI đang làm ở thư mục nào, nhánh nào. Phiên đi qua nhiều thư mục worktree thì thấy đủ từng thư mục, chỗ đang làm đứng đầu.
- Phần trăm hạn mức 5 giờ còn lại luôn hiện dưới ô nhắn, ở cả lưới nhiều phiên.
- Dán, thả hoặc đính kèm ảnh và đổi mô hình được ngay trong lúc AI đang làm.
- Antigravity có danh sách mô hình và mức suy luận để chọn.

### Bổ sung

- Bấm một thư mục trong Môi trường để mở nó trong máy, mở phiên mới tại đó hoặc chép đường dẫn.
- Bảng của phiên có Hướng dẫn (tệp AI đọc khi bắt đầu) và Trình kết nối.
- Hạn mức của Antigravity hiện theo từng nhóm mô hình.

### Thay đổi

- Kết quả đầu ra có thêm các tệp AI nhắc tới trong câu trả lời như ảnh, tài liệu và bản cài, không chỉ tệp mã đã sửa.
- Đổi mô hình lúc AI đang làm thì mô hình mới áp dụng từ lượt kế tiếp.

### Sửa lỗi

- Phiên Antigravity chỉ đọc nay thật sự không sửa được tệp và không chạy được lệnh. Trước đây mức này không có tác dụng.

## [3.3.0] - 2026-12-27

### Điểm nổi bật

- Bảng của phiên nằm ngay cạnh hội thoại: mục tiêu, việc đang làm, các tệp AI đã sửa kèm số dòng thêm bớt, các phiên con và vài thiết lập chính. Ghim cố định bên phải hoặc để nổi, kéo cạnh để đổi độ rộng, app nhớ cho lần sau.
- Ở Nhiều phiên, một bảng dùng chung cho cả lưới: bấm vào ngăn nào thì bảng nói về ngăn đó.
- Dưới ô nhắn có một dòng cho biết AI đang làm ở đâu và bằng gì: thư mục, nhánh, quyền, tài khoản, mô hình, hạn mức. Bấm vào mục nào thì đổi mục đó.

### Bổ sung

- Bấm một tệp trong Kết quả để xem ngay trong app.
- Bấm tên phiên để đổi tên tại chỗ.
- Mở thư mục của phiên trong máy từ dòng dưới ô nhắn.

### Thay đổi

- Bảng Thiết lập phiên trượt từ bên phải không còn. Những gì ở đó nay nằm trong bảng của phiên, dòng dưới ô nhắn và nút ba chấm.
- Đính kèm tệp nằm trong nút dấu cộng. Dán ảnh và kéo thả vẫn như cũ.
- Quyền Toàn quyền hiện màu cam ngay dưới ô nhắn, hạn mức sắp hết cũng vậy.

### Sửa lỗi

- Mục tiêu của phiên còn nguyên sau khi đóng mở app, lưu mã hóa trên máy này.
- Bấm Esc ngay lúc bảng tìm nhanh vừa hiện ra cũng đóng được bảng. Trước đây phím bấm quá sớm bị mất và trang web nằm khuất phía sau.

## [3.2.0] - 2026-12-27

### Điểm nổi bật

- Trả lời nhanh hơn từ tin thứ hai: Codex và Claude Code được giữ mở giữa các lượt, và mở sẵn ngay khi bạn bắt đầu gõ. Để yên vài phút thì tự đóng.
- Chữ AI viết ra chạy đều, không giật. Hội thoại dài mở nhanh hơn và cuộn, gõ mượt hơn khi AI đang trả lời.
- Mở phiên mới ở dự án có tệp CHECKPOINT.md thì thấy "Lần trước dừng ở đâu", kèm ngày ghi và nút Làm tiếp. App chỉ đọc tệp đó.
- Nút "Nhờ AI khác kiểm lại" dưới câu trả lời cuối: một AI khác, ưu tiên khác hãng, đọc lại việc vừa làm mà không sửa gì, rồi AI chính nói lại cho bạn.

### Bổ sung

- AI phụ bị vướng thì hỏi AI chính trước. Câu nào AI chính không trả lời chắc được sẽ đến bạn. Việc cần xin quyền vẫn luôn do bạn duyệt.
- Mẫu giao việc (mục tiêu, tệp được sửa, thế nào là xong) và mẫu báo cáo (đã làm, đã kiểm, còn lại) cho AI phụ.
- Chữ gõ dở và tin đang chờ còn nguyên sau khi đóng mở app, lưu mã hóa trên máy này. Mở app lên thì tin chờ chưa tự gửi.
- Dấu chấm cho phiên có câu trả lời bạn chưa xem.
- Công tắc "Giữ máy thức khi AI làm việc" trong Điều phối, mặc định bật. Màn hình vẫn tắt như thường.
- Tùy chọn gửi từng tin một khi có nhiều tin chờ. Mặc định vẫn gộp thành một tin.

### Thay đổi

- Đổi AI giữa chừng mang theo cả hội thoại, thay vì chỉ tám tin gần nhất. Khóa và mật khẩu được che trước khi chuyển.
- Ghi nhớ dự án nay đến cả AI phụ và Antigravity.
- Che được thêm nhiều loại khóa: khóa riêng, khóa AWS, Google, GitHub kiểu mới.
- Hội thoại dài chỉ vẽ phần đang xem; cuộn lên hoặc bấm Ctrl+F thì phần cũ hiện ra.

### Sửa lỗi

- Trạng thái của các phiên khác không còn làm cả màn vẽ lại khi một phiên đang trả lời.
- Các chỗ đọc cấu hình cùng lúc nay dùng chung một lần đọc.
- Cả cửa sổ không còn bị trượt sang trái, hở một mảng trống bên phải khi con trỏ nhảy sang ô khác.

## [3.1.0] - 2026-12-27

### Điểm nổi bật

- Màn Phiên trả lời gọn hơn: lời AI nói ở ngoài, các bước đọc, sửa, chạy lệnh gập thành từng dòng, bấm hoặc nhấn Ctrl+O để mở. Tên tệp trong câu trả lời bấm được để xem ngay.
- Mở phiên bằng cách chọn dự án rồi chọn tài khoản. Các nút ít dùng nằm trong nút "+" và "…".
- Màn Việc xếp lại: Hoạt động, Bảng việc, Kết quả, Lịch, Ghi nhớ, Cửa hàng. Mục Điều hành thành ngăn Điều phối. Xóa việc, lịch hay ghi nhớ thì hoàn tác được.
- Thẻ Token mới trong mục Tài khoản: xem Codex, Claude Code, Antigravity và dữ liệu web đã dùng bao nhiêu, theo nơi dùng hoặc theo mô hình, kèm biểu đồ và mức quy ra tiền theo bảng giá API.
- Tài khoản, Cài đặt, Trình duyệt và Tiện ích theo cùng một kiểu: thẻ tài khoản chung, hộp hỏi của app thay cho hộp của Windows, việc phụ gom vào "…".
- Chuyển màn, đổi thẻ, bật công tắc và đổi số có chuyển động nhẹ. Bật "Giảm chuyển động" trong Cài đặt để tắt hết.

### Bổ sung

- Bấm chuột phải vào tên tệp trong hội thoại để mở, mở thư mục chứa tệp hoặc chép đường dẫn.
- Xem trước sơ đồ Mermaid, trang HTML và hình SVG ngay trong hội thoại. Trang HTML nằm trong khung cách ly, không chạy mã và không gọi ra mạng.
- Hình nền Đen hẳn, Than khói, Dải lụa, Rừng sớm, Biển đêm, và ảnh của bạn. Nền cũ đang dùng vẫn giữ.
- Báo khi tài khoản sắp hết hạn mức, có nút Thử.

### Thay đổi

- Hạn mức ở mọi nơi ghi phần còn lại. Bản cài cũ được đổi sang cách ghi này một lần.
- Claude Code và Claude Desktop nằm chung một thẻ Claude.
- Dịch vụ API chia thành Tổng quan, Khóa, Mô hình và Nhật ký; cách chạy nằm trong ngăn Cài đặt.
- Codex: hội thoại xếp theo dự án, Đường mạng còn bốn phần, mỗi nhà cung cấp có nút Mở Codex, Thử và Sửa ngay trên thẻ. Việc xếp thứ tự mục của Codex chuyển vào Cài đặt.
- Nhật ký Dịch vụ API mỗi yêu cầu một dòng, bấm vào dòng là xem chi tiết. Muốn xem thêm thì bật cột trong nút Cột.
- Công tắc “Mục Dịch vụ API” trong Cài đặt giờ ẩn hoặc hiện thẻ Dịch vụ API trên đầu màn Tài khoản.
- Email trên thẻ tài khoản được che bớt từ đầu. Bấm Hiện email để xem đủ, app nhớ lựa chọn của bạn.
- Danh sách mô hình Claude lấy thẳng từ Claude Code trên máy, ghi đúng phiên bản (ví dụ Claude Opus 5.6), đúng mức suy luận và chế độ nhanh của từng mô hình. Dòng “Theo tài khoản” ghi rõ đang là mô hình nào. Khi không hỏi được Claude Code, app dùng danh sách ngắn không kèm số phiên bản.
- Mức suy luận “ultra” và “persistent” của Codex có tên tiếng Việt.
- Danh sách phiên có dòng tóm tắt và giờ; phiên con nằm dưới phiên giao việc.
- Nhật ký hệ thống là một mục trong Cài đặt.
- Bảng tổng hợp token không còn lặp lại ở trang Codex, Claude Code và Antigravity.
- "Tự đổi tài khoản" ở Hạn mức áp dụng cho mọi phiên đang mở và phiên mở sau này; từng phiên vẫn đổi riêng được.

### Sửa lỗi

- Giá mô hình Claude tính theo bảng giá hiện hành. Mô hình chưa biết giá thì để trống, không đoán.
- Nhật ký Dịch vụ API không còn tự mở phần Lọc thêm khi bạn chưa lọc gì. Hộp hỏi khi đóng app hiện giữa cửa sổ, không còn bị nhốt trong cột Cài đặt.
- Phiên Claude đã lưu chế độ nhanh với mô hình không còn chế độ đó thì hiện “Tự động” và không bật chế độ nhanh nữa.

## [3.0.0] - 2026-12-26

### Điểm nổi bật

- Khung app mới: thanh bên còn năm mục Phiên, Việc, Tài khoản, Trình duyệt, Tiện ích, và Cài đặt ở đáy. Các màn cùng nhóm là hàng thẻ ngay trên đầu trang.
- Nhấn Ctrl+K để tìm nhanh phiên, màn hình và lệnh, rồi Enter để mở.
- Danh sách phiên xếp theo dự án nằm cạnh khung chat và ẩn được. Phiên đang chờ bạn duyệt hiện dấu nhắc ở thanh bên và nút trên đầu trang.
- Một bảng màu than khói cho mọi màn, có nền tối và nền sáng. Chữ nhỏ nhất là 12 px và đủ tương phản để đọc.
- Bỏ thanh bên kiểu cổ điển, ô chọn nền tảng ở từng trang và tiêu đề lặp lại. Các gói màu cũ vẫn chọn được trong Cài đặt.

## [2.3.0] - 2026-12-26

### Điểm nổi bật

- Thông báo, lỗi và nhật ký do app viết ra nay đều bằng tiếng Việt. Màn hình và tệp nhật ký không còn chữ Trung Quốc.
- Lỗi đăng nhập hết hạn, hết hạn mức, proxy và không mở được ứng dụng vẫn dẫn tới đúng lời khuyên và nút bấm như trước; app nhận ra chúng theo câu chữ mới.
- Nhãn của tài khoản API OpenAI chính thức nay ghi "API chính thức".
- Tên định tuyến tạo từ tên tài khoản giữ đủ chữ: "Cổng Đà Nẵng" thành `cong-da-nang`.
- Lỗi do bản cũ đã lưu vẫn giữ chữ cũ cho tới khi tài khoản đó được làm mới một lần.

## [2.2.0] - 2026-12-26

### Điểm nổi bật

- Ứng dụng gọn lại quanh Claude, Codex và Antigravity. Các công cụ AI khác (Grok, CodeBuddy, WorkBuddy, Zcode và những công cụ đã ẩn trước đó) được gỡ hẳn. Dữ liệu tài khoản cũ trên máy giữ nguyên, ứng dụng chỉ không đọc nữa.
- Chỉ còn tiếng Việt và tiếng Anh. Thời gian và số token trong mục phiên Codex hiện theo kiểu Việt, ví dụ "5 phút trước", "12,3K".
- Danh sách nhà cung cấp mô hình chỉ còn các mục chính hãng, AWS Bedrock, OpenRouter và mục bạn tự nhập. Tài khoản đã thêm từ trước vẫn chạy.
- Sao lưu và khôi phục chỉ làm trên máy này.
- Đổi tài khoản Codex không còn chép thông tin đăng nhập sang OpenCode, OpenClaw hay Hermes.
- Ứng dụng không tự kiểm tra và tải bản mới; bạn cập nhật bằng gói cài.
- Bỏ công tắc "Cho phép mạng ngoài", vì những phần nó chặn (WebDAV, kiểm tra bản mới, thông báo từ xa) đã gỡ.
- Nhật ký không còn ghi nguyên liên kết nhập tài khoản.
- Trang Claude đánh dấu tài khoản đang dùng.
- Bộ cài và mã nguồn chỉ còn cho Windows.

## [2.1.0] - 2026-12-26

### Điểm nổi bật

- Claude Code dùng được trong Agent Hub bằng tài khoản bạn đã đăng nhập.
- Cổng nội bộ 19528 chỉ còn nhận kết nối từ chính máy này.
- Workspace không còn tự tải bảng giá mô hình từ kho của tác giả gốc.
- Antigravity thôi thử làm mới tài khoản khi chưa cấu hình Google OAuth.
- Trang Giới thiệu và dòng nhật ký khởi động ghi commit của bản dựng, để biết máy đang chạy bản nào.
- Sửa câu giải thích ở trang tài khoản Claude: đăng nhập Claude Code nằm trong tệp `.credentials.json`, không phải macOS Keychain.
- Xoá phần giao diện không còn dùng của các công cụ AI đã ẩn và trò chơi ẩn.

## [2.0.0] - 2026-12-20

### Điểm nổi bật

- Mở Điều hành để xem các phiên, lịch, hạn mức, CPU và RAM. Nhấn Ctrl+Shift+K để chuyển phiên theo nội dung, dự án hoặc nhánh.
- Giới hạn số phiên con, chọn cách phân bổ mô hình, khóa quyền sửa và chia sẻ ghi chú với từng dự án.
- Sao lưu bảng việc trên máy. Lịch đọc Codex định kỳ có thể tiếp tục sau khi mở lại ứng dụng nếu Chủ đã bật tùy chọn này.
- Tra cứu Mộc Sinh từ hồ sơ MCP đã kết nối và xem điều kiện nghiệp vụ theo danh mục máy chủ.

## [1.8.1] - 2026-12-20

### Điểm nổi bật

- Sửa lỗi mở Codex sau khi chuyển tài khoản trên Windows khi Codex và Skydive cùng dùng ChatGPT.exe. Workspace chọn cửa sổ chính và báo rõ nếu không thể xác định duy nhất một mục mặc định.

## [1.8.0] - 2026-12-20

### Điểm nổi bật

- Hiện bảng, tiêu đề, danh sách, liên kết và mã ngay khi AI trả lời. Sao chép bảng sang Excel.
- Dán ảnh bằng Ctrl+V, kéo thả tệp, phóng to và bỏ ảnh trước khi gửi. Ảnh dán chỉ gửi cho phiên đang trò chuyện.

## [1.7.0] - 2026-12-20

### Điểm nổi bật

- Theo dõi từng yêu cầu ngay trong chat, gồm thời gian, cập nhật của AI và hoạt động từng phiên. Mở lại các bước sau khi nhận câu trả lời.
- CEO kiểm tra kết nối MCP và công cụ trước khi giao việc tra cứu cho tài khoản Codex.

## [1.6.0] - 2026-12-17

### Điểm nổi bật

- Hai phiên sửa song song trong thư mục riêng, bản ghép được soát riêng trước khi dùng.
- Điểm lưu gồm đường dẫn và tiến độ dở dang. CEO nhận biết việc trùng và bước lặp.
- Tự tìm kết quả đã duyệt theo dự án. Xem hiệu suất theo tài khoản và mô hình trong Điều phối.

## [1.5.0] - 2026-12-17

### Điểm nổi bật

- CEO chọn tài khoản và mức suy luận theo việc. Có thể tăng giới hạn giữa chừng, dùng lại phiên đọc đúng dự án và tự lưu khi phiên mất phản hồi.
- Chuyển tiếp trong nhóm khi hạn mức thấp. Nếu đang sửa tệp, CEO kiểm tra riêng trước khi tiếp tục. Tối đa ba vòng sửa khi có bằng chứng mới.
- Nhắn “Tạo worktree riêng để sửa…” để làm trên nhánh mới từ dự án Git sạch. Nhánh riêng được giữ lại để kiểm tra.

## [1.4.0] - 2026-12-17

### Điểm nổi bật

- Chọn Codex hoặc Claude làm CEO của dự án. Giới hạn số tài khoản và nhận kết quả tại cùng phiên.
- Tìm lại dự án và điểm lưu trên máy. Mở luồng mới khi đổi tài khoản và giữ lại lịch sử ở tài khoản cũ.
- Chặn đổi CEO giữa lúc giao việc. Tách lượt phân công và tổng hợp khỏi quyền sửa tệp.

## [1.3.2] - 2026-12-17

### Sửa lỗi

- Dùng đúng thư mục khi kiểm tra kết nối của Claude Code. Chỉ rõ khi thư mục chưa được tin cậy hoặc tên máy chủ bị trùng.
- Báo tệp khởi động bị thiếu trong cấu hình MCP của Codex.

## [1.3.1] - 2026-12-17

### Bổ sung

- Tìm worktree theo tên nhánh, thư mục hoặc mã Git. Xem thay đổi và các khai báo MCP của Codex và Claude Code trước khi giao việc.
- Kiểm tra lại vị trí và nhánh khi xác nhận. Giữ nguyên phiên có lịch, tệp đính kèm hoặc hội thoại.

## [1.3.0] - 2026-12-17

### Bổ sung
- Bảng việc, quan hệ phụ thuộc, ghi nhớ theo thư mục và hạn mức lượt AI mỗi ngày.
- CEO có thể giao việc, soát độc lập, yêu cầu sửa và chuyển tiếp giữa các tài khoản được chọn.
- Tính số phiên đồng thời theo tải máy. Khi mở lại, quyền sửa và tự động chạy đều tắt.

## [1.2.0] - 2026-12-17

### Bổ sung

- Bật CEO trong một phiên Codex để tự phân công, mở và đổi tên các phiên con, theo dõi theo nhóm và báo cáo ngay tại phiên đó.
- Tự lưu và tạm dừng khi một cửa sổ hạn mức Codex còn tối đa 5%. Xem lại nội dung trước khi chuyển sang bản nháp ở tài khoản khác.
- Quản lý các phiên Codex, Claude Code và Antigravity trong giao diện tiếng Việt. Hiển thị tài khoản, hạn mức và ngữ cảnh khi có dữ liệu.
- Ghim phiên chính theo dự án, xem mã thay đổi, mở lại các lượt Codex gần đây và gom báo cáo theo lựa chọn.
- Chia việc cho nhiều phiên Codex. Có thể phân tích song song hoặc để một phiên thực hiện trước khi các phiên khác kiểm tra độc lập.
- Tạo thư mục Git riêng khi có xác nhận. Đưa quyền ghi về tắt khi mở lại ứng dụng.

## [1.1.0] - 2026-11-30

### Bổ sung

- Mở ChatGPT trong cửa sổ Workspace trên Windows. Mỗi hồ sơ có vùng lưu trữ riêng.
- Chuyển giữa các hồ sơ đã mở mà vẫn giữ bản nháp. Có thể đóng trang để giải phóng bộ nhớ.

### Thay đổi

- Dùng tiếng Việt và giao diện sáng cho cấu hình mới.

### Sửa lỗi

- Giữ đúng kích thước trang khi thay đổi thanh bên và khôi phục trang khi hủy thao tác thoát.

## [1.0.0] - 2026-11-30

### Bổ sung

- Quản lý hồ sơ Chrome và Edge cho ChatGPT trên Windows. Đặt tên, chọn màu, ghim liên kết và lưu trữ hồ sơ.
- Dùng bộ cài và vùng dữ liệu riêng của DNMINH AI Workspace.
