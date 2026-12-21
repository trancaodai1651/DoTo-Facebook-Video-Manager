# Kết quả kiểm thử 1.1.7

- Fixture xác minh `/me` trả ID và tên, không cần category. Khi lỗi nhận dạng hoặc quyền đọc, token đang dùng được giữ. Đối chiếu mã HTTP và Meta đã lọc. Chưa dùng token thật để kiểm tra bản sửa.

## Kết quả kiểm thử 1.1.6

- Fixture kiểm tra kết quả chỉ gồm video trong khoảng chọn theo giờ Việt Nam. Video ngoài kỳ chỉ được lưu riêng nếu bật tùy chọn từ khi quét. Gói test 1.1.6 trước đây chưa có tùy chọn này.
- Playwright kiểm tra chọn một bài và xem trước xóa toàn bộ bài ngoài kỳ, xác nhận bằng ô đồng ý và thử lại đúng bài đã bỏ qua.
- Fixture Meta kiểm tra ngày đăng thay đổi vẫn xử lý sau khi xác nhận. Phản hồi có Post ID hoặc chủ sở hữu khác bị dừng trước DELETE. Thử lại đúng hàng để nguyên hàng chờ khác. Nâng cấp SQLite giữ xác nhận cũ ở chế độ đối chiếu nghiêm ngặt.
- EXE và MSI Windows qua kiểm tra nội dung và chữ ký Tauri. Bản thực thi mở WebView2, SQLite và React ở chế độ tự kiểm tra. Kiểm thử chưa dùng Fanpage hoặc Token Meta thật.

## Kết quả kiểm thử 1.1.5

- Playwright kiểm tra đăng nhập, gửi khoảng ngày tùy chỉnh và gọi thao tác tự cài từ nút Cập nhật. Fixture SQLite kiểm tra đầu và cuối khoảng theo múi giờ Việt Nam, đồng thời loại bài ngoài kỳ khỏi kế hoạch xóa.
- Fixture Graph kiểm tra bài có nội dung thay đổi bị bỏ qua và trả mã cụ thể khi đọc đối chiếu. Fixture quản trị mô phỏng mất kết nối giữa GET và DELETE. Bài vẫn chờ, số lần thử giữ nguyên và chưa gửi DELETE. Kiểm thử phía Admin xác nhận đình chỉ và chặn áp dụng cho hai thiết bị cùng tài khoản.
- Bản Windows x64 kiểm tra giải nén EXE/MSI, metadata, payload và khởi động WebView2, SQLite, React. DoTo Admin Windows khởi động thành công với cơ sở dữ liệu thử riêng.
- Dùng khóa thử để kiểm tra chữ ký gắn với phiên bản và tạo manifest ba loại gói. Chưa chạy nâng cấp từ một GitHub Release đã ký, cài/gỡ trên Windows sạch hoặc build macOS của phiên bản này.
- Việc đọc đối chiếu và xóa dùng fixture. Chưa xác minh nguyên nhân cụ thể của 4 bài Fanpage bị bỏ qua trên Meta thật.

## Kết quả kiểm thử 1.1.3

- Fixture Graph và SQLite kiểm tra thời hạn truy cập dữ liệu đã đến mốc thì hàng đợi chuyển sang chờ Token trước khi gọi Graph. Fixture cũng mô phỏng Meta trả lỗi `190` tại bước xóa và xác nhận bài còn ở trạng thái chờ.
- Sau khi kết nối Token thay thế cho đúng Fanpage, fixture xác nhận DoTo tự chạy lại các hàng chờ Token. Hàng tạm dừng thủ công và hàng đã hủy giữ nguyên trạng thái.
- Bản Windows kiểm tra 63 bài kiểm thử Rust trong ứng dụng, một bài tích hợp SQLite, 8 Vitest và Playwright qua 11 màn hình. Cấu hình localhost có thêm bài khôi phục hồ sơ và đặt lại kênh sau tải lại.
- Xác minh Graph dùng fixture cục bộ. Hoạt động với Token và Fanpage thật chưa được xác minh cho thay đổi 1.1.3.

## Kết quả kiểm thử 1.1.2

- Fixture Rust xác nhận thời hạn do Meta trả về, hai mốc hết hạn riêng và việc xóa mốc cũ khi thay Token. Chưa đối chiếu hạn Token qua Meta thật.
- Kiểm tra bản GitHub Pages đã triển khai bằng Chromium. Ghép phiên với Rust trên Windows, nhập kênh mẫu, tải lại hồ sơ JSON và xác nhận kênh không xuất hiện ở phiên mới. Hồ sơ giữ danh sách kênh và cài đặt. Xuất báo cáo dùng cho kết quả quét và lịch sử.
- Hồi quy thao tác xóa dùng máy chủ giả lập. Không gửi lệnh xóa thật.

