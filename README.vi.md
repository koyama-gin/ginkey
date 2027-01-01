# Ginkey (Windows 11)

[English](README.md) | **Tiếng Việt**

**Ginkey** là bộ gõ đa ngôn ngữ thông minh viết bằng Rust thuần cho Windows 11 (**Tiếng Việt Telex / Tiếng Anh / Tiếng Nhật**), tích hợp sẵn **AI Bilingual Writing Coach** (gợi ý song ngữ Anh - Nhật dạng overlay) và mini-app **Từ vựng Tiếng Nhật**.

---

## Tính năng nổi bật

- **Tiếng Việt Telex + Tự giữ Tiếng Anh thông minh**:
  - Gõ Telex tự nhiên (`as` → `á`, `car` → `cả`, `gì` / `gìn`, sửa lỗi dính phím Shift `VIệt` → `Việt`), hỗ trợ gõ đúp hoặc nhấn `Esc` để giữ nguyên ký tự gốc (`ass` → `as`, `carr` → `car`, `itss` → `its`, `cowws` → `cows`).
  - Tự động bảo toàn từ tiếng Anh và code (`the`, `for`, `are`, `myVar`, `snake_case`, URL, `git`).
- **Gõ Tiếng Nhật mượt mà (`JP_FLOW`)**:
  - **Chuyển đổi cả câu kiểu Windows IME** (Viterbi + đầy đủ ma trận kết nối Mozc 2.672×2.672 trong `jp_dict.bin`): gõ liền cả câu không dấu cách (vd: `watashihagakkouniikimasu`) rồi bấm `Tab` → `私は学校に行きます`. Dùng `←/→` chuyển cụm, `Shift+←/→` co giãn ranh giới cụm, `Tab`/`Shift+Tab` đổi ứng viên, `1–9` chọn rồi tự nhảy cụm kế, `Esc` về Hiragana, `Enter` chốt. Tự học lựa chọn hay dùng tại `~/.ginkey/jp_learn.json`.
  - Nhấn `Alt+Space` (hoặc `Tab`) để chuyển Romaji → Hiragana / Katakana / Kanji; `Tab` / `Space` xác nhận an toàn tránh bấm nhầm `Enter` gửi tin nhắn (`350ms` Enter Guard).
  - Phím `Tab` tự động đi qua bình thường (pass-through) ở chế độ `EN` và trong các ứng dụng code/terminal (`code.exe`, `windowsterminal.exe`, `cmd.exe`, `powershell.exe`, v.v.).
- **AI Bilingual Writing Coach (`~/.ginkey/ai_coach.json`)**:
  - Overlay bán trong suốt, bấm xuyên (click-through), tự động mở rộng lên trên để hiển thị gợi ý `EN`, phiên âm `IPA` và `JP`.
  - Hỗ trợ **Gemini** (mặc định `gemini-2.5-flash-lite`, tắt thinking để tối ưu tốc độ & chi phí), **OpenAI**, **Groq**, **OpenRouter**, hoặc bất kỳ endpoint tương thích OpenAI qua `base_url`.
  - Theo dõi chi phí ước tính theo từng câu và tổng chi phí bằng **VNĐ**, lưu 50 gợi ý gần nhất tại `ai_history.json`, đồng thời tự động bỏ qua trình quản lý mật khẩu (`1password.exe`, `bitwarden.exe`, `keepassxc.exe`, v.v.) và ứng dụng terminal/remote (`cmd.exe`, `powershell.exe`, `windowsterminal.exe`, `putty.exe`, `mstsc.exe`).
- **Mini-App Từ vựng Tiếng Nhật (`~/.ginkey/jp_vocab.json`)**:
  - Thẻ từ vựng nhỏ gọn, bán trong suốt ở góc dưới phải màn hình, đi kèm trình **Quản lý từ vựng** (Thêm / Sửa / Xoá).
- **Chữ tắt / Macro (`~/.ginkey/snippets.json`)**:
  - Gõ `;ty`, `;ots`, `;yor`, `;ack`, `;ok` + `Space` để bung nhanh nội dung mẫu.
- **Tích hợp Windows 11**:
  - Biểu tượng System Tray hiển thị trạng thái trực tiếp (`VI` / `あ` / `EN`), khóa đơn tiến trình (single-instance), và tùy chọn **Khởi động cùng Windows**.

---

## Phím tắt

