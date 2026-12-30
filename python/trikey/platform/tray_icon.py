"""Zero-dependency native Windows 11 System Tray icon with LIVE dynamic language badge (VI / あ / EN)."""
from __future__ import annotations

import ctypes
import sys
import threading
from ctypes import wintypes
from typing import Callable, Dict, Optional, Tuple

IS_WINDOWS = sys.platform == "win32"

WM_DESTROY = 0x0002
WM_COMMAND = 0x0111
WM_USER = 0x0400
WM_TRAYICON = WM_USER + 20
WM_LBUTTONUP = 0x0202
WM_RBUTTONUP = 0x0205

NIM_ADD = 0x00000000
NIM_MODIFY = 0x00000001
NIM_DELETE = 0x00000002
NIF_MESSAGE = 0x00000001
NIF_ICON = 0x00000002
NIF_TIP = 0x00000004

MF_STRING = 0x00000000
MF_SEPARATOR = 0x00000800
MF_CHECKED = 0x00000008
TPM_RIGHTBUTTON = 0x0002
TPM_BOTTOMALIGN = 0x0020
IDI_APPLICATION = 32512

DT_CENTER = 0x00000001
DT_VCENTER = 0x00000004
DT_SINGLELINE = 0x00000020
TRANSPARENT = 1

CMD_TOGGLE_TOUCH = 1001
CMD_MODE_VI = 1002
CMD_MODE_JP = 1003
CMD_MODE_EN = 1004
CMD_TOGGLE_MINIAPP = 1005
CMD_QUIT = 1006

# Mode -> (badge_text, COLORREF BGR background)
MODE_BADGES: Dict[str, Tuple[str, int]] = {
    "VI/EN": ("VI", 0x00EB6325),   # Blue (#2563EB)
    "日本語": ("あ", 0x002626DC),   # Red (#DC2626)
    "EN": ("EN", 0x00699605),      # Emerald (#059669)
}


if IS_WINDOWS:
    user32 = ctypes.windll.user32
    kernel32 = ctypes.windll.kernel32
    shell32 = ctypes.windll.shell32
    gdi32 = ctypes.windll.gdi32

    WNDPROC = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)

    class WNDCLASSW(ctypes.Structure):
        _fields_ = [
            ("style", wintypes.UINT),
            ("lpfnWndProc", WNDPROC),
            ("cbClsExtra", ctypes.c_int),
            ("cbWndExtra", ctypes.c_int),
            ("hInstance", wintypes.HINSTANCE),
            ("hIcon", wintypes.HICON),
            ("hCursor", wintypes.HANDLE),
            ("hbrBackground", wintypes.HBRUSH),
            ("lpszMenuName", wintypes.LPCWSTR),
            ("lpszClassName", wintypes.LPCWSTR),
        ]

    class NOTIFYICONDATAW(ctypes.Structure):
        _fields_ = [
            ("cbSize", wintypes.DWORD),
            ("hWnd", wintypes.HWND),
            ("uID", wintypes.UINT),
            ("uFlags", wintypes.UINT),
            ("uCallbackMessage", wintypes.UINT),
            ("hIcon", wintypes.HICON),
            ("szTip", wintypes.WCHAR * 128),
        ]

    class ICONINFO(ctypes.Structure):
        _fields_ = [
            ("fIcon", wintypes.BOOL),
            ("xHotspot", wintypes.DWORD),
            ("yHotspot", wintypes.DWORD),
            ("hbmMask", wintypes.HBITMAP),
            ("hbmColor", wintypes.HBITMAP),
        ]

    def _create_badge_hicon(text: str, bg_bgr: int) -> int:
        """Render a crisp 32x32 colored language badge HICON using Win32 GDI."""
        size = 32
        hdc_screen = user32.GetDC(None)
        hdc_mem = gdi32.CreateCompatibleDC(hdc_screen)
        hbm_color = gdi32.CreateCompatibleBitmap(hdc_screen, size, size)
        hbm_mask = gdi32.CreateBitmap(size, size, 1, 1, None)
        old_bm = gdi32.SelectObject(hdc_mem, hbm_color)

        brush = gdi32.CreateSolidBrush(bg_bgr)
        rc = wintypes.RECT(0, 0, size, size)
        user32.FillRect(hdc_mem, ctypes.byref(rc), brush)
        gdi32.DeleteObject(brush)

        gdi32.SetBkMode(hdc_mem, TRANSPARENT)
        gdi32.SetTextColor(hdc_mem, 0x00FFFFFF)  # Crisp white text
        font_h = -22 if len(text) == 1 else -18
        hfont = gdi32.CreateFontW(font_h, 0, 0, 0, 700, 0, 0, 0, 0, 0, 0, 0, 0, "Yu Gothic UI")
        old_font = gdi32.SelectObject(hdc_mem, hfont)
        user32.DrawTextW(hdc_mem, text, -1, ctypes.byref(rc), DT_CENTER | DT_VCENTER | DT_SINGLELINE)
        gdi32.SelectObject(hdc_mem, old_font)
        gdi32.DeleteObject(hfont)

        gdi32.SelectObject(hdc_mem, old_bm)
        gdi32.DeleteDC(hdc_mem)
        user32.ReleaseDC(None, hdc_screen)

        ii = ICONINFO()
        ii.fIcon = True
        ii.hbmMask = hbm_mask
        ii.hbmColor = hbm_color
        hicon = user32.CreateIconIndirect(ctypes.byref(ii))
        gdi32.DeleteObject(hbm_color)
        gdi32.DeleteObject(hbm_mask)
        return hicon or user32.LoadIconW(None, ctypes.c_void_p(IDI_APPLICATION))


