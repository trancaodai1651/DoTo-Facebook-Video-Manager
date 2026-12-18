# Quyết định

- V27.0 dùng published_posts. Không gọi GET Page Videos hoặc DELETE Video. Thao tác duy nhất là xóa Page Post có xác nhận riêng. Nguồn và giới hạn trong release/API_CAPABILITIES.md.
- Dùng rusqlite WAL, giao dịch cho checkpoint và kế hoạch, ràng buộc duy nhất chặn trùng. Một worker tại một thời điểm. Không tự chạy lại khi mở ứng dụng.
- Không lưu User Token. Page Token trong RAM hoặc Credential Manager. Không đưa URL trang kế có thể chứa Token vào database.
- NSIS qua Tauri CLI. WiX 3.14 trực tiếp cho MSI vì bundler không tải được WiX trong môi trường ngoại tuyến.
- Bộ cài thử nghiệm chưa ký. Không chạy DELETE thật trong QA.

## 1.1.0
- Mọi request đi qua một MetaGraphClient. Dùng khóa Tokio đến sau khi commit số đo. Không giữ khóa SQLite khi chờ mạng.
- Không biết App ID thì cùng dùng app:*. Chặn chưa rõ phạm vi áp dụng bảo thủ. Không cộng phần trăm. Thời gian UTC trong DB, hiển thị giờ Việt Nam.
- Ngừng ở 85%, cần dữ liệu mới dưới 75% để phục hồi sau thời gian chờ. Không tự gỡ chặn vì mất header hoặc sau khi khởi động lại.
- Hàng logic bất biến. Nhóm thay đổi kích thước và khoảng nghỉ. Chỉ 1 DELETE đồng thời. Multi-ID chỉ dùng để đọc lại metadata, không dùng HTTP Batch. ETA thay khoảng chờ ngắn bằng khoảng nghỉ nhóm khi trùng mốc.
- Duy trì lockfile trong bản Git bundle của dự án vì thư mục .git gốc chỉ đọc.
