# Build Windows x64

Cài Windows 10 hoặc 11 x64, Microsoft C++ Build Tools với Windows SDK, Rust stable MSVC, Node.js 26 với npm, WebView2 Evergreen, Python 3.13 và WiX Toolset 3.14.1. Thêm thư mục chứa candle.exe, light.exe và dark.exe vào PATH hoặc dùng bộ WiX 3.14 trong cache Tauri. Lần đầu cần mạng để tải gói, công cụ NSIS và Chromium.

Từ thư mục gốc trong PowerShell, chạy lần lượt các lệnh sau.

```powershell
.\scripts\setup.ps1
.\scripts\test.ps1
.\scripts\build.ps1
.\scripts\smoke.ps1
.\scripts\runtime-smoke.ps1
```

Dùng `scripts/dev.ps1` khi phát triển. Trước khi chạy tự kiểm tra, đóng các bản ứng dụng đang mở. Xem log tại .work/runtime.log. Chế độ --self-test sử dụng thư mục tạm mới, khởi tạo SQLite và chờ Dashboard gửi tín hiệu sẵn sàng qua IPC. Chế độ này không cho kết nối Meta.

Tauri CLI tạo NSIS. WiX biên dịch scripts/installer.wxs trực tiếp từ tệp x64 production, với gói per-user. Bản MSI yêu cầu máy có WebView2 trước. Quy trình smoke kiểm CRC, giải nén và so khớp payload, không thực hiện cài đặt. Workflow thủ công trong .github/workflows/windows.yml cần được chạy trên máy Windows có mạng để xác minh môi trường sạch. Trên runner Windows do GitHub cung cấp, scripts/installed-smoke.ps1 cài, chạy --self-test và gỡ từng gói. Không chạy bước này trên máy làm việc.

Bản 1.1.1 đã chạy `npm ci` với lockfile. Các lệnh kiểm thử và đóng gói Rust dùng `--locked`. Không dùng thư mục .work làm nguồn build trên máy khác.

Tệp ZIP và Git bundle đã có trong thư mục release là bản lưu mã nguồn 1.1.0.

## Build macOS Universal

Trên macOS, cài Xcode Command Line Tools, Rust stable và Node.js 26. Chạy từ thư mục gốc.

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm ci --no-audit --no-fund
npm run tauri -- build --target universal-apple-darwin --bundles dmg -- --locked
```

DMG nằm trong `src-tauri/target/universal-apple-darwin/release/bundle/dmg`. Workflow **Verify macOS Universal installer** xác minh DMG, kiểm tra slice Intel và Apple Silicon, rồi chạy chế độ tự kiểm tra với ứng dụng lấy từ DMG.

## Đăng nhập bản desktop

Bản kiểm thử mặc định dùng dịch vụ DoTo Admin tại `http://127.0.0.1:14732/`. Khi đóng gói cho nhiều máy, đặt biến build `DOTO_ADMIN_URL` thành URL HTTPS gốc của dịch vụ. Địa chỉ được nhúng trong bản cài. Phiên desktop cần tài khoản do Admin tạo. Dịch vụ mất kết nối sẽ làm hàng đợi chờ trước yêu cầu Graph tiếp theo.

Sau khi đăng nhập, app gửi thông tin hoạt động, tối đa 30 hàng đợi và mã lỗi đã lọc theo đợt khoảng 15 giây. Báo cáo không chứa Token, Page ID, Post ID, nội dung bài, tên máy hoặc nội dung gốc do Meta trả về. DoTo Admin gắn dữ liệu với tài khoản và thiết bị của phiên đã xác thực. Bản cài kiểm thử công khai dùng DoTo Admin chạy trên cùng máy. DoTo Admin được phân phối riêng.

## Gói tự cập nhật

Tạo và giữ một cặp khóa ký Tauri cho kênh ổn định. Đặt khóa công khai qua biến `DOTO_UPDATE_PUBKEY`, khóa riêng qua secret `TAURI_SIGNING_PRIVATE_KEY` và mật khẩu khóa qua secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Khóa ký cập nhật Tauri và chữ ký hệ điều hành phục vụ hai mục đích riêng.

1. Build Windows bằng `scripts/build.ps1` để tạo EXE và MSI cùng `.sig` tương ứng. Chạy workflow macOS Universal để tạo DMG và gói `.app.tar.gz` đã ký.
2. Gom ba gói cập nhật và các tệp `.sig` vào cùng thư mục rồi chạy `node scripts/updater.mjs manifest <thu-muc>`. Đính kèm `latest.json`, ba gói cập nhật và các bộ cài vào đúng GitHub Release trùng phiên bản trong `tauri.conf.json`.
3. Kiểm tra nâng cấp từ một bản đã cài và có cùng khóa công khai. Kiểm tra riêng Windows EXE, Windows MSI và macOS Universal. Bản 1.1.4 cần tải bộ cài 1.1.5 lần đầu để bắt đầu dùng trình tự cập nhật đã ký.

Tham khảo [Tauri Updater](https://v2.tauri.app/plugin/updater/).