class Win32TrayIcon:
    """Native Windows 11 system tray icon showing live VI / あ / EN badge."""

    def __init__(
        self,
        on_toggle_touch: Callable[[], None],
        on_set_mode: Callable[[str], None],
        on_toggle_miniapp: Callable[[], None],
        on_quit: Callable[[], None],
        get_mode_label: Callable[[], str],
        is_miniapp_running: Callable[[], bool],
    ) -> None:
        self._on_toggle_touch = on_toggle_touch
        self._on_set_mode = on_set_mode
        self._on_toggle_miniapp = on_toggle_miniapp
        self._on_quit = on_quit
        self._get_mode_label = get_mode_label
        self._is_miniapp_running = is_miniapp_running

        self._hwnd = None
        self._hicon = None
        self._last_mode = ""
        self._thread: Optional[threading.Thread] = None
        self._wndproc_ref = None
        self._running = False

    def start(self) -> None:
        if not IS_WINDOWS or self._running:
            return
        self._running = True
        self._thread = threading.Thread(target=self._run_loop, daemon=True)
        self._thread.start()

    def stop(self) -> None:
        self._running = False
        if IS_WINDOWS and self._hwnd:
            try:
                user32.PostMessageW(self._hwnd, WM_DESTROY, 0, 0)
            except Exception:
                pass

    def update_status(self, mode_label: str) -> None:
        """Update BOTH the Tray icon badge (VI / あ / EN) and tooltip live."""
        if not IS_WINDOWS or not self._hwnd or mode_label == self._last_mode:
            return
        self._last_mode = mode_label
        try:
            badge_txt, bg_bgr = MODE_BADGES.get(mode_label, ("VI", 0x00EB6325))
            new_icon = _create_badge_hicon(badge_txt, bg_bgr)
            nid = NOTIFYICONDATAW()
            nid.cbSize = ctypes.sizeof(NOTIFYICONDATAW)
            nid.hWnd = self._hwnd
            nid.uID = 1
            nid.uFlags = NIF_ICON | NIF_TIP
            nid.hIcon = new_icon
            nid.szTip = f"TriKey [{mode_label}] — Shift+Space: VI↔JP | Esc: về VI/EN"[:127]
            shell32.Shell_NotifyIconW(NIM_MODIFY, ctypes.byref(nid))
            if self._hicon:
                user32.DestroyIcon(self._hicon)
            self._hicon = new_icon
        except Exception:
            pass

    def _show_menu(self, hwnd: int) -> None:
        hmenu = user32.CreatePopupMenu()
        if not hmenu:
            return
        try:
            cur = self._get_mode_label()
            mini_on = self._is_miniapp_running()
            user32.AppendMenuW(hmenu, MF_STRING, CMD_TOGGLE_TOUCH, "Bật / Tắt Bàn phím Touch (Ctrl+Alt+K)")
            user32.AppendMenuW(hmenu, MF_SEPARATOR, 0, None)
            user32.AppendMenuW(hmenu, MF_STRING | (MF_CHECKED if cur == "VI/EN" else 0), CMD_MODE_VI, "Chế độ: VI/EN (Tự động Việt - Anh)")
            user32.AppendMenuW(hmenu, MF_STRING | (MF_CHECKED if cur == "日本語" else 0), CMD_MODE_JP, "Chế độ: 日本語 (Tiếng Nhật — Shift+Space)")
            user32.AppendMenuW(hmenu, MF_STRING | (MF_CHECKED if cur == "EN" else 0), CMD_MODE_EN, "Chế độ: EN (Thuần Tiếng Anh)")
            user32.AppendMenuW(hmenu, MF_SEPARATOR, 0, None)
            user32.AppendMenuW(hmenu, MF_STRING | (MF_CHECKED if mini_on else 0), CMD_TOGGLE_MINIAPP, "Mini App: Từ vựng Tiếng Nhật")
            user32.AppendMenuW(hmenu, MF_SEPARATOR, 0, None)
            user32.AppendMenuW(hmenu, MF_STRING, CMD_QUIT, "Thoát TriKey")

            pt = wintypes.POINT()
            user32.GetCursorPos(ctypes.byref(pt))
            user32.SetForegroundWindow(hwnd)
            user32.TrackPopupMenu(hmenu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None)
            user32.PostMessageW(hwnd, 0, 0, 0)
        finally:
            user32.DestroyMenu(hmenu)

    def _run_loop(self) -> None:
        hinst = kernel32.GetModuleHandleW(None)
        cls_name = "TriKeyWin11TrayClassV2"

        def wndproc(hwnd, msg, wp, lp):
            if msg == WM_TRAYICON:
                if lp == WM_LBUTTONUP:
                    self._on_toggle_touch()
                elif lp == WM_RBUTTONUP:
                    self._show_menu(hwnd)
                return 0
            if msg == WM_COMMAND:
                cmd = wp & 0xFFFF
                if cmd == CMD_TOGGLE_TOUCH:
                    self._on_toggle_touch()
                elif cmd == CMD_MODE_VI:
                    self._on_set_mode("AUTO_VI_EN")
                elif cmd == CMD_MODE_JP:
                    self._on_set_mode("JP_FLOW")
                elif cmd == CMD_MODE_EN:
                    self._on_set_mode("EN_ONLY")
                elif cmd == CMD_TOGGLE_MINIAPP:
                    self._on_toggle_miniapp()
                elif cmd == CMD_QUIT:
                    self._on_quit()
                return 0
            if msg == WM_DESTROY:
                nid = NOTIFYICONDATAW()
                nid.cbSize = ctypes.sizeof(NOTIFYICONDATAW)
                nid.hWnd = hwnd
                nid.uID = 1
                shell32.Shell_NotifyIconW(NIM_DELETE, ctypes.byref(nid))
                if self._hicon:
                    user32.DestroyIcon(self._hicon)
                user32.PostQuitMessage(0)
                return 0
            return user32.DefWindowProcW(hwnd, msg, wp, lp)

        self._wndproc_ref = WNDPROC(wndproc)
        wc = WNDCLASSW()
        wc.lpfnWndProc = self._wndproc_ref
        wc.hInstance = hinst
        wc.lpszClassName = cls_name
        user32.RegisterClassW(ctypes.byref(wc))

        hwnd = user32.CreateWindowExW(0, cls_name, "TriKeyTray", 0, 0, 0, 0, 0, None, None, hinst, None)
        self._hwnd = hwnd

        cur_mode = self._get_mode_label()
        self._last_mode = cur_mode
        badge_txt, bg_bgr = MODE_BADGES.get(cur_mode, ("VI", 0x00EB6325))
        self._hicon = _create_badge_hicon(badge_txt, bg_bgr)

        nid = NOTIFYICONDATAW()
        nid.cbSize = ctypes.sizeof(NOTIFYICONDATAW)
        nid.hWnd = hwnd
        nid.uID = 1
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP
        nid.uCallbackMessage = WM_TRAYICON
        nid.hIcon = self._hicon
        nid.szTip = f"TriKey [{cur_mode}] — Shift+Space: VI↔JP | Esc: về VI/EN"[:127]
        shell32.Shell_NotifyIconW(NIM_ADD, ctypes.byref(nid))

        msg = wintypes.MSG()
        while self._running and user32.GetMessageW(ctypes.byref(msg), None, 0, 0) != 0:
            user32.TranslateMessage(ctypes.byref(msg))
            user32.DispatchMessageW(ctypes.byref(msg))
