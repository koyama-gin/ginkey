//! Native Win32 Global Keyboard Hook (WH_KEYBOARD_LL) + Hybrid SendInput / CF_UNICODETEXT Paste.

use crate::core::engine::OutputAction;

/// Map standard US QWERTY virtual-key code + Shift/CapsLock state to a printable ASCII character.
pub fn vk_to_char(vk_code: u16, shift: bool, caps_lock: bool) -> Option<char> {
    if (0x41..=0x5A).contains(&vk_code) {
        let ch = (vk_code as u8 as char).to_ascii_lowercase();
        return Some(if shift ^ caps_lock { ch.to_ascii_uppercase() } else { ch });
    }
    let pair = match vk_code {
        0x30 => ('0', ')'),
        0x31 => ('1', '!'),
        0x32 => ('2', '@'),
        0x33 => ('3', '#'),
        0x34 => ('4', '$'),
        0x35 => ('5', '%'),
        0x36 => ('6', '^'),
        0x37 => ('7', '&'),
        0x38 => ('8', '*'),
        0x39 => ('9', '('),
        0xBA => (';', ':'),
        0xBB => ('=', '+'),
        0xBC => (',', '<'),
        0xBD => ('-', '_'),
        0xBE => ('.', '>'),
        0xBF => ('/', '?'),
        0xC0 => ('`', '~'),
        0xDB => ('[', '{'),
        0xDC => ('\\', '|'),
        0xDD => (']', '}'),
        0xDE => ('\'', '"'),
        _ => return None,
    };
    Some(if shift { pair.1 } else { pair.0 })
}

