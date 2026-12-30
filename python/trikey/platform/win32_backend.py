"""Native Windows 11 Win32 backend using ctypes (zero external dependencies).

Provides:
- Win32TextInjector: Sends Backspaces and arbitrary Unicode (VI/JP/EN) via SendInput.
- get_foreground_app_name(): Detects the active Windows 11 foreground .exe process.
- make_window_no_activate(hwnd): Keeps Touch Keyboard always-on-top without stealing focus.
- Win32KeyboardHook: Low-level WH_KEYBOARD_LL global hook with injected-event filtering.
"""
from __future__ import annotations

import ctypes
import sys
import queue
import threading
import time
import unicodedata
from ctypes import wintypes
from pathlib import Path
from typing import Callable, Optional

from ..core.engine import OutputAction

IS_WINDOWS = sys.platform == "win32"

# Win32 constants
WH_KEYBOARD_LL = 13
WM_KEYDOWN = 0x0100
WM_SYSKEYDOWN = 0x0104
LLKHF_INJECTED = 0x00000010

INPUT_KEYBOARD = 1
KEYEVENTF_KEYUP = 0x0002
KEYEVENTF_UNICODE = 0x0004

VK_BACK = 0x08
VK_TAB = 0x09
VK_RETURN = 0x0D
VK_SHIFT = 0x10
VK_CONTROL = 0x11
VK_MENU = 0x12
VK_CAPITAL = 0x14
VK_ESCAPE = 0x1B
VK_SPACE = 0x20
VK_LWIN = 0x5B
VK_RWIN = 0x5C

GWL_EXSTYLE = -20
WS_EX_TOPMOST = 0x00000008
WS_EX_TOOLWINDOW = 0x00000080
WS_EX_NOACTIVATE = 0x08000000

PROCESS_QUERY_LIMITED_INFORMATION = 0x1000


if IS_WINDOWS:
    user32 = ctypes.windll.user32
    kernel32 = ctypes.windll.kernel32
    ULONG_PTR = ctypes.c_uint64 if ctypes.sizeof(ctypes.c_void_p) == 8 else ctypes.c_uint32

    class KBDLLHOOKSTRUCT(ctypes.Structure):
        _fields_ = [
            ("vkCode", wintypes.DWORD),
            ("scanCode", wintypes.DWORD),
            ("flags", wintypes.DWORD),
            ("time", wintypes.DWORD),
            ("dwExtraInfo", ULONG_PTR),
        ]

    class KEYBDINPUT(ctypes.Structure):
        _fields_ = [
            ("wVk", wintypes.WORD),
            ("wScan", wintypes.WORD),
            ("dwFlags", wintypes.DWORD),
            ("time", wintypes.DWORD),
            ("dwExtraInfo", ULONG_PTR),
        ]

    class MOUSEINPUT(ctypes.Structure):
        _fields_ = [
            ("dx", wintypes.LONG),
            ("dy", wintypes.LONG),
            ("mouseData", wintypes.DWORD),
            ("dwFlags", wintypes.DWORD),
            ("time", wintypes.DWORD),
            ("dwExtraInfo", ULONG_PTR),
        ]

    class HARDWAREINPUT(ctypes.Structure):
        _fields_ = [
            ("uMsg", wintypes.DWORD),
            ("wParamL", wintypes.WORD),
            ("wParamH", wintypes.WORD),
        ]

    class _INPUT_UNION(ctypes.Union):
        _fields_ = [("ki", KEYBDINPUT), ("mi", MOUSEINPUT), ("hi", HARDWAREINPUT)]

    class INPUT(ctypes.Structure):
        _fields_ = [("type", wintypes.DWORD), ("union", _INPUT_UNION)]

    HOOKPROC = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, ctypes.c_int, wintypes.WPARAM, wintypes.LPARAM)

    user32.SetWindowsHookExW.argtypes = [ctypes.c_int, HOOKPROC, wintypes.HINSTANCE, wintypes.DWORD]
    user32.SetWindowsHookExW.restype = wintypes.HHOOK
    user32.CallNextHookEx.argtypes = [wintypes.HHOOK, ctypes.c_int, wintypes.WPARAM, wintypes.LPARAM]
    user32.CallNextHookEx.restype = ctypes.c_ssize_t
    user32.UnhookWindowsHookEx.argtypes = [wintypes.HHOOK]
    user32.UnhookWindowsHookEx.restype = wintypes.BOOL
    user32.SendInput.argtypes = [wintypes.UINT, ctypes.POINTER(INPUT), ctypes.c_int]
    user32.SendInput.restype = wintypes.UINT


