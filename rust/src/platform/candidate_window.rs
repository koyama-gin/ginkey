//! Non-activating, click-through Win32 candidate & bunsetsu segment overlay for JP whole-sentence conversion.

#[cfg(windows)]
pub mod win {
    use std::ptr::null_mut;
    use std::sync::{Mutex, OnceLock};
    use std::thread;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, ClientToScreen, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject,
        DrawTextW, EndPaint, FillRect, GetTextExtentPoint32W, InvalidateRect, RoundRect,
        SelectObject, SetBkMode, SetTextColor, DT_LEFT, DT_SINGLELINE, DT_VCENTER, PAINTSTRUCT,
        PS_SOLID, TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetGUIThreadInfo,
        GetMessageW, GetWindowThreadProcessId, PostMessageW, RegisterClassW,
        SetLayeredWindowAttributes, SetWindowPos, ShowWindow, SystemParametersInfoW,
        TranslateMessage, GUITHREADINFO, HWND_TOPMOST, LWA_ALPHA, MSG, SPI_GETWORKAREA,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_PAINT, WM_USER, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };

    const WM_UPDATE_CANDS: u32 = WM_USER + 40;
    const WM_HIDE_CANDS: u32 = WM_USER + 41;

    const WIN_W: i32 = 460;
    const HEADER_H: i32 = 34;
    const ROW_H: i32 = 23;
    const PAD: i32 = 8;

    #[derive(Clone, Default)]
    struct CandSnapshot {
        segs: Vec<String>,
        focus: usize,
        cands: Vec<String>,
        sel: usize,
    }

    struct CandState {
        hwnd: Mutex<isize>,
        snap: Mutex<CandSnapshot>,
    }

    static CAND_STATE: OnceLock<CandState> = OnceLock::new();

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn ensure_started() {
        if CAND_STATE.get().is_some() {
            return;
        }
        let _ = CAND_STATE.set(CandState {
            hwnd: Mutex::new(0),
            snap: Mutex::new(CandSnapshot::default()),
        });
        thread::spawn(|| unsafe {
            let hinst = GetModuleHandleW(null_mut());
            let cls = wide("GinkeyJpCandidateClass");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(cand_wndproc),
                hInstance: hinst,
                lpszClassName: cls.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            let title = wide("GinkeyCandidates");
            let ex_style = WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(
                ex_style,
                cls.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                WIN_W,
                HEADER_H + ROW_H * 3 + PAD * 2,
                null_mut(),
                null_mut(),
                hinst,
                null_mut(),
            );
            if hwnd.is_null() {
                return;
            }
            SetLayeredWindowAttributes(hwnd, 0, 238, LWA_ALPHA);
            if let Some(st) = CAND_STATE.get() {
                *st.hwnd.lock().unwrap_or_else(|e| e.into_inner()) = hwnd as isize;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }

    pub fn show_candidates(segs: Vec<String>, focus: usize, cands: Vec<String>, sel: usize) {
        ensure_started();
        if let Some(st) = CAND_STATE.get() {
            {
                let mut s = st.snap.lock().unwrap_or_else(|e| e.into_inner());
                s.segs = segs;
                s.focus = focus;
                s.cands = cands;
                s.sel = sel;
            }
            let h = *st.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            if h != 0 {
                unsafe {
                    PostMessageW(h as HWND, WM_UPDATE_CANDS, 0, 0);
                }
            }
        }
    }

    pub fn hide() {
        if let Some(st) = CAND_STATE.get() {
            let h = *st.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            if h != 0 {
                unsafe {
                    PostMessageW(h as HWND, WM_HIDE_CANDS, 0, 0);
                }
            }
        }
    }

    unsafe fn calc_position(win_h: i32) -> (i32, i32) {
        let mut wa = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut _, 0);

        let fg = GetForegroundWindow();
        if !fg.is_null() {
            let tid = GetWindowThreadProcessId(fg, null_mut());
            let mut gui: GUITHREADINFO = std::mem::zeroed();
            gui.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            if GetGUIThreadInfo(tid, &mut gui) != 0 && !gui.hwndCaret.is_null() {
                let mut pt = POINT {
                    x: gui.rcCaret.left,
                    y: gui.rcCaret.bottom,
                };
                if ClientToScreen(gui.hwndCaret, &mut pt) != 0
                    && pt.x >= wa.left
                    && pt.x < wa.right
                    && pt.y >= wa.top
                    && pt.y < wa.bottom
                {
                    let mut x = pt.x;
                    let mut y = pt.y + 6;
                    if x + WIN_W > wa.right - 8 {
                        x = wa.right - WIN_W - 8;
                    }
                    if y + win_h > wa.bottom - 8 {
                        y = (pt.y - win_h - 24).max(wa.top + 8);
                    }
                    return (x, y);
                }
            }
        }

        // Fallback: centered above taskbar
        let x = wa.left + ((wa.right - wa.left) - WIN_W) / 2;
        let y = wa.bottom - win_h - 102;
        (x, y)
    }

    unsafe extern "system" fn cand_wndproc(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_UPDATE_CANDS => {
                let snap = CAND_STATE
                    .get()
                    .map(|st| st.snap.lock().unwrap_or_else(|e| e.into_inner()).clone())
                    .unwrap_or_default();
                let n_cands = snap.cands.len().min(9) as i32;
                let win_h = HEADER_H + PAD + (n_cands * ROW_H) + 22;
                let (x, y) = calc_position(win_h);
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    WIN_W,
                    win_h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                InvalidateRect(hwnd, null_mut(), 1);
                return 0;
            }
            WM_HIDE_CANDS => {
                ShowWindow(hwnd, SW_HIDE);
                return 0;
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let snap = CAND_STATE
                    .get()
                    .map(|st| st.snap.lock().unwrap_or_else(|e| e.into_inner()).clone())
                    .unwrap_or_default();

                let n_cands = snap.cands.len().min(9) as i32;
                let win_h = HEADER_H + PAD + (n_cands * ROW_H) + 22;

                // Dark panel background
                let bg = CreateSolidBrush(0x0024201E);
                let border = CreatePen(PS_SOLID, 1, 0x0058504A);
                let old_br = SelectObject(hdc, bg as _);
                let old_pen = SelectObject(hdc, border as _);
                RoundRect(hdc, 0, 0, WIN_W, win_h, 10, 10);
                SelectObject(hdc, old_br);
                SelectObject(hdc, old_pen);
                DeleteObject(bg as _);
                DeleteObject(border as _);

                SetBkMode(hdc, TRANSPARENT as i32);

                // Font for Japanese text
                let font_name = wide("Yu Gothic UI");
                let hfont = CreateFontW(-15, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
                let old_font = SelectObject(hdc, hfont as _);

                // Segment strip
                let mut sx = PAD;
                for (i, seg) in snap.segs.iter().enumerate() {
                    let wseg = wide(seg);
                    let mut sz = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
                    GetTextExtentPoint32W(hdc, wseg.as_ptr(), (wseg.len() - 1) as i32, &mut sz);
                    let pill_w = sz.cx + 12;
                    if sx + pill_w > WIN_W - PAD {
                        break;
                    }
                    let rc = RECT {
                        left: sx,
                        top: 6,
                        right: sx + pill_w,
                        bottom: 30,
                    };
                    if i == snap.focus {
                        let hi_br = CreateSolidBrush(0x00D87426);
                        FillRect(hdc, &rc, hi_br);
                        DeleteObject(hi_br as _);
                        SetTextColor(hdc, 0x00FFFFFF);
                    } else {
                        SetTextColor(hdc, 0x00D0CCC8);
                    }
                    let mut trc = RECT {
                        left: sx + 6,
                        top: 6,
                        right: sx + pill_w,
                        bottom: 30,
                    };
                    DrawTextW(hdc, wseg.as_ptr(), -1, &mut trc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                    sx += pill_w + 3;
                }

                // Candidate rows (1..9)
                let mut ry = HEADER_H;
                for (i, cand) in snap.cands.iter().take(9).enumerate() {
                    let row_rc = RECT {
                        left: PAD,
                        top: ry,
                        right: WIN_W - PAD,
                        bottom: ry + ROW_H,
                    };
                    if i == snap.sel {
                        let sel_br = CreateSolidBrush(0x004D3B2E);
                        FillRect(hdc, &row_rc, sel_br);
                        DeleteObject(sel_br as _);
                        SetTextColor(hdc, 0x00FFFFFF);
                    } else {
                        SetTextColor(hdc, 0x00D8D4D0);
                    }
                    let line = format!("{}  {}", i + 1, cand);
                    let wline = wide(&line);
                    let mut trc = RECT {
                        left: PAD + 6,
                        top: ry,
                        right: WIN_W - PAD,
                        bottom: ry + ROW_H,
                    };
                    DrawTextW(hdc, wline.as_ptr(), -1, &mut trc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                    ry += ROW_H;
                }

                SelectObject(hdc, old_font);
                DeleteObject(hfont as _);

                // Hint bar
                let hsmall = CreateFontW(-11, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, font_name.as_ptr());
                let old_sfont = SelectObject(hdc, hsmall as _);
                SetTextColor(hdc, 0x009E9892);
                let hint = wide("←→ cụm  |  Shift+←→ co giãn  |  Tab đổi  |  1-9 chọn  |  Enter chốt  |  Esc huỷ");
                let mut hrc = RECT {
                    left: PAD + 2,
                    top: win_h - 19,
                    right: WIN_W - PAD,
                    bottom: win_h - 3,
                };
                DrawTextW(hdc, hint.as_ptr(), -1, &mut hrc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                SelectObject(hdc, old_sfont);
                DeleteObject(hsmall as _);

                EndPaint(hwnd, &ps);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}
