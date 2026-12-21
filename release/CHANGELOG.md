# 1.1.7

- Kết nối và thay Page Access Token bằng kiểm tra danh tính tối giản, đối chiếu Page ID và thử quyền đọc bài đăng. Lỗi hiện ngay tại biểu mẫu và kèm HTTP, mã Meta và mã phụ khi có.

# 1.1.6

- Quét theo ngày mặc định chỉ lưu video trong khoảng đã chọn. Bật tùy chọn lưu thêm để xử lý video ngoài kỳ trong tab riêng.
- Xử lý theo Post ID đã xác nhận khi ngày đăng hoặc thông tin bài thay đổi. Meta vẫn phải trả về đúng Post ID và chủ sở hữu là Fanpage đã xác nhận.
- Có thể xác nhận lại từng bài đã bị bỏ qua do thay đổi thông tin. Các hàng tạm dừng giữ nguyên trạng thái.
- Tab Ngoài kỳ hỗ trợ tích chọn và xóa tất cả bài hợp lệ theo bộ lọc từ lần quét đã lưu. Màn hình xác nhận dùng ô đồng ý và nút xóa.

# 1.1.5

- Desktop có màn hình đăng nhập. Hàng đợi chờ khi dịch vụ quản trị mất kết nối hoặc tài khoản bị đình chỉ.
- Màn hình đăng nhập mới có nút hiện mật khẩu và hiển thị riêng trạng thái mất kết nối, đình chỉ và chặn.
- Bản desktop gửi hoạt động, tóm tắt hàng đợi và mã lỗi chẩn đoán đã lọc tới DoTo Admin qua phiên đăng nhập của thiết bị.
- Quét theo ngày đã chọn, bao gồm cả ngày kết thúc theo giờ Việt Nam.
- Chi tiết hàng đợi hiển thị mã lỗi DoTo, mã Meta khi có và nguyên nhân cụ thể nếu bài không qua đối chiếu. Có thể kiểm tra chỉ đọc các bài bị bỏ qua.
- Nút Cập nhật tải và cài gói đã ký khi bản phát hành có đủ gói cho bộ cài hiện tại.

# 1.1.4

- Ứng dụng desktop kiểm tra GitHub Releases khi mở và mỗi giờ khi đang dùng. Chọn **Cập nhật** để mở trang tải bộ cài hoặc **Bỏ qua phiên bản này** để ẩn lời nhắc cho bản đó.

# 1.1.3

- Dừng yêu cầu của hàng đợi khi Page Token hoặc quyền truy cập dữ liệu đến hạn, hoặc khi Meta trả lỗi xác thực Token.
- Khi thay đúng Token của kết nối Fanpage, tự tiếp tục các hàng đang chờ Token và giữ nguyên danh sách bài đã xác nhận. Tôn trọng tạm dừng thủ công, trạng thái cần kiểm tra và hạn mức.
- Thêm hướng dẫn chọn đúng App Access Token và lấy Page Token dài hạn từ Meta.

# 1.1.2

- Hiển thị thời gian còn lại của Page Token và thời hạn truy cập dữ liệu Meta trong màn hình Fanpage.
- Kiểm tra từng Post ID trước khi xóa và bổ sung nút thử đọc cho bài lỗi. Phiên quét mới hiển thị danh sách bài ngoài khoảng ngày.
- DoTo Web trên Windows giữ phiên trong RAM và kết nối giao diện GitHub Pages với Rust trên máy. Hồ sơ tải về gồm danh sách Fanpage và cài đặt. Mở lại hồ sơ rồi kết nối Token để tiếp tục.
- Kiểm thử Graph dùng máy chủ giả lập. Quyền xác minh Token và thao tác trên Fanpage thật cần được kiểm tra với ứng dụng Meta của người dùng.

# 1.1.1 · 18/12/2026

- Mặc định hiện hai ô Page ID và Page Access Token. Kết nối trực tiếp thành công sẽ mở màn hình quét với Fanpage vừa kết nối.
- Bổ sung kiểm thử luồng kết nối và quét bằng Page Token, gồm đối chiếu Page ID và chọn đúng Fanpage khi đã kết nối nhiều Page.

# 1.1.0 · 18/12/2026

- Thêm Hạn mức Meta API, thống kê phiên và khoảng thời gian, biểu đồ, cảnh báo Windows, dự báo theo lịch sử và xuất số đo.
- Một bộ điều phối Rust dùng chung cho kết nối, quét, kiểm tra và xóa. Điều tiết theo phạm vi dùng chung, bảo lưu thời gian chặn và tăng tốc dần khi phục hồi.
- Tách nhóm thực thi khỏi hàng logic. Kiểm tra quyền sở hữu theo nhóm, đọc lại khi cần. Tạm dừng thủ công có ưu tiên.
- Migration 002 giữ dữ liệu cũ và bổ sung lịch sử API, cấu hình, thống kê ngày, thời gian chờ và lần thử phục hồi.
- Bổ sung kiểm thử bằng đồng hồ giả, máy chủ HTTP cục bộ và Playwright. Xem TEST_REPORT.md trước khi cài.

# 1.0.0 · 18/12/2026

- Tauri v2, React, Rust, SQLite, lưu Page Token tùy chọn qua Windows Credential Manager.
- Quét metadata bài có video theo ngày Việt Nam, phân trang, tiếp tục theo checkpoint và lọc tại máy.
- Xác nhận riêng việc xóa bài, đóng băng danh sách Post ID, kiểm tra lại trước mỗi lệnh.
- Hàng đợi tuần tự có giới hạn nội bộ, lưu trạng thái, điều tiết theo header và kiểm tra kết quả chưa rõ.
- Báo cáo CSV UTF-8 BOM, XLSX và JSON. Hai bộ cài Windows x64 chưa ký.
- Giới hạn phát hành và kết quả xác minh được ghi trong API_CAPABILITIES.md và TEST_REPORT.md.