CF_UNICODETEXT = 13
GMEM_MOVEABLE = 0x0002
VK_V = 0x56

# Apps where WinUI/RichEdit/Terminal SendInput bursts can drop backspaces or mangle CJK
CLIPBOARD_PREFERRED_APPS = {
    "notepad.exe",
    "windowsterminal.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "winword.exe",
    "excel.exe",
    "powerpnt.exe",
    "teams.exe",
    "ms-teams.exe",
    "slack.exe",
}


def should_use_clipboard_paste(text: str, active_app: str, injection_mode: str = "hybrid") -> bool:
    """Decide whether to inject via atomic CF_UNICODETEXT paste vs SendInput."""
    if not text:
        return False
    if injection_mode == "clipboard":
        return True
    if injection_mode == "sendinput":
        return False
    # Hybrid mode:
    # - Always use atomic Clipboard Paste for CJK/Japanese/emoji (> 0x2E7F) or multi-char non-ASCII
    # - Use Clipboard Paste for any non-ASCII char in WinUI Notepad / Office / Terminal
    has_cjk_or_high = any(ord(ch) >= 0x2E80 for ch in text)
    has_non_ascii = any(ord(ch) > 127 for ch in text)
    if has_cjk_or_high:
        return True
    if has_non_ascii and (len(text) > 1 or active_app.lower() in CLIPBOARD_PREFERRED_APPS):
        return True
    if len(text) > 1 and active_app.lower() in CLIPBOARD_PREFERRED_APPS:
        return True
    return False


