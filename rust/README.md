# Ginkey (Native Rust Core)

Native Win32 implementation of **Ginkey** (`ginkey.exe`):
- `src/core/`: Telex (`vietnamese.rs`), Romaji/Kanji (`japanese.rs`), IME state machine (`engine.rs`), AI Coach (`ai_coach.rs`), Text Snippets (`snippets.rs`).
- `src/miniapps/`: Japanese Vocab overlay + Manager (`jp_vocab.rs`), AI Coach overlay (`ai_coach_overlay.rs`).
- `src/platform/`: Global keyboard/mouse hooks & SendInput (`win32_backend.rs`), System Tray (`tray_icon.rs`), Windows Startup (`startup.rs`).

## Commands

```powershell
# Run all tests (999-hardest + engine audit + AI coach & snippets)
.\run_tests.bat

# Build release binary (target\release\ginkey.exe)
.\build_release.bat
```
