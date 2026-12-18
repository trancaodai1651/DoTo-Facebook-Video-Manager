# Trạng thái 18/12/2026

1.1.1 Windows x64 đã đóng gói EXE NSIS và MSI chưa ký. Mặc định dùng Page ID và Page Access Token, tự mở màn hình quét với Page vừa kết nối. Đạt 60 Rust, 8 Vitest, Playwright qua 11 màn hình, kiểm tra nội dung hai bộ cài và đối chiếu SHA-256. Báo cáo tại release/TEST_REPORT.md.

Đã khởi động native trên Windows 11 bằng tệp bản phát hành và tệp giải nén từ MSI. SQLite, WebView2 và Dashboard đi qua IPC thành công. Chưa xác minh cài/gỡ trên máy sạch, Credential Manager, thông báo Windows hay quyền Meta với Token thật. Các kiểm thử xóa bài dùng fixture.
