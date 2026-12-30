"""Minimalist Windows 11 Fluent-style Touch Keyboard with spring bounce & sound feedback.

Improvements:
- Starts minimized as a tiny floating pill by default (start_minimized=True).
- Uses 'Yu Gothic UI' for Japanese/CJK labels so 日/かな9/日本語 render crisply with zero tofu boxes.
- Crisp true-arc rounded keycaps with subtle 1px border, solid opacity (no bleed-through), and symmetric grid.
- Never steals focus (WS_EX_NOACTIVATE + WM_MOUSEACTIVATE -> MA_NOACTIVATE).
"""
from __future__ import annotations

import tkinter as tk
from typing import Callable, Dict, List, Optional, Tuple

from ..core.engine import EngineSnapshot, InputMode
from ..core.kana_flick import FLICK_GRID_ROWS, resolve_flick_char
from ..platform.sound_feedback import TouchSoundFeedback
from ..platform.win32_backend import IS_WINDOWS, make_window_no_activate
from .animation import SPRING_RELEASE_FRAMES, rounded_rect_points

UI_FONT = "Yu Gothic UI" if IS_WINDOWS else "Segoe UI"

THEMES: Dict[str, Dict[str, str]] = {
    "dark": {
        "bg": "#1F1F24",
        "surface": "#282830",
        "key_bg": "#33333D",
        "key_border": "#42424F",
        "key_active": "#4A4A5A",
        "key_fn_bg": "#292932",
        "key_shadow": "#141418",
        "text": "#F5F5F7",
        "muted": "#A1A1AA",
        "accent": "#2563EB",
        "accent_text": "#FFFFFF",
        "jp_chip": "#1E3A5F",
        "jp_chip_active": "#2B4F80",
        "border": "#3A3A46",
    },
    "light": {
        "bg": "#E9ECF2",
        "surface": "#DFE4ED",
        "key_bg": "#FFFFFF",
        "key_border": "#D1D6E0",
        "key_active": "#DCE6FA",
        "key_fn_bg": "#D8DEE9",
        "key_shadow": "#C3C9D4",
        "text": "#18181B",
        "muted": "#52525B",
        "accent": "#2563EB",
        "accent_text": "#FFFFFF",
        "jp_chip": "#DBEAFE",
        "jp_chip_active": "#BFDBFE",
        "border": "#C5CCD8",
    },
}

# (key_id, col_span out of 20)
QWERTY_GRID = [
    [("q", 2), ("w", 2), ("e", 2), ("r", 2), ("t", 2), ("y", 2), ("u", 2), ("i", 2), ("o", 2), ("p", 2)],
    [("_padL", 1), ("a", 2), ("s", 2), ("d", 2), ("f", 2), ("g", 2), ("h", 2), ("j", 2), ("k", 2), ("l", 2), ("_padR", 1)],
    [("SHIFT", 3), ("z", 2), ("x", 2), ("c", 2), ("v", 2), ("b", 2), ("n", 2), ("m", 2), ("BS", 3)],
    [("123", 3), ("JP_TAB", 3), ("SPACE", 8), (".", 2), ("ENTER", 4)],
]

SYMBOL_GRID = [
    [("1", 2), ("2", 2), ("3", 2), ("4", 2), ("5", 2), ("6", 2), ("7", 2), ("8", 2), ("9", 2), ("0", 2)],
    [("@", 2), ("#", 2), ("$", 2), ("_", 2), ("&", 2), ("-", 2), ("+", 2), ("(", 2), (")", 2), ("/", 2)],
    [("SYM2", 3), ("*", 2), ('"', 2), ("'", 2), (":", 2), (";", 2), ("!", 2), ("?", 2), ("BS", 3)],
    [("ABC", 3), ("JP_TAB", 3), ("SPACE", 8), (",", 2), ("ENTER", 4)],
]