#[cfg(windows)]
pub mod win {
    use super::*;
    use std::path::Path;
    use std::ptr::{copy_nonoverlapping, null_mut};
    use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicUsize, Ordering};
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::thread;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{CloseHandle, GlobalFree, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows_sys::Win32::System::Threading::{
        GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, GetKeyState, MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
        KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_ESCAPE, VK_LCONTROL, VK_LMENU,
        VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE,
        VK_TAB, VK_V,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowLongPtrW,
        GetWindowThreadProcessId, PostThreadMessageW, SetWindowPos, SetWindowsHookExW, TranslateMessage,
        UnhookWindowsHookEx, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
        MSLLHOOKSTRUCT, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN,
        WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WS_EX_TOPMOST,
    };

    use crate::core::ai_coach::{is_sensitive_app, AiCoachConfig, AiCoachWorker, AiSuggestion, SentenceTracker};
    use crate::core::engine::{ArrowDir, InputMode, TriKeyEngine};
    use crate::core::snippets::{load_snippets_or_init, match_snippet_with_telex, snippets_path};

    const HK_ALT_SPACE: u8 = 0;
    const HK_ALT_SHIFT_SPACE: u8 = 1;
    const HK_SHIFT_SPACE: u8 = 2;
    const HK_CTRL_ALT_M: u8 = 3;

    static SWITCH_HOTKEY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(HK_ALT_SPACE);

    pub fn set_switch_hotkey(key: &str) {
        let val = match key {
            "alt_shift_space" => HK_ALT_SHIFT_SPACE,
            "shift_space" => HK_SHIFT_SPACE,
            "ctrl_alt_m" => HK_CTRL_ALT_M,
            _ => HK_ALT_SPACE,
        };
        SWITCH_HOTKEY.store(val, Ordering::Relaxed);
    }

    fn show_mode_toast(mode: InputMode) {
        match mode {
            InputMode::AutoViEn => crate::platform::toast::win::show_toast("VI / EN", 0x00EB6325),
            InputMode::JpFlow => crate::platform::toast::win::show_toast("日本語  (JP)", 0x002626DC),
            InputMode::EnOnly => crate::platform::toast::win::show_toast("EN  (English)", 0x00699605),
        }
    }

    fn sync_candidate_overlay(eng: &TriKeyEngine) {
        if let Some((segs, focus)) = eng.conversion_state() {
            let seg_labels: Vec<String> = segs.iter().map(|s| s.surface.clone()).collect();
            let (cands, sel) = segs
                .get(focus)
                .map(|s| (s.cands.iter().map(|c| c.surface.clone()).collect(), s.sel))
                .unwrap_or_default();
            crate::platform::candidate_window::win::show_candidates(seg_labels, focus, cands, sel);
        } else {
            crate::platform::candidate_window::win::hide();
        }
    }

    const CF_UNICODETEXT: u32 = 13;
    const LLMHF_INJECTED: u32 = 0x0000_0001;

    enum InjectItem {
        Action(OutputAction, String),
        Vk(u16),
    }

    pub struct Win32Injector {
        tx: Sender<InjectItem>,
        in_flight: Arc<AtomicUsize>,
    }

    impl Win32Injector {
        pub fn new() -> Self {
            let (tx, rx) = mpsc::channel::<InjectItem>();
            let in_flight = Arc::new(AtomicUsize::new(0));
            let in_flight_worker = Arc::clone(&in_flight);
            thread::spawn(move || {
                while let Ok(item) = rx.recv() {
                    match item {
                        InjectItem::Action(act, app) => {
                            let is_notepad = app.eq_ignore_ascii_case("notepad.exe");
                            if act.backspaces > 0 {
                                let bs_ms = if is_notepad || act.backspaces >= 3 { 10 } else { 5 };
                                for _ in 0..act.backspaces {
                                    send_vk(VK_BACK);
                                    thread::sleep(Duration::from_millis(bs_ms));
                                }
                                if !act.text.is_empty() {
                                    let settle_ms = if is_notepad || act.backspaces >= 3 { 20 } else { 10 };
                                    thread::sleep(Duration::from_millis(settle_ms));
                                }
                            }
                            if !act.text.is_empty() {
                                let has_cjk = act.text.chars().any(|c| (c as u32) >= 0x3000);
                                let is_slow = is_notepad
                                    || matches!(
                                        app.to_ascii_lowercase().as_str(),
                                        "windowsterminal.exe"
                                            | "cmd.exe"
                                            | "powershell.exe"
                                            | "pwsh.exe"
                                            | "winword.exe"
                                            | "excel.exe"
                                            | "teams.exe"
                                            | "slack.exe"
                                    );
                                if is_notepad && has_cjk {
                                    if !paste_unicode_atomic(&act.text) {
                                        send_unicode_smart(&act.text, true);
                                    }
                                } else {
                                    send_unicode_smart(&act.text, is_slow);
                                }
                            }
                        }
                        InjectItem::Vk(vk) => {
                            send_vk(vk);
                        }
                    }
                    in_flight_worker.fetch_sub(1, Ordering::AcqRel);
                }
            });
            Self { tx, in_flight }
        }

        pub fn send(&self, act: OutputAction, app: &str) {
            if act.backspaces > 0 || !act.text.is_empty() {
                self.in_flight.fetch_add(1, Ordering::AcqRel);
                if self.tx.send(InjectItem::Action(act, app.to_string())).is_err() {
                    self.in_flight.fetch_sub(1, Ordering::AcqRel);
                }
            }
        }

        pub fn send_vk_queued(&self, vk: u16) {
            self.in_flight.fetch_add(1, Ordering::AcqRel);
            if self.tx.send(InjectItem::Vk(vk)).is_err() {
                self.in_flight.fetch_sub(1, Ordering::AcqRel);
            }
        }

        pub fn has_pending(&self) -> bool {
            self.in_flight.load(Ordering::Acquire) > 0
        }
    }

    impl Default for Win32Injector {
        fn default() -> Self {
            Self::new()
        }
    }

    fn send_vk(vk: u16) {
        unsafe {
            let scan = MapVirtualKeyW(vk as u32, 0) as u16;
            let inputs = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: 0, time: 0, dwExtraInfo: 0 } },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: KEYEVENTF_KEYUP, time: 0, dwExtraInfo: 0 } },
                },
            ];
            SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }

    fn send_unicode_smart(text: &str, paced: bool) {
        unsafe {
            let utf16: Vec<u16> = text.encode_utf16().collect();
            if utf16.is_empty() {
                return;
            }
            if paced && utf16.len() > 1 {
                for (idx, &unit) in utf16.iter().enumerate() {
                    let inputs = [
                        INPUT {
                            r#type: INPUT_KEYBOARD,
                            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: unit, dwFlags: KEYEVENTF_UNICODE, time: 0, dwExtraInfo: 0 } },
                        },
                        INPUT {
                            r#type: INPUT_KEYBOARD,
                            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: unit, dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP, time: 0, dwExtraInfo: 0 } },
                        },
                    ];
                    SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
                    if idx + 1 < utf16.len() {
                        thread::sleep(Duration::from_millis(4));
                    }
                }
            } else {
                send_unicode(text);
            }
        }
    }

    fn send_unicode(text: &str) {
        unsafe {
            let utf16: Vec<u16> = text.encode_utf16().collect();
            let mut inputs = Vec::with_capacity(utf16.len() * 2);
            for unit in utf16 {
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: unit, dwFlags: KEYEVENTF_UNICODE, time: 0, dwExtraInfo: 0 } },
                });
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: unit, dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP, time: 0, dwExtraInfo: 0 } },
                });
            }
            SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }

    unsafe fn get_clipboard_utf16() -> Option<Vec<u16>> {
        const MAX_CLIP_U16: usize = 65_536;
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 || OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let mut res = None;
        let h = GetClipboardData(CF_UNICODETEXT);
        if !h.is_null() {
            let ptr = GlobalLock(h) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while len < MAX_CLIP_U16 && *ptr.add(len) != 0 {
                    len += 1;
                }
                let mut buf = std::slice::from_raw_parts(ptr, len).to_vec();
                buf.push(0);
                res = Some(buf);
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        res
    }

    unsafe fn set_clipboard_utf16(data: &[u16]) -> bool {
        let mut opened = false;
        for _ in 0..4 {
            if OpenClipboard(null_mut()) != 0 {
                opened = true;
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        if !opened {
            return false;
        }
        EmptyClipboard();
        let bytes = data.len() * 2;
        let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if h_mem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(h_mem) as *mut u16;
        if ptr.is_null() {
            GlobalFree(h_mem);
            CloseClipboard();
            return false;
        }
        copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        GlobalUnlock(h_mem);
        let ok = !SetClipboardData(CF_UNICODETEXT, h_mem).is_null();
        if !ok {
            GlobalFree(h_mem);
        }
        CloseClipboard();
        ok
    }

    fn paste_unicode_atomic(text: &str) -> bool {
        unsafe {
            let prev = get_clipboard_utf16();
            let mut data: Vec<u16> = text.encode_utf16().collect();
            data.push(0);
            if !set_clipboard_utf16(&data) {
                return false;
            }
            // Verify clipboard matches exact UTF-16 payload before Ctrl+V
            if get_clipboard_utf16().as_deref() != Some(data.as_slice()) {
                if let Some(old) = prev {
                    let _ = set_clipboard_utf16(&old);
                }
                return false;
            }
            let sc_ctrl = MapVirtualKeyW(VK_CONTROL as u32, 0) as u16;
            let sc_v = MapVirtualKeyW(VK_V as u32, 0) as u16;
            let inputs = [
                INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_CONTROL, wScan: sc_ctrl, dwFlags: 0, time: 0, dwExtraInfo: 0 } } },
                INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_V, wScan: sc_v, dwFlags: 0, time: 0, dwExtraInfo: 0 } } },
                INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_V, wScan: sc_v, dwFlags: KEYEVENTF_KEYUP, time: 0, dwExtraInfo: 0 } } },
                INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_CONTROL, wScan: sc_ctrl, dwFlags: KEYEVENTF_KEYUP, time: 0, dwExtraInfo: 0 } } },
            ];
            SendInput(4, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
            thread::sleep(Duration::from_millis(60));
            if let Some(old) = prev {
                let _ = set_clipboard_utf16(&old);
            }
            true
        }
    }

    struct HookState {
        engine: Arc<Mutex<TriKeyEngine>>,
        injector: Arc<Win32Injector>,
        coach: Arc<AiCoachWorker>,
        tracker: Mutex<SentenceTracker>,
    }

    static HOOK_STATE: OnceLock<HookState> = OnceLock::new();
    static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
    static LAST_FG_HWND: AtomicIsize = AtomicIsize::new(0);
    static LAST_FG_APP: OnceLock<Mutex<String>> = OnceLock::new();
    static SNIPPETS_SIG: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static SNIPPETS_LAST_CHECK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static SNIPPETS_CACHE: OnceLock<Mutex<Vec<(String, String)>>> = OnceLock::new();

    fn get_cached_snippets() -> Vec<(String, String)> {
        let cache = SNIPPETS_CACHE.get_or_init(|| Mutex::new(load_snippets_or_init()));
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let prev_check = SNIPPETS_LAST_CHECK.load(Ordering::Relaxed);
        if now_secs.saturating_sub(prev_check) >= 2 {
            SNIPPETS_LAST_CHECK.store(now_secs, Ordering::Relaxed);
            let sig = std::fs::metadata(snippets_path())
                .ok()
                .map(|m| {
                    let len = m.len();
                    let mt = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_nanos() as u64)
                        .unwrap_or(0);
                    len ^ mt
                })
                .unwrap_or(0);
            if sig != SNIPPETS_SIG.load(Ordering::Relaxed) {
                SNIPPETS_SIG.store(sig, Ordering::Relaxed);
                let fresh = load_snippets_or_init();
                if let Ok(mut g) = cache.lock() {
                    *g = fresh;
                }
            }
        }
        cache.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn get_foreground_app_name() -> Option<String> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let hwnd_val = hwnd as isize;
            let cache = LAST_FG_APP.get_or_init(|| Mutex::new(String::new()));
            if LAST_FG_HWND.load(Ordering::Relaxed) == hwnd_val {
                if let Ok(guard) = cache.lock() {
                    if !guard.is_empty() {
                        return Some(guard.clone());
                    }
                }
            }

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                return None;
            }
            let h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h_proc.is_null() {
                return None;
            }
            let mut buf = [0u16; 512];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h_proc, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(h_proc);
            if ok == 0 || size == 0 {
                return None;
            }
            let full = String::from_utf16_lossy(&buf[..size as usize]);
            let app = Path::new(&full)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())?;
            LAST_FG_HWND.store(hwnd_val, Ordering::Relaxed);
            if let Ok(mut guard) = cache.lock() {
                *guard = app.clone();
            }
            Some(app)
        }
    }

    fn is_modifier_vk(vk: u16) -> bool {
        matches!(
            vk,
            VK_CONTROL
                | VK_MENU
                | VK_SHIFT
                | VK_LWIN
                | VK_RWIN
                | VK_LCONTROL
                | VK_RCONTROL
                | VK_LMENU
                | VK_RMENU
                | VK_LSHIFT
                | VK_RSHIFT
        )
    }

    unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && (wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN) {
            let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
            if (kb.flags & LLKHF_INJECTED) == 0 {
                let ctrl = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
                let alt = (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0;
                let win = ((GetAsyncKeyState(VK_LWIN as i32) | GetAsyncKeyState(VK_RWIN as i32)) as u16 & 0x8000) != 0;
                let shift = (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
                let caps = (GetKeyState(VK_CAPITAL as i32) as u16 & 0x0001) != 0;
                let vk = kb.vkCode as u16;

                if let Some(st) = HOOK_STATE.get() {
                    let hk = SWITCH_HOTKEY.load(Ordering::Relaxed);
                    let alt_space_hit = (hk == HK_ALT_SPACE && alt && !ctrl && !win && !shift && vk == VK_SPACE)
                        || (hk == HK_ALT_SHIFT_SPACE && alt && shift && !ctrl && !win && vk == VK_SPACE);
                    if alt_space_hit {
                        let new_mode = st.engine.lock().ok().map(|mut eng| eng.toggle_vi_jp());
                        // Mask bare-Alt release so Windows does not activate the app menu bar
                        let mask = INPUT {
                            r#type: INPUT_KEYBOARD,
                            Anonymous: INPUT_0 {
                                ki: KEYBDINPUT {
                                    wVk: 0xFF,
                                    wScan: 0,
                                    dwFlags: KEYEVENTF_KEYUP,
                                    time: 0,
                                    dwExtraInfo: 0,
                                },
                            },
                        };
                        SendInput(1, &mask, std::mem::size_of::<INPUT>() as i32);
                        if let Some(m) = new_mode {
                            show_mode_toast(m);
                        }
                        crate::platform::tray_icon::win::notify_mode_changed();
                        return 1;
                    }
                    if ctrl && alt && !win && vk == b'M' as u16 {
                        let new_mode = st.engine.lock().ok().map(|mut eng| eng.toggle_vi_jp());
                        if let Some(m) = new_mode {
                            show_mode_toast(m);
                        }
                        crate::platform::tray_icon::win::notify_mode_changed();
                        return 1;
                    }
                    if ctrl && alt && !win && vk == b'E' as u16 {
                        thread::spawn(|| {
                            if let Some(sug) = AiSuggestion::load() {
                                if !sug.en.is_empty() {
                                    let mut utf16: Vec<u16> = sug.en.encode_utf16().collect();
                                    utf16.push(0);
                                    unsafe {
                                        let _ = set_clipboard_utf16(&utf16);
                                    }
                                }
                            }
                        });
                        return 1;
                    }
                    if ctrl && alt && !win && vk == b'J' as u16 {
                        thread::spawn(|| {
                            if let Some(sug) = AiSuggestion::load() {
                                if !sug.jp.is_empty() {
                                    let mut utf16: Vec<u16> = sug.jp.encode_utf16().collect();
                                    utf16.push(0);
                                    unsafe {
                                        let _ = set_clipboard_utf16(&utf16);
                                    }
                                }
                            }
                        });
                        return 1;
                    }
                    if ctrl && alt && !win && vk == b'A' as u16 {
                        thread::spawn(|| {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.enabled = !cfg.enabled;
                            let _ = cfg.save();
                            crate::platform::tray_icon::win::notify_ai_toggled();
                        });
                        return 1;
                    }
                    if ctrl && alt && !win && vk == b'T' as u16 {
                        thread::spawn(|| unsafe {
                            let fg = GetForegroundWindow();
                            if !fg.is_null() {
                                let ex = GetWindowLongPtrW(fg, GWL_EXSTYLE);
                                let is_top = (ex & (WS_EX_TOPMOST as isize)) != 0;
                                let insert_after = if is_top { HWND_NOTOPMOST } else { HWND_TOPMOST };
                                SetWindowPos(
                                    fg,
                                    insert_after,
                                    0,
                                    0,
                                    0,
                                    0,
                                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                                );
                                if is_top {
                                    crate::platform::toast::win::show_toast("Always on Top: TẮT", 0x004A4A4A);
                                } else {
                                    crate::platform::toast::win::show_toast("Always on Top: BẬT", 0x00699605);
                                }
                            }
                        });
                        return 1;
                    }

                    if ctrl || alt || win {
                        if !is_modifier_vk(vk) {
                            if let Ok(mut eng) = st.engine.lock() {
                                eng.reset_all_transient();
                            }
                            if let Ok(mut tr) = st.tracker.lock() {
                                if ctrl && !alt && !win && vk == VK_BACK {
                                    tr.delete_last_word();
                                } else {
                                    tr.on_reset();
                                }
                            }
                        }
                        return CallNextHookEx(null_mut(), code, wparam, lparam);
                    }

                    // Navigation / Delete / Insert / Numpad keys reset word state
                    // (except arrows while whole-sentence JP conversion is active)
                    let arrow_dir = match vk {
                        0x25 => Some(ArrowDir::Left),
                        0x26 => Some(ArrowDir::Up),
                        0x27 => Some(ArrowDir::Right),
                        0x28 => Some(ArrowDir::Down),
                        _ => None,
                    };
                    if let Some(dir) = arrow_dir {
                        if let Ok(mut eng) = st.engine.lock() {
                            if eng.is_converting() {
                                let act = eng.handle_arrow(dir, shift);
                                let app = eng.active_app.clone();
                                sync_candidate_overlay(&eng);
                                drop(eng);
                                if act.consume_key && (act.backspaces > 0 || !act.text.is_empty()) {
                                    st.injector.send(act, &app);
                                }
                                return 1;
                            }
                        }
                    }
                    if matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x60..=0x6F) {
                        if let Ok(mut eng) = st.engine.lock() {
                            eng.reset_all_transient();
                            sync_candidate_overlay(&eng);
                        }
                        if let Ok(mut tr) = st.tracker.lock() {
                            tr.on_reset();
                        }
                        return CallNextHookEx(null_mut(), code, wparam, lparam);
                    }

                    let mut eng = st.engine.lock().unwrap_or_else(|e| e.into_inner());
                    let prev_app = eng.active_app.clone();
                    if let Some(app_name) = get_foreground_app_name() {
                        if app_name != "ginkey.exe" {
                            eng.set_active_app(&app_name);
                        }
                    }
                    let app_changed = eng.active_app != prev_app;
                    let app = eng.active_app.clone();
                    let sensitive = is_sensitive_app(&app);

                    if vk == VK_SPACE && !shift && !sensitive {
                        let snippet_hit = if let Ok(mut tr) = st.tracker.lock() {
                            let snippets = get_cached_snippets();
                            if let Some((bs, expanded)) = match_snippet_with_telex(
                                tr.buffer(),
                                &eng.raw_buffer,
                                &eng.displayed_buffer,
                                &snippets,
                            ) {
                                tr.apply_action(bs, &expanded);
                                Some(OutputAction::emit(bs, expanded))
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        if let Some(s_act) = snippet_hit {
                            eng.reset_all_transient();
                            drop(eng);
                            st.injector.send(s_act, &app);
                            return 1;
                        }
                    }

                    let prev_mode = eng.mode;
                    let act = if vk == VK_SPACE && shift && SWITCH_HOTKEY.load(Ordering::Relaxed) == HK_SHIFT_SPACE {
                        if eng.should_ignore_shift_space_toggle() {
                            eng.handle_space(false)
                        } else {
                            let new_mode = eng.toggle_vi_jp();
                            drop(eng);
                            show_mode_toast(new_mode);
                            crate::platform::tray_icon::win::notify_mode_changed();
                            return 1;
                        }
                    } else if vk == VK_SPACE {
                        eng.handle_space(false)
                    } else if vk == VK_TAB && shift {
                        eng.handle_shift_tab()
                    } else if vk == VK_TAB {
                        eng.handle_tab()
                    } else if vk == VK_RETURN {
                        eng.handle_enter()
                    } else if vk == VK_BACK {
                        eng.handle_backspace()
                    } else if vk == VK_ESCAPE {
                        eng.handle_escape()
                    } else if let Some(ch) = vk_to_char(vk, shift, caps) {
                        eng.handle_char(ch)
                    } else {
                        OutputAction::passthrough()
                    };
                    let mode_changed = eng.mode != prev_mode;
                    sync_candidate_overlay(&eng);
                    drop(eng);
                    if app_changed || sensitive {
                        if let Ok(mut tr) = st.tracker.lock() {
                            tr.on_reset();
                        }
                    }
                    if mode_changed {
                        crate::platform::tray_icon::win::notify_mode_changed();
                    }
                    if act.consume_key {
                        if !sensitive {
                            if let Ok(mut tr) = st.tracker.lock() {
                                if let Some(sentence) = tr.apply_action(act.backspaces, &act.text) {
                                    st.coach.submit(sentence);
                                }
                            }
                        }
                        st.injector.send(act, &app);
                        return 1;
                    }
                    if vk == VK_BACK {
                        if !sensitive {
                            if let Ok(mut tr) = st.tracker.lock() {
                                tr.apply_action(1, "");
                            }
                        }
                        if st.injector.has_pending() {
                            st.injector.send_vk_queued(VK_BACK);
                            return 1;
                        }
                    }
                    if vk == VK_TAB && st.injector.has_pending() {
                        st.injector.send_vk_queued(VK_TAB);
                        return 1;
                    }
                    if vk == VK_RETURN {
                        if !sensitive {
                            if let Ok(mut tr) = st.tracker.lock() {
                                if let Some(sentence) = tr.on_enter() {
                                    st.coach.submit(sentence);
                                }
                            }
                        }
                        if st.injector.has_pending() {
                            st.injector.send_vk_queued(VK_RETURN);
                            return 1;
                        }
                    }
                }
            }
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }

    unsafe extern "system" fn ll_mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && matches!(wparam as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
            let ms = &*(lparam as *const MSLLHOOKSTRUCT);
            if (ms.flags & LLMHF_INJECTED) == 0 {
                if let Some(st) = HOOK_STATE.get() {
                    if let Ok(mut eng) = st.engine.try_lock() {
                        eng.reset_all_transient();
                    }
                    if let Ok(mut tr) = st.tracker.try_lock() {
                        tr.on_reset();
                    }
                }
            }
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }

    pub fn request_hook_exit() {
        let tid = HOOK_THREAD_ID.load(Ordering::Acquire);
        if tid != 0 {
            unsafe {
                PostThreadMessageW(tid, WM_QUIT, 0, 0);
            }
        }
    }

    pub fn run_global_hook(engine: Arc<Mutex<TriKeyEngine>>, injector: Arc<Win32Injector>) {
        let coach = Arc::new(AiCoachWorker::new());
        let _ = HOOK_STATE.set(HookState {
            engine,
            injector,
            coach,
            tracker: Mutex::new(SentenceTracker::new()),
        });
        unsafe {
            HOOK_THREAD_ID.store(GetCurrentThreadId(), Ordering::Release);
            let kbd_hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), null_mut(), 0);
            let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(ll_mouse_proc), null_mut(), 0);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut() as HWND, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if !mouse_hook.is_null() {
                UnhookWindowsHookEx(mouse_hook);
            }
            if !kbd_hook.is_null() {
                UnhookWindowsHookEx(kbd_hook);
            }
        }
    }
}
