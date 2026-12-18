# Lấy Page Access Token, Page ID và test quét

## 1. Chuẩn bị tài khoản và ứng dụng Meta

Đăng nhập Facebook bằng tài khoản có quyền quản lý hoặc đọc bài viết của Fanpage cần quét. Vào **My Apps** trên Meta for Developers. Chọn ứng dụng Meta mà bạn có vai trò quản trị viên, nhà phát triển hoặc người thử nghiệm. Nếu chưa có, dùng **Create App** và chọn trường hợp sử dụng hỗ trợ quản lý Facebook Page. Kiểm tra hai quyền ở bước tiếp theo có sẵn cho ứng dụng đã chọn. [Meta for Developers](https://developers.facebook.com/apps/) · [Hướng dẫn Graph API Explorer](https://developers.facebook.com/docs/graph-api/guides/explorer/)

## 2. Tạo User Access Token để lấy danh sách Page

1. Mở **Graph API Explorer**, chọn ứng dụng ở **Meta App** và phiên bản **v27.0**.
2. Chọn **User Token**. Thêm **`pages_show_list`** để liệt kê Fanpage và **`pages_read_engagement`** để đọc bài do Page đăng.
3. Bấm **Generate Access Token**. Đăng nhập nếu được yêu cầu, chọn Fanpage muốn quét trong hộp thoại cấp quyền rồi xác nhận. Hai quyền trên phục vụ lần thử chỉ đọc. [Graph API Explorer](https://developers.facebook.com/tools/explorer/) · [Tài liệu Pages API](https://developers.facebook.com/documentation/pages-api/getting-started)

## 3. Lấy đúng cặp Page ID và Page Access Token

1. Giữ User Token vừa tạo trong Explorer. Chọn phương thức **GET**, điền truy vấn bên dưới và bấm **Submit**.

   ```text
   /me/accounts?fields=id,name,access_token
   ```

2. Trong mảng `data`, tìm mục có `name` đúng tên Fanpage. Sao chép **`id`** dạng số vào ô **Page ID** và **`access_token`** từ cùng mục vào ô **Page Access Token**. Giữ Token riêng tư, tránh đưa vào chat, ảnh chụp màn hình hoặc tệp văn bản. [Cách Meta trả Page ID và Token](https://developers.facebook.com/documentation/pages-api/getting-started)

Nếu Fanpage vắng mặt, kiểm tra quyền trên Page và phạm vi Fanpage đã chọn trong hộp thoại cấp quyền. Tạo lại User Token sau khi cập nhật quyền. Nếu đã kết nối nhưng đọc bài bị từ chối, kiểm tra `pages_read_engagement`, vai trò trên Meta App và Fanpage, và quyền truy cập của Meta App. Có thể tra loại Token và thời hạn tại [Access Token Debugger](https://developers.facebook.com/tools/debug/accesstoken/).

## 4. Chạy thử trên DoTo 1.1.1

1. Mở DoTo, bấm **Kết nối Fanpage**, dán Page ID và Page Access Token rồi bấm **Kiểm tra và kết nối**. Tùy chọn lưu giữ Page Token trong Windows Credential Manager hoặc macOS Keychain để dùng lần sau. Mặc định Token chỉ dùng trong phiên.
2. Khi màn hình **Quét video** mở, kiểm tra tên và ID ở ô **Fanpage**. Chọn khoảng có ít nhất một bài video đã đăng, chẳng hạn **30 ngày gần nhất** với một video đăng gần đây, rồi bấm **Bắt đầu quét**.
3. Đợi trạng thái **Hoàn thành** và bấm **Xem kết quả**. Đối chiếu ngày đăng, tiêu đề và Post ID với một bài bạn biết trên Fanpage. Quét đọc bài qua Meta và có thể bỏ sót nội dung mà Meta không trả về.

Nếu thấy lỗi `190`, lấy lại Token và dùng **Tài khoản → Thay Token** cho đúng Page. Với lần test quét, dừng ở **Xem kết quả**.
