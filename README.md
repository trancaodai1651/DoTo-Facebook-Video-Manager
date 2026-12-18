# DoTo Facebook Video Manager

## DoTo Web

Trên Windows, giải nén **DoTo-Web-Windows.zip** từ [GitHub Releases](https://github.com/trancaodai1651/DoTo-Facebook-Video-Manager/releases/latest), rồi chạy **open-web.cmd**. Thoát ứng dụng desktop từ khay hệ thống để DoTo Web dùng bộ điều phối Graph và cơ sở dữ liệu hạn mức trên máy. Ở trang localhost, chọn **Mở GitHub Pages**. Trình duyệt có thể yêu cầu quyền truy cập dịch vụ cục bộ.

Mỗi lần tải lại tạo một phiên mới. Chọn **Tải hồ sơ kênh** trước khi rời trang để giữ danh sách Fanpage và cài đặt dưới dạng JSON. Chọn **Mở hồ sơ** để nhập lại các kênh và cài đặt, sau đó kết nối lại Page Token. Dùng chức năng **Xuất báo cáo** để giữ kết quả quét và lịch sử xử lý. Hồ sơ JSON không mang Token hoặc hàng đợi xóa.

Trong **Fanpage → Xem hạn Token**, nhập App Access Token hoặc User Access Token của nhà phát triển thuộc ứng dụng Meta đã cấp Page Token. DoTo hiển thị thời hạn Token và thời hạn truy cập dữ liệu riêng theo phản hồi của Meta. [Tài liệu Meta](https://developers.facebook.com/docs/graph-api/reference/debug_token/)

Ứng dụng desktop kết nối Fanpage và quét các bài viết có video qua Meta Graph API v27.0. Kết quả phụ thuộc vào các bài viết Meta trả về và quyền trên Fanpage.

- [Tải bộ cài từ GitHub Releases](https://github.com/trancaodai1651/DoTo-Facebook-Video-Manager/releases)
- [Lấy Page Access Token, Page ID và test quét](release/HUONG_DAN_META_TOKEN.md)
- [Cài đặt và sử dụng](release/README_VI.md)
- [Phạm vi hỗ trợ của Graph API](release/API_CAPABILITIES.md)

Các chức năng xóa yêu cầu xác nhận kế hoạch xóa cả bài viết. Bản thử nghiệm quét chỉ cần quyền đọc.