class Win32TextInjector:
    """Universal Windows 11 Unicode text injector (Hybrid SendInput + Atomic CF_UNICODETEXT Paste).

    Fixes Windows 11 Notepad WinUI SendInput bugs (▯▯▯▯ tofu boxes on Japanese & dropped
    backspaces like 'tieếp') while keeping single ASCII typing ultra-fast and preserving
    the user's clipboard contents.
    """

    def __init__(self, injection_mode: str = "sendinput") -> None:
        self.injection_mode = injection_mode
        self.active_app = ""
        self._q: "queue.Queue[tuple[str, object]]" = queue.Queue()
        self._running = True
        if IS_WINDOWS:
            self._setup_clipboard_api()
            self._worker = threading.Thread(target=self._worker_loop, daemon=True)
            self._worker.start()

    def _setup_clipboard_api(self) -> None:
        kernel32.GlobalAlloc.argtypes = [wintypes.UINT, ctypes.c_size_t]
        kernel32.GlobalAlloc.restype = wintypes.HGLOBAL
        kernel32.GlobalLock.argtypes = [wintypes.HGLOBAL]
        kernel32.GlobalLock.restype = ctypes.c_void_p
        kernel32.GlobalUnlock.argtypes = [wintypes.HGLOBAL]
        kernel32.GlobalUnlock.restype = wintypes.BOOL
        kernel32.GlobalFree.argtypes = [wintypes.HGLOBAL]
        kernel32.GlobalFree.restype = wintypes.HGLOBAL
        user32.OpenClipboard.argtypes = [wintypes.HWND]
        user32.OpenClipboard.restype = wintypes.BOOL
        user32.CloseClipboard.argtypes = []
        user32.CloseClipboard.restype = wintypes.BOOL
        user32.EmptyClipboard.argtypes = []
        user32.EmptyClipboard.restype = wintypes.BOOL
        user32.GetClipboardData.argtypes = [wintypes.UINT]
        user32.GetClipboardData.restype = wintypes.HANDLE
        user32.SetClipboardData.argtypes = [wintypes.UINT, wintypes.HANDLE]
        user32.SetClipboardData.restype = wintypes.HANDLE
        user32.IsClipboardFormatAvailable.argtypes = [wintypes.UINT]
        user32.IsClipboardFormatAvailable.restype = wintypes.BOOL

    def stop(self) -> None:
        self._running = False
        try:
            self._q.put_nowait(("stop", None))
        except Exception:
            pass

    def _worker_loop(self) -> None:
        while self._running:
            try:
                kind, payload = self._q.get(timeout=0.5)
            except queue.Empty:
                continue
            if kind == "stop":
                break
            try:
                if kind == "action":
                    act, app_name = payload  # type: ignore
                    app_low = app_name.lower()
                    is_notepad = app_low == "notepad.exe"
                    is_slow_app = app_low in CLIPBOARD_PREFERRED_APPS
                    if act.backspaces > 0:
                        bs_delay = 0.010 if (is_notepad or act.backspaces >= 3) else (0.006 if is_slow_app else 0.003)
                        self._send_backspaces_sync(act.backspaces, step_delay=bs_delay)
                        if act.text:
                            time.sleep(0.020 if (is_notepad or act.backspaces >= 3) else 0.008)
                    if act.text:
                        text_nfc = unicodedata.normalize("NFC", act.text)
                        has_cjk = any(ord(c) >= 0x3000 for c in text_nfc)
                        if is_notepad and has_cjk:
                            if not self._paste_unicode_verified_sync(text_nfc):
                                self._send_unicode_sync(text_nfc, per_char_delay=0.005)
                        else:
                            self._send_unicode_sync(text_nfc, per_char_delay=0.004 if (is_slow_app or len(text_nfc) > 1) else 0.0)
                elif kind == "vk":
                    self._send_vk_sync(int(payload))  # type: ignore
            except Exception:
                pass

    def send_action(self, action: OutputAction, active_app: str = "") -> None:
        if not IS_WINDOWS:
            return
        if action.backspaces > 0 or action.text:
            app = active_app or self.active_app
            self._q.put(("action", (OutputAction(action.backspaces, action.text, action.consume_key), app)))

    def send_vk(self, vk_code: int) -> None:
        if not IS_WINDOWS:
            return
        self._q.put(("vk", vk_code))

    def _get_clipboard_text(self) -> Optional[str]:
        if not user32.IsClipboardFormatAvailable(CF_UNICODETEXT):
            return None
        if not user32.OpenClipboard(None):
            return None
        try:
            handle = user32.GetClipboardData(CF_UNICODETEXT)
            if not handle:
                return None
            ptr = kernel32.GlobalLock(handle)
            if not ptr:
                return None
            try:
                return ctypes.wstring_at(ptr)
            finally:
                kernel32.GlobalUnlock(handle)
        finally:
            user32.CloseClipboard()

    def _set_clipboard_text(self, text: str) -> bool:
        data = (text + "\x00").encode("utf-16-le")
        for _ in range(4):
            if user32.OpenClipboard(None):
                break
            time.sleep(0.005)
        else:
            return False
        try:
            user32.EmptyClipboard()
            h_mem = kernel32.GlobalAlloc(GMEM_MOVEABLE, len(data))
            if not h_mem:
                return False
            ptr = kernel32.GlobalLock(h_mem)
            if not ptr:
                kernel32.GlobalFree(h_mem)
                return False
            try:
                ctypes.memmove(ptr, data, len(data))
            finally:
                kernel32.GlobalUnlock(h_mem)
            if not user32.SetClipboardData(CF_UNICODETEXT, h_mem):
                kernel32.GlobalFree(h_mem)
                return False
            return True
        finally:
            user32.CloseClipboard()

    def _send_ctrl_v(self) -> None:
        scan_ctrl = user32.MapVirtualKeyW(VK_CONTROL, 0)
        scan_v = user32.MapVirtualKeyW(VK_V, 0)
        inputs = (INPUT * 4)()
        inputs[0].type = INPUT_KEYBOARD
        inputs[0].union.ki = KEYBDINPUT(wVk=VK_CONTROL, wScan=scan_ctrl, dwFlags=0, time=0, dwExtraInfo=0)
        inputs[1].type = INPUT_KEYBOARD
        inputs[1].union.ki = KEYBDINPUT(wVk=VK_V, wScan=scan_v, dwFlags=0, time=0, dwExtraInfo=0)
        inputs[2].type = INPUT_KEYBOARD
        inputs[2].union.ki = KEYBDINPUT(wVk=VK_V, wScan=scan_v, dwFlags=KEYEVENTF_KEYUP, time=0, dwExtraInfo=0)
        inputs[3].type = INPUT_KEYBOARD
        inputs[3].union.ki = KEYBDINPUT(wVk=VK_CONTROL, wScan=scan_ctrl, dwFlags=KEYEVENTF_KEYUP, time=0, dwExtraInfo=0)
        user32.SendInput(4, inputs, ctypes.sizeof(INPUT))

    def _paste_unicode_verified_sync(self, text: str) -> bool:
        """Verified-readback CF_UNICODETEXT paste (ONLY called for CJK in notepad.exe).

        Reads back clipboard before sending Ctrl+V so it is mathematically impossible
        to ever paste old/stale clipboard contents.
        """
        prev_clip = self._get_clipboard_text()
        if not self._set_clipboard_text(text):
            return False
        if self._get_clipboard_text() != text:
            if prev_clip is not None:
                self._set_clipboard_text(prev_clip)
            return False
        self._send_ctrl_v()
        time.sleep(0.060)
        if prev_clip is not None:
            self._set_clipboard_text(prev_clip)
        return True

    def _paste_unicode_sync(self, text: str) -> bool:
        return self._paste_unicode_verified_sync(text)

    def _send_vk_sync(self, vk_code: int) -> None:
        scan = user32.MapVirtualKeyW(vk_code, 0) if IS_WINDOWS else 0
        inputs = (INPUT * 2)()
        inputs[0].type = INPUT_KEYBOARD
        inputs[0].union.ki = KEYBDINPUT(wVk=vk_code, wScan=scan, dwFlags=0, time=0, dwExtraInfo=0)
        inputs[1].type = INPUT_KEYBOARD
        inputs[1].union.ki = KEYBDINPUT(wVk=vk_code, wScan=scan, dwFlags=KEYEVENTF_KEYUP, time=0, dwExtraInfo=0)
        user32.SendInput(2, inputs, ctypes.sizeof(INPUT))

    def _send_backspaces_sync(self, count: int, step_delay: float = 0.004) -> None:
        if count <= 0:
            return
        for _ in range(count):
            self._send_vk_sync(VK_BACK)
            time.sleep(step_delay)

    def _send_unicode_sync(self, text: str, per_char_delay: float = 0.0) -> None:
        if not text:
            return
        raw = text.encode("utf-16-le")
        code_units = [int.from_bytes(raw[i:i + 2], "little") for i in range(0, len(raw), 2)]
        if per_char_delay > 0.0 and len(code_units) > 1:
            for unit in code_units:
                pair = (INPUT * 2)()
                pair[0].type = INPUT_KEYBOARD
                pair[0].union.ki = KEYBDINPUT(wVk=0, wScan=unit, dwFlags=KEYEVENTF_UNICODE, time=0, dwExtraInfo=0)
                pair[1].type = INPUT_KEYBOARD
                pair[1].union.ki = KEYBDINPUT(wVk=0, wScan=unit, dwFlags=KEYEVENTF_UNICODE | KEYEVENTF_KEYUP, time=0, dwExtraInfo=0)
                user32.SendInput(2, pair, ctypes.sizeof(INPUT))
                time.sleep(per_char_delay)
            return
        total = len(code_units) * 2
        inputs = (INPUT * total)()
        for idx, unit in enumerate(code_units):
            inputs[2 * idx].type = INPUT_KEYBOARD
            inputs[2 * idx].union.ki = KEYBDINPUT(
                wVk=0, wScan=unit, dwFlags=KEYEVENTF_UNICODE, time=0, dwExtraInfo=0
            )
            inputs[2 * idx + 1].type = INPUT_KEYBOARD
            inputs[2 * idx + 1].union.ki = KEYBDINPUT(
                wVk=0, wScan=unit, dwFlags=KEYEVENTF_UNICODE | KEYEVENTF_KEYUP, time=0, dwExtraInfo=0
            )
        user32.SendInput(total, inputs, ctypes.sizeof(INPUT))


