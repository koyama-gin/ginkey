# TriKey Win11 (Rust Native Edition)

Bản viết lại bằng **Rust** siêu nhẹ cho Windows 11 (chỉ dùng `windows-sys`, không cần Python runtime, độ trễ phím < 0.1ms, đóng gói 1 file `.exe` duy nhất).

## Tính năng nổi bật
- **Việt – Anh tự động (`AUTO_VI_EN`)**:
  - Hỗ trợ gõ dấu & `w` ở cuối từ: `nuaxw`/`nuawx` → `nữa` (đã sửa lỗi `hơn nuẵ`), `cuarw` → `cửa`, `truongwf` → `trường`, `dduocwj` → `được`.
  - **`w` đứng riêng luôn là `w`** (không biến thành `ư`, giữ nguyên tốc độ gõ `we`, `win`, `windows`, `tw`, `sw` trong khi `uw/ow/aw/uow/uaw` tiếng Việt vẫn giữ nguyên).
- **Tiếng Nhật thông minh (`JP_FLOW`) + Layout vuốt 9 phím (`かな9`)**:
  - **`Tab`** chọn & duyệt ứng viên tiếng Nhật; **`Space`** luôn gõ dấu cách.
  - **Safe Enter Guard (350ms)** chống gửi nhầm tin nhắn Slack/Teams/Chatwork.
- **Bơm ký tự lai `SendInput` + `CF_UNICODETEXT` Clipboard Paste**: Tương thích mọi ứng dụng Windows 11 (Notepad, VS Code, Terminal, Office, Chrome, Slack, Teams).
- **Âm thanh phản hồi tổng hợp trong RAM** (`PlaySoundW` với `SND_MEMORY`, không ghi file tạm).
- **Bộ test 999 case dễ lỗi nhất** trong `tests/test_999_hardest.rs`.

## Chạy kiểm thử & Build trên Windows 11
1. Cài Rust từ [rustup.rs](https://rustup.rs/).
2. Chạy kiểm thử 999 case: nhấp đúp **`run_tests.bat`** (hoặc `cargo test`).
3. Build bản release `.exe`: nhấp đúp **`build_release.bat`** (xuất ra `target\release\trikey-win11.exe`).
