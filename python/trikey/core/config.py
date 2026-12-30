"""Configuration & per-app language memory for TriKey Win11."""
from __future__ import annotations

import json
from dataclasses import dataclass, field, asdict
from pathlib import Path
from typing import Dict, List


DEFAULT_CODE_APPS = [
    "code.exe",
    "windowsterminal.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "pycharm64.exe",
    "idea64.exe",
    "devenv.exe",
    "sublime_text.exe",
]


@dataclass
class TriKeyConfig:
    """User preferences and per-app language memory."""
    double_space_period: bool = True           # Touch keyboard double-space -> '. ' / '。'
    double_space_on_hardware: bool = False     # Disabled on physical keyboard
    double_space_timeout_ms: int = 550
    disable_double_space_in_code_apps: bool = True
    modern_tone_placement: bool = True
    auto_english_restore: bool = True
    auto_exit_jp_on_newline: bool = True
    auto_return_to_vi_en_on_telex: bool = True   # Auto-exit JP_FLOW when typing VI Telex
    jp_enter_guard_ms: int = 350                 # Prevent accidental send on double-Enter after JP commit
    jp_trigger_key: str = "tab"
    touch_theme: str = "dark"
    touch_opacity: float = 1.0
    touch_start_minimized: bool = True         # Mặc định ẩn bàn phím touch, điều khiển từ Tray icon
    miniapp_enabled: bool = True               # Bật Mini App (tách luồng riêng) ở góc màn hình
    active_miniapp: str = "jp_vocab"
    touch_sound_enabled: bool = True
    touch_bounce_enabled: bool = True
    injection_mode: str = "sendinput"          # "sendinput" (an toàn, không đụng clipboard) hoặc "clipboard"
    auto_disable_in_code_apps: bool = False    # False = support all apps (VS Code, Notepad, Terminal, etc.)
    code_apps: List[str] = field(default_factory=lambda: list(DEFAULT_CODE_APPS))
    per_app_modes: Dict[str, str] = field(default_factory=dict)

    @classmethod
    def load(cls, path: Path) -> "TriKeyConfig":
        if not path.exists():
            return cls()
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
            valid = {k: v for k, v in data.items() if k in cls.__dataclass_fields__}
            return cls(**valid)
        except Exception:
            return cls()

    def save(self, path: Path) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(asdict(self), ensure_ascii=False, indent=2), encoding="utf-8")

    def is_code_app(self, app_name: str) -> bool:
        return app_name.lower() in {a.lower() for a in self.code_apps}
