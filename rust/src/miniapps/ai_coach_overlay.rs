//! Independent AI Bilingual Writing Coach Overlay (Translucent Dim + Click-Through).

#[cfg(windows)]
pub fn run_ai_coach_window() {
    use crate::core::ai_coach::{
        config_path, format_vnd, suggestion_path, usage_path, AiCoachConfig, AiSuggestion, AiUsageStats,
    };
    use std::fs;
    use std::path::Path;
    use std::ptr::null_mut;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::UNIX_EPOCH;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, FrameRect,
        InvalidateRect, SelectObject, SetBkMode, SetTextColor, DT_LEFT, DT_SINGLELINE, DT_WORDBREAK, PAINTSTRUCT,
        TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
        LoadCursorW, PostQuitMessage, RegisterClassW, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW,
        ShowWindow, TranslateMessage, GWL_EXSTYLE, IDC_ARROW, LWA_ALPHA, MA_NOACTIVATE, MSG, SM_CXSCREEN,
        SM_CYSCREEN, SW_HIDE, SW_SHOWNOACTIVATE, WM_DESTROY, WM_MOUSEACTIVATE, WM_PAINT, WM_TIMER, WNDCLASSW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    const OVERLAY_W: i32 = 240;
    const OVERLAY_H: i32 = 132;
    const TIMER_POLL: usize = 1;

    fn short_model_label(model: &str) -> &str {
        model
            .strip_prefix("google/")
            .or_else(|| model.strip_prefix("openai/"))
            .unwrap_or(model)
            .strip_prefix("gemini-")
            .unwrap_or_else(|| {
                model
                    .strip_prefix("google/")
                    .or_else(|| model.strip_prefix("openai/"))
                    .unwrap_or(model)
            })
    }

    static LAST_UPDATED_AT: AtomicU64 = AtomicU64::new(0);
    static LAST_MILLI_VND: AtomicU64 = AtomicU64::new(u64::MAX);
    static LAST_OPACITY: AtomicU8 = AtomicU8::new(185);
    static LAST_ENABLED: AtomicBool = AtomicBool::new(true);
    static CLICK_THROUGH: AtomicBool = AtomicBool::new(true);
    static CFG_SIG: AtomicU64 = AtomicU64::new(0);
    static USAGE_SIG: AtomicU64 = AtomicU64::new(0);
    static SUG_SIG: AtomicU64 = AtomicU64::new(0);
    static CACHED_CFG: OnceLock<Mutex<AiCoachConfig>> = OnceLock::new();
    static CACHED_USAGE: OnceLock<Mutex<AiUsageStats>> = OnceLock::new();
    static LAST_SUGGESTION: OnceLock<Mutex<Option<AiSuggestion>>> = OnceLock::new();

    fn file_sig(path: &Path) -> u64 {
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

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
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
                if wp == TIMER_POLL {
                    if !crate::miniapps::is_parent_alive() {
                        PostQuitMessage(0);
                        return 0;
                    }
                    let mut need_repaint = false;

                    let c_sig = file_sig(&config_path());
                    let cfg_store = CACHED_CFG.get_or_init(|| Mutex::new(AiCoachConfig::load_or_create()));
                    let cfg = if c_sig != CFG_SIG.swap(c_sig, Ordering::Relaxed) {
                        let fresh = AiCoachConfig::load_or_create();
                        if let Ok(mut g) = cfg_store.lock() {
                            *g = fresh.clone();
                        }
                        need_repaint = true;
                        fresh
                    } else {
                        cfg_store.lock().map(|g| g.clone()).unwrap_or_default()
                    };

                    let prev_ct = CLICK_THROUGH.swap(cfg.click_through, Ordering::Relaxed);
                    if prev_ct != cfg.click_through {
                        sync_click_through(hwnd, cfg.click_through);
                    }
                    if LAST_OPACITY.swap(cfg.opacity, Ordering::Relaxed) != cfg.opacity {
                        SetLayeredWindowAttributes(hwnd, 0, cfg.opacity, LWA_ALPHA);
                    }
                    if LAST_ENABLED.swap(cfg.enabled, Ordering::Relaxed) != cfg.enabled {
                        ShowWindow(hwnd, if cfg.enabled { SW_SHOWNOACTIVATE } else { SW_HIDE });
                    }

                    let u_sig = file_sig(&usage_path());
                    let usage_store = CACHED_USAGE.get_or_init(|| Mutex::new(AiUsageStats::load()));
                    if u_sig != USAGE_SIG.swap(u_sig, Ordering::Relaxed) {
                        let fresh = AiUsageStats::load();
                        if LAST_MILLI_VND.swap(fresh.total_milli_vnd, Ordering::Relaxed) != fresh.total_milli_vnd {
                            need_repaint = true;
                        }
                        if let Ok(mut g) = usage_store.lock() {
                            *g = fresh;
                        }
                    }

                    let s_sig = file_sig(&suggestion_path());
                    if s_sig != SUG_SIG.swap(s_sig, Ordering::Relaxed) {
                        if let Some(sug) = AiSuggestion::load() {
                            let prev_ts = LAST_UPDATED_AT.load(Ordering::Relaxed);
                            if sug.updated_at != prev_ts {
                                LAST_UPDATED_AT.store(sug.updated_at, Ordering::Relaxed);
                                let store = LAST_SUGGESTION.get_or_init(|| Mutex::new(None));
                                if let Ok(mut guard) = store.lock() {
                                    *guard = Some(sug);
                                }
                                need_repaint = true;
                            }
                        }
                    }
                    if need_repaint {
                        InvalidateRect(hwnd, null_mut(), 1);
                    }
                }
                return 0;
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let rect = RECT { left: 0, top: 0, right: OVERLAY_W, bottom: OVERLAY_H };
                let bg = CreateSolidBrush(0x00241D1D);
                FillRect(hdc, &rect, bg);
                DeleteObject(bg as _);
                let border = CreateSolidBrush(0x00524642);
                FrameRect(hdc, &rect, border);
                DeleteObject(border as _);

                SetBkMode(hdc, TRANSPARENT as i32);
                let font_name = wide("Yu Gothic UI");
                let f_head = CreateFontW(-11, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
                let f_body = CreateFontW(-12, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
                let f_ipa = CreateFontW(-10, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
                let f_foot = CreateFontW(-10, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());

                let cfg = CACHED_CFG
                    .get_or_init(|| Mutex::new(AiCoachConfig::load_or_create()))
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                let sug_opt = LAST_SUGGESTION
                    .get_or_init(|| Mutex::new(AiSuggestion::load()))
                    .lock()
                    .ok()
                    .and_then(|g| g.clone());

                let old_f = SelectObject(hdc, f_head as _);
                let usage = CACHED_USAGE
                    .get_or_init(|| Mutex::new(AiUsageStats::load()))
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                let model_name = sug_opt
                    .as_ref()
                    .map(|s| s.model.as_str())
                    .filter(|m| !m.is_empty())
                    .unwrap_or(cfg.model.as_str());
                let per_cost = sug_opt
                    .as_ref()
                    .filter(|s| s.status == "ready" && s.last_milli_vnd > 0)
                    .map(|s| format!(" · {}", format_vnd(s.last_milli_vnd)))
                    .unwrap_or_default();
                let header = wide(&format!("AI · {}{}", short_model_label(model_name), per_cost));
                SetTextColor(hdc, 0x00FDC593);
                let mut r_head = RECT { left: 8, top: 4, right: OVERLAY_W - 8, bottom: 18 };
                DrawTextW(hdc, header.as_ptr(), -1, &mut r_head, DT_LEFT | DT_SINGLELINE);

                SelectObject(hdc, f_body as _);
                match sug_opt {
                    Some(sug) if sug.status == "ready" => {
                        let mut cur_y = 20;
                        if !sug.en.is_empty() {
                            SetTextColor(hdc, 0x00FFF6D6);
                            let en_txt = wide(&format!("EN: {}", sug.en));
                            let mut r_en = RECT { left: 8, top: cur_y, right: OVERLAY_W - 8, bottom: cur_y + 32 };
                            DrawTextW(hdc, en_txt.as_ptr(), -1, &mut r_en, DT_LEFT | DT_WORDBREAK);
                            cur_y += 33;
                        }

                        if !sug.ipa.is_empty() {
                            SelectObject(hdc, f_ipa as _);
                            SetTextColor(hdc, 0x00D6C6B8);
                            let ipa_txt = wide(&sug.ipa);
                            let mut r_ipa = RECT { left: 8, top: cur_y, right: OVERLAY_W - 8, bottom: cur_y + 24 };
                            DrawTextW(hdc, ipa_txt.as_ptr(), -1, &mut r_ipa, DT_LEFT | DT_WORDBREAK);
                            SelectObject(hdc, f_body as _);
                            cur_y += 26;
                        }

                        if !sug.jp.is_empty() {
                            SetTextColor(hdc, 0x009CE8FF);
                            let jp_txt = wide(&format!("JP: {}", sug.jp));
                            let mut r_jp = RECT { left: 8, top: cur_y, right: OVERLAY_W - 8, bottom: 111 };
                            DrawTextW(hdc, jp_txt.as_ptr(), -1, &mut r_jp, DT_LEFT | DT_WORDBREAK);
                        }

                        SelectObject(hdc, f_foot as _);
                        let over_budget = cfg.monthly_budget_vnd > 0
                            && usage.total_milli_vnd >= cfg.monthly_budget_vnd * 1000;
                        SetTextColor(hdc, if over_budget { 0x0080A0FF } else { 0x00B8B0AE });
                        let src_short: String = sug.source.chars().take(16).collect();
                        let warn = if over_budget { "!" } else { "" };
                        let foot = wide(&format!(
                            "Tổng{}: {} · \"{}\"",
                            warn,
                            format_vnd(usage.total_milli_vnd),
                            src_short
                        ));
                        let mut r_foot = RECT { left: 8, top: 114, right: OVERLAY_W - 8, bottom: 128 };
                        DrawTextW(hdc, foot.as_ptr(), -1, &mut r_foot, DT_LEFT | DT_SINGLELINE);
                    }
                    Some(sug) if sug.status == "loading" => {
                        SetTextColor(hdc, 0x00E0E0E0);
                        let msg_txt = wide("Đang gợi ý EN / IPA / JP...");
                        let mut r_msg = RECT { left: 8, top: 24, right: OVERLAY_W - 8, bottom: 56 };
                        DrawTextW(hdc, msg_txt.as_ptr(), -1, &mut r_msg, DT_LEFT | DT_WORDBREAK);
                        if usage.total_milli_vnd > 0 {
                            SelectObject(hdc, f_foot as _);
                            SetTextColor(hdc, 0x00B8B0AE);
                            let foot = wide(&format!("Tổng: {}", format_vnd(usage.total_milli_vnd)));
                            let mut r_foot = RECT { left: 8, top: 114, right: OVERLAY_W - 8, bottom: 128 };
                            DrawTextW(hdc, foot.as_ptr(), -1, &mut r_foot, DT_LEFT | DT_SINGLELINE);
                        }
                    }
                    Some(sug) if sug.status == "error" => {
                        SetTextColor(hdc, 0x008080FF);
                        let msg_txt = wide(&format!("Lỗi: {}", sug.error));
                        let mut r_msg = RECT { left: 8, top: 24, right: OVERLAY_W - 8, bottom: 110 };
                        DrawTextW(hdc, msg_txt.as_ptr(), -1, &mut r_msg, DT_LEFT | DT_WORDBREAK);
                        if usage.total_milli_vnd > 0 {
                            SelectObject(hdc, f_foot as _);
                            SetTextColor(hdc, 0x00B8B0AE);
                            let foot = wide(&format!("Tổng: {}", format_vnd(usage.total_milli_vnd)));
                            let mut r_foot = RECT { left: 8, top: 114, right: OVERLAY_W - 8, bottom: 128 };
                            DrawTextW(hdc, foot.as_ptr(), -1, &mut r_foot, DT_LEFT | DT_SINGLELINE);
                        }
                    }
                    _ => {
                        SetTextColor(hdc, 0x00D8D4D4);
                        let msg_txt = wide("Chuột phải Tray → Cài đặt AI (API Key) rồi gõ câu.");
                        let mut r_msg = RECT { left: 8, top: 24, right: OVERLAY_W - 8, bottom: 110 };
                        DrawTextW(hdc, msg_txt.as_ptr(), -1, &mut r_msg, DT_LEFT | DT_WORDBREAK);
                        if usage.total_milli_vnd > 0 {
                            SelectObject(hdc, f_foot as _);
                            SetTextColor(hdc, 0x00B8B0AE);
                            let foot = wide(&format!("Tổng: {}", format_vnd(usage.total_milli_vnd)));
                            let mut r_foot = RECT { left: 8, top: 114, right: OVERLAY_W - 8, bottom: 128 };
                            DrawTextW(hdc, foot.as_ptr(), -1, &mut r_foot, DT_LEFT | DT_SINGLELINE);
                        }
                    }
                }

                SelectObject(hdc, old_f);
                DeleteObject(f_head as _);
                DeleteObject(f_body as _);
                DeleteObject(f_ipa as _);
                DeleteObject(f_foot as _);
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
        CFG_SIG.store(file_sig(&config_path()), Ordering::Relaxed);
        let _ = CACHED_CFG.set(Mutex::new(cfg.clone()));
        let usage = AiUsageStats::load();
        USAGE_SIG.store(file_sig(&usage_path()), Ordering::Relaxed);
        LAST_MILLI_VND.store(usage.total_milli_vnd, Ordering::Relaxed);
        let _ = CACHED_USAGE.set(Mutex::new(usage));
        CLICK_THROUGH.store(cfg.click_through, Ordering::Relaxed);
        SUG_SIG.store(file_sig(&suggestion_path()), Ordering::Relaxed);
        if let Some(sug) = AiSuggestion::load() {
            LAST_UPDATED_AT.store(sug.updated_at, Ordering::Relaxed);
            let store = LAST_SUGGESTION.get_or_init(|| Mutex::new(None));
            if let Ok(mut guard) = store.lock() {
                *guard = Some(sug);
            }
        }

        let hinst = GetModuleHandleW(null_mut());
        let cls = wide("TriKeyAiCoachOverlayClass");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: cls.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let title = wide("TriKey AI Coach");
        let mut ex_style = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        if cfg.click_through {
            ex_style |= WS_EX_TRANSPARENT;
        }
        let hwnd = CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            sw - 258,
            sh - 276,
            OVERLAY_W,
            OVERLAY_H,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );
        LAST_OPACITY.store(cfg.opacity, Ordering::Relaxed);
        SetLayeredWindowAttributes(hwnd, 0, cfg.opacity, LWA_ALPHA);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, TIMER_POLL, 400, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