| Phím tắt | Chức năng |
|---|---|
| `Alt + Space` | Chuyển đổi `VI/EN` ↔ `日本語` |
| `Ctrl + Alt + M` | Chuyển đổi `VI/EN` ↔ `日本語` |
| `Tab` / `Shift + Tab` | Chuyển đổi cả câu tiếng Nhật & duyệt ứng viên của cụm đang chọn (đi qua bình thường ở `EN` / Terminal / IDE) |
| `← / →` · `Shift + ← / →` | Khi đang chuyển đổi tiếng Nhật: chuyển cụm / co giãn ranh giới cụm |
| `Esc` | Hoàn nguyên từ đang gõ về ASCII gốc (hoặc thoát từ `日本語` về `VI/EN`) |
| `Ctrl + Alt + E` | Sao chép gợi ý **Tiếng Anh** mới nhất từ AI Coach |
| `Ctrl + Alt + J` | Sao chép gợi ý **Tiếng Nhật** mới nhất từ AI Coach |
| `Ctrl + Alt + A` | Bật / Tắt AI Coach |
| `Ctrl + Alt + T` | Bật / Tắt **Luôn nổi trên cùng (Always on Top)** cho cửa sổ đang hoạt động |

---

## Cài đặt & Sử dụng nhanh (Windows 11)

1. Tải **`Ginkey-v1.1.0-win-x64.zip`** từ trang [Releases](../../releases).
2. Giải nén toàn bộ (giữ `jp_dict.bin` và `jp_dict.tsv` cùng thư mục với `ginkey.exe` để dùng chuyển đổi cả câu tiếng Nhật offline).
3. Chạy **`ginkey.exe`**. Nhấp chuột phải vào biểu tượng trên khay hệ thống (`VI` / `あ` / `EN`) để đổi chế độ gõ, quản lý từ vựng tiếng Nhật, chỉnh sửa chữ tắt, hoặc mở `ai_coach.json` để thêm API key AI.

---

## Build từ mã nguồn

Yêu cầu cài đặt Rust toolchain (`x86_64-pc-windows-gnu` kèm `windres`, hoặc MSVC Build Tools kèm `rc.exe`).

```powershell
cd rust
cargo test
cargo build --release
```

File thực thi đầu ra: `rust/target/release/ginkey.exe` (hoặc chạy trực tiếp `rust\build_release.bat`).

### Từ điển Tiếng Nhật Offline (`jp_dict.tsv`)

Đặt `jp_dict.bin` (332k mục đọc + ma trận kết nối Mozc đầy đủ) và `jp_dict.tsv` cùng thư mục với `ginkey.exe` (đã đóng gói sẵn trong `Ginkey-v1.1.0-win-x64.zip`). Có thể tạo lại `jp_dict.tsv` hoặc rebuild `jp_dict.bin` bằng `rust/tools/dictgen`:

```powershell
powershell -ExecutionPolicy Bypass -File rust\scripts\build_jp_dict.ps1
```

## Lưu ý & Quyền riêng tư

- **Windows SmartScreen**: Vì `ginkey.exe` là phần mềm mã nguồn mở chưa ký chứng chỉ số (unsigned), Windows SmartScreen có thể hiển thị *"Windows protected your PC"* ở lần chạy đầu tiên — chọn **More info → Run anyway** (hoặc tự build từ mã nguồn).
- **Khởi động cùng Windows**: Khi bật **"Khởi động cùng Windows"**, Ginkey sẽ ghi đường dẫn `ginkey.exe` hiện tại vào `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Nếu sau này bạn di chuyển `ginkey.exe` sang thư mục khác, hãy tắt rồi bật lại tùy chọn này trong tray menu để cập nhật đường dẫn.
- **Quyền riêng tư AI Coach**: Không có dữ liệu nào được gửi đi cho đến khi bạn tự thêm `api_key` vào `~/.ginkey/ai_coach.json`. Các trình quản lý mật khẩu và terminal/remote app được bỏ qua tự động; API key và 50 gợi ý gần nhất (`~/.ginkey/ai_history.json`) chỉ lưu cục bộ dưới dạng JSON trên máy bạn.
- **Cấu trúc thư mục**:
  - `rust/` — Phiên bản chính thức đang phát triển (`ginkey.exe`) cho Windows 11.
  - `python/` — Phiên bản thử nghiệm cũ (**Legacy / Outdated**), chỉ giữ lại để tham khảo lịch sử, không dùng cho bản phát hành.

## Giấy phép

- **Mã nguồn Ginkey**: [MIT License](LICENSE)
- **Từ điển tiếng Nhật đi kèm (`jp_dict.tsv`)**: Trích xuất từ dự án mã nguồn mở [Mozc](https://github.com/google/mozc) của Google (`src/data/dictionary_oss/dictionary00.txt`), bao gồm dữ liệu theo BSD-3-Clause (Google Inc.), NAIST / IPAdic, ICOT Free Software và Okinawa Dictionary. Toàn bộ thông báo bản quyền và giấy phép gốc được lưu trong [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) và đóng gói kèm trong mọi bản phát hành ZIP.
