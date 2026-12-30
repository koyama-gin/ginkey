"""Unified Proposal-4 Smart Trilingual IME Engine (VI/EN Auto + Safe JP Flow + Double-Space).

Key behaviors:
1. AUTO_VI_EN (default): Seamless Vietnamese Telex + automatic English restore.
2. Safe JP_FLOW (Japanese rhythm without accidental Enter-sends):
   - Press Tab (or tap JP chip on Touch) to convert Romaji -> Japanese & enter JP_FLOW.
   - Commit Japanese safely WITHOUT Enter: press Tab again, 1-5, tap chip, or just
     keep typing the next word/punctuation (auto-commit).
   - Safe Enter Guard: pressing Enter right after a JP commit (< 350ms) is swallowed
     so you never accidentally send half-finished Slack/Teams/Chatwork messages.
3. Effortless return to AUTO_VI_EN:
   - Auto-return when typing Vietnamese Telex patterns impossible in Japanese (e.g. dduowcj, tieengs).
   - Press Esc on empty buffer, tap [← VI/EN] on Touch, swipe Spacebar, or Ctrl+Alt+M.
4. Smart Double-Space: Space x 2 within timeout when cursor is immediately after a
   word character inserts ". " (Latin/VI) or "。" (JP), with Backspace undo.
"""
from __future__ import annotations

import time
import unicodedata
from dataclasses import dataclass, field
from enum import Enum
from typing import Callable, List, Optional

from .config import TriKeyConfig
from .japanese import JapaneseConverter, is_japanese_char, romaji_to_hiragana
from .kana_flick import cycle_kana_modifier
from .vietnamese import ENGLISH_COMMON_WORDS, is_valid_vietnamese_syllable, telex_process


class InputMode(str, Enum):
    AUTO_VI_EN = "AUTO_VI_EN"
    JP_FLOW = "JP_FLOW"
    EN_ONLY = "EN_ONLY"


@dataclass
class OutputAction:
    """Describes the exact text mutation to send to the focused Windows app."""
    backspaces: int = 0
    text: str = ""
    consume_key: bool = True


@dataclass
class EngineSnapshot:
    """Read-only UI state for the Touch Keyboard & floating suggestion bar."""
    mode: InputMode
    raw_buffer: str
    displayed_buffer: str
    jp_candidates: List[str] = field(default_factory=list)
    selected_candidate_idx: int = 0
    active_app: str = ""
    can_convert_to_jp: bool = False
    jp_preview: str = ""


def _looks_like_non_japanese_telex(raw: str, modern_tone: bool) -> Optional[str]:
    """Detect Vietnamese Telex input that is impossible in Japanese Romaji.

    Returns the converted Vietnamese syllable if clearly Vietnamese, else None.
    """
    if len(raw) < 3 or not raw.isalpha():
        return None
    hira = romaji_to_hiragana(raw, finalize=True)
    # Count unconverted ASCII characters left in Hiragana output
    unconverted = sum(1 for ch in hira if "a" <= ch.lower() <= "z")
    # Impossible in Japanese Romaji: 2+ unconverted ASCII letters (e.g. tieengs, dduowcj, truowfng)
    # or explicit Telex horn/breve combos (aw/ow/uw) not followed by a/i/e/o
    low = raw.lower()
    has_impossible_jp = unconverted >= 2 or any(
        pat in low for pat in ("uow", "uw", "ow", "aw")
    )
    if not has_impossible_jp:
        return None

    vi_text, has_diacritic = telex_process(raw, modern_tone=modern_tone, auto_english_restore=False)
    if has_diacritic and is_valid_vietnamese_syllable(vi_text):
        return vi_text
    return None


