"""Zero-dependency synthesized tactile click sound engine for Windows 11 touch keys.

Generates crisp, subtle, low-latency WAV files (tap, space, action) once at startup
and plays them asynchronously via winsound.PlaySound (SND_ASYNC | SND_NODEFAULT).
"""
from __future__ import annotations

import io
import math
import struct
import sys
import tempfile
import wave
from pathlib import Path
from typing import Dict

IS_WINDOWS = sys.platform == "win32"
if IS_WINDOWS:
    import winsound  # type: ignore


def synthesize_click_wav(
    freq_start: float,
    freq_end: float,
    duration_ms: float = 18.0,
    volume: float = 0.32,
    sample_rate: int = 22050,
) -> bytes:
    """Synthesize a short, soft, natural tactile click sound as PCM WAV bytes."""
    n_samples = max(1, int(sample_rate * (duration_ms / 1000.0)))
    frames = bytearray()

    for i in range(n_samples):
        t = i / sample_rate
        progress = i / n_samples

        # Fast attack (1.5ms) + exponential decay for organic mechanical/glass tap feel
        attack = min(1.0, i / max(1.0, sample_rate * 0.0015))
        decay = math.exp(-7.5 * progress)
        env = attack * decay

        # Smooth pitch drop from freq_start -> freq_end
        freq = freq_start + (freq_end - freq_start) * (progress ** 0.7)
        tone = math.sin(2.0 * math.pi * freq * t)
        harmonic = 0.30 * math.sin(2.0 * math.pi * (freq * 2.15) * t) * math.exp(-12.0 * progress)

        sample = (tone + harmonic) * env * volume
        sample = max(-1.0, min(1.0, sample))
        frames.extend(struct.pack("<h", int(sample * 32767)))

    buf = io.BytesIO()
    with wave.open(buf, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sample_rate)
        wf.writeframes(bytes(frames))
    return buf.getvalue()


class TouchSoundFeedback:
    """Manages synthesized tactile sounds and async playback on Windows 11."""

    PROFILES = {
        "tap": (1080.0, 560.0, 17.0, 0.28),     # Crisp soft tap for letters
        "space": (520.0, 260.0, 24.0, 0.36),    # Deeper warm thock for Space / Enter
        "action": (820.0, 440.0, 16.0, 0.26),   # Subtle tick for Backspace / Shift / JP
    }

    def __init__(self, enabled: bool = True) -> None:
        self.enabled = enabled
        self._cache_dir = Path(tempfile.gettempdir()) / "trikey_win11_sfx"
        self._wav_paths: Dict[str, Path] = {}
        self._prepare_sounds()

    def _prepare_sounds(self) -> None:
        try:
            self._cache_dir.mkdir(parents=True, exist_ok=True)
            for name, (f0, f1, dur, vol) in self.PROFILES.items():
                p = self._cache_dir / f"trikey_{name}.wav"
                if not p.exists():
                    p.write_bytes(synthesize_click_wav(f0, f1, dur, vol))
                self._wav_paths[name] = p
        except Exception:
            self._wav_paths.clear()

    def play(self, kind: str = "tap") -> None:
        if not self.enabled or not IS_WINDOWS:
            return
        path = self._wav_paths.get(kind) or self._wav_paths.get("tap")
        if not path or not path.exists():
            return
        try:
            flags = winsound.SND_FILENAME | winsound.SND_ASYNC | winsound.SND_NODEFAULT
            winsound.PlaySound(str(path), flags)
        except Exception:
            pass
