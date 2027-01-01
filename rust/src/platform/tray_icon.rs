//! Native Windows 11 System Tray icon in Rust with live colored language badge (VI / あ / EN)
//! and right-click context menu (Mode switch, Mini App toggle, Quit).

use crate::core::engine::InputMode;

#[cfg(windows)]
pub mod win {
    use super::*;
    use std::ptr::null_mut;
    use std::sync::{Arc, Mutex, OnceLock};
    use std::thread;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateBitmap, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DeleteDC,
        DeleteObject, DrawTextW, FillRect, GetDC, ReleaseDC, SelectObject, SetBkMode, SetTextColor, DT_CENTER,
        DT_SINGLELINE, DT_VCENTER, TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
        DestroyMenu, DispatchMessageW, GetCursorPos, GetMessageW, PostMessageW, PostQuitMessage, RegisterClassW,
        SetForegroundWindow, TrackPopupMenu, TranslateMessage, HICON, ICONINFO, MF_CHECKED, MF_POPUP,
        MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, WM_COMMAND, WM_DESTROY, WM_LBUTTONUP,
        WM_RBUTTONUP, WM_USER, WNDCLASSW,
    };

    use crate::core::ai_coach::{
        config_path, format_vnd, history_path, AiCoachConfig, AiSuggestion, AiUsageStats, MODEL_PRESETS,
    };
    use crate::core::engine::TriKeyEngine;
    use crate::core::snippets::{load_snippets_or_init, snippets_path};
    use crate::miniapps::jp_vocab::{load_vocab_or_init, save_vocab, vocab_add, VocabEntry};
    use crate::miniapps::MiniAppHost;
    use crate::platform::startup::{is_startup_enabled, set_startup_enabled};

    const WM_TRAYICON: u32 = WM_USER + 20;
    const WM_UPDATE_BADGE: u32 = WM_USER + 21;
    const WM_SYNC_AI_COACH: u32 = WM_USER + 22;

    const CMD_MODE_VI: usize = 1001;
    const CMD_MODE_JP: usize = 1002;
    const CMD_MODE_EN: usize = 1003;
    const CMD_TOGGLE_MINIAPP: usize = 1004;
    const CMD_QUIT: usize = 1005;
    const CMD_AI_TOGGLE: usize = 1006;
    const CMD_AI_OPEN_CONFIG: usize = 1007;
    const CMD_MINI_CLICK_THROUGH: usize = 1008;
    const CMD_VOCAB_MANAGER: usize = 1009;
    const CMD_AI_RESET_USAGE: usize = 1010;
    const CMD_AI_SAVE_JP_VOCAB: usize = 1011;
    const CMD_AI_OPEN_HISTORY: usize = 1012;
    const CMD_OPEN_SNIPPETS: usize = 1013;
    const CMD_TOGGLE_STARTUP: usize = 1014;
    const CMD_MINI_ALWAYS_ON_TOP: usize = 1015;
    const CMD_OUT_BOTH: usize = 1020;
    const CMD_OUT_EN: usize = 1021;
    const CMD_OUT_JP: usize = 1022;
    const CMD_OPACITY_LOW: usize = 1030;
    const CMD_OPACITY_MED: usize = 1031;
    const CMD_OPACITY_HIGH: usize = 1032;
    const CMD_HK_ALT_SPACE: usize = 1040;
    const CMD_HK_ALT_SHIFT_SPACE: usize = 1041;
    const CMD_HK_SHIFT_SPACE: usize = 1042;
    const CMD_HK_CTRL_ALT_M: usize = 1043;
    const CMD_JP_SENTENCE_MODE: usize = 1044;
    const CMD_AI_MODEL_BASE: usize = 1100;

    struct TrayState {
        engine: Arc<Mutex<TriKeyEngine>>,
        miniapps: Arc<Mutex<MiniAppHost>>,
        hwnd: Mutex<isize>,
        current_icon: Mutex<isize>,
    }

    static TRAY_STATE: OnceLock<TrayState> = OnceLock::new();

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn hotkey_label(key: &str) -> &'static str {
        match key {
            "alt_shift_space" => "Alt+Shift+Space",
            "shift_space" => "Shift+Space",
            "ctrl_alt_m" => "Ctrl+Alt+M",
            _ => "Alt+Space",
        }
    }

    fn show_mode_toast(mode: InputMode) {
        match mode {
            InputMode::AutoViEn => crate::platform::toast::win::show_toast("VI / EN", 0x00EB6325),
            InputMode::JpFlow => crate::platform::toast::win::show_toast("日本語  (JP)", 0x002626DC),
            InputMode::EnOnly => crate::platform::toast::win::show_toast("EN  (English)", 0x00699605),
        }
    }

    fn mode_badge(mode: InputMode) -> (&'static str, u32, &'static str) {
        match mode {
            InputMode::AutoViEn => ("VI", 0x00EB6325, "Ginkey [VI/EN] — Alt+Space: VI↔JP | Esc: VI/EN"),
            InputMode::JpFlow => ("あ", 0x002626DC, "Ginkey [日本語] — Alt+Space / Esc: về VI/EN"),
            InputMode::EnOnly => ("EN", 0x00699605, "Ginkey [EN] — Right-Click: Menu"),
        }
    }

    unsafe fn create_badge_hicon(text: &str, bg_bgr: u32) -> HICON {
        let size = 32i32;
        let hdc_screen = GetDC(null_mut());
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbm_color = CreateCompatibleBitmap(hdc_screen, size, size);
        let hbm_mask = CreateBitmap(size, size, 1, 1, null_mut());
        let old_bm = SelectObject(hdc_mem, hbm_color as _);

        let brush = CreateSolidBrush(bg_bgr);
        let mut rc = RECT { left: 0, top: 0, right: size, bottom: size };
        FillRect(hdc_mem, &rc, brush);
        DeleteObject(brush as _);

        SetBkMode(hdc_mem, TRANSPARENT as i32);
        SetTextColor(hdc_mem, 0x00FFFFFF);
        let font_h = if text.chars().count() == 1 { -22 } else { -18 };
        let font_name = wide("Yu Gothic UI");
        let hfont = CreateFontW(font_h, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
        let old_font = SelectObject(hdc_mem, hfont as _);
        let txt_w = wide(text);
        DrawTextW(hdc_mem, txt_w.as_ptr(), -1, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(hdc_mem, old_font);
        DeleteObject(hfont as _);

        SelectObject(hdc_mem, old_bm);
        DeleteDC(hdc_mem);
        ReleaseDC(null_mut(), hdc_screen);

        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&ii);
        DeleteObject(hbm_color as _);
        DeleteObject(hbm_mask as _);
        hicon
    }

    unsafe fn apply_tray_badge(hwnd: HWND, mode: InputMode, is_add: bool) {
        let (badge, color, tip) = mode_badge(mode);
        let new_icon = create_badge_hicon(badge, color);
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAYICON;
        nid.hIcon = new_icon;
        let tip_u16: Vec<u16> = tip.encode_utf16().take(127).collect();
        for (i, &c) in tip_u16.iter().enumerate() {
            nid.szTip[i] = c;
        }
        Shell_NotifyIconW(if is_add { NIM_ADD } else { NIM_MODIFY }, &nid);

        if let Some(st) = TRAY_STATE.get() {
            let mut guard = st.current_icon.lock().unwrap_or_else(|e| e.into_inner());
            let old = *guard;
            *guard = new_icon as isize;
            if old != 0 {
                DestroyIcon(old as HICON);
            }
        }
    }

    unsafe fn show_context_menu(hwnd: HWND) {
        let Some(st) = TRAY_STATE.get() else { return };
        let cur_mode = st.engine.lock().unwrap_or_else(|e| e.into_inner()).mode;
        let mini_on = st.miniapps.lock().unwrap_or_else(|e| e.into_inner()).is_running("jp_vocab");
        let ai_cfg = AiCoachConfig::load_or_create();
        let ai_usage = AiUsageStats::load();

        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return;
        }

        // 1. Input modes (top-level for 1-click switch)
        let m_vi = wide("VI / EN  (Việt - Anh)");
        let m_jp = wide(&format!("日本語  ({})", hotkey_label(&ai_cfg.switch_hotkey)));
        let m_en = wide("EN  (Thuần Tiếng Anh)");
        AppendMenuW(hmenu, MF_STRING | if cur_mode == InputMode::AutoViEn { MF_CHECKED } else { 0 }, CMD_MODE_VI, m_vi.as_ptr());
        AppendMenuW(hmenu, MF_STRING | if cur_mode == InputMode::JpFlow { MF_CHECKED } else { 0 }, CMD_MODE_JP, m_jp.as_ptr());
        AppendMenuW(hmenu, MF_STRING | if cur_mode == InputMode::EnOnly { MF_CHECKED } else { 0 }, CMD_MODE_EN, m_en.as_ptr());
        AppendMenuW(hmenu, MF_SEPARATOR, 0, null_mut());

        // 2. AI Coach submenu
        let hsub_ai = CreatePopupMenu();
        if !hsub_ai.is_null() {
            let l_ai_on = wide("Bật AI Coach (EN / JP)");
            let l_out_mode = wide("Ngôn ngữ gợi ý");
            let l_ai_models = wide("Chọn Model");
            let l_ai_save_jp = wide("Lưu gợi ý JP vào Từ vựng");
            let l_ai_history = wide("Lịch sử AI (ai_history.json)");
            let l_ai_cfg = wide("Cài đặt API Key (ai_coach.json)");
            let l_ai_usage = wide(&format!(
                "Chi phí: {} ({} câu) — Đặt lại",
                format_vnd(ai_usage.total_milli_vnd),
                ai_usage.total_requests
            ));

            AppendMenuW(hsub_ai, MF_STRING | if ai_cfg.enabled { MF_CHECKED } else { 0 }, CMD_AI_TOGGLE, l_ai_on.as_ptr());
            AppendMenuW(hsub_ai, MF_SEPARATOR, 0, null_mut());

            let hsub_out = CreatePopupMenu();
            if !hsub_out.is_null() {
                let l_both = wide("Cả EN + IPA + JP");
                let l_en = wide("Chỉ EN + IPA");
                let l_jp = wide("Chỉ JP");
                AppendMenuW(hsub_out, MF_STRING | if ai_cfg.output_mode == "both" { MF_CHECKED } else { 0 }, CMD_OUT_BOTH, l_both.as_ptr());
                AppendMenuW(hsub_out, MF_STRING | if ai_cfg.output_mode == "en" { MF_CHECKED } else { 0 }, CMD_OUT_EN, l_en.as_ptr());
                AppendMenuW(hsub_out, MF_STRING | if ai_cfg.output_mode == "jp" { MF_CHECKED } else { 0 }, CMD_OUT_JP, l_jp.as_ptr());
                AppendMenuW(hsub_ai, MF_POPUP, hsub_out as usize, l_out_mode.as_ptr());
            }

            let hsub_models = CreatePopupMenu();
            if !hsub_models.is_null() {
                for (idx, preset) in MODEL_PRESETS.iter().enumerate() {
                    let lbl = wide(preset.label);
                    let checked = ai_cfg.provider == preset.provider && ai_cfg.model == preset.model;
                    AppendMenuW(
                        hsub_models,
                        MF_STRING | if checked { MF_CHECKED } else { 0 },
                        CMD_AI_MODEL_BASE + idx,
                        lbl.as_ptr(),
                    );
                }
                AppendMenuW(hsub_ai, MF_POPUP, hsub_models as usize, l_ai_models.as_ptr());
            }

            AppendMenuW(hsub_ai, MF_SEPARATOR, 0, null_mut());
            AppendMenuW(hsub_ai, MF_STRING, CMD_AI_SAVE_JP_VOCAB, l_ai_save_jp.as_ptr());
            AppendMenuW(hsub_ai, MF_STRING, CMD_AI_OPEN_HISTORY, l_ai_history.as_ptr());
            AppendMenuW(hsub_ai, MF_STRING, CMD_AI_OPEN_CONFIG, l_ai_cfg.as_ptr());
            AppendMenuW(hsub_ai, MF_STRING, CMD_AI_RESET_USAGE, l_ai_usage.as_ptr());

            let m_ai = wide(if ai_cfg.enabled { "AI Coach  (Bật)" } else { "AI Coach  (Tắt)" });
            AppendMenuW(hmenu, MF_POPUP, hsub_ai as usize, m_ai.as_ptr());
        }

        // 3. Japanese Vocab submenu
        let hsub_vocab = CreatePopupMenu();
        if !hsub_vocab.is_null() {
            let l_mini = wide("Hiện thẻ Từ vựng");
            let l_vocab_mgr = wide("Quản lý từ vựng (Thêm / Sửa / Xoá)");
            AppendMenuW(hsub_vocab, MF_STRING | if mini_on { MF_CHECKED } else { 0 }, CMD_TOGGLE_MINIAPP, l_mini.as_ptr());
            AppendMenuW(hsub_vocab, MF_STRING, CMD_VOCAB_MANAGER, l_vocab_mgr.as_ptr());
            let m_vocab = wide(if mini_on { "Từ vựng JP  (Hiện)" } else { "Từ vựng JP  (Ẩn)" });
            AppendMenuW(hmenu, MF_POPUP, hsub_vocab as usize, m_vocab.as_ptr());
        }

        // 4. Overlay display submenu
        let hsub_overlay = CreatePopupMenu();
        if !hsub_overlay.is_null() {
            let l_mini_ct = wide("Bấm xuyên (Click-Through)");
            let l_mini_top = wide("Luôn nổi (Always on Top)");
            let l_opacity = wide("Độ mờ");
            AppendMenuW(hsub_overlay, MF_STRING | if ai_cfg.click_through { MF_CHECKED } else { 0 }, CMD_MINI_CLICK_THROUGH, l_mini_ct.as_ptr());
            AppendMenuW(hsub_overlay, MF_STRING | if ai_cfg.always_on_top { MF_CHECKED } else { 0 }, CMD_MINI_ALWAYS_ON_TOP, l_mini_top.as_ptr());
            let hsub_op = CreatePopupMenu();
            if !hsub_op.is_null() {
                let l_lo = wide("Mờ nhiều (45%)");
                let l_med = wide("Vừa (72%)");
                let l_hi = wide("Rõ nét (92%)");
                AppendMenuW(hsub_op, MF_STRING | if ai_cfg.opacity <= 130 { MF_CHECKED } else { 0 }, CMD_OPACITY_LOW, l_lo.as_ptr());
                AppendMenuW(hsub_op, MF_STRING | if ai_cfg.opacity > 130 && ai_cfg.opacity <= 210 { MF_CHECKED } else { 0 }, CMD_OPACITY_MED, l_med.as_ptr());
                AppendMenuW(hsub_op, MF_STRING | if ai_cfg.opacity > 210 { MF_CHECKED } else { 0 }, CMD_OPACITY_HIGH, l_hi.as_ptr());
                AppendMenuW(hsub_overlay, MF_POPUP, hsub_op as usize, l_opacity.as_ptr());
            }
            let m_overlay = wide("Overlay");
            AppendMenuW(hmenu, MF_POPUP, hsub_overlay as usize, m_overlay.as_ptr());
        }

        // 5. Settings submenu
        let hsub_settings = CreatePopupMenu();
        if !hsub_settings.is_null() {
            let hsub_hk = CreatePopupMenu();
            if !hsub_hk.is_null() {
                let l_hk_alt = wide("Alt + Space  (Mặc định)");
                let l_hk_alt_shift = wide("Alt + Shift + Space");
                let l_hk_shift = wide("Shift + Space");
                let l_hk_cam = wide("Chỉ Ctrl + Alt + M");
                AppendMenuW(hsub_hk, MF_STRING | if ai_cfg.switch_hotkey == "alt_space" { MF_CHECKED } else { 0 }, CMD_HK_ALT_SPACE, l_hk_alt.as_ptr());
                AppendMenuW(hsub_hk, MF_STRING | if ai_cfg.switch_hotkey == "alt_shift_space" { MF_CHECKED } else { 0 }, CMD_HK_ALT_SHIFT_SPACE, l_hk_alt_shift.as_ptr());
                AppendMenuW(hsub_hk, MF_STRING | if ai_cfg.switch_hotkey == "shift_space" { MF_CHECKED } else { 0 }, CMD_HK_SHIFT_SPACE, l_hk_shift.as_ptr());
                AppendMenuW(hsub_hk, MF_STRING | if ai_cfg.switch_hotkey == "ctrl_alt_m" { MF_CHECKED } else { 0 }, CMD_HK_CTRL_ALT_M, l_hk_cam.as_ptr());
                let l_hk = wide("Phím chuyển VI ↔ JP");
                AppendMenuW(hsub_settings, MF_POPUP, hsub_hk as usize, l_hk.as_ptr());
            }
            let l_jp_sent = wide("Chuyển cả câu JP (Tab — Mozc)");
            let l_snippets = wide("Chữ tắt / Macro (snippets.json)");
            let l_startup = wide("Khởi động cùng Windows");
            AppendMenuW(hsub_settings, MF_STRING | if ai_cfg.jp_sentence_mode { MF_CHECKED } else { 0 }, CMD_JP_SENTENCE_MODE, l_jp_sent.as_ptr());
            AppendMenuW(hsub_settings, MF_STRING, CMD_OPEN_SNIPPETS, l_snippets.as_ptr());
            AppendMenuW(hsub_settings, MF_STRING | if is_startup_enabled() { MF_CHECKED } else { 0 }, CMD_TOGGLE_STARTUP, l_startup.as_ptr());
            let m_settings = wide("Cài đặt");
            AppendMenuW(hmenu, MF_POPUP, hsub_settings as usize, m_settings.as_ptr());
        }

        AppendMenuW(hmenu, MF_SEPARATOR, 0, null_mut());
        let m_quit = wide("Thoát Ginkey");
        AppendMenuW(hmenu, MF_STRING, CMD_QUIT, m_quit.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(hmenu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, null_mut());
        PostMessageW(hwnd, 0, 0, 0);
        DestroyMenu(hmenu);
    }

    unsafe extern "system" fn tray_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_TRAYICON => {
                let ev = lp as u32;
                if ev == WM_LBUTTONUP {
                    if let Some(st) = TRAY_STATE.get() {
                        let new_mode = st.engine.lock().unwrap_or_else(|e| e.into_inner()).toggle_vi_jp();
                        apply_tray_badge(hwnd, new_mode, false);
                        show_mode_toast(new_mode);
                    }
                    return 0;
                } else if ev == WM_RBUTTONUP {
                    show_context_menu(hwnd);
                    return 0;
                }
            }
            WM_UPDATE_BADGE => {
                if let Some(st) = TRAY_STATE.get() {
                    let mode = st.engine.lock().unwrap_or_else(|e| e.into_inner()).mode;
                    apply_tray_badge(hwnd, mode, false);
                }
                return 0;
            }
            WM_SYNC_AI_COACH => {
                if let Some(st) = TRAY_STATE.get() {
                    let cfg = AiCoachConfig::load_or_create();
                    let mut host = st.miniapps.lock().unwrap_or_else(|e| e.into_inner());
                    if cfg.enabled {
                        host.start("ai_coach");
                    } else {
                        host.stop("ai_coach");
                    }
                }
                return 0;
            }
            WM_COMMAND => {
                let cmd = wp & 0xFFFF;
                if let Some(st) = TRAY_STATE.get() {
                    match cmd {
                        CMD_MODE_VI => {
                            let mut eng = st.engine.lock().unwrap_or_else(|e| e.into_inner());
                            eng.mode = InputMode::AutoViEn;
                            eng.reset_word();
                            drop(eng);
                            apply_tray_badge(hwnd, InputMode::AutoViEn, false);
                            show_mode_toast(InputMode::AutoViEn);
                        }
                        CMD_MODE_JP => {
                            let mut eng = st.engine.lock().unwrap_or_else(|e| e.into_inner());
                            eng.mode = InputMode::JpFlow;
                            eng.reset_word();
                            drop(eng);
                            apply_tray_badge(hwnd, InputMode::JpFlow, false);
                            show_mode_toast(InputMode::JpFlow);
                        }
                        CMD_MODE_EN => {
                            let mut eng = st.engine.lock().unwrap_or_else(|e| e.into_inner());
                            eng.mode = InputMode::EnOnly;
                            eng.reset_word();
                            drop(eng);
                            apply_tray_badge(hwnd, InputMode::EnOnly, false);
                            show_mode_toast(InputMode::EnOnly);
                        }
                        CMD_TOGGLE_MINIAPP => {
                            let now_on = st.miniapps.lock().unwrap_or_else(|e| e.into_inner()).toggle("jp_vocab");
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.jp_vocab_enabled = now_on;
                            let _ = cfg.save();
                        }
                        CMD_HK_ALT_SPACE | CMD_HK_ALT_SHIFT_SPACE | CMD_HK_SHIFT_SPACE | CMD_HK_CTRL_ALT_M => {
                            let key = match cmd {
                                CMD_HK_ALT_SHIFT_SPACE => "alt_shift_space",
                                CMD_HK_SHIFT_SPACE => "shift_space",
                                CMD_HK_CTRL_ALT_M => "ctrl_alt_m",
                                _ => "alt_space",
                            };
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.switch_hotkey = key.to_string();
                            let _ = cfg.save();
                            crate::platform::win32_backend::win::set_switch_hotkey(key);
                        }
                        CMD_JP_SENTENCE_MODE => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.jp_sentence_mode = !cfg.jp_sentence_mode;
                            let enabled = cfg.jp_sentence_mode;
                            let _ = cfg.save();
                            if let Ok(mut eng) = st.engine.lock() {
                                eng.config.jp_sentence_mode = enabled;
                                eng.reset_word();
                            }
                        }
                        CMD_VOCAB_MANAGER => {
                            let mut host = st.miniapps.lock().unwrap_or_else(|e| e.into_inner());
                            host.stop("jp_vocab_manager");
                            host.start("jp_vocab_manager");
                        }
                        CMD_MINI_CLICK_THROUGH => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.click_through = !cfg.click_through;
                            let _ = cfg.save();
                        }
                        CMD_MINI_ALWAYS_ON_TOP => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.always_on_top = !cfg.always_on_top;
                            let _ = cfg.save();
                        }
                        CMD_AI_TOGGLE => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.enabled = !cfg.enabled;
                            let _ = cfg.save();
                            let mut host = st.miniapps.lock().unwrap_or_else(|e| e.into_inner());
                            if cfg.enabled {
                                host.start("ai_coach");
                            } else {
                                host.stop("ai_coach");
                            }
                        }
                        CMD_AI_OPEN_CONFIG => {
                            let _ = AiCoachConfig::load_or_create();
                            let p = config_path();
                            let _ = std::process::Command::new("notepad.exe").arg(p).spawn();
                        }
                        CMD_AI_SAVE_JP_VOCAB => {
                            if let Some(sug) = AiSuggestion::load() {
                                if !sug.jp.trim().is_empty() {
                                    let mut entries = load_vocab_or_init();
                                    let entry = VocabEntry {
                                        word: sug.jp,
                                        reading: String::new(),
                                        meaning: if !sug.en.is_empty() { sug.en } else { sug.source },
                                        tag: "AI".to_string(),
                                    };
                                    if vocab_add(&mut entries, entry) {
                                        let _ = save_vocab(&entries);
                                    }
                                }
                            }
                        }
                        CMD_AI_OPEN_HISTORY => {
                            let p = history_path();
                            if !p.exists() {
                                let _ = std::fs::write(&p, "[]\n");
                            }
                            let _ = std::process::Command::new("notepad.exe").arg(p).spawn();
                        }
                        CMD_OPEN_SNIPPETS => {
                            let _ = load_snippets_or_init();
                            let _ = std::process::Command::new("notepad.exe").arg(snippets_path()).spawn();
                        }
                        CMD_TOGGLE_STARTUP => {
                            let cur = is_startup_enabled();
                            set_startup_enabled(!cur);
                        }
                        CMD_OUT_BOTH => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.output_mode = "both".to_string();
                            let _ = cfg.save();
                        }
                        CMD_OUT_EN => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.output_mode = "en".to_string();
                            let _ = cfg.save();
                        }
                        CMD_OUT_JP => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.output_mode = "jp".to_string();
                            let _ = cfg.save();
                        }
                        CMD_OPACITY_LOW => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.opacity = 115;
                            let _ = cfg.save();
                        }
                        CMD_OPACITY_MED => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.opacity = 185;
                            let _ = cfg.save();
                        }
                        CMD_OPACITY_HIGH => {
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.opacity = 235;
                            let _ = cfg.save();
                        }
                        CMD_AI_RESET_USAGE => {
                            let _ = AiUsageStats::default().save_atomic();
                        }
                        c if c >= CMD_AI_MODEL_BASE && c < CMD_AI_MODEL_BASE + MODEL_PRESETS.len() => {
                            let preset = MODEL_PRESETS[c - CMD_AI_MODEL_BASE];
                            let mut cfg = AiCoachConfig::load_or_create();
                            cfg.provider = preset.provider.to_string();
                            cfg.model = preset.model.to_string();
                            let _ = cfg.save();
                        }
                        CMD_QUIT => {
                            st.miniapps.lock().unwrap_or_else(|e| e.into_inner()).stop_all();
                            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                            nid.hWnd = hwnd;
                            nid.uID = 1;
                            Shell_NotifyIconW(NIM_DELETE, &nid);
                            crate::platform::win32_backend::win::request_hook_exit();
                            PostQuitMessage(0);
                        }
                        _ => {}
                    }
                }
                return 0;
            }
            WM_DESTROY => {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = 1;
                Shell_NotifyIconW(NIM_DELETE, &nid);
                PostQuitMessage(0);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }

    pub fn notify_mode_changed() {
        if let Some(st) = TRAY_STATE.get() {
            let h = *st.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            if h != 0 {
                unsafe {
                    PostMessageW(h as HWND, WM_UPDATE_BADGE, 0, 0);
                }
            }
        }
    }

    pub fn notify_ai_toggled() {
        if let Some(st) = TRAY_STATE.get() {
            let h = *st.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            if h != 0 {
                unsafe {
                    PostMessageW(h as HWND, WM_SYNC_AI_COACH, 0, 0);
                }
            }
        }
    }

    pub fn start_tray_thread(engine: Arc<Mutex<TriKeyEngine>>, miniapps: Arc<Mutex<MiniAppHost>>) {
        let _ = TRAY_STATE.set(TrayState {
            engine: engine.clone(),
            miniapps,
            hwnd: Mutex::new(0),
            current_icon: Mutex::new(0),
        });
        thread::spawn(move || unsafe {
            let hinst = GetModuleHandleW(null_mut());
            let cls = wide("GinkeyRustTrayClass");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wndproc),
                hInstance: hinst,
                lpszClassName: cls.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            let title = wide("GinkeyTray");
            let hwnd = CreateWindowExW(0, cls.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), hinst, null_mut());
            if let Some(st) = TRAY_STATE.get() {
                *st.hwnd.lock().unwrap_or_else(|e| e.into_inner()) = hwnd as isize;
            }
            let init_mode = engine.lock().unwrap_or_else(|e| e.into_inner()).mode;
            apply_tray_badge(hwnd, init_mode, true);

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }
}
