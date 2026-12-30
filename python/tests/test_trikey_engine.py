"""End-to-end automated tests for TriKey Win11 Proposal-4 Smart IME Engine."""
import tempfile
import unittest
from pathlib import Path

from trikey.core.config import TriKeyConfig
from trikey.core.engine import InputMode, OutputAction, TriKeyEngine
from trikey.core.japanese import JapaneseConverter


class FakeClock:
    def __init__(self, start: float = 100.0) -> None:
        self.t = start

    def __call__(self) -> float:
        return self.t

    def advance_ms(self, ms: float) -> None:
        self.t += ms / 1000.0


class SimulatedEditor:
    """Simulates a Windows 11 text box receiving OutputAction mutations."""

    def __init__(self, engine: TriKeyEngine, clock: FakeClock) -> None:
        self.engine = engine
        self.clock = clock
        self.text = ""

    def _apply(self, action: OutputAction, fallback: str = "") -> None:
        if action.consume_key:
            if action.backspaces > 0:
                self.text = self.text[:-action.backspaces] if action.backspaces <= len(self.text) else ""
            self.text += action.text
        else:
            self.text += fallback

    def type_str(self, s: str, step_ms: float = 40.0, from_touch: bool = False) -> None:
        for ch in s:
            self.clock.advance_ms(step_ms)
            if ch == " ":
                self._apply(self.engine.handle_space(from_touch=from_touch), " ")
            elif ch == "\t":
                self._apply(self.engine.handle_tab(), "\t")
            elif ch == "\n":
                self._apply(self.engine.handle_enter(), "\n")
            else:
                self._apply(self.engine.handle_char(ch), ch)

    def press_backspace(self) -> None:
        self.clock.advance_ms(40.0)
        act = self.engine.handle_backspace()
        if act.consume_key:
            self._apply(act)
        elif self.text:
            self.text = self.text[:-1]

    def press_escape(self) -> None:
        self.clock.advance_ms(40.0)
        self._apply(self.engine.handle_escape())