def get_foreground_app_name() -> str:
    """Return lowercase executable name of the active foreground window (e.g. 'code.exe')."""
    if not IS_WINDOWS:
        return ""
    try:
        hwnd = user32.GetForegroundWindow()
        if not hwnd:
            return ""
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if not pid.value:
            return ""
        h_proc = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid.value)
        if not h_proc:
            return ""
        try:
            buf = ctypes.create_unicode_buffer(512)
            size = wintypes.DWORD(512)
            if kernel32.QueryFullProcessImageNameW(h_proc, 0, buf, ctypes.byref(size)):
                return Path(buf.value).name.lower()
        finally:
            kernel32.CloseHandle(h_proc)
    except Exception:
        return ""
    return ""


GWLP_WNDPROC = -4
GA_ROOT = 2
WM_MOUSEACTIVATE = 0x0021
MA_NOACTIVATE = 3
SWP_NOSIZE = 0x0001
SWP_NOMOVE = 0x0002
SWP_NOZORDER = 0x0004
SWP_NOACTIVATE = 0x0010
SWP_FRAMECHANGED = 0x0020

_SUBCLASSED_WNDPROCS = {}


def _resolve_root_hwnd(hwnd: int) -> int:
    if not IS_WINDOWS or not hwnd:
        return hwnd
    try:
        user32.GetAncestor.argtypes = [wintypes.HWND, wintypes.UINT]
        user32.GetAncestor.restype = wintypes.HWND
        root = user32.GetAncestor(hwnd, GA_ROOT)
        if root:
            return int(root)
    except Exception:
        pass
    try:
        user32.GetParent.argtypes = [wintypes.HWND]
        user32.GetParent.restype = wintypes.HWND
        parent = user32.GetParent(hwnd)
        if parent:
            return int(parent)
    except Exception:
        pass
    return hwnd