class BouncyKeyCanvas(tk.Canvas):
    """Crisp rounded touch keycap with natural press compression & spring-back bounce."""

    def __init__(
        self,
        parent: tk.Widget,
        label: str,
        bg_outer: str,
        fill_normal: str,
        fill_active: str,
        border_color: str,
        shadow_color: str,
        text_color: str,
        font: Tuple[str, int, str],
        bounce_enabled: bool = True,
        on_press: Optional[Callable[[tk.Event], None]] = None,
        on_release: Optional[Callable[[tk.Event], None]] = None,
        height: int = 50,
    ) -> None:
        super().__init__(
            parent,
            bg=bg_outer,
            highlightthickness=0,
            bd=0,
            height=height,
            cursor="hand2",
            takefocus=False,
        )
        self.label = label
        self.fill_normal = fill_normal
        self.fill_active = fill_active
        self.border_color = border_color
        self.shadow_color = shadow_color
        self.text_color = text_color
        self.font = font
        self.bounce_enabled = bounce_enabled

        self._on_press_cb = on_press
        self._on_release_cb = on_release
        self._pressed = False
        self._y_offset = 0.0
        self._inset = 0.0
        self._anim_after_id: Optional[str] = None

        self.bind("<Configure>", lambda _e: self._redraw())
        self.bind("<ButtonPress-1>", self._handle_press)
        self.bind("<ButtonRelease-1>", self._handle_release)

    def _cancel_anim(self) -> None:
        if self._anim_after_id is not None:
            try:
                self.after_cancel(self._anim_after_id)
            except Exception:
                pass
            self._anim_after_id = None

    def _handle_press(self, event: tk.Event) -> None:
        self._cancel_anim()
        self._pressed = True
        if self.bounce_enabled:
            self._y_offset = 2.2
            self._inset = 1.4
        self._redraw()
        if self._on_press_cb:
            self._on_press_cb(event)

    def _handle_release(self, event: tk.Event) -> None:
        self._pressed = False
        if self._on_release_cb:
            self._on_release_cb(event)
        if self.bounce_enabled:
            self._run_spring(0)
        else:
            self._y_offset = 0.0
            self._inset = 0.0
            self._redraw()

    def _run_spring(self, frame_idx: int) -> None:
        if frame_idx >= len(SPRING_RELEASE_FRAMES):
            self._anim_after_id = None
            return
        self._y_offset, self._inset = SPRING_RELEASE_FRAMES[frame_idx]
        self._redraw()
        if frame_idx + 1 < len(SPRING_RELEASE_FRAMES):
            self._anim_after_id = self.after(15, lambda: self._run_spring(frame_idx + 1))
        else:
            self._anim_after_id = None

    def _redraw(self) -> None:
        self.delete("all")
        w = max(24, self.winfo_width())
        h = max(24, self.winfo_height())

        pad_x = 2.5 + self._inset
        pad_top = 2.5 + self._y_offset + (self._inset * 0.35)
        pad_bot = 4.0 - (self._y_offset * 0.45) + (self._inset * 0.35)

        x1 = max(1.0, pad_x)
        x2 = max(x1 + 10.0, w - pad_x)
        y1 = max(1.0, pad_top)
        y2 = max(y1 + 10.0, h - pad_bot)

        # Bottom subtle shadow
        shadow_drop = 0.4 if self._pressed else 1.8
        if shadow_drop > 0.2:
            s_pts = rounded_rect_points(x1, y1 + shadow_drop, x2, y2 + shadow_drop, r=6.5)
            self.create_polygon(s_pts, smooth=False, fill=self.shadow_color, outline="")

        # Crisp keycap body with 1px subtle border
        fill = self.fill_active if self._pressed else self.fill_normal
        k_pts = rounded_rect_points(x1, y1, x2, y2, r=6.5)
        self.create_polygon(k_pts, smooth=False, fill=fill, outline=self.border_color, width=1)

        # Centered label
        self.create_text(
            (x1 + x2) / 2.0,
            (y1 + y2) / 2.0,
            text=self.label,
            fill=self.text_color,
            font=self.font,
        )


