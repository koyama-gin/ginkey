"""Standalone, process-isolated Japanese Random Vocabulary Mini-App.

Runs in its own OS process completely isolated from TriKey IME so crashes or future
custom UI themes/plugins NEVER affect typing latency.
- Positioned cleanly at the bottom-right corner (WS_EX_NOACTIVATE, never steals focus).
- Click card: next random Japanese word.
- Right-click card: cycle theme (Dark / Light / Sakura) or hide.
- Auto-rotates every 25 seconds.
"""
from __future__ import annotations

import json
import sys
import tkinter as tk
from pathlib import Path
from typing import Dict

from ..platform.win32_backend import IS_WINDOWS, make_window_no_activate
from .jp_vocab_data import VocabDeck

UI_FONT = "Yu Gothic UI" if IS_WINDOWS else "Segoe UI"

MINI_THEMES: Dict[str, Dict[str, str]] = {
    "dark": {
        "bg": "#1F1F26",
        "border": "#3B82F6",
        "word": "#F8FAFC",
        "reading": "#93C5FD",
        "meaning": "#D4D4D8",
        "tag_bg": "#272733",
        "tag_fg": "#A1A1AA",
    },
    "light": {
        "bg": "#FFFFFF",
        "border": "#2563EB",
        "word": "#0F172A",
        "reading": "#2563EB",
        "meaning": "#334155",
        "tag_bg": "#EFF6FF",
        "tag_fg": "#1D4ED8",
    },
    "sakura": {
        "bg": "#FFF5F7",
        "border": "#EC4899",
        "word": "#4A154B",
        "reading": "#DB2777",
        "meaning": "#6B21A8",
        "tag_bg": "#FCE7F3",
        "tag_fg": "#BE185D",
    },
}


class JpVocabMiniApp:
    def __init__(self, data_dir: Path, rotate_ms: int = 25000) -> None:
        self.data_dir = data_dir
        self.rotate_ms = rotate_ms
        self.deck = VocabDeck(custom_path=data_dir / "custom_vocab.json")
        self.theme_order = ["dark", "light", "sakura"]
        self.theme_idx = 0
        self._load_theme_pref()

        self.root = tk.Tk()
        self.root.title("TriKey MiniApp · JP Vocab")
        self.root.overrideredirect(True)
        self.root.attributes("-topmost", True)

        sw = self.root.winfo_screenwidth()
        sh = self.root.winfo_screenheight()
        w, h = 236, 76
        self.root.geometry(f"{w}x{h}+{sw - w - 18}+{sh - h - 58}")

        self._drag_x = 0
        self._drag_y = 0
        self._current_card = self.deck.next_random()

        self._build_ui()
        self._apply_no_activate()
        self.root.after(60, self._apply_no_activate)
        self.root.after(self.rotate_ms, self._auto_rotate)

    def _load_theme_pref(self) -> None:
        p = self.data_dir / "miniapp_theme.json"
        if p.exists():
            try:
                name = json.loads(p.read_text(encoding="utf-8")).get("theme", "dark")
                if name in self.theme_order:
                    self.theme_idx = self.theme_order.index(name)
            except Exception:
                pass

    def _save_theme_pref(self) -> None:
        try:
            self.data_dir.mkdir(parents=True, exist_ok=True)
            (self.data_dir / "miniapp_theme.json").write_text(
                json.dumps({"theme": self.theme_order[self.theme_idx]}, indent=2),
                encoding="utf-8",
            )
        except Exception:
            pass

    @property
    def c(self) -> Dict[str, str]:
        return MINI_THEMES[self.theme_order[self.theme_idx]]

    def _apply_no_activate(self) -> None:
        if IS_WINDOWS:
            try:
                self.root.update_idletasks()
                make_window_no_activate(self.root.winfo_id())
            except Exception:
                pass

    def _build_ui(self) -> None:
        for child in self.root.winfo_children():
            child.destroy()

        frame = tk.Frame(
            self.root,
            bg=self.c["bg"],
            highlightthickness=1,
            highlightbackground=self.c["border"],
            padx=10,
            pady=6,
            cursor="hand2",
        )
        frame.pack(fill="both", expand=True)

        top = tk.Frame(frame, bg=self.c["bg"])
        top.pack(fill="x")

        self.lbl_word = tk.Label(
            top,
            text=self._current_card.word,
            font=(UI_FONT, 13, "bold"),
            bg=self.c["bg"],
            fg=self.c["word"],
            anchor="w",
        )
        self.lbl_word.pack(side="left")

        self.lbl_tag = tk.Label(
            top,
            text=self._current_card.tag,
            font=(UI_FONT, 8, "bold"),
            bg=self.c["tag_bg"],
            fg=self.c["tag_fg"],
            padx=6,
            pady=1,
        )
        self.lbl_tag.pack(side="right")

        self.lbl_reading = tk.Label(
            frame,
            text=self._current_card.reading,
            font=(UI_FONT, 9),
            bg=self.c["bg"],
            fg=self.c["reading"],
            anchor="w",
        )
        self.lbl_reading.pack(fill="x")

        self.lbl_meaning = tk.Label(
            frame,
            text=self._current_card.meaning,
            font=(UI_FONT, 9),
            bg=self.c["bg"],
            fg=self.c["meaning"],
            anchor="w",
        )
        self.lbl_meaning.pack(fill="x")

        for widget in (frame, top, self.lbl_word, self.lbl_tag, self.lbl_reading, self.lbl_meaning):
            widget.bind("<Button-1>", self._on_click)
            widget.bind("<Button-3>", self._on_right_click)
            widget.bind("<ButtonPress-2>", self._start_drag)
            widget.bind("<B2-Motion>", self._do_drag)

    def _on_click(self, _event: tk.Event) -> None:
        self._current_card = self.deck.next_random()
        self._refresh_card()

    def _on_right_click(self, _event: tk.Event) -> None:
        self.theme_idx = (self.theme_idx + 1) % len(self.theme_order)
        self._save_theme_pref()
        self._build_ui()

    def _refresh_card(self) -> None:
        self.lbl_word.configure(text=self._current_card.word)
        self.lbl_reading.configure(text=self._current_card.reading)
        self.lbl_meaning.configure(text=self._current_card.meaning)
        self.lbl_tag.configure(text=self._current_card.tag)

    def _auto_rotate(self) -> None:
        self._current_card = self.deck.next_random()
        self._refresh_card()
        self.root.after(self.rotate_ms, self._auto_rotate)

    def _start_drag(self, event: tk.Event) -> None:
        self._drag_x = event.x
        self._drag_y = event.y

    def _do_drag(self, event: tk.Event) -> None:
        x = self.root.winfo_x() + (event.x - self._drag_x)
        y = self.root.winfo_y() + (event.y - self._drag_y)
        self.root.geometry(f"+{x}+{y}")

    def run(self) -> None:
        self.root.mainloop()


def main() -> None:
    data_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else (Path.home() / ".trikey_win11")
    app = JpVocabMiniApp(data_dir=data_dir)
    app.run()


if __name__ == "__main__":
    main()