def make_window_no_activate(hwnd: int) -> None:
    """Prevent a Tkinter/Win32 window from EVER stealing focus on mouse click or touch tap.

    1. Resolves the true top-level root HWND (GA_ROOT).
    2. Applies WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW + SetWindowPos(SWP_FRAMECHANGED).
    3. Subclasses WndProc to return MA_NOACTIVATE on WM_MOUSEACTIVATE (fixes Tkinter focus stealing).
    """
    if not IS_WINDOWS or not hwnd:
        return
    try:
        root_hwnd = _resolve_root_hwnd(hwnd)

        get_wl = getattr(user32, "GetWindowLongPtrW", user32.GetWindowLongW)
        set_wl = getattr(user32, "SetWindowLongPtrW", user32.SetWindowLongW)
        get_wl.argtypes = [wintypes.HWND, ctypes.c_int]
        get_wl.restype = ctypes.c_ssize_t
        set_wl.argtypes = [wintypes.HWND, ctypes.c_int, ctypes.c_ssize_t]
        set_wl.restype = ctypes.c_ssize_t

        ex_style = get_wl(root_hwnd, GWL_EXSTYLE)
        new_style = ex_style | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW
        set_wl(root_hwnd, GWL_EXSTYLE, new_style)

        user32.SetWindowPos.argtypes = [
            wintypes.HWND, wintypes.HWND,
            ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int,
            wintypes.UINT,
        ]
        user32.SetWindowPos.restype = wintypes.BOOL
        user32.SetWindowPos(
            root_hwnd, 0, 0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )

        # Subclass WndProc once per root_hwnd to intercept WM_MOUSEACTIVATE
        if root_hwnd not in _SUBCLASSED_WNDPROCS:
            WNDPROCTYPE = ctypes.WINFUNCTYPE(
                ctypes.c_ssize_t, wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM
            )
            user32.CallWindowProcW.argtypes = [
                ctypes.c_void_p, wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM
            ]
            user32.CallWindowProcW.restype = ctypes.c_ssize_t

            orig_proc = get_wl(root_hwnd, GWLP_WNDPROC)

            def _no_activate_wndproc(h, msg, wp, lp):
                if msg == WM_MOUSEACTIVATE:
                    return MA_NOACTIVATE
                return user32.CallWindowProcW(orig_proc, h, msg, wp, lp)

            cb = WNDPROCTYPE(_no_activate_wndproc)
            cb_ptr = ctypes.cast(cb, ctypes.c_void_p).value
            set_wl(root_hwnd, GWLP_WNDPROC, cb_ptr)
            _SUBCLASSED_WNDPROCS[root_hwnd] = (cb, orig_proc)
    except Exception:
        pass


# Standard US QWERTY VK -> (unshifted, shifted)
VK_CHAR_MAP = {
    0x30: ("0", ")"), 0x31: ("1", "!"), 0x32: ("2", "@"), 0x33: ("3", "#"), 0x34: ("4", "$"),
    0x35: ("5", "%"), 0x36: ("6", "^"), 0x37: ("7", "&"), 0x38: ("8", "*"), 0x39: ("9", "("),
    0xBA: (";", ":"), 0xBB: ("=", "+"), 0xBC: (",", "<"), 0xBD: ("-", "_"), 0xBE: (".", ">"),
    0xBF: ("/", "?"), 0xC0: ("`", "~"), 0xDB: ("[", "{"), 0xDC: ("\\", "|"), 0xDD: ("]", "}"),
    0xDE: ("'", '"'),
}


def vk_to_char(vk_code: int, shift: bool, caps_lock: bool) -> Optional[str]:
    if 0x41 <= vk_code <= 0x5A:
        ch = chr(vk_code).lower()
        return ch.upper() if (shift ^ caps_lock) else ch
    if vk_code in VK_CHAR_MAP:
        unshifted, shifted = VK_CHAR_MAP[vk_code]
        return shifted if shift else unshifted
    return None


