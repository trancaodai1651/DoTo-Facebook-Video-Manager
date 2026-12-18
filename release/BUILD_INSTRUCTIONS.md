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
