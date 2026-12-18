# Lấy Page Access Token, Page ID và test quét

## 1. Chuẩn bị tài khoản và ứng dụng Meta

Đăng nhập Facebook bằng tài khoản có quyền quản lý hoặc đọc bài viết của Fanpage cần quét. Vào **My Apps** trên Meta for Developers. Chọn ứng dụng Meta mà bạn có vai trò quản trị viên, nhà phát triển hoặc người thử nghiệm. Nếu chưa có, dùng **Create App → Manage everything on your Page**. Nếu thiếu quyền `pages_read_engagement`, thêm trong phần **Customize** của use case. [Cách tạo ứng dụng Meta](https://developers.facebook.com/documentation/development/create-an-app) · [Meta for Developers](https://developers.facebook.com/apps/)

## 2. Tạo User Access Token để lấy danh sách Page

1. Mở **Graph API Explorer**, chọn ứng dụng ở **Meta App** và phiên bản **v27.0**.
2. Chọn **User Token**. Thêm **`pages_show_list`** để liệt kê Fanpage và **`pages_read_engagement`** để đọc bài do Page đăng.
3. Bấm **Generate Access Token**. Đăng nhập nếu được yêu cầu, chọn Fanpage muốn quét trong hộp thoại cấp quyền rồi xác nhận. Hai quyền trên phục vụ lần thử chỉ đọc. [Graph API Explorer](https://developers.facebook.com/tools/explorer/) · [Tài liệu Pages API](https://developers.facebook.com/documentation/pages-api/getting-started)

## 3. Lấy đúng cặp Page ID và Page Access Token

1. Giữ User Token vừa tạo trong Explorer. Chọn phương thức **GET**, điền truy vấn bên dưới và bấm **Submit**.

   ```text
   me/accounts?fields=id,name,access_token
   ```

2. Trong mảng `data`, tìm mục có `name` đúng tên Fanpage. Sao chép **`id`** dạng số vào ô **Page ID** và **`access_token`** từ cùng mục vào ô **Page Access Token**. Giữ Token riêng tư, tránh đưa vào chat, ảnh chụp màn hình hoặc tệp văn bản. [Cách Meta trả Page ID và Token](https://developers.facebook.com/documentation/pages-api/getting-started)

Nếu Fanpage vắng mặt, kiểm tra quyền trên Page và phạm vi Fanpage đã chọn trong hộp thoại cấp quyền. Tạo lại User Token sau khi cập nhật quyền. Nếu đã kết nối nhưng đọc bài bị từ chối, kiểm tra `pages_read_engagement`, vai trò trên Meta App và Fanpage, và quyền truy cập của Meta App. Có thể tra loại Token và thời hạn tại [Access Token Debugger](https://developers.facebook.com/tools/debug/accesstoken/).

## 4. Chạy thử trên DoTo

1. Mở DoTo, bấm **Kết nối Fanpage**, dán Page ID và Page Access Token rồi bấm **Kiểm tra và kết nối**. Tùy chọn lưu giữ Page Token trong Windows Credential Manager hoặc macOS Keychain để dùng lần sau. Mặc định Token chỉ dùng trong phiên.
2. Khi màn hình **Quét video** mở, kiểm tra tên và ID ở ô **Fanpage**. Chọn khoảng có ít nhất một bài video đã đăng, chẳng hạn **30 ngày gần nhất** với một video đăng gần đây, rồi bấm **Bắt đầu quét**.
3. Đợi trạng thái **Hoàn thành** và bấm **Xem kết quả**. Đối chiếu ngày đăng, tiêu đề và Post ID với một bài bạn biết trên Fanpage. Quét đọc bài qua Meta và có thể bỏ sót nội dung mà Meta không trả về.

Nếu thấy lỗi `190`, lấy lại Token và dùng **Tài khoản → Thay Token** cho đúng Page. Với lần test quét, dừng ở **Xem kết quả**.

## 5. Xem hạn Token từng Fanpage

1. Dán Page Access Token đang dùng vào **Access Token Debugger** của Meta. Bấm **Debug** và ghi lại **App ID**. Đối chiếu số này với **App Settings → Basic → App ID** trong **My Apps**. [Access Token Debugger](https://developers.facebook.com/tools/debug/accesstoken/) · [My Apps](https://developers.facebook.com/apps/)
2. Trong **Graph API Explorer**, chọn đúng ứng dụng ở **Meta App**, rồi chọn **Get App Token** trong menu Token nếu ứng dụng hiển thị tùy chọn đó. Sao chép giá trị ở **Access Token**. Nếu menu không có tùy chọn này, dùng App ID và App Secret của ứng dụng đó để tạo App Access Token qua `/v27.0/oauth/access_token` với `grant_type=client_credentials` từ môi trường riêng. Giữ App Secret và Token ngoài mã nguồn, lịch sử lệnh và ảnh chụp. [Graph API Explorer](https://developers.facebook.com/tools/explorer/) · [Cách Meta cấp App Access Token](https://developers.facebook.com/documentation/facebook-login/guides/access-tokens#apptokens)
3. Trong DoTo, mở **Fanpage → Xem hạn Token** tại từng dòng và dán App Access Token vào **Token xác minh**. Bấm **Đọc thời hạn** để xem hạn Token và hạn truy cập dữ liệu. Dùng cùng một App Access Token cho các Page Token do cùng Meta App cấp. [Tham chiếu Graph API Debug Token](https://developers.facebook.com/docs/graph-api/reference/debug_token/)

## 6. Lấy Page Token dài hạn

1. Lấy **User Access Token** mới của đúng Meta App với quyền và Fanpage cần dùng. Đổi nó thành User Token dài hạn bằng `/v27.0/oauth/access_token` và `grant_type=fb_exchange_token` từ môi trường riêng. User Token dài hạn thường có hiệu lực khoảng 60 ngày. [Hướng dẫn đổi Token của Meta](https://developers.facebook.com/documentation/facebook-login/guides/access-tokens/get-long-lived/)
2. Dùng User Token dài hạn để gọi **GET** `/me/accounts?fields=id,name,access_token` và lấy `access_token` ở đúng Page ID. Page Token tạo qua luồng này có thể không có ngày hết hạn cố định. Kiểm tra lại **Is Valid**, **Expires** và **Data Access Expires** trong Access Token Debugger. Meta vẫn có thể thu hồi Token, chẳng hạn khi quyền truy cập Page bị gỡ. [Page Token dài hạn](https://developers.facebook.com/documentation/facebook-login/guides/access-tokens/get-long-lived#long-lived-page-token)

Từ DoTo 1.1.3, hàng đợi chuyển sang **Chờ Token mới** khi hết hạn đã biết hoặc khi Graph báo Token không hợp lệ. Vào **Tài khoản → Thay Token** ở đúng kết nối Fanpage. Khi xác minh thành công, DoTo tự lên lịch lại các hàng đang chờ Token của kết nối đó, theo thời gian nghỉ và hạn mức hiện hành. Các hàng tạm dừng thủ công tiếp tục chờ thao tác của bạn. Việc nhập Token mới có thể tiếp tục xóa các bài đã được bạn xác nhận trong hàng đợi.
