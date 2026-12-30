"""Process-isolated Mini-App Host & Plugin Registry for TriKey Win11.

Spawns each mini-app in a completely separate OS process so the main IME engine
is 100% isolated from mini-app UI, themes, or future third-party custom mini-apps.
"""
from __future__ import annotations

import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Optional


@dataclass(frozen=True)
class MiniAppSpec:
    app_id: str
    title: str
    module_path: str


MINIAPP_REGISTRY: Dict[str, MiniAppSpec] = {
    "jp_vocab": MiniAppSpec(
        app_id="jp_vocab",
        title="Từ vựng Tiếng Nhật ngẫu nhiên",
        module_path="trikey.miniapps.jp_vocab_widget",
    ),
}


class MiniAppHost:
    """Manages launching, stopping, and toggling isolated mini-app processes."""

    def __init__(self, data_dir: Path, project_root: Optional[Path] = None) -> None:
        self.data_dir = data_dir
        self.project_root = project_root or Path(__file__).resolve().parents[2]
        self._procs: Dict[str, subprocess.Popen] = {}

    def is_running(self, app_id: str = "jp_vocab") -> bool:
        proc = self._procs.get(app_id)
        if proc is None:
            return False
        if proc.poll() is not None:
            self._procs.pop(app_id, None)
            return False
        return True

    def start(self, app_id: str = "jp_vocab") -> bool:
        if self.is_running(app_id):
            return True
        spec = MINIAPP_REGISTRY.get(app_id)
        if not spec:
            return False
        try:
            creationflags = 0x08000000 if sys.platform == "win32" else 0  # CREATE_NO_WINDOW
            proc = subprocess.Popen(
                [sys.executable, "-m", spec.module_path, str(self.data_dir)],
                cwd=str(self.project_root),
                creationflags=creationflags,
            )
            self._procs[app_id] = proc
            return True
        except Exception:
            return False

    def stop(self, app_id: str = "jp_vocab") -> None:
        proc = self._procs.pop(app_id, None)
        if proc is not None and proc.poll() is None:
            try:
                proc.terminate()
                proc.wait(timeout=1.5)
            except Exception:
                try:
                    proc.kill()
                except Exception:
                    pass

    def toggle(self, app_id: str = "jp_vocab") -> bool:
        if self.is_running(app_id):
            self.stop(app_id)
            return False
        return self.start(app_id)

    def stop_all(self) -> None:
        for app_id in list(self._procs.keys()):
            self.stop(app_id)
