# TriKey Win11 — Bàn phím 3 ngôn ngữ Nhật – Anh – Việt tối giản (Phím cứng + Touch)

Ứng dụng bàn phím & bộ gõ thông minh tối giản cho **Windows 11**, chạy thuần Python 3.11+ (không cần cài thư viện nặng) với Win32 `WH_KEYBOARD_LL` hook, `SendInput` Unicode và giao diện **Touch Keyboard** không cướp focus (`WS_EX_NOACTIVATE`).

## Tính năng cốt lõi (Cơ chế Lai — Đề xuất 4)

1. **Việt – Anh tự động không cần chuyển ngôn ngữ (`AUTO_VI_EN`)**
   - Gõ Telex chuẩn (`tieengs vieetj` → `tiếng Việt`, `truowfng` → `trường`, `dduowcj` → `được`).
   - Tự động nhận diện & phục hồi từ tiếng Anh / lập trình (`more`, `this makes sense`, `const`, `my_var`, `test123`, `git push`).
2. **Tiếng Nhật theo cụm & tự giữ nhịp (`JP_FLOW`)**
   - Đang ở chế độ Việt–Anh, chỉ cần gõ Romaji rồi nhấn **`Tab`** (hoặc chạm chip **`Tab → 日本語`** trên bàn phím cảm ứng) để chuyển sang tiếng Nhật và **tự giữ nhịp tiếng Nhật** cho các từ tiếp theo trong câu.
   - Nhấn **`Space`** để đổi ứng viên Kanji/Hiragana/Katakana, nhấn **`1–5`** hoặc chạm chip để chọn nhanh, **`Enter`** để chốt cụm, **`Esc`** để hoàn về Romaji gốc.
   - Khi nhấn **`Enter`** xuống dòng trên bộ đệm trống, bộ gõ tự động quay về `AUTO_VI_EN` (trừ khi bạn ghim app đó ở chế độ Nhật).
3. **Phím tắt `Space × 2` thông minh (chỉ khi con trỏ sát ký tự trước đó)**
   - Gõ `Space` 2 lần liên tiếp (trong 550ms) ngay sau ký tự chữ/số: tự động chèn **`. `** (tiếng Việt/Anh) hoặc **`。`** (tiếng Nhật).
   - Không kích hoạt sau khoảng trắng, sau dấu câu (`. , ! ?`) hoặc trong các app code (`code.exe`, `windowsterminal.exe`, ...).
   - Nhấn **`Backspace`** ngay sau đó để hoàn tác về 2 dấu cách nếu lỡ tay.
4. **Bàn phím cảm ứng tối giản (Touch UI) chuẩn Windows 11**
   - Nổi luôn trên cùng, không viền, **không cướp focus** khỏi cửa sổ đang gõ.
   - Có thanh gợi ý & chip chuyển nhanh tiếng Nhật, vuốt ngang thanh `Space` để đổi chế độ, hỗ trợ giao diện Sáng/Tối (`◐`) và thu gọn thành viên thuốc nổi (`—`).
5. **Tự nhớ theo từng ứng dụng & Từ điển người dùng**
   - Tự động chuyển sang `EN_ONLY` khi focus vào VS Code, Windows Terminal, PowerShell...
   - Cấu hình lưu tại `%USERPROFILE%\.trikey_win11\config.json` và từ điển Nhật bổ sung tại `%USERPROFILE%\.trikey_win11\user_dict.json`.

## Phím tắt toàn cục
- **`Tab`** (khi đang gõ từ): Chuyển cụm Romaji sang tiếng Nhật & bật nhịp `JP_FLOW`
- **`Ctrl + Alt + K`**: Ẩn / Hiện bàn phím cảm ứng (Touch Keyboard)
- **`Ctrl + Alt + M`**: Chuyển thủ công giữa `VI/EN` → `日本語` → `EN`

## Cách chạy trên Windows 11

### Cách 1: Chạy trực tiếp (khuyên dùng khi phát triển/tùy biến)
1. Cài **Python 3.11+** (từ python.org hoặc Microsoft Store).
2. Giải nén thư mục dự án và nhấp đúp **`run.bat`** (hoặc chạy `python main.py`).

### Cách 2: Đóng gói thành 1 file `TriKey.exe` độc lập
1. Nhấp đúp **`build_exe.bat`** (sẽ dùng PyInstaller build `dist\TriKey.exe`).
2. Chạy `dist\TriKey.exe` (có thể đặt shortcut vào `shell:startup` để tự khởi động cùng Windows 11).

## Chạy kiểm thử tự động (Unit Tests)
```bash
python -m unittest discover -s tests -v
```