class TestTriKeyEngine(unittest.TestCase):
    def setUp(self) -> None:
        self.clock = FakeClock()
        self.config = TriKeyConfig()
        self.engine = TriKeyEngine(config=self.config, clock=self.clock)
        self.ed = SimulatedEditor(self.engine, self.clock)

    def test_vietnamese_telex_basic_and_mixed_english(self) -> None:
        self.ed.type_str("xin chaof windows more this makes sense ")
        self.assertEqual(self.ed.text, "xin chào windows more this makes sense ")

    def test_vietnamese_complex_words_and_escapes(self) -> None:
        self.ed.type_str("tieengs vieetj truowfng dduowcj ")
        self.assertEqual(self.ed.text, "tiếng việt trường được ")

    def test_code_tokens_not_mangled(self) -> None:
        self.ed.type_str("const my_var test123 myVar ")
        self.assertEqual(self.ed.text, "const my_var test123 myVar ")

    def test_double_space_inserts_period_and_space_latin(self) -> None:
        self.ed.type_str("xin chaof")
        self.ed.type_str(" ", step_ms=50, from_touch=True)
        self.ed.type_str(" ", step_ms=150, from_touch=True)
        self.assertEqual(self.ed.text, "xin chào. ")

    def test_double_space_undo_with_backspace(self) -> None:
        self.ed.type_str("hello")
        self.ed.type_str(" ", step_ms=50, from_touch=True)
        self.ed.type_str(" ", step_ms=120, from_touch=True)
        self.assertEqual(self.ed.text, "hello. ")
        self.ed.press_backspace()
        self.assertEqual(self.ed.text, "hello  ")


    def test_double_space_disabled_on_hardware_keyboard(self) -> None:
        self.ed.type_str("xin chaof")
        self.ed.type_str(" ", step_ms=50, from_touch=False)
        self.ed.type_str(" ", step_ms=120, from_touch=False)
        self.assertEqual(self.ed.text, "xin chào  ")

        # Also disabled in JP_FLOW for hardware keyboard
        self.ed.type_str("kakunin\t")
        self.ed.type_str(" ", step_ms=50, from_touch=False)
        self.ed.type_str(" ", step_ms=120, from_touch=False)
        self.assertEqual(self.ed.text, "xin chào  確認  ")

    def test_double_space_not_triggered_after_space_or_punctuation_or_timeout(self) -> None:
        self.ed.type_str("  ", step_ms=100)
        self.assertEqual(self.ed.text, "  ")
        self.ed.type_str("hi.  ", step_ms=100)
        self.assertEqual(self.ed.text, "  hi.  ")
        self.ed.type_str("ok", step_ms=40)
        self.ed.type_str(" ", step_ms=40)
        self.ed.type_str(" ", step_ms=700)
        self.assertEqual(self.ed.text, "  hi.  ok  ")

    def test_safe_japanese_commit_with_tab_and_space_always_spaces(self) -> None:
        # Tab converts Romaji -> JP & enters JP_FLOW; typing next word auto-commits without Enter!
        self.ed.type_str("xin chaof ")
        self.ed.type_str("nihongo\t")
        self.assertEqual(self.engine.mode, InputMode.JP_FLOW)
        self.assertEqual(self.ed.text, "xin chào 日本語")

        # Space ALWAYS inserts a real space even while selecting JP candidate!
        self.ed.type_str(" ")
        self.assertEqual(self.ed.text, "xin chào 日本語 ")
        self.assertEqual(self.engine.mode, InputMode.JP_FLOW)

        # Next JP word: Tab converts to 確認, Space inserts a space!
        self.ed.type_str("kakunin\t ")
        self.assertEqual(self.ed.text, "xin chào 日本語 確認 ")

    def test_safe_enter_guard_prevents_accidental_chat_send(self) -> None:
        self.ed.type_str("kakunin\t")   # selecting 確認
        self.ed.type_str("\n", step_ms=40)  # 1st Enter commits 確認
        self.assertEqual(self.ed.text, "確認")
        # Accidental 2nd Enter 100ms later is swallowed (no newline sent to Slack/Teams!)
        self.ed.type_str("\n", step_ms=100)
        self.assertEqual(self.ed.text, "確認")
        # Intentional Enter after 400ms passes through & returns to AUTO_VI_EN
        self.ed.type_str("\n", step_ms=400)
        self.assertEqual(self.ed.text, "確認\n")
        self.assertEqual(self.engine.mode, InputMode.AUTO_VI_EN)

    def test_auto_return_from_jp_flow_when_typing_vietnamese_telex(self) -> None:
        self.ed.type_str("kakunin\t ")  # 確認 committed with space, still in JP_FLOW
        self.assertEqual(self.engine.mode, InputMode.JP_FLOW)
        # Immediately type Vietnamese Telex without pressing any switch key!
        self.ed.type_str("dduowcj ")
        self.assertEqual(self.engine.mode, InputMode.AUTO_VI_EN)
        self.assertEqual(self.ed.text, "確認 được ")

    def test_esc_on_empty_buffer_returns_to_vi_en(self) -> None:
        self.ed.type_str("kakunin\t ")
        self.assertEqual(self.engine.mode, InputMode.JP_FLOW)
        self.ed.press_escape()
        self.assertEqual(self.engine.mode, InputMode.AUTO_VI_EN)

    def test_japanese_double_space_inserts_japanese_period(self) -> None:
        self.ed.type_str("kakunin\t")  # 確認 selected via Tab
        self.ed.type_str(" ", step_ms=50, from_touch=True)   # commits 確認 + space
        self.ed.type_str(" ", step_ms=120, from_touch=True)  # 2nd touch space -> 。
        self.assertEqual(self.ed.text, "確認。")

    def test_japanese_candidate_cycling_with_tab_and_escape(self) -> None:
        self.ed.type_str("nihongo\t")
        self.assertEqual(self.ed.text, "日本語")
        self.ed.type_str("\t")  # Tab cycles to next candidate (にほんご)
        self.assertEqual(self.ed.text, "にほんご")
        self.ed.press_escape()
        self.assertEqual(self.ed.text, "nihongo")
        self.assertEqual(self.engine.mode, InputMode.AUTO_VI_EN)

    def test_per_app_code_mode_disables_telex_and_double_space(self) -> None:
        # Default: works in all apps (including Code.exe), while opt-in auto_disable_in_code_apps switches to EN_ONLY
        self.engine.set_active_app("Code.exe")
        self.assertEqual(self.engine.mode, InputMode.AUTO_VI_EN)
        self.config.auto_disable_in_code_apps = True
        self.engine.active_app = ""
        self.engine.set_active_app("Code.exe")
        self.assertEqual(self.engine.mode, InputMode.EN_ONLY)
        self.ed.type_str("tieengs  ", step_ms=100)
        self.assertEqual(self.ed.text, "tieengs  ")

        self.engine.set_active_app("Slack.exe")
        self.assertEqual(self.engine.mode, InputMode.AUTO_VI_EN)

    def test_user_dictionary_persistence(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dict_path = Path(tmp) / "user_dict.json"
            conv = JapaneseConverter(user_dict_path=dict_path)
            conv.add_user_word("ぎん", "銀")
            conv2 = JapaneseConverter(user_dict_path=dict_path)
            self.assertEqual(conv2.get_candidates("gin")[0], "銀")


class TestTouchFeedback(unittest.TestCase):
    def test_synthesized_click_wav_valid_and_distinct(self) -> None:
        from trikey.platform.sound_feedback import TouchSoundFeedback, synthesize_click_wav

        tap_wav = synthesize_click_wav(1080.0, 560.0, 17.0, 0.28)
        space_wav = synthesize_click_wav(520.0, 260.0, 24.0, 0.36)

        self.assertTrue(tap_wav.startswith(b"RIFF"))
        self.assertIn(b"WAVE", tap_wav[:16])
        self.assertTrue(space_wav.startswith(b"RIFF"))
        self.assertNotEqual(tap_wav, space_wav)

        sfx = TouchSoundFeedback(enabled=True)
        self.assertTrue(sfx._wav_paths["tap"].exists())
        self.assertTrue(sfx._wav_paths["space"].exists())
        self.assertTrue(sfx._wav_paths["action"].exists())

    def test_spring_bounce_curve_overshoots_and_settles(self) -> None:
        from trikey.ui.animation import SPRING_RELEASE_FRAMES

        y_vals = [y for y, _ in SPRING_RELEASE_FRAMES]
        self.assertLess(min(y_vals), 0.0)
        self.assertEqual(y_vals[-1], 0.0)


if __name__ == "__main__":
    unittest.main()


class TestJapaneseFlickLayout(unittest.TestCase):
    def test_flick_directions_and_dakuten_cycle(self) -> None:
        from trikey.core.kana_flick import cycle_kana_modifier, resolve_flick_char

        self.assertEqual(resolve_flick_char("あ", 0, 0), "あ")
        self.assertEqual(resolve_flick_char("あ", -35, 0), "い")
        self.assertEqual(resolve_flick_char("あ", 0, -35), "う")
        self.assertEqual(resolve_flick_char("あ", 35, 0), "え")
        self.assertEqual(resolve_flick_char("あ", 0, 35), "お")

        self.assertEqual(cycle_kana_modifier("は"), "ば")
        self.assertEqual(cycle_kana_modifier("ば"), "ぱ")
        self.assertEqual(cycle_kana_modifier("ぱ"), "は")
        self.assertEqual(cycle_kana_modifier("つ"), "っ")

    def test_flick_direct_kana_to_kanji_conversion(self) -> None:
        clock = FakeClock()
        engine = TriKeyEngine(clock=clock)
        ed = SimulatedEditor(engine, clock)

        # Input にほんご via 12-key Flick (including dakuten on こ -> ご)
        for ch in ("に", "ほ", "ん", "こ"):
            ed._apply(engine.handle_kana_char(ch))
        ed._apply(engine.handle_kana_dakuten())  # こ -> ご
        self.assertEqual(ed.text, "にほんご")

        # Press 変換 (Tab) -> converts to 日本語!
        ed._apply(engine.handle_tab())
        self.assertEqual(ed.text, "日本語")


class TestEnglishIsAndNotepadRegression(unittest.TestCase):
    def test_is_stays_english_in_auto_vi_en(self) -> None:
        clock = FakeClock()
        engine = TriKeyEngine(clock=clock)
        ed = SimulatedEditor(engine, clock)
        ed.type_str("this is a test of us or if as ")
        self.assertEqual(ed.text, "this is a test of us or if as ")

    def test_is_rescued_cleanly_in_jp_flow_on_space(self) -> None:
        clock = FakeClock()
        engine = TriKeyEngine(clock=clock)
        ed = SimulatedEditor(engine, clock)
        ed.type_str("nihongo\t ")  # 日本語 committed + space, still in JP_FLOW
        self.assertEqual(engine.mode, InputMode.JP_FLOW)
        ed.type_str("is ")
        self.assertEqual(ed.text, "日本語 is ")
        self.assertEqual(engine.mode, InputMode.AUTO_VI_EN)

    def test_are_has_zero_backspace_flicker_and_vietnamese_intact(self) -> None:
        clock = FakeClock()
        engine = TriKeyEngine(clock=clock)
        # Typing 'a', 'r', 'e' must NEVER emit backspaces or 'ả'
        for ch in "are":
            act = engine.handle_char(ch)
            self.assertEqual(act.backspaces, 0)
            self.assertEqual(act.text, ch)

        ed = SimulatedEditor(TriKeyEngine(clock=FakeClock()), FakeClock())
        ed.type_str("you are here in the room down town quar trar aj af ys owr uwf ")
        self.assertEqual(ed.text, "you are here in the room down town quả trả ạ à ý ở ừ ")


class TestUniversalUnicodeInjection(unittest.TestCase):
    def test_hybrid_injection_uses_clipboard_for_japanese_and_notepad_unicode(self) -> None:
        from trikey.platform.win32_backend import should_use_clipboard_paste

        # Japanese CJK/Kana always uses atomic CF_UNICODETEXT paste (no ▯▯▯▯ boxes!)
        self.assertTrue(should_use_clipboard_paste("日本語", "notepad.exe", "hybrid"))
        self.assertTrue(should_use_clipboard_paste("にほんご", "chrome.exe", "hybrid"))
        self.assertTrue(should_use_clipboard_paste("。", "slack.exe", "hybrid"))

        # Vietnamese multi-char or Notepad non-ASCII uses atomic paste (no tieếp!)
        self.assertTrue(should_use_clipboard_paste("tiếp", "notepad.exe", "hybrid"))
        self.assertTrue(should_use_clipboard_paste("ử", "notepad.exe", "hybrid"))

        # Single plain ASCII stays instant SendInput (zero clipboard overhead)
        self.assertFalse(should_use_clipboard_paste("a", "notepad.exe", "hybrid"))
        self.assertFalse(should_use_clipboard_paste(" ", "chrome.exe", "hybrid"))


class TestTrayAndMiniAppArchitecture(unittest.TestCase):
    def test_jp_vocab_deck_random_non_repeating_and_custom_json(self) -> None:
        import json
        from trikey.miniapps.jp_vocab_data import VocabDeck

        with tempfile.TemporaryDirectory() as tmp:
            custom_path = Path(tmp) / "custom_vocab.json"
            custom_path.write_text(
                json.dumps([{"word": "テスト", "reading": "てすと", "meaning": "Kiểm thử", "tag": "Custom"}]),
                encoding="utf-8",
            )
            deck = VocabDeck(custom_path=custom_path)
            self.assertGreaterEqual(len(deck.cards), 40)
            c1 = deck.next_random()
            c2 = deck.next_random()
            self.assertNotEqual(c1, c2)

    def test_miniapp_registry_contains_jp_vocab(self) -> None:
        from trikey.miniapps.host import MINIAPP_REGISTRY
        self.assertIn("jp_vocab", MINIAPP_REGISTRY)

    def test_backspace_override_english_word_to_vietnamese(self) -> None:
        # Typing "as" stays English; pressing Backspace + "s" overrides to Vietnamese "á"!
        clock = FakeClock()
        engine = TriKeyEngine(clock=clock)
        ed = SimulatedEditor(engine, clock)
        ed.type_str("as")
        self.assertEqual(ed.text, "as")
        ed.press_backspace()
        self.assertEqual(ed.text, "a")
        ed.type_str("s")
        self.assertEqual(ed.text, "á")

        # Same for "car" -> BS -> "r" = "cả"
        ed.type_str(" car")
        self.assertEqual(ed.text, "á car")
        ed.press_backspace()
        ed.type_str("r")
        self.assertEqual(ed.text, "á cả")

    def test_default_injection_is_clipboard_free_sendinput(self) -> None:
        cfg = TriKeyConfig()
        self.assertEqual(cfg.injection_mode, "sendinput")