class FlickKeyCanvas(BouncyKeyCanvas):
    """Japanese 9/12-key Kana Flick keycap with live directional preview & spring bounce."""

    def __init__(
        self,
        parent: tk.Widget,
        key_id: str,
        on_flick_commit: Callable[[str], None],
        **kwargs,
    ) -> None:
        self.key_id = key_id
        self._on_flick_commit = on_flick_commit
        self._start_x = 0
        self._start_y = 0
        self._preview_char = key_id
        super().__init__(parent, label=key_id, **kwargs)
        self.bind("<B1-Motion>", self._handle_motion)

    def _handle_press(self, event: tk.Event) -> None:
        self._start_x = event.x_root
        self._start_y = event.y_root
        self._preview_char = self.key_id
        self.label = self._preview_char
        super()._handle_press(event)

    def _handle_motion(self, event: tk.Event) -> None:
        if not self._pressed:
            return
        ch = resolve_flick_char(self.key_id, event.x_root - self._start_x, event.y_root - self._start_y)
        if ch != self._preview_char:
            self._preview_char = ch
            self.label = ch
            self._redraw()

    def _handle_release(self, event: tk.Event) -> None:
        ch = resolve_flick_char(self.key_id, event.x_root - self._start_x, event.y_root - self._start_y)
        self.label = self.key_id
        super()._handle_release(event)
        self._on_flick_commit(ch)