## Kết quả tham chiếu của bản 1.1.1 · 18/12/2026

| Kiểm tra | Kết quả |
|---|---|
| `npm ci` và `scripts/test.ps1` | Đạt TypeScript, ESLint, Vite, 8/8 Vitest, Playwright qua 11 màn hình, cargo fmt, Clippy và 60/60 Rust dùng lockfile |
| Kết nối Fanpage | Playwright kiểm tra biểu mẫu Page ID và Page Access Token, chọn đúng Page vừa kết nối và chỉ gửi yêu cầu quét khi người dùng bấm bắt đầu |
| Graph và phục hồi | Máy chủ HTTP cục bộ kiểm tra Token sai, thiếu quyền, Page ID lệch, đọc bài, phân trang và quét. Các bài kiểm thử phục hồi xác minh SQLite giữ thời gian chặn và danh sách bài đã xác nhận |
| Đóng gói Windows x64 | `scripts/build.ps1` dùng Cargo `--locked`. Tạo EXE NSIS và MSI 1.1.1. Cả hai chưa ký số |
| Kiểm tra nội dung gói | `scripts/smoke.ps1` xác minh SHA-256, CRC32, nội dung NSIS, metadata MSI và tệp thực thi x64 trong hai gói. Windows Installer cũng giải nén thành công MSI vào thư mục kiểm thử bằng `msiexec /a` |
| Khởi động Windows 11 | `scripts/runtime-smoke.ps1` đạt với tệp thực thi bản phát hành và tệp giải nén từ MSI. SQLite, WebView2 và React Dashboard đều sẵn sàng |
| Windows sạch trên GitHub Actions | EXE và MSI đều cài, mở Dashboard và gỡ thành công. [Workflow Windows](https://github.com/trancaodai1651/DoTo-Facebook-Video-Manager/actions/runs/50250353828) |
| macOS Universal trên GitHub Actions | Đạt bộ kiểm thử với Cargo lockfile. DMG qua kiểm tra tính toàn vẹn, chữ ký ad hoc và hai kiến trúc Intel, Apple Silicon. Ứng dụng chép từ DMG khởi động đến Dashboard trên runner Apple Silicon. [Workflow macOS](https://github.com/trancaodai1651/DoTo-Facebook-Video-Manager/actions/runs/50251636168) |

Chưa xác minh lưu Token vào kho thông tin xác thực, thông báo và thao tác khay hệ thống. Chưa thử Token hoặc Page thật, Graph Multi-ID hay header hạn mức thật. Tất cả kiểm thử xóa bài dùng fixture cục bộ.

## Kết quả tham chiếu của bản 1.1.0 · 18/12/2026

Windows x64, Rust stable MSVC. Dùng máy chủ HTTP loopback, đồng hồ giả cho lịch chạy và dữ liệu thử trong SQLite riêng. Không dùng Token thật, không gửi DELETE đến Facebook, không gây giới hạn thật.

| Phạm vi | Kết quả thực chạy |
|---|---|
| TypeScript strict, ESLint, Vite production | Đạt |
| Vitest | 8/8 về quy tắc chọn và khoảng ngày |
| Playwright trên Chromium, frontend production với IPC giả | Đạt 1 luồng qua 11 màn hình. Có biểu đồ 72%, trạng thái chưa biết, khóa làm mới, tùy chỉnh, bảng ảo, không chọn, hủy, Shift, mục ẩn và xác nhận xóa bài |
| cargo fmt --check, clippy --locked --all-targets với -D warnings | Đạt |
| cargo test --locked | 59/59 trong ứng dụng, gồm 42 bài hạn mức và 17 hồi quy. Thêm 1/1 tích hợp mở lại SQLite. Không bỏ qua bài nào |
| Nâng cấp và phục hồi | Migration 002 từ dữ liệu cũ. Giữ mục thành công và chặn đang hiệu lực. Mục Sending chưa rõ kết quả sang NeedsReview. Không tự chạy khi mở lại |
| Báo cáo | CSV UTF-8 BOM, XLSX, JSON, kiểm tra công thức, giá trị và che Token mẫu. Kiểm tra riêng xuất dữ liệu usage |
| Tauri x64, NSIS và WiX | Đã build production. Cả hai tệp NotSigned. SHA-256 tính lại khớp SHA256SUMS.txt |
| Kiểm tra gói bằng scripts/smoke.ps1 | Đạt CRC32 và giải nén LZMA NSIS, đối chiếu mã x64 với dấu NSS của Tauri. WiX dark giải nén MSI đúng payload, publisher, version |
| scripts/runtime-smoke.ps1 | **Chưa đạt**. Hai lần khởi động ở thư mục dữ liệu riêng đều mở được SQLite, hết thời gian sau 60 giây ở bước WebView2. Nhật ký lần hai ghi GPU process thoát mã 0xC0000022. Chưa nhận tín hiệu React ready |
| Cài và gỡ thực tế | Chưa chạy. Đã thêm scripts/installed-smoke.ps1 cho runner Windows sạch của GitHub Actions. Đã kiểm tra cú pháp PowerShell, chưa chạy workflow |

## Đối chiếu 40 tình huống bổ sung

Các số dưới đây chỉ tình huống trong yêu cầu, có thể được ghép trong cùng một bài kiểm thử. Mã kiểm thử nằm ở src-tauri/src/quota_tests.rs, src-tauri/src/tests.rs, src-tauri/tests/sqlite.rs và tests/ui.mjs.

| Mã | Nội dung kiểm tra bằng fixture và mock |
|---|---|
| 01–11 | Các mốc 0, 49, 50, 69, 70, 79, 80, 84, 85, 95, 100% |
| 12–15 | Vắng header, sai JSON, thiếu trường, nhiều BUC và nhiều object |
| 16–17, 35–36 | Dùng chung App, khóa worker, đổi Page, chặn theo User/endpoint, nhiều Page chung BUC |
| 18–21 | HTTP 429, Retry-After số giây và ngày HTTP, mã 4/17/32/613/80001, subcode, 19 phút phục hồi |
| 22–26 | Mở lại DB, Token hết hạn, tăng vọt trong hàng, điều kiện mở chặn, dữ liệu không giảm, giới hạn lần thử |
| 27–30 | Cache, chống nhấn liên tiếp, chặn DELETE và làm mới quá sớm, bảo toàn chặn khi mất header, lọc Token mẫu khỏi dữ liệu ghi và xuất |
| 31–34 | Không lặp ID, timeout cần kiểm tra, biên chia hàng, nhóm thay đổi không đổi kế hoạch |
| 37–40 | Phát hiện lỗi throttle trong mảng con, ưu tiên tạm dừng tay, dữ liệu cũ và không hiển thị quota giả |

## Kết quả đáng chú ý

- Với 200 mục, kiểm tra 5 hàng 49 + 49 + 49 + 49 + 4. Khi mức sử dụng là 75%, một hàng 49 được chia thành 15 + 15 + 15 + 4.
- Mock tăng lên 86% sau 8 DELETE. Đã sửa lỗi giữ khóa SQLite khi phục hồi và chạy lại. Ghi nhận đúng 8 DELETE trước bước kiểm tra phục hồi, 41 sau đó, tổng 49 ID khác nhau.
- Đã sửa kỳ vọng kiểm thử ETA khi thiếu header. Có 48 khoảng chờ cho 49 mục, gồm 44 khoảng 10 giây và 4 lần nghỉ 180 giây, tổng 1.160 giây. Không cộng hai lần các mốc trùng nhau.
- Hồi quy kiểm tra chặn nhầm Page, Token thay đổi, thiếu quyền, live/chia sẻ/hỗn hợp, cursor lặp, quét một phần, snapshot không thêm bài mới, nhấn xác nhận hai lần và timeout DELETE cần duyệt lại.

## Đo SQLite một lần trong đợt chạy cuối

| Số mục giả lập | Chèn | Truy vấn | Tạo kế hoạch |
|---:|---:|---:|---:|
| 10.000 | 76,86 ms | 56,78 ms | 317,68 ms |
| 100.000 | 499,31 ms | 308,69 ms | 2,053 s |

Đây là thời gian cục bộ trong bản test. Chưa đo tốc độ mạng Meta, độ trễ WebView2 hay thời gian chạy thực tế trên 100.000 bài.

## Phạm vi chưa xác minh

Chưa xác minh phiên WebView2 native, Credential Manager, thông báo Windows, khay hệ thống, quyền Meta thực, Graph Multi-ID trên Page Post, dữ liệu header thật hay xóa bài thật. Playwright dùng IPC giả. Bộ cài dành cho kiểm thử có kiểm soát. Chỉ sử dụng trên Page thật sau khi xác minh độc lập và hiểu tác động xóa toàn bộ bài. Không hỗ trợ xóa riêng Video ID.
