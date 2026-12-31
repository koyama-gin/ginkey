//! Process-isolated Japanese Random Vocabulary Mini-App (Rust native) with JSON CRUD & Manager UI.

use crate::core::ai_coach::{data_dir, extract_json_string_field, json_escape, write_atomic_retry};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocabCard {
    pub word: &'static str,
    pub reading: &'static str,
    pub meaning: &'static str,
    pub tag: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VocabEntry {
    pub word: String,
    pub reading: String,
    pub meaning: String,
    pub tag: String,
}

pub const BUILTIN_JP_VOCAB: &[VocabCard] = &[
    VocabCard { word: "進捗", reading: "しんちょく", meaning: "Tiến độ", tag: "N2 · IT" },
    VocabCard { word: "仕様書", reading: "しようしょ", meaning: "Tài liệu đặc tả (Spec)", tag: "N2 · IT" },
    VocabCard { word: "確認", reading: "かくにん", meaning: "Xác nhận", tag: "N3 · Work" },
    VocabCard { word: "修正", reading: "しゅうせい", meaning: "Chỉnh sửa / Fix", tag: "N2 · IT" },
    VocabCard { word: "対応", reading: "たいおう", meaning: "Xử lý / Đáp ứng", tag: "N2 · Work" },
    VocabCard { word: "検証", reading: "けんしょう", meaning: "Kiểm chứng / Verify", tag: "N1 · QA" },
    VocabCard { word: "品質", reading: "ひんしつ", meaning: "Chất lượng", tag: "N2 · QA" },
    VocabCard { word: "見積もり", reading: "みつもり", meaning: "Ước lượng / Báo giá", tag: "N2 · BrSE" },
    VocabCard { word: "納品", reading: "のうひん", meaning: "Bàn giao sản phẩm", tag: "N2 · BrSE" },
    VocabCard { word: "本番環境", reading: "ほんばんかんきょう", meaning: "Môi trường Production", tag: "IT" },
    VocabCard { word: "議事録", reading: "ぎじろく", meaning: "Biên bản cuộc họp", tag: "N2 · Work" },
    VocabCard { word: "締切", reading: "しめきり", meaning: "Hạn chót (Deadline)", tag: "N3 · Work" },
    VocabCard { word: "再現", reading: "さいげん", meaning: "Tái hiện lỗi (Repro)", tag: "N1 · QA" },
    VocabCard { word: "原因", reading: "げんいん", meaning: "Nguyên nhân", tag: "N3 · QA" },
    VocabCard { word: "影響範囲", reading: "えいきょうはんい", meaning: "Phạm vi ảnh hưởng", tag: "IT · BrSE" },
    VocabCard { word: "切り分け", reading: "きりわけ", meaning: "Khoanh vùng lỗi", tag: "IT · QA" },
    VocabCard { word: "基本設計", reading: "きほんせっけい", meaning: "Thiết kế cơ bản (BD)", tag: "IT · BrSE" },
    VocabCard { word: "詳細設計", reading: "しょうさいせっけい", meaning: "Thiết kế chi tiết (DD)", tag: "IT · BrSE" },
    VocabCard { word: "承知しました", reading: "しょうちしました", meaning: "Tôi đã rõ (kính ngữ)", tag: "Keigo" },
    VocabCard { word: "念のため", reading: "ねんのため", meaning: "Để chắc chắn hơn", tag: "N2 · Work" },
    VocabCard { word: "早速", reading: "さっそく", meaning: "Ngay lập tức", tag: "N2 · Work" },
    VocabCard { word: "共有", reading: "きょうゆう", meaning: "Chia sẻ (Share)", tag: "N2 · Work" },
    VocabCard { word: "不具合", reading: "ふぐあい", meaning: "Lỗi phần mềm (Bug)", tag: "IT · QA" },
    VocabCard { word: "自動化", reading: "じどうか", meaning: "Tự động hóa", tag: "IT · QA" },
];

pub fn vocab_path() -> PathBuf {
    data_dir().join("jp_vocab.json")
}

pub fn builtin_entries() -> Vec<VocabEntry> {
    BUILTIN_JP_VOCAB
        .iter()
        .map(|c| VocabEntry {
            word: c.word.to_string(),
            reading: c.reading.to_string(),
            meaning: c.meaning.to_string(),
            tag: c.tag.to_string(),
        })
        .collect()
}

pub fn vocab_to_json(entries: &[VocabEntry]) -> String {
    let mut out = String::from("[\n");
    for (i, e) in entries.iter().enumerate() {
        let comma = if i + 1 < entries.len() { "," } else { "" };
        out.push_str(&format!(
            "  {{\"word\": \"{}\", \"reading\": \"{}\", \"meaning\": \"{}\", \"tag\": \"{}\"}}{}\n",
            json_escape(&e.word),
            json_escape(&e.reading),
            json_escape(&e.meaning),
            json_escape(&e.tag),
            comma
        ));
    }
    out.push_str("]\n");
    out
}

pub fn vocab_from_json(s: &str) -> Vec<VocabEntry> {
    let mut res = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut depth = 0i32;
    let mut obj_start: Option<usize> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    obj_start = Some(i);
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(start) = obj_start.take() {
                        let obj = &s[start..=i];
                        let word = extract_json_string_field(obj, "word").unwrap_or_default();
                        if !word.trim().is_empty() {
                            res.push(VocabEntry {
                                word: word.trim().to_string(),
                                reading: extract_json_string_field(obj, "reading").unwrap_or_default(),
                                meaning: extract_json_string_field(obj, "meaning").unwrap_or_default(),
                                tag: extract_json_string_field(obj, "tag").unwrap_or_default(),
                            });
                        }
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    res
}

pub fn save_vocab(entries: &[VocabEntry]) -> std::io::Result<()> {
    write_atomic_retry(&vocab_path(), &vocab_to_json(entries))
}

pub fn load_vocab_or_init() -> Vec<VocabEntry> {
    let path = vocab_path();
    if let Ok(content) = fs::read_to_string(&path) {
        let parsed = vocab_from_json(&content);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    let def = builtin_entries();
    let _ = save_vocab(&def);
    def
}

pub fn vocab_add(entries: &mut Vec<VocabEntry>, entry: VocabEntry) -> bool {
    if entry.word.trim().is_empty() {
        return false;
    }
    entries.push(VocabEntry {
        word: entry.word.trim().to_string(),
        reading: entry.reading.trim().to_string(),
        meaning: entry.meaning.trim().to_string(),
        tag: entry.tag.trim().to_string(),
    });
    true
}

pub fn vocab_update(entries: &mut [VocabEntry], idx: usize, entry: VocabEntry) -> bool {
    if idx >= entries.len() || entry.word.trim().is_empty() {
        return false;
    }
    entries[idx] = VocabEntry {
        word: entry.word.trim().to_string(),
        reading: entry.reading.trim().to_string(),
        meaning: entry.meaning.trim().to_string(),
        tag: entry.tag.trim().to_string(),
    };
    true
}

pub fn vocab_delete(entries: &mut Vec<VocabEntry>, idx: usize) -> bool {
    if idx >= entries.len() {
        return false;
    }
    entries.remove(idx);
    true
}

pub fn pick_next_card(prev_idx: usize, seed: u64) -> (usize, VocabCard) {
    let n = BUILTIN_JP_VOCAB.len();
    let mut idx = (seed as usize) % n;
    if n > 1 && idx == prev_idx {
        idx = (idx + 1) % n;
    }
    (idx, BUILTIN_JP_VOCAB[idx])
}

pub fn pick_next_entry_idx(prev_idx: usize, len: usize, seed: u64) -> usize {
    if len == 0 {
        return 0;
    }
    let mut idx = (seed as usize) % len;
    if len > 1 && idx == prev_idx {
        idx = (idx + 1) % len;
    }
    idx
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub fn run_jp_vocab_window() {
    use crate::core::ai_coach::{config_path, AiCoachConfig};
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{SystemTime, UNIX_EPOCH};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, FrameRect,
        InvalidateRect, SelectObject, SetBkMode, SetTextColor, DT_LEFT, DT_SINGLELINE, PAINTSTRUCT, TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
        LoadCursorW, PostQuitMessage, RegisterClassW, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW,
        SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage, GWL_EXSTYLE, HWND_NOTOPMOST,
        HWND_TOPMOST, IDC_ARROW, LWA_ALPHA, MA_NOACTIVATE, MSG, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNOACTIVATE, WM_DESTROY, WM_MOUSEACTIVATE, WM_PAINT,
        WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT, WS_POPUP,
    };

    const OVERLAY_W: i32 = 240;
    const OVERLAY_H: i32 = 78;
    const TIMER_VOCAB: usize = 1;
    const TIMER_POLL: usize = 2;

    static CARD_IDX: AtomicUsize = AtomicUsize::new(0);
    static CLICK_THROUGH: AtomicBool = AtomicBool::new(true);
    static ALWAYS_ON_TOP: AtomicBool = AtomicBool::new(true);
    static LAST_OPACITY: AtomicU8 = AtomicU8::new(185);
    static LAST_INTERVAL_SEC: AtomicU64 = AtomicU64::new(60);
    static LAST_FILE_SIG: AtomicU64 = AtomicU64::new(0);
    static CFG_SIG: AtomicU64 = AtomicU64::new(0);
    static ENTRIES: OnceLock<Mutex<Vec<VocabEntry>>> = OnceLock::new();

    fn now_seed() -> u64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
    }

    fn path_sig(path: &std::path::Path) -> u64 {
        let Ok(meta) = fs::metadata(path) else { return 0 };
        let len = meta.len();
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        len ^ mtime
    }

    fn file_sig() -> u64 {
        path_sig(&vocab_path())
    }

    unsafe fn sync_click_through(hwnd: HWND, click_through: bool) {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let want = if click_through {
            ex | (WS_EX_TRANSPARENT as isize)
        } else {
            ex & !(WS_EX_TRANSPARENT as isize)
        };
        if want != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want);
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_TIMER => {
                if wp == TIMER_VOCAB {
                    let store = ENTRIES.get_or_init(|| Mutex::new(load_vocab_or_init()));
                    let len = store.lock().map(|g| g.len()).unwrap_or(0);
                    let prev = CARD_IDX.load(Ordering::Relaxed);
                    CARD_IDX.store(pick_next_entry_idx(prev, len, now_seed()), Ordering::Relaxed);
                    InvalidateRect(hwnd, null_mut(), 1);
                } else if wp == TIMER_POLL {
                    if !crate::miniapps::is_parent_alive() {
                        PostQuitMessage(0);
                        return 0;
                    }
                    let c_sig = path_sig(&config_path());
                    if c_sig != CFG_SIG.swap(c_sig, Ordering::Relaxed) {
                        let cfg = AiCoachConfig::load_or_create();
                        let prev_ct = CLICK_THROUGH.swap(cfg.click_through, Ordering::Relaxed);
                        if prev_ct != cfg.click_through {
                            sync_click_through(hwnd, cfg.click_through);
                        }
                        if ALWAYS_ON_TOP.swap(cfg.always_on_top, Ordering::Relaxed) != cfg.always_on_top {
                            let insert_after = if cfg.always_on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
                            SetWindowPos(
                                hwnd,
                                insert_after,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                            );
                        }
                        if LAST_OPACITY.swap(cfg.opacity, Ordering::Relaxed) != cfg.opacity {
                            SetLayeredWindowAttributes(hwnd, 0, cfg.opacity, LWA_ALPHA);
                        }
                        if LAST_INTERVAL_SEC.swap(cfg.vocab_interval_sec, Ordering::Relaxed) != cfg.vocab_interval_sec {
                            SetTimer(hwnd, TIMER_VOCAB, (cfg.vocab_interval_sec * 1000) as u32, None);
                        }
                    }
                    let sig = file_sig();
                    if sig != LAST_FILE_SIG.load(Ordering::Relaxed) {
                        LAST_FILE_SIG.store(sig, Ordering::Relaxed);
                        let fresh = load_vocab_or_init();
                        let store = ENTRIES.get_or_init(|| Mutex::new(Vec::new()));
                        if let Ok(mut guard) = store.lock() {
                            *guard = fresh;
                        }
                        InvalidateRect(hwnd, null_mut(), 1);
                    }
                }
                return 0;
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let rect = RECT { left: 0, top: 0, right: OVERLAY_W, bottom: OVERLAY_H };
                let brush = CreateSolidBrush(0x00261F1F);
                FillRect(hdc, &rect, brush);
                DeleteObject(brush as _);
                let border = CreateSolidBrush(0x00483D3B);
                FrameRect(hdc, &rect, border);
                DeleteObject(border as _);

                SetBkMode(hdc, TRANSPARENT as i32);
                let store = ENTRIES.get_or_init(|| Mutex::new(load_vocab_or_init()));
                let entry_opt = store.lock().ok().and_then(|g| {
                    if g.is_empty() {
                        None
                    } else {
                        Some(g[CARD_IDX.load(Ordering::Relaxed) % g.len()].clone())
                    }
                });

                if let Some(card) = entry_opt {
                    let font_name = wide("Yu Gothic UI");
                    let f_big = CreateFontW(-20, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
                    let old_f = SelectObject(hdc, f_big as _);
                    SetTextColor(hdc, 0x00FCFAF8);
                    let w_txt = wide(&card.word);
                    let mut r1 = RECT { left: 10, top: 6, right: 230, bottom: 32 };
                    DrawTextW(hdc, w_txt.as_ptr(), -1, &mut r1, DT_LEFT | DT_SINGLELINE);

                    let f_sm = CreateFontW(-13, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
                    SelectObject(hdc, f_sm as _);
                    SetTextColor(hdc, 0x00FDC593);
                    let r_txt = wide(&format!("{}  [{}]", card.reading, card.tag));
                    let mut r2 = RECT { left: 10, top: 32, right: 230, bottom: 52 };
                    DrawTextW(hdc, r_txt.as_ptr(), -1, &mut r2, DT_LEFT | DT_SINGLELINE);

                    SetTextColor(hdc, 0x00D8D4D4);
                    let m_txt = wide(&card.meaning);
                    let mut r3 = RECT { left: 10, top: 52, right: 230, bottom: 72 };
                    DrawTextW(hdc, m_txt.as_ptr(), -1, &mut r3, DT_LEFT | DT_SINGLELINE);

                    SelectObject(hdc, old_f);
                    DeleteObject(f_big as _);
                    DeleteObject(f_sm as _);
                }

                EndPaint(hwnd, &ps);
                return 0;
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }

    unsafe {
        let cfg = AiCoachConfig::load_or_create();
        CFG_SIG.store(path_sig(&config_path()), Ordering::Relaxed);
        CLICK_THROUGH.store(cfg.click_through, Ordering::Relaxed);
        ALWAYS_ON_TOP.store(cfg.always_on_top, Ordering::Relaxed);
        let init_entries = load_vocab_or_init();
        let init_len = init_entries.len();
        let _ = ENTRIES.set(Mutex::new(init_entries));
        LAST_FILE_SIG.store(file_sig(), Ordering::Relaxed);
        CARD_IDX.store(pick_next_entry_idx(0, init_len, now_seed()), Ordering::Relaxed);

        let hinst = GetModuleHandleW(null_mut());
        let cls = wide("GinkeyMiniVocabClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: cls.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let mut wa: RECT = std::mem::zeroed();
        let (wa_right, wa_bottom) =
            if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut RECT as *mut _, 0) != 0 {
                (wa.right, wa.bottom)
            } else {
                (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN) - 48)
            };
        let title = wide("Ginkey MiniApp JP Vocab");
        let mut ex_style = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        if cfg.always_on_top {
            ex_style |= WS_EX_TOPMOST;
        }
        if cfg.click_through {
            ex_style |= WS_EX_TRANSPARENT;
        }
        let hwnd = CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            wa_right - OVERLAY_W - 18,
            wa_bottom - OVERLAY_H - 12,
            OVERLAY_W,
            OVERLAY_H,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        LAST_OPACITY.store(cfg.opacity, Ordering::Relaxed);
        LAST_INTERVAL_SEC.store(cfg.vocab_interval_sec, Ordering::Relaxed);
        SetLayeredWindowAttributes(hwnd, 0, cfg.opacity, LWA_ALPHA);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, TIMER_VOCAB, (cfg.vocab_interval_sec * 1000) as u32, None);
        SetTimer(hwnd, TIMER_POLL, 1_000, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(windows)]
pub fn run_jp_vocab_manager_window() {
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{CreateFontW, DeleteObject, GetStockObject, DEFAULT_GUI_FONT};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetDlgItem, GetMessageW, GetSystemMetrics,
        GetWindowTextW, LoadCursorW, LoadIconW, PostQuitMessage, RegisterClassW, SendMessageW, SetTimer,
        SetWindowTextW, ShowWindow, TranslateMessage, ES_AUTOHSCROLL, IDC_ARROW, LBS_NOTIFY, LB_ADDSTRING,
        LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, MSG, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WM_COMMAND,
        WM_CREATE, WM_DESTROY, WM_SETFONT, WM_TIMER, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_OVERLAPPED,
        WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
    };

    const TIMER_MGR_POLL: usize = 1;

    const ID_LIST: i32 = 101;
    const ID_WORD: i32 = 102;
    const ID_READ: i32 = 103;
    const ID_MEAN: i32 = 104;
    const ID_TAG: i32 = 105;
    const ID_BTN_ADD: i32 = 201;
    const ID_BTN_SAVE: i32 = 202;
    const ID_BTN_DEL: i32 = 203;
    const ID_BTN_JSON: i32 = 204;
    const LBN_SELCHANGE: u32 = 1;

    static MGR_ENTRIES: OnceLock<Mutex<Vec<VocabEntry>>> = OnceLock::new();
    static MGR_FONT: AtomicIsize = AtomicIsize::new(0);

    unsafe fn get_edit_text(hwnd: HWND, id: i32) -> String {
        let ctrl = GetDlgItem(hwnd, id);
        if ctrl.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(ctrl, buf.as_mut_ptr(), buf.len() as i32);
        if len <= 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..len as usize])
        }
    }

    unsafe fn set_edit_text(hwnd: HWND, id: i32, text: &str) {
        let ctrl = GetDlgItem(hwnd, id);
        if !ctrl.is_null() {
            let w = wide(text);
            SetWindowTextW(ctrl, w.as_ptr());
        }
    }

    unsafe fn refresh_listbox(hwnd: HWND, select_idx: Option<usize>) {
        let lb = GetDlgItem(hwnd, ID_LIST);
        if lb.is_null() {
            return;
        }
        SendMessageW(lb, LB_RESETCONTENT, 0, 0);
        let store = MGR_ENTRIES.get_or_init(|| Mutex::new(load_vocab_or_init()));
        if let Ok(guard) = store.lock() {
            for e in guard.iter() {
                let line = wide(&format!("{} ({}) — {} [{}]", e.word, e.reading, e.meaning, e.tag));
                SendMessageW(lb, LB_ADDSTRING, 0, line.as_ptr() as isize);
            }
            if let Some(idx) = select_idx {
                if idx < guard.len() {
                    SendMessageW(lb, LB_SETCURSEL, idx, 0);
                    let e = &guard[idx];
                    set_edit_text(hwnd, ID_WORD, &e.word);
                    set_edit_text(hwnd, ID_READ, &e.reading);
                    set_edit_text(hwnd, ID_MEAN, &e.meaning);
                    set_edit_text(hwnd, ID_TAG, &e.tag);
                    return;
                }
            }
            set_edit_text(hwnd, ID_WORD, "");
            set_edit_text(hwnd, ID_READ, "");
            set_edit_text(hwnd, ID_MEAN, "");
            set_edit_text(hwnd, ID_TAG, "");
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn create_ctrl(
        hinst: HINSTANCE,
        parent: HWND,
        cls: &str,
        text: &str,
        style: u32,
        ex_style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        id: i32,
        font: isize,
    ) -> HWND {
        let c = wide(cls);
        let t = wide(text);
        let ctrl = CreateWindowExW(
            ex_style,
            c.as_ptr(),
            t.as_ptr(),
            style | WS_CHILD | WS_VISIBLE,
            x,
            y,
            w,
            h,
            parent,
            id as isize as _,
            hinst,
            null_mut(),
        );
        if font != 0 {
            SendMessageW(ctrl, WM_SETFONT, font as usize, 1);
        }
        ctrl
    }

    unsafe extern "system" fn mgr_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_CREATE => {
                let hinst = GetModuleHandleW(null_mut());
                let font_name = wide("Yu Gothic UI");
                let font = CreateFontW(-14, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr()) as isize;
                if font != 0 {
                    MGR_FONT.store(font, Ordering::Relaxed);
                }
                let f = if font != 0 { font } else { GetStockObject(DEFAULT_GUI_FONT) as isize };

                create_ctrl(
                    hinst,
                    hwnd,
                    "LISTBOX",
                    "",
                    (LBS_NOTIFY as u32) | WS_VSCROLL | WS_BORDER | WS_TABSTOP,
                    0,
                    12,
                    12,
                    420,
                    168,
                    ID_LIST,
                    f,
                );

                create_ctrl(hinst, hwnd, "STATIC", "Từ vựng:", 0, 0, 12, 190, 80, 20, 0, f);
                create_ctrl(hinst, hwnd, "EDIT", "", WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, 96, 188, 336, 24, ID_WORD, f);

                create_ctrl(hinst, hwnd, "STATIC", "Cách đọc:", 0, 0, 12, 220, 80, 20, 0, f);
                create_ctrl(hinst, hwnd, "EDIT", "", WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, 96, 218, 336, 24, ID_READ, f);

                create_ctrl(hinst, hwnd, "STATIC", "Nghĩa:", 0, 0, 12, 250, 80, 20, 0, f);
                create_ctrl(hinst, hwnd, "EDIT", "", WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, 96, 248, 336, 24, ID_MEAN, f);

                create_ctrl(hinst, hwnd, "STATIC", "Tag:", 0, 0, 12, 280, 80, 20, 0, f);
                create_ctrl(hinst, hwnd, "EDIT", "", WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, 96, 278, 336, 24, ID_TAG, f);

                create_ctrl(hinst, hwnd, "BUTTON", "Thêm", WS_TABSTOP, 0, 12, 314, 96, 30, ID_BTN_ADD, f);
                create_ctrl(hinst, hwnd, "BUTTON", "Lưu sửa", WS_TABSTOP, 0, 118, 314, 96, 30, ID_BTN_SAVE, f);
                create_ctrl(hinst, hwnd, "BUTTON", "Xoá", WS_TABSTOP, 0, 224, 314, 96, 30, ID_BTN_DEL, f);
                create_ctrl(hinst, hwnd, "BUTTON", "Mở JSON", WS_TABSTOP, 0, 330, 314, 102, 30, ID_BTN_JSON, f);

                refresh_listbox(hwnd, Some(0));
                SetTimer(hwnd, TIMER_MGR_POLL, 2_000, None);
                return 0;
            }
            WM_TIMER => {
                if wp == TIMER_MGR_POLL && !crate::miniapps::is_parent_alive() {
                    PostQuitMessage(0);
                }
                return 0;
            }
            WM_COMMAND => {
                let id = (wp & 0xFFFF) as i32;
                let notif = ((wp >> 16) & 0xFFFF) as u32;
                let store = MGR_ENTRIES.get_or_init(|| Mutex::new(load_vocab_or_init()));

                if id == ID_LIST && notif == LBN_SELCHANGE {
                    let lb = GetDlgItem(hwnd, ID_LIST);
                    let sel = SendMessageW(lb, LB_GETCURSEL, 0, 0);
                    if sel >= 0 {
                        if let Ok(guard) = store.lock() {
                            if let Some(e) = guard.get(sel as usize) {
                                set_edit_text(hwnd, ID_WORD, &e.word);
                                set_edit_text(hwnd, ID_READ, &e.reading);
                                set_edit_text(hwnd, ID_MEAN, &e.meaning);
                                set_edit_text(hwnd, ID_TAG, &e.tag);
                            }
                        }
                    }
                    return 0;
                }

                match id {
                    ID_BTN_ADD => {
                        let entry = VocabEntry {
                            word: get_edit_text(hwnd, ID_WORD),
                            reading: get_edit_text(hwnd, ID_READ),
                            meaning: get_edit_text(hwnd, ID_MEAN),
                            tag: get_edit_text(hwnd, ID_TAG),
                        };
                        let mut new_idx = None;
                        if let Ok(mut guard) = store.lock() {
                            if vocab_add(&mut guard, entry) {
                                let _ = save_vocab(&guard);
                                new_idx = Some(guard.len() - 1);
                            }
                        }
                        if new_idx.is_some() {
                            refresh_listbox(hwnd, new_idx);
                        }
                    }
                    ID_BTN_SAVE => {
                        let lb = GetDlgItem(hwnd, ID_LIST);
                        let sel = SendMessageW(lb, LB_GETCURSEL, 0, 0);
                        if sel >= 0 {
                            let idx = sel as usize;
                            let entry = VocabEntry {
                                word: get_edit_text(hwnd, ID_WORD),
                                reading: get_edit_text(hwnd, ID_READ),
                                meaning: get_edit_text(hwnd, ID_MEAN),
                                tag: get_edit_text(hwnd, ID_TAG),
                            };
                            let mut updated = false;
                            if let Ok(mut guard) = store.lock() {
                                if vocab_update(&mut guard, idx, entry) {
                                    let _ = save_vocab(&guard);
                                    updated = true;
                                }
                            }
                            if updated {
                                refresh_listbox(hwnd, Some(idx));
                            }
                        }
                    }
                    ID_BTN_DEL => {
                        let lb = GetDlgItem(hwnd, ID_LIST);
                        let sel = SendMessageW(lb, LB_GETCURSEL, 0, 0);
                        if sel >= 0 {
                            let idx = sel as usize;
                            let mut next_sel = None;
                            if let Ok(mut guard) = store.lock() {
                                if vocab_delete(&mut guard, idx) {
                                    let _ = save_vocab(&guard);
                                    if !guard.is_empty() {
                                        next_sel = Some(idx.min(guard.len() - 1));
                                    }
                                }
                            }
                            refresh_listbox(hwnd, next_sel);
                        }
                    }
                    ID_BTN_JSON => {
                        let _ = load_vocab_or_init();
                        let _ = std::process::Command::new("notepad.exe").arg(vocab_path()).spawn();
                    }
                    _ => {}
                }
                return 0;
            }
            WM_DESTROY => {
                let f = MGR_FONT.swap(0, Ordering::Relaxed);
                if f != 0 {
                    DeleteObject(f as _);
                }
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }

    unsafe {
        let _ = MGR_ENTRIES.set(Mutex::new(load_vocab_or_init()));
        let hinst = GetModuleHandleW(null_mut());
        let cls = wide("GinkeyVocabManagerClass");
        #[allow(clippy::manual_dangling_ptr)]
        let h_icon = LoadIconW(hinst, 1usize as *const u16);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(mgr_wndproc),
            hInstance: hinst,
            hIcon: h_icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: 6_isize as _, // COLOR_WINDOW + 1
            lpszClassName: cls.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let w = 460;
        let h = 395;
        let title = wide("Ginkey — Quản lý Từ vựng Tiếng Nhật");
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            (sw - w) / 2,
            (sh - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        ShowWindow(hwnd, SW_SHOW);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
