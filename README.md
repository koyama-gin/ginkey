# Ginkey (Windows 11)

**English** | [Tiếng Việt](README.vi.md)

**Ginkey** is a lightweight, native-Rust Windows 11 trilingual smart IME (**Vietnamese Telex / English / Japanese**), paired with an **AI Bilingual Writing Coach** overlay and a **Japanese Vocabulary** mini-app.

---

## Highlights

- **Vietnamese-first Telex + Smart English**:
  - Natural Telex (`as` → `á`, `car` → `cả`, `gì` / `gìn`, sticky-Shift `VIệt`) with double-tap or `Esc` escape (`ass` → `as`, `carr` → `car`, `itss` → `its`).
  - Automatic English/code preservation (`the`, `for`, `are`, `myVar`, `snake_case`, URLs, `git`).
- **Seamless Japanese Flow (`JP_FLOW`)**:
  - **Windows-IME-style whole-sentence conversion** (Viterbi + full Mozc 2,672×2,672 connection matrix in `jp_dict.bin`): type a full sentence without spaces (e.g. `watashihagakkouniikimasu`) and press `Tab` → `私は学校に行きます`. Navigate segments with `←/→`, resize boundaries with `Shift+←/→`, cycle candidates with `Tab`/`Shift+Tab` or `1–9` (select & jump to next segment), `Esc` to revert to Hiragana, `Enter` to commit. Learns frequent choices locally in `~/.ginkey/jp_learn.json`.
  - `Alt+Space` (or `Tab`) converts Romaji → Hiragana / Katakana / Kanji; `Tab` / `Space` commits safely without accidental `Enter` sends (`350ms` Enter Guard).
  - `Tab` automatically passes through in `EN` mode and code/terminal apps (`code.exe`, `windowsterminal.exe`, `cmd.exe`, `powershell.exe`, etc.).
- **AI Bilingual Writing Coach (`~/.ginkey/ai_coach.json`)**:
  - Translucent, click-through overlay that auto-expands upward to fit `EN`, `IPA` pronunciation, and `JP` suggestions.
  - Supports **Gemini** (default `gemini-2.5-flash-lite`, thinking disabled for speed/cost), **OpenAI**, **Groq**, **OpenRouter**, or any OpenAI-compatible `base_url`.
  - Tracks per-sentence and total estimated cost in VNĐ, saves last 50 suggestions to `ai_history.json`, and automatically skips password managers (`1password.exe`, `bitwarden.exe`, `keepassxc.exe`, etc.) and terminal/remote apps (`cmd.exe`, `powershell.exe`, `windowsterminal.exe`, `putty.exe`, `mstsc.exe`).
- **Japanese Vocab Mini-App (`~/.ginkey/jp_vocab.json`)**:
  - Compact bottom-right translucent click-through card with native **Add / Edit / Delete** Vocab Manager.
- **Text Snippets / Macros (`~/.ginkey/snippets.json`)**:
  - Type `;ty`, `;ots`, `;yor`, `;ack`, `;ok` + `Space` to expand immediately.
- **Windows Integration**:
  - Live colored System Tray badge (`VI` / `あ` / `EN`), single-instance lock, and **Run at Windows Startup** toggle.

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Alt + Space` | Toggle `VI/EN` ↔ `日本語` |
| `Ctrl + Alt + M` | Toggle `VI/EN` ↔ `日本語` |
| `Tab` / `Shift + Tab` | Convert whole Japanese sentence & cycle candidates of focused segment (passes through in `EN` / Terminal / IDE) |
| `← / →` · `Shift + ← / →` | While converting JP: move between segments / resize segment boundary |
| `Esc` | Revert active word to raw ASCII (or return from `日本語` to `VI/EN`) |
| `Ctrl + Alt + E` | Copy latest AI Coach **English** suggestion |
| `Ctrl + Alt + J` | Copy latest AI Coach **Japanese** suggestion |
| `Ctrl + Alt + A` | Toggle AI Coach on / off |
| `Ctrl + Alt + T` | Toggle **Always on Top** for the active window |

---

## Quick Start (Windows 11)

1. Download **`Ginkey-v1.1.0-win-x64.zip`** from the [Releases](../../releases) page.
2. Extract the archive (keep `jp_dict.bin` and `jp_dict.tsv` next to `ginkey.exe` for offline whole-sentence Japanese conversion).
3. Run **`ginkey.exe`**. Right-click the tray icon (`VI` / `あ` / `EN`) to switch modes, manage Japanese vocab, edit snippets, or open `ai_coach.json` to add your AI API key.

---

## Build from Source

Requires Rust toolchain (`x86_64-pc-windows-gnu` with `windres` or MSVC Build Tools with `rc.exe`).

```powershell
cd rust
cargo test
cargo build --release
```

Output binary: `rust/target/release/ginkey.exe` (or run `rust\build_release.bat`).

### Offline Japanese Dictionary (`jp_dict.tsv`)

Place `jp_dict.bin` (332k readings + lossless Mozc connection matrix) and `jp_dict.tsv` next to `ginkey.exe` (included in `Ginkey-v1.1.0-win-x64.zip`). You can regenerate `jp_dict.tsv` anytime or rebuild `jp_dict.bin` using `rust/tools/dictgen`:

```powershell
powershell -ExecutionPolicy Bypass -File rust\scripts\build_jp_dict.ps1
```

## Notes & Privacy

- **Windows SmartScreen**: Because `ginkey.exe` is an unsigned open-source binary, Windows SmartScreen may show *"Windows protected your PC"* on first launch — click **More info → Run anyway** (or build from source).
- **Run at Windows Startup**: Enabling **"Khởi động cùng Windows"** registers the current `ginkey.exe` path under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (no Startup folder shortcut needed). If you later move `ginkey.exe` to another folder, toggle the setting off and on again from the tray menu to refresh the path.
- **AI Coach Privacy**: Nothing is sent to any AI provider unless you manually configure an `api_key` in `~/.ginkey/ai_coach.json`. Password managers and terminal/remote apps are skipped automatically; your API key and last 50 suggestions (`~/.ginkey/ai_history.json`) are stored locally in plain JSON on your machine.
- **Repository Structure**:
  - `rust/` — **Active** native Windows 11 implementation (`ginkey.exe`) used for all releases.
  - `python/` — **Legacy / Outdated** early prototype kept for historical reference only; do not use for production or new development.

## License

- **Ginkey source code**: [MIT License](LICENSE)
- **Bundled Japanese dictionary (`jp_dict.tsv`)**: Derived from Google's open-source [Mozc](https://github.com/google/mozc) (`src/data/dictionary_oss/dictionary00.txt`), which incorporates BSD-3-Clause (Google Inc.), NAIST / IPAdic, ICOT Free Software, and Okinawa Dictionary data. Full upstream copyright and license notices are included in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) and bundled inside every release ZIP.
