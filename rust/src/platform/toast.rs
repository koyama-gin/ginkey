//! Lightweight non-blocking Win32 OSD toast pill (~750ms) for mode switches and Always-on-Top feedback.

#[cfg(windows)]
pub mod win {
    use std::ptr::null_mut;
    use std::sync::{Mutex, OnceLock};
    use std::thread;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
        InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_SINGLELINE,
        DT_VCENTER, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, KillTimer, PostMessageW,
        RegisterClassW, SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow,
        SystemParametersInfoW, TranslateMessage, HWND_TOPMOST, LWA_ALPHA, MSG, SPI_GETWORKAREA,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_PAINT, WM_TIMER, WM_USER, WNDCLASSW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        WS_POPUP,
    };

    const WM_SHOW_TOAST: u32 = WM_USER + 30;
    const TIMER_HIDE_ID: usize = 1;
    const TOAST_W: i32 = 210;
    const TOAST_H: i32 = 38;
    const TOAST_DURATION_MS: u32 = 750;

    struct ToastPayload {
        text: String,
        bg_bgr: u32,
    }

    struct ToastState {
        hwnd: Mutex<isize>,
        payload: Mutex<ToastPayload>,
    }

    static TOAST_STATE: OnceLock<ToastState> = OnceLock::new();

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn ensure_started() {
        if TOAST_STATE.get().is_some() {
            return;
        }
        let _ = TOAST_STATE.set(ToastState {
            hwnd: Mutex::new(0),
            payload: Mutex::new(ToastPayload {
                text: String::new(),
                bg_bgr: 0x002B2B2B,
            }),
        });
        thread::spawn(|| unsafe {
            let hinst = GetModuleHandleW(null_mut());
            let cls = wide("GinkeyOsdToastClass");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(toast_wndproc),
                hInstance: hinst,
                lpszClassName: cls.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            let title = wide("GinkeyToast");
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
                TOAST_W,
                TOAST_H,
                null_mut(),
                null_mut(),
                hinst,
                null_mut(),
            );
            if hwnd.is_null() {
                return;
            }
            SetLayeredWindowAttributes(hwnd, 0, 224, LWA_ALPHA);
            if let Some(st) = TOAST_STATE.get() {
                *st.hwnd.lock().unwrap_or_else(|e| e.into_inner()) = hwnd as isize;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }

    pub fn show_toast(text: &str, bg_bgr: u32) {
        ensure_started();
        if let Some(st) = TOAST_STATE.get() {
            {
                let mut p = st.payload.lock().unwrap_or_else(|e| e.into_inner());
                p.text = text.to_string();
                p.bg_bgr = bg_bgr;
            }
            let h = *st.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            if h != 0 {
                unsafe {
                    PostMessageW(h as HWND, WM_SHOW_TOAST, 0, 0);
                }
            }
        }
    }

    unsafe extern "system" fn toast_wndproc(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_SHOW_TOAST => {
                let mut wa = RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1040,
                };
                SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut _, 0);
                let x = wa.left + ((wa.right - wa.left) - TOAST_W) / 2;
                let y = wa.bottom - TOAST_H - 56;
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    TOAST_W,
                    TOAST_H,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                InvalidateRect(hwnd, null_mut(), 1);
                SetTimer(hwnd, TIMER_HIDE_ID, TOAST_DURATION_MS, None);
                return 0;
            }
            WM_TIMER => {
                if wp == TIMER_HIDE_ID {
                    KillTimer(hwnd, TIMER_HIDE_ID);
                    ShowWindow(hwnd, SW_HIDE);
                }
                return 0;
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                let (text, bg_bgr) = TOAST_STATE
                    .get()
                    .map(|st| {
                        let p = st.payload.lock().unwrap_or_else(|e| e.into_inner());
                        (p.text.clone(), p.bg_bgr)
                    })
                    .unwrap_or_else(|| (String::new(), 0x002B2B2B));

                let brush = CreateSolidBrush(bg_bgr);
                let pen = CreatePen(PS_SOLID, 1, 0x00555555);
                let old_br = SelectObject(hdc, brush as _);
                let old_pen = SelectObject(hdc, pen as _);
                RoundRect(hdc, 0, 0, TOAST_W, TOAST_H, 12, 12);
                SelectObject(hdc, old_br);
                SelectObject(hdc, old_pen);
                DeleteObject(brush as _);
                DeleteObject(pen as _);

                SetBkMode(hdc, TRANSPARENT as i32);
                SetTextColor(hdc, 0x00FFFFFF);
                let font_name = wide("Segoe UI");
                let hfont = CreateFontW(
                    -16,
                    0,
                    0,
                    0,
                    700,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    font_name.as_ptr(),
                );
                let old_font = SelectObject(hdc, hfont as _);
                let mut rc = RECT {
                    left: 8,
                    top: 0,
                    right: TOAST_W - 8,
                    bottom: TOAST_H,
                };
                let wtxt = wide(&text);
                DrawTextW(
                    hdc,
                    wtxt.as_ptr(),
                    -1,
                    &mut rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                SelectObject(hdc, old_font);
                DeleteObject(hfont as _);

                EndPaint(hwnd, &ps);
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}