class TriKeyEngine:
    """Platform-independent state machine for TriKey Win11."""

    def __init__(
        self,
        config: Optional[TriKeyConfig] = None,
        jp_converter: Optional[JapaneseConverter] = None,
        clock: Optional[Callable[[], float]] = None,
    ) -> None:
        self.config = config or TriKeyConfig()
        self.jp = jp_converter or JapaneseConverter()
        self._clock = clock or time.monotonic

        self.mode: InputMode = InputMode.AUTO_VI_EN
        self.active_app: str = ""

        # Active word buffer
        self.raw_buffer: str = ""
        self.bypass_english_for_word: bool = False
        self.displayed_buffer: str = ""

        # Japanese candidate selection state
        self.jp_candidates: List[str] = []
        self.selected_candidate_idx: int = 0
        self.jp_selecting: bool = False
        self._last_jp_commit_time: float = -10.0

        # Cursor & double-space tracking
        self.last_committed_char: str = ""
        self.pending_double_space: bool = False
        self.last_space_time: float = 0.0
        self.last_double_space_script: str = "LATIN"
        self.just_inserted_double_space: Optional[str] = None

    def snapshot(self) -> EngineSnapshot:
        jp_preview = ""
        can_convert = False
        if self.raw_buffer and self.raw_buffer.isalpha():
            cands = self.jp.get_candidates(self.raw_buffer)
            if cands:
                jp_preview = cands[0]
                can_convert = self.mode != InputMode.EN_ONLY
        return EngineSnapshot(
            mode=self.mode,
            raw_buffer=self.raw_buffer,
            displayed_buffer=self.displayed_buffer,
            jp_candidates=list(self.jp_candidates),
            selected_candidate_idx=self.selected_candidate_idx,
            active_app=self.active_app,
            can_convert_to_jp=can_convert,
            jp_preview=jp_preview,
        )

    def set_active_app(self, app_name: str) -> None:
        app_low = app_name.lower()
        if app_low == self.active_app:
            return
        self.active_app = app_low
        self._reset_word_state()
        self.pending_double_space = False
        self.just_inserted_double_space = None

        if app_low in self.config.per_app_modes:
            try:
                self.mode = InputMode(self.config.per_app_modes[app_low])
                return
            except ValueError:
                pass

        if self.config.auto_disable_in_code_apps and self.config.is_code_app(app_low):
            self.mode = InputMode.EN_ONLY
        else:
            self.mode = InputMode.AUTO_VI_EN

    def set_mode(self, mode: InputMode, remember_for_app: bool = False) -> None:
        self.mode = mode
        self._reset_word_state()
        if remember_for_app and self.active_app:
            self.config.per_app_modes[self.active_app] = mode.value


    def toggle_vi_jp(self) -> InputMode:
        nxt = InputMode.AUTO_VI_EN if self.mode == InputMode.JP_FLOW else InputMode.JP_FLOW
        self.set_mode(nxt)
        return nxt

    def toggle_mode(self) -> InputMode:
        order = [InputMode.AUTO_VI_EN, InputMode.JP_FLOW, InputMode.EN_ONLY]
        nxt = order[(order.index(self.mode) + 1) % len(order)]
        self.set_mode(nxt)
        return nxt

    def _reset_word_state(self) -> None:
        self.raw_buffer = ""
        self.displayed_buffer = ""
        self.bypass_english_for_word = False
        self.jp_candidates = []
        self.selected_candidate_idx = 0
        self.jp_selecting = False

    def _mark_jp_committed(self) -> None:
        self._last_jp_commit_time = self._clock()

    def _can_double_space(self, from_touch: bool = False) -> bool:
        if not self.config.double_space_period:
            return False
        if not from_touch and not self.config.double_space_on_hardware:
            return False
        if self.config.disable_double_space_in_code_apps and self.config.is_code_app(self.active_app):
            return False
        return True

    def _diff_replace(self, old_text: str, new_text: str) -> OutputAction:
        common = 0
        limit = min(len(old_text), len(new_text))
        while common < limit and old_text[common] == new_text[common]:
            common += 1
        backspaces = len(old_text) - common
        text_to_insert = new_text[common:]
        return OutputAction(backspaces=backspaces, text=unicodedata.normalize("NFC", text_to_insert), consume_key=True)

    def handle_char(self, ch: str) -> OutputAction:
        """Handle a printable character keystroke."""
        self.just_inserted_double_space = None

        # Digit 1-6 while selecting Japanese candidates commits that candidate safely
        if self.jp_selecting and ch.isdigit() and 1 <= int(ch) <= len(self.jp_candidates):
            return self.select_candidate(int(ch) - 1)

        # Punctuation / word boundary characters commit the current buffer
        if not ch.isalnum() and ch not in ("'", "-"):
            return self._commit_and_append_punct(ch)

        self.pending_double_space = False

        if self.mode == InputMode.EN_ONLY:
            self.raw_buffer += ch
            self.displayed_buffer += ch
            self.last_committed_char = ch
            return OutputAction(backspaces=0, text=ch, consume_key=True)

        if self.mode == InputMode.JP_FLOW:
            # Auto-commit selected candidate seamlessly when user starts typing the next word!
            if self.jp_selecting:
                self._finalize_jp_selection()
            self.raw_buffer += ch

            # Smart auto-return to VI/EN if user types unmistakable Vietnamese Telex!
            if self.config.auto_return_to_vi_en_on_telex:
                vi_match = _looks_like_non_japanese_telex(
                    self.raw_buffer, modern_tone=self.config.modern_tone_placement
                )
                if vi_match is not None:
                    self.mode = InputMode.AUTO_VI_EN
                    action = self._diff_replace(self.displayed_buffer, vi_match)
                    self.displayed_buffer = vi_match
                    self.jp_candidates = []
                    self.selected_candidate_idx = 0
                    self.jp_selecting = False
                    self.last_committed_char = vi_match[-1]
                    return action

            new_display = romaji_to_hiragana(self.raw_buffer, finalize=False)
            action = self._diff_replace(self.displayed_buffer, new_display)
            self.displayed_buffer = new_display
            self.jp_candidates = (self.jp.get_candidates_from_hiragana(self.raw_buffer) if self.raw_buffer and is_japanese_char(self.raw_buffer[0]) else self.jp.get_candidates(self.raw_buffer))
            self.selected_candidate_idx = 0
            if new_display:
                self.last_committed_char = new_display[-1]
            return action

        # Default: AUTO_VI_EN
        self.raw_buffer += ch
        new_display, _ = telex_process(
            self.raw_buffer,
            modern_tone=self.config.modern_tone_placement,
            auto_english_restore=(self.config.auto_english_restore and not self.bypass_english_for_word),
        )
        action = self._diff_replace(self.displayed_buffer, new_display)
        self.displayed_buffer = new_display
        if new_display:
            self.last_committed_char = new_display[-1]
        return action

    def _commit_and_append_punct(self, ch: str) -> OutputAction:
        if self.mode == InputMode.JP_FLOW:
            if self.raw_buffer and not self.jp_selecting:
                final_hira = romaji_to_hiragana(self.raw_buffer, finalize=True)
                action = self._diff_replace(self.displayed_buffer, final_hira)
                mapped = {".": "。", ",": "、"}.get(ch, ch)
                action.text += mapped
                self._reset_word_state()
                self._mark_jp_committed()
                self.last_committed_char = mapped
                self.pending_double_space = False
                return action
            mapped = {".": "。", ",": "、"}.get(ch, ch)
            self._reset_word_state()
            self._mark_jp_committed()
            self.last_committed_char = mapped
            self.pending_double_space = False
            return OutputAction(backspaces=0, text=mapped, consume_key=True)

        self._reset_word_state()
        self.last_committed_char = ch
        self.pending_double_space = False
        return OutputAction(backspaces=0, text=ch, consume_key=True)


    def handle_kana_char(self, kana: str) -> OutputAction:
        """Direct Hiragana/punctuation input from the 12-key Japanese Flick touch layout."""
        self.just_inserted_double_space = None
        self.pending_double_space = False

        # Direct punctuation from Flick key (、。？！…)
        if kana in ("、", "。", "？", "！", "…", "「", "」"):
            self._finalize_jp_selection()
            self.mode = InputMode.JP_FLOW
            self.last_committed_char = kana
            return OutputAction(backspaces=0, text=kana, consume_key=True)

        self.mode = InputMode.JP_FLOW
        if self.jp_selecting:
            self._finalize_jp_selection()

        self.raw_buffer += kana
        self.displayed_buffer += kana
        self.jp_candidates = self.jp.get_candidates_from_hiragana(self.displayed_buffer)
        self.selected_candidate_idx = 0
        self.last_committed_char = kana
        return OutputAction(backspaces=0, text=kana, consume_key=True)

    def handle_kana_dakuten(self) -> OutputAction:
        """Cycle dakuten / handakuten / small-kana on the last Hiragana character."""
        self.just_inserted_double_space = None
        self.pending_double_space = False
        if not self.displayed_buffer:
            return OutputAction(backspaces=0, text="", consume_key=True)
        last = self.displayed_buffer[-1]
        cycled = cycle_kana_modifier(last)
        if not cycled:
            return OutputAction(backspaces=0, text="", consume_key=True)
        new_disp = self.displayed_buffer[:-1] + cycled
        if self.raw_buffer and self.raw_buffer[-1] == last:
            self.raw_buffer = self.raw_buffer[:-1] + cycled
        action = self._diff_replace(self.displayed_buffer, new_disp)
        self.displayed_buffer = new_disp
        self.jp_candidates = self.jp.get_candidates_from_hiragana(new_disp)
        self.selected_candidate_idx = 0
        self.last_committed_char = cycled
        return action

    def handle_tab(self) -> OutputAction:
        """Tab converts & cycles Japanese candidates (Space always inserts a space)."""
        self.just_inserted_double_space = None
        self.pending_double_space = False

        if not self.raw_buffer:
            return OutputAction(backspaces=0, text="", consume_key=False)

        is_kana_buf = is_japanese_char(self.raw_buffer[0])
        candidates = (
            self.jp.get_candidates_from_hiragana(self.raw_buffer)
            if is_kana_buf
            else self.jp.get_candidates(self.raw_buffer)
        )
        if not candidates:
            return OutputAction(backspaces=0, text="", consume_key=False)

        self.mode = InputMode.JP_FLOW
        self.jp_candidates = candidates
        if not self.jp_selecting:
            self.jp_selecting = True
            self.selected_candidate_idx = 0
        else:
            self.selected_candidate_idx = (self.selected_candidate_idx + 1) % len(self.jp_candidates)

        target = self.jp_candidates[self.selected_candidate_idx]
        action = self._diff_replace(self.displayed_buffer, target)
        self.displayed_buffer = target
        if target:
            self.last_committed_char = target[-1]
        return action

    def select_candidate(self, index: int) -> OutputAction:
        """Select and safely commit a specific Japanese candidate (by 1-5 or touch tap)."""
        if not self.jp_candidates or index < 0 or index >= len(self.jp_candidates):
            return OutputAction(backspaces=0, text="", consume_key=True)
        target = self.jp_candidates[index]
        action = self._diff_replace(self.displayed_buffer, target)
        self.displayed_buffer = target
        self.last_committed_char = target[-1] if target else ""
        self._reset_word_state()
        self._mark_jp_committed()
        self.mode = InputMode.JP_FLOW
        return action

    def _finalize_jp_selection(self) -> None:
        if self.displayed_buffer:
            self.last_committed_char = self.displayed_buffer[-1]
        self._reset_word_state()
        self._mark_jp_committed()

    def handle_space(self, from_touch: bool = False) -> OutputAction:
        """Handle Space: candidate cycling in JP_FLOW, commit in VI/EN, or Smart Double-Space."""
        now = self._clock()
        self.just_inserted_double_space = None

        # Case 1: In JP_FLOW with active buffer -> Space ALWAYS commits & inserts a space!
        if self.mode == InputMode.JP_FLOW and self.raw_buffer:
            # Smart English rescue: if raw_buffer is a known English word AND Romaji has
            # unconverted ASCII leftovers (e.g. "is" -> "いs"), restore English + space cleanly!
            if (
                not self.jp_selecting
                and len(self.raw_buffer) >= 2
                and any("a" <= c.lower() <= "z" for c in romaji_to_hiragana(self.raw_buffer, finalize=True))
            ):
                restored = self.raw_buffer + " "
                action = self._diff_replace(self.displayed_buffer, restored)
                self._reset_word_state()
                self.mode = InputMode.AUTO_VI_EN
                self.last_committed_char = " "
                if self._can_double_space(from_touch=from_touch):
                    self.pending_double_space = True
                    self.last_space_time = now
                    self.last_double_space_script = "LATIN"
                return action

            # Commit selected candidate (or finalized Hiragana) + insert literal Space!
            if self.jp_selecting:
                last_ch = self.displayed_buffer[-1] if self.displayed_buffer else ""
                self._finalize_jp_selection()
                action = OutputAction(backspaces=0, text=" ", consume_key=True)
            else:
                final_text = (
                    self.displayed_buffer
                    if is_japanese_char(self.raw_buffer[0])
                    else romaji_to_hiragana(self.raw_buffer, finalize=True)
                )
                last_ch = final_text[-1] if final_text else ""
                action = self._diff_replace(self.displayed_buffer, final_text + " ")
                self._reset_word_state()
                self._mark_jp_committed()

            if last_ch and self._can_double_space(from_touch=from_touch):
                self.pending_double_space = True
                self.last_space_time = now
                self.last_double_space_script = "JP" if is_japanese_char(last_ch) else "LATIN"
            else:
                self.pending_double_space = False
            self.last_committed_char = " "
            return action

        # Case 2: Second Space within timeout right after a word character -> ". " or "。"
        elapsed_ms = (now - self.last_space_time) * 1000.0
        if (
            self.pending_double_space
            and not self.raw_buffer
            and self._can_double_space(from_touch=from_touch)
            and elapsed_ms <= self.config.double_space_timeout_ms
        ):
            self.pending_double_space = False
            if self.last_double_space_script == "JP":
                self.just_inserted_double_space = "。"
                self.last_committed_char = "。"
                return OutputAction(backspaces=1, text="。", consume_key=True)
            else:
                self.just_inserted_double_space = ". "
                self.last_committed_char = " "
                return OutputAction(backspaces=1, text=". ", consume_key=True)

        # Case 3: First Space after a word
        had_adjacent_word_char = False
        script = "LATIN"

        if self.displayed_buffer:
            last_ch = self.displayed_buffer[-1]
            had_adjacent_word_char = last_ch.isalnum() or is_japanese_char(last_ch)
            script = "JP" if is_japanese_char(last_ch) else "LATIN"
            self.last_committed_char = last_ch
            self._reset_word_state()
        elif self.last_committed_char:
            last_ch = self.last_committed_char
            if last_ch.isalnum() or (is_japanese_char(last_ch) and last_ch not in "。、「」"):
                had_adjacent_word_char = True
                script = "JP" if is_japanese_char(last_ch) else "LATIN"

        if had_adjacent_word_char and self._can_double_space(from_touch=from_touch):
            self.pending_double_space = True
            self.last_space_time = now
            self.last_double_space_script = script
        else:
            self.pending_double_space = False

        self.last_committed_char = " "
        return OutputAction(backspaces=0, text=" ", consume_key=True)

    def handle_enter(self) -> OutputAction:
        """Handle Enter with Safe Enter Guard so double-tapping Enter never sends chat accidentally."""
        now = self._clock()
        self.just_inserted_double_space = None
        self.pending_double_space = False

        if self.mode == InputMode.JP_FLOW and self.raw_buffer:
            if not self.jp_selecting:
                final_hira = romaji_to_hiragana(self.raw_buffer, finalize=True)
                action = self._diff_replace(self.displayed_buffer, final_hira)
                self.last_committed_char = final_hira[-1] if final_hira else ""
                self._reset_word_state()
                self._mark_jp_committed()
                return action
            else:
                self._finalize_jp_selection()
                return OutputAction(backspaces=0, text="", consume_key=True)

        # Safe Enter Guard: swallow accidental 2nd Enter within jp_enter_guard_ms of a JP commit!
        since_jp_commit_ms = (now - self._last_jp_commit_time) * 1000.0
        if since_jp_commit_ms < self.config.jp_enter_guard_ms:
            return OutputAction(backspaces=0, text="", consume_key=True)

        # Intentional Enter: pass through to app & auto-exit JP_FLOW back to AUTO_VI_EN
        self._reset_word_state()
        self.last_committed_char = "\n"
        if (
            self.mode == InputMode.JP_FLOW
            and self.config.auto_exit_jp_on_newline
            and self.config.per_app_modes.get(self.active_app) != InputMode.JP_FLOW.value
        ):
            self.mode = InputMode.AUTO_VI_EN
        return OutputAction(backspaces=0, text="", consume_key=False)

    def handle_backspace(self) -> OutputAction:
        self.pending_double_space = False

        if self.just_inserted_double_space:
            inserted = self.just_inserted_double_space
            self.just_inserted_double_space = None
            return OutputAction(backspaces=len(inserted), text="  ", consume_key=True)

        if not self.raw_buffer:
            self.last_committed_char = ""
            return OutputAction(backspaces=0, text="", consume_key=False)

        if self.jp_selecting:
            self.jp_selecting = False
            hira = romaji_to_hiragana(self.raw_buffer, finalize=False)
            action = self._diff_replace(self.displayed_buffer, hira)
            self.displayed_buffer = hira
            return action

        if self.mode == InputMode.AUTO_VI_EN and self.raw_buffer.lower() in ENGLISH_COMMON_WORDS:
            self.bypass_english_for_word = True
        self.raw_buffer = self.raw_buffer[:-1]
        if not self.raw_buffer:
            bs = len(self.displayed_buffer)
            self._reset_word_state()
            self.last_committed_char = ""
            return OutputAction(backspaces=bs, text="", consume_key=True)

        if self.mode == InputMode.JP_FLOW:
            new_display = romaji_to_hiragana(self.raw_buffer, finalize=False)
            self.jp_candidates = (self.jp.get_candidates_from_hiragana(self.raw_buffer) if self.raw_buffer and is_japanese_char(self.raw_buffer[0]) else self.jp.get_candidates(self.raw_buffer))
        elif self.mode == InputMode.EN_ONLY:
            new_display = self.raw_buffer
        else:
            new_display, _ = telex_process(
                self.raw_buffer,
                modern_tone=self.config.modern_tone_placement,
                auto_english_restore=(self.config.auto_english_restore and not self.bypass_english_for_word),
            )

        action = self._diff_replace(self.displayed_buffer, new_display)
        self.displayed_buffer = new_display
        return action

    def handle_escape(self) -> OutputAction:
        """Esc reverts JP buffer to Romaji, OR on empty buffer exits JP_FLOW -> AUTO_VI_EN."""
        self.pending_double_space = False
        self.just_inserted_double_space = None

        if self.raw_buffer and self.displayed_buffer != self.raw_buffer:
            action = self._diff_replace(self.displayed_buffer, self.raw_buffer)
            raw = self.raw_buffer
            self._reset_word_state()
            self.mode = InputMode.AUTO_VI_EN
            self.last_committed_char = raw[-1]
            return action

        if self.mode == InputMode.JP_FLOW:
            self._reset_word_state()
            self.mode = InputMode.AUTO_VI_EN
            return OutputAction(backspaces=0, text="", consume_key=True)

        self._reset_word_state()
        return OutputAction(backspaces=0, text="", consume_key=False)
