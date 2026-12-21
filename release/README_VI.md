# DoTo Facebook Video Manager 1.1.1

DoTo Company · Windows x64 và macOS Universal · vn.doto.facebookvideomanager

**Đây là công cụ xử lý bài viết chứa video.** Ứng dụng không gửi DELETE theo Video ID. Xóa bài có thể mất cả nội dung, bình luận và tương tác. Xóa bài không chứng minh tệp video gốc đã bị xóa.

## Cài đặt

Mở `DoTo-Facebook-Video-Manager-Setup.exe` để cài trên Windows 10/11 x64. Bộ cài có thể tải WebView2 khi thiếu. Chọn bản MSI nếu cần cài bằng Windows Installer và máy đã có WebView2 Evergreen. Chỉ chạy một bộ cài. Bản cài chưa ký số. Đối chiếu `Get-FileHash` với SHA256SUMS.txt trước khi chạy.

Trên Mac Intel hoặc Apple Silicon, mở DMG Universal và kéo ứng dụng vào **Applications**. DMG dùng chữ ký ad hoc và chưa được Apple notarize. Đối chiếu bằng `shasum -a 256`. [Hướng dẫn ký macOS](https://v2.tauri.app/distribute/sign/macos/)

## Kết nối và quét lần đầu

1. Mở ứng dụng và chọn **Kết nối Fanpage**.
2. Nhập **Page ID** dạng số và **Page Access Token** của cùng Fanpage, rồi chọn **Kiểm tra và kết nối**. Tích **Lưu Page Token trên thiết bị** nếu muốn dùng lại khi mở ứng dụng.
3. Khi kết nối thành công, màn hình **Quét video** mở với Fanpage vừa kết nối. Chọn khoảng ngày và bấm **Bắt đầu quét**. Token cần quyền đọc bài viết của Fanpage. Xem [hướng dẫn lấy Token](HUONG_DAN_META_TOKEN.md).

## Quy trình

1. Để kết nối nhiều Page, mở **Tài khoản** và chọn **User Access Token** để lấy danh sách Page được cấp quyền.
2. Vào **Fanpage** để tìm theo tên hoặc ID, kiểm tra quyền đọc và chọn **Quét video**. Ngày kết thúc được tính đến trước 00 giờ ngày hôm sau theo giờ Việt Nam.
3. Xem kết quả, lý do loại trừ, tiêu đề và Post ID. Thống kê phản ánh bài có video mà Meta trả về. Bài hỗn hợp, live chưa rõ trạng thái, bài chia sẻ hoặc thiếu bằng chứng sở hữu bị khóa.
4. Chọn từng bài, Shift để chọn một khoảng trong trang hoặc chọn tất cả hợp lệ trên nhiều trang. **Không tích ô nào sẽ nhắm tới tất cả bài hợp lệ theo bộ lọc hiện tại.** Nếu có mục ẩn, kiểm tra toàn bộ lựa chọn trước. Dữ liệu một phần đòi hỏi xác nhận thêm.
5. Kiểm tra tên Page, ID, phạm vi, số lượng và các bài trong bản xem trước. Tích xác nhận xóa cả bài viết, rồi bấm nút xóa để khởi chạy hàng đợi. Để xử lý video ngoài kỳ của lần quét mới, bật **Lưu thêm video ngoài kỳ trong một tab riêng** trước khi quét.
6. Với hàng đã hoàn tất có bài bị bỏ qua vì `[DOTO-POST-CHANGED]`, mở chi tiết, chọn **Xóa dù bài đã thay đổi** và xác nhận lại bài đó. App kiểm tra đúng Post ID và Fanpage trước khi gửi lệnh xóa.
7. Trong **Hàng đợi**, có thể tạm dừng từng hàng, dừng toàn bộ hoặc hủy các mục chưa gửi. Lệnh đã gửi có thể vẫn hoàn tất. Khi khởi động lại, chủ động tiếp tục. Mục chưa rõ kết quả phải đối chiếu trên Facebook trước khi yêu cầu thử lại.
7. Xem lịch sử quét và báo cáo xóa riêng. Mở thư mục Downloads / DoTo Reports để xem CSV, XLSX hoặc JSON. Thời gian xuất dạng Unix giây. Không chia sẻ báo cáo có nội dung nhạy cảm.

## Hạn mức Meta API

Chọn Fanpage rồi mở **Hạn mức Meta API**. Nút **Kiểm tra hạn mức API** ưu tiên số liệu mới trong 120 giây. Khi cần làm mới, ứng dụng chỉ đọc định danh bằng GET và chặn yêu cầu lặp trong 15 giây. Kiểm tra này không xóa nội dung. Xem thời điểm cập nhật và chọn khoảng biểu đồ từ 5 phút đến 30 ngày.

- Xám nghĩa là thiếu dữ liệu mới. Mặc định chạy tuần tự, cách nhau ít nhất 10 giây, tối đa 10 mục mỗi nhóm và nghỉ 180 giây. Một chặn đang hiệu lực vẫn được ưu tiên.
- Xanh lá, xanh dương, vàng, cam thể hiện bốn mức tốc độ. Đỏ báo tạm dừng từ 85% hoặc bị Meta giới hạn. Xem mốc kiểm tra tiếp theo trên màn hình Hàng đợi. Bộ đếm về 0 chỉ cho phép kiểm tra lại.
- Khi tự phục hồi bật, ứng dụng yêu cầu số liệu mới dưới 75% và hết mọi thời gian chờ. Nếu đã tự tay tạm dừng hoặc vừa mở lại ứng dụng, hãy kiểm tra trạng thái và chủ động tiếp tục. Với lỗi 190, cập nhật Token đúng Page.
- Trong **Cài đặt**, dùng Automatic cho vận hành bình thường, Conservative để hạn chế tốc độ hoặc Custom để đặt các mốc và thời lượng riêng. Có thể khôi phục mặc định. Tùy chỉnh không gỡ được chặn của Meta.
- Cỡ hàng mặc định là 49. Khi usage đạt 75%, một hàng 49 bài chia thành các nhóm 15 + 15 + 15 + 4 nếu số đo giữ ổn định. Cả hàng vẫn dùng danh sách đã xác nhận. ETA thay đổi theo số đo và chưa tính độ trễ mạng hay thời gian phải chờ phát sinh.

Ctrl+B thu gọn thanh bên. Ctrl+K chọn ô tìm kiếm. Alt+1 đến Alt+0 mở 10 màn hình chính. Dùng menu khay hệ thống để ẩn, mở hoặc thoát.

Dữ liệu cục bộ nằm ở `%LOCALAPPDATA%\vn.doto.facebookvideomanager` trên Windows và `~/Library/Application Support/vn.doto.facebookvideomanager` trên macOS. SQLite chứa metadata và lịch sử. Khi chọn lưu Token, ứng dụng dùng Windows Credential Manager hoặc macOS Keychain. Dùng **Gỡ Token** trước khi gỡ ứng dụng nếu muốn xóa thông tin xác thực.

Xem API_CAPABILITIES.md và TEST_REPORT.md trước khi dùng với Page thật.
