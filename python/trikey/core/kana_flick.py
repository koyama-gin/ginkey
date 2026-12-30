"""Japanese 12-key (9+3) Kana Flick layout, gesture resolver, and dakuten/small-kana cycler."""
from __future__ import annotations

from typing import Dict, List, Optional, Tuple

# Each key maps (center, left, up, right, down) — standard Japanese mobile Flick order
FLICK_KEY_MAP: Dict[str, Tuple[str, str, str, str, str]] = {
    "あ": ("あ", "い", "う", "え", "お"),
    "か": ("か", "き", "く", "け", "こ"),
    "さ": ("さ", "し", "す", "せ", "そ"),
    "た": ("た", "ち", "つ", "て", "と"),
    "な": ("な", "に", "ぬ", "ね", "の"),
    "は": ("は", "ひ", "ふ", "へ", "ほ"),
    "ま": ("ま", "み", "む", "め", "も"),
    "や": ("や", "「", "ゆ", "」", "よ"),
    "ら": ("ら", "り", "る", "れ", "ろ"),
    "わ": ("わ", "を", "ん", "ー", "〜"),
    "、": ("、", "。", "？", "！", "…"),
}

FLICK_GRID_ROWS: List[List[str]] = [
    ["あ", "か", "さ"],
    ["た", "な", "は"],
    ["ま", "や", "ら"],
    ["゛゜小", "わ", "、"],
]

# Dakuten / Handakuten / Small-kana cycle rings
KANA_MOD_CYCLES: List[Tuple[str, ...]] = [
    ("あ", "ぁ"), ("い", "ぃ"), ("う", "ぅ", "ゔ"), ("え", "ぇ"), ("お", "ぉ"),
    ("か", "が"), ("き", "ぎ"), ("く", "ぐ"), ("け", "げ"), ("こ", "ご"),
    ("さ", "ざ"), ("し", "じ"), ("す", "ず"), ("せ", "ぜ"), ("そ", "ぞ"),
    ("た", "だ"), ("ち", "ぢ"), ("つ", "っ", "づ"), ("て", "で"), ("と", "ど"),
    ("は", "ば", "ぱ"), ("ひ", "び", "ぴ"), ("ふ", "ぶ", "ぷ"), ("へ", "べ", "ぺ"), ("ほ", "ぼ", "ぽ"),
    ("や", "ゃ"), ("ゆ", "ゅ"), ("よ", "ょ"), ("わ", "ゎ"),
]

_MOD_NEXT: Dict[str, str] = {}
for _ring in KANA_MOD_CYCLES:
    for _i, _ch in enumerate(_ring):
        _MOD_NEXT[_ch] = _ring[(_i + 1) % len(_ring)]


def resolve_flick_direction(dx: float, dy: float, threshold: float = 22.0) -> int:
    """Return flick index: 0=center, 1=left, 2=up, 3=right, 4=down."""
    if abs(dx) < threshold and abs(dy) < threshold:
        return 0
    if abs(dx) >= abs(dy):
        return 1 if dx < 0 else 3
    return 2 if dy < 0 else 4


def resolve_flick_char(key_id: str, dx: float, dy: float, threshold: float = 22.0) -> str:
    """Resolve the Kana character for a given flick key and swipe delta (dx, dy)."""
    chars = FLICK_KEY_MAP.get(key_id)
    if not chars:
        return key_id
    idx = resolve_flick_direction(dx, dy, threshold=threshold)
    return chars[idx]


def cycle_kana_modifier(ch: str) -> Optional[str]:
    """Cycle dakuten / handakuten / small kana for the given Hiragana character."""
    return _MOD_NEXT.get(ch)