class MinimalTouchKeyboard:
    """Floating minimalist Windows 11 touch keyboard + compact pill widget."""

    def __init__(
        self,
        root: tk.Tk,
        on_touch_key: Callable[[str, Optional[str]], None],
        on_select_candidate: Callable[[int], None],
        on_toggle_mode: Callable[[], None],
        on_quit: Callable[[], None],
        theme: str = "dark",
        opacity: float = 1.0,
        sound_enabled: bool = True,
        bounce_enabled: bool = True,
        start_minimized: bool = True,
    ) -> None:
        self.root = root
        self.on_touch_key = on_touch_key
        self.on_select_candidate = on_select_candidate
        self.on_toggle_mode = on_toggle_mode
        self.on_quit = on_quit

        self.theme_name = theme if theme in THEMES else "dark"
        self.opacity = opacity
        self.bounce_enabled = bounce_enabled
        self.sound = TouchSoundFeedback(enabled=sound_enabled)

        self.shift_active = False
        self.symbol_layer = False
        self.flick_layer = False
        self.is_minimized = start_minimized

        self._drag_x = 0
        self._drag_y = 0
        self._space_swipe_start_x: Optional[int] = None
        self._last_snapshot: Optional[EngineSnapshot] = None
        self._pill_label: Optional[tk.Label] = None

        self._setup_window()
        self._build_ui()

    @property
    def sound_enabled(self) -> bool:
        return self.sound.enabled

    @property
    def c(self) -> Dict[str, str]:
        return THEMES[self.theme_name]

    def _setup_window(self) -> None:
        self.root.title("TriKey Touch")
        self.root.overrideredirect(True)
        self.root.attributes("-topmost", True)
        self.root.attributes("-alpha", self.opacity)

        if not self.is_minimized:
            sw = self.root.winfo_screenwidth()
            sh = self.root.winfo_screenheight()
            width, height = 760, 294
            x = max(20, (sw - width) // 2)
            y = max(40, sh - height - 56)
            self.root.geometry(f"{width}x{height}+{x}+{y}")

        self._apply_no_activate()
        self.root.after(60, self._apply_no_activate)

    def _apply_no_activate(self) -> None:
        if IS_WINDOWS:
            try:
                self.root.update_idletasks()
                make_window_no_activate(self.root.winfo_id())
            except Exception:
                pass

    def _build_ui(self) -> None:
        for w in self.root.winfo_children():
            w.destroy()
        self._pill_label = None
        self.root.configure(bg=self.c["bg"])

        if self.is_minimized:
            self.root.withdraw()
            return
        self.root.deiconify()

        outer = tk.Frame(
            self.root,
            bg=self.c["bg"],
            padx=10,
            pady=8,
            highlightthickness=1,
            highlightbackground=self.c["border"],
        )
        outer.pack(fill="both", expand=True)

        # --- Clean Top Bar ---
        top_bar = tk.Frame(outer, bg=self.c["surface"], height=38, padx=6, pady=4)
        top_bar.pack(fill="x", pady=(0, 8))
        top_bar.pack_propagate(False)
        top_bar.bind("<ButtonPress-1>", self._start_drag)
        top_bar.bind("<B1-Motion>", self._do_drag)

        self.mode_badge = tk.Label(
            top_bar,
            text="VI/EN",
            font=(UI_FONT, 9, "bold"),
            bg=self.c["accent"],
            fg=self.c["accent_text"],
            padx=10,
            pady=2,
            cursor="hand2",
        )
        self.mode_badge.pack(side="left", padx=(0, 6))
        self.mode_badge.bind("<Button-1>", self._on_mode_badge_tap)

        self.flick_toggle = tk.Label(
            top_bar,
            text="QWERTY" if self.flick_layer else "かな9",
            font=(UI_FONT, 9, "bold"),
            bg=self.c["jp_chip"] if self.flick_layer else self.c["key_fn_bg"],
            fg=self.c["text"],
            padx=9,
            pady=2,
            cursor="hand2",
        )
        self.flick_toggle.pack(side="left", padx=(0, 8))
        self.flick_toggle.bind("<Button-1>", lambda _e: self._tap_and_call("action", self.toggle_flick_layout))

        self.cand_frame = tk.Frame(top_bar, bg=self.c["surface"])
        self.cand_frame.pack(side="left", fill="both", expand=True)
        self.cand_frame.bind("<ButtonPress-1>", self._start_drag)
        self.cand_frame.bind("<B1-Motion>", self._do_drag)

        # Clean crisp right utility controls (no broken emoji/monochrome glyphs)
        self._mini_btn(top_bar, "✕", self.on_quit).pack(side="right", padx=2)
        self._mini_btn(top_bar, "—", self.toggle_minimize).pack(side="right", padx=2)
        theme_lbl = "Dark" if self.theme_name == "light" else "Light"
        self._mini_btn(top_bar, theme_lbl, self.toggle_theme).pack(side="right", padx=2)
        sound_lbl = "SFX On" if self.sound.enabled else "Mute"
        self.btn_sound = self._mini_btn(top_bar, sound_lbl, self.toggle_sound)
        self.btn_sound.pack(side="right", padx=2)

        # --- Symmetric Key Grid ---
        grid_frame = tk.Frame(outer, bg=self.c["bg"])
        grid_frame.pack(fill="both", expand=True)

        if self.flick_layer:
            self._build_flick_grid(grid_frame)
        else:
            self._build_qwerty_grid(grid_frame)

        if self._last_snapshot is not None:
            self.update_snapshot(self._last_snapshot)
        self._apply_no_activate()

    def _build_qwerty_grid(self, parent: tk.Frame) -> None:
        layout = SYMBOL_GRID if self.symbol_layer else QWERTY_GRID
        for col in range(20):
            parent.grid_columnconfigure(col, weight=1, uniform="kcol")
        for r_idx, row in enumerate(layout):
            parent.grid_rowconfigure(r_idx, weight=1, uniform="krow")
            col_cursor = 0
            for key, span in row:
                if key in ("_padL", "_padR"):
                    col_cursor += span
                    continue
                widget = self._make_qwerty_key(parent, key)
                widget.grid(row=r_idx, column=col_cursor, columnspan=span, sticky="nsew", padx=1, pady=1)
                col_cursor += span

    def _make_qwerty_key(self, parent: tk.Frame, key: str) -> BouncyKeyCanvas:
        is_special = key in ("SHIFT", "BS", "123", "ABC", "SYM2", "JP_TAB", "SPACE", "ENTER")
        fill_normal = self.c["key_fn_bg"] if is_special else self.c["key_bg"]
        fill_active = self.c["key_active"]

        if key == "JP_TAB":
            fill_normal = self.c["jp_chip"]
            fill_active = self.c["jp_chip_active"]
        elif key == "SHIFT" and self.shift_active:
            fill_normal = self.c["accent"]

        label_map = {
            "SHIFT": "Shift",
            "BS": "⌫",
            "JP_TAB": "JP / Tab",
            "SPACE": "Space",
            "ENTER": "Enter",
            "SYM2": "#+=",
        }
        display = label_map.get(key, key.upper() if (self.shift_active and len(key) == 1) else key)
        font_spec = (UI_FONT, 11 if not is_special else 10, "bold" if not is_special else "normal")
        text_fg = self.c["accent_text"] if (key == "SHIFT" and self.shift_active) else self.c["text"]

        if key == "SPACE":
            return BouncyKeyCanvas(
                parent,
                label=display,
                bg_outer=self.c["bg"],
                fill_normal=fill_normal,
                fill_active=fill_active,
                border_color=self.c["key_border"],
                shadow_color=self.c["key_shadow"],
                text_color=text_fg,
                font=font_spec,
                bounce_enabled=self.bounce_enabled,
                on_press=self._on_space_down,
                on_release=self._on_space_up,
            )

        return BouncyKeyCanvas(
            parent,
            label=display,
            bg_outer=self.c["bg"],
            fill_normal=fill_normal,
            fill_active=fill_active,
            border_color=self.c["key_border"],
            shadow_color=self.c["key_shadow"],
            text_color=text_fg,
            font=font_spec,
            bounce_enabled=self.bounce_enabled,
            on_press=lambda _e, k=key: self._on_key_press(k),
        )

    def _build_flick_grid(self, parent: tk.Frame) -> None:
        left_keys = ["ABC", "Tab", "123", "VI/EN"]
        right_keys = ["BS", "変換", "SPACE", "ENTER"]
        for col in range(5):
            parent.grid_columnconfigure(col, weight=1, uniform="fcol")
        for r_idx, kana_row in enumerate(FLICK_GRID_ROWS):
            parent.grid_rowconfigure(r_idx, weight=1, uniform="frow")

            lk = left_keys[r_idx]
            lbtn = BouncyKeyCanvas(
                parent,
                label=lk,
                bg_outer=self.c["bg"],
                fill_normal=self.c["key_fn_bg"],
                fill_active=self.c["key_active"],
                border_color=self.c["key_border"],
                shadow_color=self.c["key_shadow"],
                text_color=self.c["text"],
                font=(UI_FONT, 10, "bold"),
                bounce_enabled=self.bounce_enabled,
                on_press=lambda _e, k=lk: self._on_flick_side_key(k),
            )
            lbtn.grid(row=r_idx, column=0, sticky="nsew", padx=2, pady=1)

            for c_idx, key_id in enumerate(kana_row):
                if key_id == "゛゜小":
                    kbtn: BouncyKeyCanvas = BouncyKeyCanvas(
                        parent,
                        label="゛゜小",
                        bg_outer=self.c["bg"],
                        fill_normal=self.c["key_fn_bg"],
                        fill_active=self.c["key_active"],
                        border_color=self.c["key_border"],
                        shadow_color=self.c["key_shadow"],
                        text_color=self.c["text"],
                        font=(UI_FONT, 11, "bold"),
                        bounce_enabled=self.bounce_enabled,
                        on_press=lambda _e: self._tap_and_call("action", lambda: self.on_touch_key("kana_dakuten", None)),
                    )
                else:
                    kbtn = FlickKeyCanvas(
                        parent,
                        key_id=key_id,
                        on_flick_commit=self._on_flick_commit,
                        bg_outer=self.c["bg"],
                        fill_normal=self.c["key_bg"],
                        fill_active=self.c["accent"],
                        border_color=self.c["key_border"],
                        shadow_color=self.c["key_shadow"],
                        text_color=self.c["text"],
                        font=(UI_FONT, 13, "bold"),
                        bounce_enabled=self.bounce_enabled,
                        on_press=lambda _e: self.sound.play("tap"),
                    )
                kbtn.grid(row=r_idx, column=c_idx + 1, sticky="nsew", padx=2, pady=1)

            rk = right_keys[r_idx]
            r_label = {"BS": "⌫", "SPACE": "空白", "ENTER": "Enter"}.get(rk, rk)
            r_fill = self.c["jp_chip"] if rk == "変換" else self.c["key_fn_bg"]
            rbtn = BouncyKeyCanvas(
                parent,
                label=r_label,
                bg_outer=self.c["bg"],
                fill_normal=r_fill,
                fill_active=self.c["key_active"],
                border_color=self.c["key_border"],
                shadow_color=self.c["key_shadow"],
                text_color=self.c["text"],
                font=(UI_FONT, 10, "bold"),
                bounce_enabled=self.bounce_enabled,
                on_press=lambda _e, k=rk: self._on_flick_side_key(k),
            )
            rbtn.grid(row=r_idx, column=4, sticky="nsew", padx=2, pady=1)

    def _build_pill_ui(self) -> None:
        sw = self.root.winfo_screenwidth()
        sh = self.root.winfo_screenheight()
        pw, ph = 112, 34
        self.root.geometry(f"{pw}x{ph}+{sw - pw - 18}+{sh - ph - 60}")

        pill = tk.Frame(
            self.root,
            bg=self.c["bg"],
            highlightthickness=1,
            highlightbackground=self.c["accent"],
            padx=6,
            pady=3,
        )
        pill.pack(fill="both", expand=True)

        mode_txt = "VI/EN"
        if self._last_snapshot is not None:
            mode_txt = {
                InputMode.AUTO_VI_EN: "VI/EN",
                InputMode.JP_FLOW: "日本語",
                InputMode.EN_ONLY: "EN",
            }.get(self._last_snapshot.mode, "VI/EN")

        self._pill_label = tk.Label(
            pill,
            text=f"TriKey · {mode_txt}",
            font=(UI_FONT, 9, "bold"),
            bg=self.c["bg"],
            fg=self.c["text"],
            cursor="hand2",
        )
        self._pill_label.pack(fill="both", expand=True)
        self._pill_label.bind("<Button-1>", lambda _e: self._tap_and_call("action", self.toggle_minimize))

    def _mini_btn(self, parent: tk.Widget, text: str, cmd: Callable[[], None]) -> tk.Label:
        lbl = tk.Label(
            parent,
            text=text,
            font=(UI_FONT, 9),
            bg=self.c["surface"],
            fg=self.c["muted"],
            padx=7,
            pady=2,
            cursor="hand2",
        )
        lbl.bind("<Button-1>", lambda _e: self._tap_and_call("action", cmd))
        return lbl

    def _tap_and_call(self, sound_kind: str, fn: Callable[[], None]) -> None:
        self.sound.play(sound_kind)
        fn()

    def _on_mode_badge_tap(self, _event: tk.Event) -> None:
        self.sound.play("action")
        self.on_toggle_mode()

    def _on_key_press(self, key: str) -> None:
        if key in ("ENTER", "SPACE"):
            self.sound.play("space")
        elif key in ("SHIFT", "BS", "123", "ABC", "SYM2", "JP_TAB"):
            self.sound.play("action")
        else:
            self.sound.play("tap")

        if key == "SHIFT":
            self.shift_active = not self.shift_active
            self.root.after(80, self._build_ui)
            return
        if key in ("123", "ABC"):
            self.symbol_layer = not self.symbol_layer
            self.shift_active = False
            self.root.after(80, self._build_ui)
            return
        if key == "SYM2":
            return
        if key == "BS":
            self.on_touch_key("backspace", None)
        elif key == "JP_TAB":
            self.on_touch_key("tab", "\t")
        elif key == "ENTER":
            self.on_touch_key("enter", "\n")
        else:
            ch = key.upper() if self.shift_active else key
            self.on_touch_key("char", ch)
            if self.shift_active:
                self.shift_active = False
                self.root.after(80, self._build_ui)

    def _on_flick_commit(self, ch: str) -> None:
        self.on_touch_key("kana", ch)

    def _on_flick_side_key(self, key: str) -> None:
        if key in ("SPACE", "ENTER"):
            self.sound.play("space")
        else:
            self.sound.play("action")
        if key == "ABC":
            self.flick_layer = False
            self.symbol_layer = False
            self.root.after(80, self._build_ui)
        elif key == "123":
            self.flick_layer = False
            self.symbol_layer = True
            self.root.after(80, self._build_ui)
        elif key == "VI/EN":
            self.flick_layer = False
            self.on_touch_key("escape", None)
            self.root.after(80, self._build_ui)
        elif key == "Tab":
            self.on_touch_key("tab", "\t")
        elif key == "BS":
            self.on_touch_key("backspace", None)
        elif key == "変換":
            self.on_touch_key("tab", "\t")
        elif key == "SPACE":
            self.on_touch_key("space", " ")
        elif key == "ENTER":
            self.on_touch_key("enter", "\n")

    def _on_space_down(self, event: tk.Event) -> None:
        self._space_swipe_start_x = event.x_root
        self.sound.play("space")

    def _on_space_up(self, event: tk.Event) -> None:
        if self._space_swipe_start_x is not None:
            delta = event.x_root - self._space_swipe_start_x
            self._space_swipe_start_x = None
            if abs(delta) >= 48:
                self.on_toggle_mode()
                return
        self.on_touch_key("space", " ")

    def update_snapshot(self, snap: EngineSnapshot) -> None:
        self._last_snapshot = snap
        mode_txt = {
            InputMode.AUTO_VI_EN: "VI/EN",
            InputMode.JP_FLOW: "日本語",
            InputMode.EN_ONLY: "EN",
        }.get(snap.mode, "VI/EN")

        if self.is_minimized:
            if self._pill_label is not None:
                self._pill_label.configure(text=f"TriKey · {mode_txt}")
            return

        self.mode_badge.configure(text=mode_txt)

        for w in self.cand_frame.winfo_children():
            w.destroy()

        if snap.mode == InputMode.JP_FLOW:
            back_chip = tk.Label(
                self.cand_frame,
                text="← VI/EN",
                font=(UI_FONT, 9, "bold"),
                bg=self.c["key_fn_bg"],
                fg=self.c["text"],
                padx=8,
                pady=2,
                cursor="hand2",
            )
            back_chip.pack(side="left", padx=(0, 5))
            back_chip.bind("<Button-1>", lambda _e: self._tap_and_call("action", lambda: self.on_touch_key("escape", None)))

        if snap.jp_candidates:
            for idx, cand in enumerate(snap.jp_candidates[:5]):
                is_sel = idx == snap.selected_candidate_idx
                chip = tk.Label(
                    self.cand_frame,
                    text=f"{idx + 1}. {cand}",
                    font=(UI_FONT, 10, "bold" if is_sel else "normal"),
                    bg=self.c["accent"] if is_sel else self.c["key_bg"],
                    fg=self.c["accent_text"] if is_sel else self.c["text"],
                    padx=8,
                    pady=2,
                    cursor="hand2",
                )
                chip.pack(side="left", padx=3)
                chip.bind("<Button-1>", lambda _e, i=idx: self._tap_and_call("action", lambda: self.on_select_candidate(i)))
        elif snap.can_convert_to_jp and snap.jp_preview:
            jp_btn = tk.Label(
                self.cand_frame,
                text=f"Tab → {snap.jp_preview}",
                font=(UI_FONT, 10, "bold"),
                bg=self.c["jp_chip"],
                fg=self.c["text"],
                padx=10,
                pady=2,
                cursor="hand2",
            )
            jp_btn.pack(side="left", padx=4)
            jp_btn.bind("<Button-1>", lambda _e: self._tap_and_call("action", lambda: self.on_touch_key("tab", "\t")))

    def toggle_flick_layout(self) -> None:
        self.flick_layer = not self.flick_layer
        self.symbol_layer = False
        self._build_ui()

    def toggle_sound(self) -> None:
        self.sound.enabled = not self.sound.enabled
        if hasattr(self, "btn_sound"):
            self.btn_sound.configure(text="SFX On" if self.sound.enabled else "Mute")

    def toggle_theme(self) -> None:
        self.theme_name = "light" if self.theme_name == "dark" else "dark"
        self._build_ui()

    def toggle_minimize(self) -> None:
        self.is_minimized = not self.is_minimized
        if not self.is_minimized:
            self._setup_window()
        self._build_ui()

    def _start_drag(self, event: tk.Event) -> None:
        self._drag_x = event.x
        self._drag_y = event.y

    def _do_drag(self, event: tk.Event) -> None:
        x = self.root.winfo_x() + (event.x - self._drag_x)
        y = self.root.winfo_y() + (event.y - self._drag_y)
        self.root.geometry(f"+{x}+{y}")