class Win32KeyboardHook:
    """Global low-level Windows keyboard hook routing keystrokes into TriKeyEngine."""

    def __init__(
        self,
        on_key_event: Callable[[str, Optional[str], bool, bool], bool],
    ) -> None:
        """
        on_key_event(event_type, char, ctrl, alt) -> bool (True = consume key, False = pass through).
        event_type is one of: 'char', 'space', 'tab', 'enter', 'backspace', 'escape', 'hotkey_touch', 'hotkey_mode', 'reset'.
        """
        self._on_key_event = on_key_event
        self._hook_id = None
        self._thread: Optional[threading.Thread] = None
        self._thread_id: Optional[int] = None
        self._running = False
        self._proc_ref = None  # prevent GC of ctypes callback

    def start(self) -> None:
        if not IS_WINDOWS or self._running:
            return
        self._running = True
        self._thread = threading.Thread(target=self._loop, daemon=True)
        self._thread.start()

    def stop(self) -> None:
        self._running = False
        if IS_WINDOWS and self._thread_id:
            user32.PostThreadMessageW(self._thread_id, 0x0012, 0, 0)  # WM_QUIT

    def _is_key_down(self, vk: int) -> bool:
        return bool(user32.GetAsyncKeyState(vk) & 0x8000)

    def _is_toggled(self, vk: int) -> bool:
        return bool(user32.GetKeyState(vk) & 0x0001)

    def _loop(self) -> None:
        self._thread_id = kernel32.GetCurrentThreadId()

        def low_level_proc(n_code: int, w_param: int, l_param: int) -> int:
            if n_code >= 0 and w_param in (WM_KEYDOWN, WM_SYSKEYDOWN):
                kb = ctypes.cast(l_param, ctypes.POINTER(KBDLLHOOKSTRUCT)).contents
                # Ignore injected events from our own SendInput
                if not (kb.flags & LLKHF_INJECTED):
                    vk = kb.vkCode
                    ctrl = self._is_key_down(VK_CONTROL)
                    alt = self._is_key_down(VK_MENU)
                    win = self._is_key_down(VK_LWIN) or self._is_key_down(VK_RWIN)
                    shift = self._is_key_down(VK_SHIFT)
                    caps = self._is_toggled(VK_CAPITAL)

                    # Global shortcuts: Ctrl+Alt+K (touch UI) / Ctrl+Alt+M (cycle mode)
                    if ctrl and alt and not win:
                        if vk == ord("K"):
                            self._on_key_event("hotkey_touch", None, ctrl, alt)
                            return 1
                        if vk == ord("M"):
                            self._on_key_event("hotkey_mode", None, ctrl, alt)
                            return 1

                    # Let OS/App shortcuts pass through and reset word buffer
                    if ctrl or alt or win:
                        if vk not in (VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN):
                            self._on_key_event("reset", None, ctrl, alt)
                        return user32.CallNextHookEx(self._hook_id, n_code, w_param, l_param)

                    consume = False
                    if vk == VK_SPACE and shift:
                        self._on_key_event("hotkey_jp_toggle", None, False, False)
                        return 1
                    if vk == VK_SPACE:
                        consume = self._on_key_event("space", " ", False, False)
                    elif vk == VK_TAB:
                        consume = self._on_key_event("tab", "\t", False, False)
                    elif vk == VK_RETURN:
                        consume = self._on_key_event("enter", "\n", False, False)
                    elif vk == VK_BACK:
                        consume = self._on_key_event("backspace", None, False, False)
                    elif vk == VK_ESCAPE:
                        consume = self._on_key_event("escape", None, False, False)
                    else:
                        ch = vk_to_char(vk, shift, caps)
                        if ch is not None:
                            consume = self._on_key_event("char", ch, False, False)
                        elif vk in (0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x2E):
                            # Navigation / Delete keys reset buffer
                            self._on_key_event("reset", None, False, False)

                    if consume:
                        return 1

            return user32.CallNextHookEx(self._hook_id, n_code, w_param, l_param)

        self._proc_ref = HOOKPROC(low_level_proc)
        self._hook_id = user32.SetWindowsHookExW(WH_KEYBOARD_LL, self._proc_ref, None, 0)
        msg = wintypes.MSG()
        while self._running and user32.GetMessageW(ctypes.byref(msg), None, 0, 0) != 0:
            user32.TranslateMessage(ctypes.byref(msg))
            user32.DispatchMessageW(ctypes.byref(msg))

        if self._hook_id:
            user32.UnhookWindowsHookEx(self._hook_id)
            self._hook_id = None
