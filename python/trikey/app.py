"""Main application controller binding Win32 Hook, Tray Icon, Isolated MiniAppHost, and Touch UI."""
from __future__ import annotations

import threading
import tkinter as tk
from pathlib import Path
from typing import Optional

from .core.config import TriKeyConfig
from .core.engine import InputMode, OutputAction, TriKeyEngine
from .core.japanese import JapaneseConverter
from .miniapps.host import MiniAppHost
from .platform.tray_icon import Win32TrayIcon
from .platform.win32_backend import (
    IS_WINDOWS,
    Win32KeyboardHook,
    Win32TextInjector,
    get_foreground_app_name,
)
from .ui.touch_keyboard import MinimalTouchKeyboard


class TriKeyApp:
    """Coordinates global keyboard hook, system tray icon, isolated mini-apps, and touch UI."""

    def __init__(self, data_dir: Optional[Path] = None) -> None:
        self.data_dir = data_dir or (Path.home() / ".trikey_win11")
        self.config_path = self.data_dir / "config.json"
        self.user_dict_path = self.data_dir / "user_dict.json"

        self.config = TriKeyConfig.load(self.config_path)
        self.jp_converter = JapaneseConverter(user_dict_path=self.user_dict_path)
        self.engine = TriKeyEngine(config=self.config, jp_converter=self.jp_converter)
        self.injector = Win32TextInjector(injection_mode=self.config.injection_mode)
        self.miniapps = MiniAppHost(data_dir=self.data_dir)
        self._lock = threading.Lock()

        self.root = tk.Tk()
        self.ui = MinimalTouchKeyboard(
            root=self.root,
            on_touch_key=self._handle_touch_key,
            on_select_candidate=self._handle_select_candidate,
            on_toggle_mode=self._handle_toggle_mode,
            on_quit=self.quit,
            theme=self.config.touch_theme,
            opacity=self.config.touch_opacity,
            sound_enabled=self.config.touch_sound_enabled,
            bounce_enabled=self.config.touch_bounce_enabled,
            start_minimized=self.config.touch_start_minimized,
        )
        self.hook = Win32KeyboardHook(on_key_event=self._handle_hook_event)
        self.tray = Win32TrayIcon(
            on_toggle_touch=lambda: self.root.after(0, self.ui.toggle_minimize),
            on_set_mode=self._handle_set_mode,
            on_toggle_miniapp=self._handle_toggle_miniapp,
            on_quit=lambda: self.root.after(0, self.quit),
            get_mode_label=self._mode_label,
            is_miniapp_running=lambda: self.miniapps.is_running(self.config.active_miniapp),
        )

    def _mode_label(self) -> str:
        return {
            InputMode.AUTO_VI_EN: "VI/EN",
            InputMode.JP_FLOW: "日本語",
            InputMode.EN_ONLY: "EN",
        }.get(self.engine.mode, "VI/EN")

    def _sync_foreground_app(self) -> None:
        app = get_foreground_app_name()
        if app and app not in ("python.exe", "pythonw.exe", "trikey.exe"):
            self.engine.set_active_app(app)
            self.injector.active_app = app

    def _schedule_ui_refresh(self) -> None:
        snap = self.engine.snapshot()
        self.tray.update_status(self._mode_label())
        try:
            self.root.after(0, lambda: self.ui.update_snapshot(snap))
        except Exception:
            pass

    def _dispatch_key(self, event_type: str, char: Optional[str], from_touch: bool = False) -> OutputAction:
        self._sync_foreground_app()
        if event_type == "char" and char is not None:
            return self.engine.handle_char(char)
        if event_type == "kana" and char is not None:
            return self.engine.handle_kana_char(char)
        if event_type == "kana_dakuten":
            return self.engine.handle_kana_dakuten()
        if event_type == "space":
            return self.engine.handle_space(from_touch=from_touch)
        if event_type == "tab":
            return self.engine.handle_tab()
        if event_type == "enter":
            return self.engine.handle_enter()
        if event_type == "backspace":
            return self.engine.handle_backspace()
        if event_type == "escape":
            return self.engine.handle_escape()
        if event_type == "reset":
            self.engine._reset_word_state()
            self.engine.pending_double_space = False
            return OutputAction(consume_key=False)
        return OutputAction(consume_key=False)

    def _handle_hook_event(self, event_type: str, char: Optional[str], _ctrl: bool, _alt: bool) -> bool:
        if event_type == "hotkey_touch":
            self.root.after(0, self.ui.toggle_minimize)
            return True
        if event_type == "hotkey_mode":
            self._handle_toggle_mode()
            return True
        if event_type == "hotkey_jp_toggle":
            with self._lock:
                self.engine.toggle_vi_jp()
                self._schedule_ui_refresh()
            return True

        with self._lock:
            action = self._dispatch_key(event_type, char, from_touch=False)
            if action.consume_key:
                self.injector.send_action(action, active_app=self.engine.active_app)
            self._schedule_ui_refresh()
            return action.consume_key

    def _handle_touch_key(self, event_type: str, char: Optional[str]) -> None:
        with self._lock:
            action = self._dispatch_key(event_type, char, from_touch=True)
            if action.consume_key:
                self.injector.send_action(action, active_app=self.engine.active_app)
            elif event_type == "enter":
                self.injector.send_vk(0x0D)
            elif event_type == "backspace":
                self.injector.send_vk(0x08)
            elif event_type == "tab":
                self.injector.send_vk(0x09)
            self._schedule_ui_refresh()

    def _handle_select_candidate(self, index: int) -> None:
        with self._lock:
            action = self.engine.select_candidate(index)
            self.injector.send_action(action, active_app=self.engine.active_app)
            self._schedule_ui_refresh()

    def _handle_set_mode(self, mode_val: str) -> None:
        with self._lock:
            try:
                self.engine.set_mode(InputMode(mode_val))
            except ValueError:
                pass
            self._schedule_ui_refresh()

    def _handle_toggle_mode(self) -> None:
        with self._lock:
            self.engine.toggle_mode()
            self._schedule_ui_refresh()

    def _handle_toggle_miniapp(self) -> None:
        running = self.miniapps.toggle(self.config.active_miniapp)
        self.config.miniapp_enabled = running

    def run(self) -> None:
        if IS_WINDOWS:
            self.hook.start()
            self.tray.start()
            if self.config.miniapp_enabled:
                self.miniapps.start(self.config.active_miniapp)
        self._schedule_ui_refresh()
        self.root.mainloop()

    def quit(self) -> None:
        self.hook.stop()
        self.tray.stop()
        self.miniapps.stop_all()
        self.injector.stop()
        self.config.touch_theme = self.ui.theme_name
        self.config.touch_sound_enabled = self.ui.sound_enabled
        self.config.save(self.config_path)
        try:
            self.root.quit()
            self.root.destroy()
        except Exception:
            pass
