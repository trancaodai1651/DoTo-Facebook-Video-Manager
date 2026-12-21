# Graph API v27.0

Đối chiếu tài liệu ngày 18/12/2026. Đây là phiên bản duy nhất cấu hình trong ứng dụng. Chưa kiểm chứng với Token thật.

| Chức năng | API và quyền liên quan | Hỗ trợ và giới hạn |
|---|---|---|
| Tài khoản và Page | GET /me, /me/permissions, /me/accounts · pages_show_list với User Token | Lấy danh sách phân trang và Page Token theo phạm vi người dùng đã cấp |
| Thông tin Page | GET /me với Page Token · id, name | Đối chiếu Page ID và thử đọc một mục qua published_posts trước khi lưu token |
| Video thường | GET /{page-id}/published_posts · pages_read_engagement | Phân tích attachments, không đọc /{page-id}/videos vì tài liệu đánh dấu không hỗ trợ đọc |
| Reels | Cùng nguồn bài đăng | Nhận diện khi loại đính kèm thể hiện Reel. Không suy ra từ Video ID hoặc URL |
| Livestream kết thúc | Cùng nguồn bài đăng | Chỉ nhãn kết thúc rõ ràng. Không dùng Live ID thay Post ID. Không đảm bảo Meta trả về nhãn này |
| Bài có video | Cùng nguồn bài đăng | Khoảng 600 bài được xếp hạng mỗi năm, lấy tối đa 50 bài mỗi trang. Lọc ngày phía Rust. Không đảm bảo toàn bộ nội dung, lượt xem, thời lượng hay các bài hạn chế |
| Xóa riêng video, Reel, Live | Không gọi | Không có căn cứ hỗ trợ DELETE trực tiếp trong tài liệu Video đã kiểm tra. Không tự đổi loại đối tượng |
| Xóa bài | DELETE /{page-id}_{post-id} với Page Token · pages_manage_posts và quyền đọc | Meta giới hạn cho một số nhà phát triển. Xác nhận riêng từng kế hoạch. Đọc lại Post ID và chủ sở hữu trước khi gửi. Chỉ ghi thành công với true hoặc success=true |

Lọc bảo thủ yêu cầu from.id trùng Page, Post ID đúng tiền tố, status_type bằng added_video và đúng một đính kèm thuộc danh sách nhận diện có target ID. Thiếu tín hiệu có thể khiến một bài hợp lệ bị loại. Bài hỗn hợp chỉ xem. Không phát hiện được Reel nếu Meta chỉ phân loại nó như video thường. Quét hoàn tất chỉ có nghĩa đã đi hết cursor nhận được.

## Điều tiết trong 1.1.0

Mọi lệnh đi qua MetaGraphClient. Rust đọc X-App-Usage, X-Page-Usage nếu có và X-Business-Use-Case-Usage trên phản hồi thành công lẫn lỗi. Tách từng Business Object và loại BUC. Không lấy ID đối tượng nghiệp vụ làm Page ID. Dùng mức cao nhất giữa call_count, total_cputime và total_time trên các phạm vi liên quan, làm tròn lên để bảo vệ. Ứng dụng không có App Secret. Khi chưa biết App ID, dùng chung app:* để tránh bỏ sót chặn giữa các Page. Cách này có thể làm các Page độc lập chờ lâu hơn.

### Chính sách nội bộ mặc định

| Số đo | Khoảng cách tối thiểu | Mục mỗi nhóm | Nghỉ giữa nhóm |
|---|---:|---:|---:|
| Dưới 50% | 3 giây | 49 | 60 giây |
| 50 đến dưới 70% | 5 giây | 30 | 120 giây |
| 70 đến dưới 80% | 10 giây | 15 | 300 giây |
| 80 đến dưới 85% | 20 giây | 5 | 600 giây |
| Từ 85% | Chặn DELETE | 0 | Chờ xác minh |
| Thiếu số liệu mới và không có chặn | 10 giây | 10 | 180 giây |

Không quy đổi phần trăm còn dư thành hạn ngạch tuyệt đối. Dữ liệu mới có hiệu lực 120 giây. Ước lượng dựa trên trung bình trượt có trọng số theo phương thức, endpoint và phạm vi, cần ít nhất 10 biến thiên so sánh được trong một giờ. Khoảng dự báo chỉ đến ngưỡng nội bộ. Không bảo đảm tránh Rate Limit.

### Phục hồi

- HTTP 429, mã 4, 17, 32, 613, 80001 và một số mã BUC tạo chặn. Retry-After nhận giây hoặc ngày HTTP. estimated_time_to_regain_access tính bằng phút. Dùng mốc chờ muộn nhất, kể cả thời gian bảo vệ nội bộ và backoff 5, 10, 20, 40, 60 phút với jitter dương.
- Sau hạn chờ, đọc lại GET /me?fields=id. Cần đủ bằng chứng mới dưới 75% để tự chạy lại. Thiếu header không gỡ chặn. Sau giới hạn thử mặc định 5 lần, cần kiểm tra thủ công. Không đổi Token tự động. Lỗi 190 yêu cầu cập nhật Token. Thiếu quyền dừng xử lý. Timeout hoặc 5xx không rõ kết quả sau DELETE chuyển sang NeedsReview.
- Trước khi xóa, đọc từng bài theo Post ID qua cùng bộ điều tiết. Kế hoạch mới có thể chấp nhận thay đổi thông tin sau khi người dùng xác nhận. Mọi lần xóa đều cần đúng Post ID và chủ sở hữu là Fanpage trong kế hoạch. Với mục ngoài kỳ lưu từ bản cũ chưa có tình trạng đủ điều kiện, yêu cầu Meta trả về dữ liệu đủ để kiểm tra loại bài và quyền sở hữu. Luồng này mới được xác minh bằng máy chủ giả lập.
- Lưu thời gian Unix UTC, giao diện theo giờ Việt Nam. Dữ liệu chi tiết mặc định giữ 90 ngày và có thể cấu hình. Lưu số liệu chọn lọc, không giữ raw response hay Token trong bảng thống kê.

## Tài liệu

[Phiên bản](https://developers.facebook.com/docs/graph-api/) · [Pages](https://developers.facebook.com/docs/pages-api/) · [Page Videos](https://developers.facebook.com/docs/graph-api/reference/page/videos/) · [Video](https://developers.facebook.com/docs/graph-api/reference/video/) · [Published Posts](https://developers.facebook.com/docs/graph-api/reference/page/published_posts/) · [Page Post](https://developers.facebook.com/docs/graph-api/reference/page-post/) · [Rate limits](https://developers.facebook.com/docs/graph-api/overview/rate-limiting/) · [HTTP Batch](https://developers.facebook.com/docs/graph-api/batch-requests/) · [Phân loại lỗi](https://developers.facebook.com/docs/graph-api/guides/error-handling/)
