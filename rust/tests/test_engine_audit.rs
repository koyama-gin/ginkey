//! Comprehensive audit tests for Option A (VI-first + double-tap EN escape) and engine edge cases.

use ginkey::core::config::TriKeyConfig;
use ginkey::core::engine::{InputMode, OutputAction, TriKeyEngine};
use ginkey::core::japanese::romaji_to_hiragana;
use ginkey::core::vietnamese::{telex_process, ENGLISH_COMMON_WORDS};
use ginkey::platform::win32_backend::vk_to_char;

struct SimEditor {
    engine: TriKeyEngine,
    text: String,
}

impl SimEditor {
    fn new() -> Self {
        Self {
            engine: TriKeyEngine::new(TriKeyConfig::default()),
            text: String::new(),
        }
    }

    fn apply(&mut self, act: OutputAction) {
        for _ in 0..act.backspaces {
            self.text.pop();
        }
        self.text.push_str(&act.text);
    }

    fn type_str(&mut self, s: &str) {
        for ch in s.chars() {
            let act = match ch {
                ' ' => self.engine.handle_space(false),
                '\t' => self.engine.handle_tab(),
                '\n' => self.engine.handle_enter(),
                _ => self.engine.handle_char(ch),
            };
            if act.consume_key {
                self.apply(act);
            } else if ch == '\n' {
                self.text.push('\n');
            }
        }
    }

    fn press_backspace(&mut self) {
        let act = self.engine.handle_backspace();
        if act.consume_key {
            self.apply(act);
        } else {
            self.text.pop();
        }
    }

    fn press_escape(&mut self) {
        let act = self.engine.handle_escape();
        if act.consume_key {
            self.apply(act);
        }
    }
}

#[test]
fn test_option_a_as_and_car_both_vi_and_en() {
    assert_eq!(telex_process("as", true, true).0, "á");
    assert_eq!(telex_process("As", true, true).0, "Á");
    assert_eq!(telex_process("ass", true, true).0, "as");
    assert_eq!(telex_process("Ass", true, true).0, "As");

    assert_eq!(telex_process("car", true, true).0, "cả");
    assert_eq!(telex_process("Car", true, true).0, "Cả");
    assert_eq!(telex_process("carr", true, true).0, "car");
    assert_eq!(telex_process("Carr", true, true).0, "Car");
}

#[test]
fn test_option_a_escape_reverts_vi_to_en_in_engine() {
    let mut ed = SimEditor::new();
    ed.type_str("as");
    assert_eq!(ed.text, "á");
    ed.press_escape();
    assert_eq!(ed.text, "as");

    ed.type_str(" Car");
    assert_eq!(ed.text, "as Cả");
    ed.press_escape();
    assert_eq!(ed.text, "as Car");
}

#[test]
fn test_option_a_common_vi_and_double_tap_en_escapes() {
    let cases = [
        ("its", "ít"),
        ("itss", "its"),
        ("cow", "cơ"),
        ("coww", "cow"),
        ("bow", "bơ"),
        ("boww", "bow"),
        ("too", "tô"),
        ("tooo", "too"),
        ("bee", "bê"),
        ("beee", "bee"),
        ("six", "sĩ"),
        ("sixx", "six"),
        ("docs", "dóc"),
        ("docss", "docs"),
        ("us", "ú"),
        ("uss", "us"),
        ("ur", "ủ"),
        ("urr", "ur"),
    ];
    for &(raw, expected) in &cases {
        assert_eq!(telex_process(raw, true, true).0, expected, "raw={}", raw);
    }
}

#[test]
fn test_gi_words_and_git_stay_correct() {
    assert_eq!(telex_process("gif", true, true).0, "gì");
    assert_eq!(telex_process("ginf", true, true).0, "gìn");
    assert_eq!(telex_process("gis", true, true).0, "gí");
    assert_eq!(telex_process("gir", true, true).0, "gỉ");
    assert_eq!(telex_process("gix", true, true).0, "gĩ");
    assert_eq!(telex_process("gij", true, true).0, "gị");
    assert_eq!(telex_process("git", true, true).0, "git");
}

#[test]
fn test_sticky_shift_vs_camel_and_pascal_case() {
    assert_eq!(telex_process("VIeetj", true, true).0, "VIệt");
    assert_eq!(telex_process("TRowif", true, true).0, "TRời");
    assert_eq!(telex_process("myVar", true, true).0, "myVar");
    assert_eq!(telex_process("getUser", true, true).0, "getUser");
    assert_eq!(telex_process("GetUser", true, true).0, "GetUser");
}

#[test]
fn test_backspace_override_english_word_in_engine() {
    let mut ed = SimEditor::new();
    ed.type_str("is");
    assert_eq!(ed.text, "is");
    ed.press_backspace();
    assert_eq!(ed.text, "i");
    ed.type_str("s");
    assert_eq!(ed.text, "í");

    ed.type_str(" of");
    assert_eq!(ed.text, "í of");
    ed.press_backspace();
    ed.type_str("f");
    assert_eq!(ed.text, "í ò");

    ed.type_str(" or");
    assert_eq!(ed.text, "í ò or");
    ed.press_backspace();
    ed.type_str("r");
    assert_eq!(ed.text, "í ò ỏ");
}

#[test]
fn test_punctuation_commits_and_resets_buffer() {
    let mut ed = SimEditor::new();
    ed.type_str("ca.s");
    assert_eq!(ed.text, "ca.s");
}

#[test]
fn test_set_active_app_resets_buffer_and_respects_code_apps() {
    let mut eng = TriKeyEngine::new(TriKeyConfig::default());
    eng.handle_char('c');
    eng.handle_char('a');
    assert_eq!(eng.raw_buffer, "ca");

    eng.set_active_app("notepad.exe");
    assert!(eng.raw_buffer.is_empty());
    assert!(eng.displayed_buffer.is_empty());
    assert_eq!(eng.active_app, "notepad.exe");
    assert_eq!(eng.mode, InputMode::AutoViEn);

    let cfg_code = TriKeyConfig {
        auto_disable_in_code_apps: true,
        ..Default::default()
    };
    let mut eng_code = TriKeyEngine::new(cfg_code);
    eng_code.set_active_app("Code.exe");
    assert_eq!(eng_code.mode, InputMode::EnOnly);
}

#[test]
fn test_vk_to_char_mapping() {
    assert_eq!(vk_to_char(0x41, false, false), Some('a'));
    assert_eq!(vk_to_char(0x41, true, false), Some('A'));
    assert_eq!(vk_to_char(0x41, true, true), Some('a'));
    assert_eq!(vk_to_char(0x31, false, false), Some('1'));
    assert_eq!(vk_to_char(0x31, true, false), Some('!'));
    assert_eq!(vk_to_char(0xBE, false, false), Some('.'));
    assert_eq!(vk_to_char(0xBE, true, false), Some('>'));
    assert_eq!(vk_to_char(0xBC, false, false), Some(','));
}

#[test]
fn test_jp_flow_digit_selection_and_space_english_rescue() {
    let mut ed = SimEditor::new();
    ed.type_str("nihongo\t");
    assert_eq!(ed.engine.mode, InputMode::JpFlow);
    assert_eq!(ed.text, "日本語");

    // Digit 1 commits candidate and returns to clean buffer
    ed.type_str("1");
    assert_eq!(ed.text, "日本語");

    // Space English rescue: "is " rescues "is " and returns to AutoViEn
    ed.type_str("is ");
    assert_eq!(ed.text, "日本語is ");
    assert_eq!(ed.engine.mode, InputMode::AutoViEn);
}

#[test]
fn test_english_double_letter_words_intact() {
    for word in [
        "school", "choose", "process", "stress", "pass", "boss", "miss", "less", "staff", "stuff",
    ] {
        assert_eq!(telex_process(word, true, true).0, word, "word={}", word);
    }
}

#[test]
fn test_english_common_words_strictly_sorted() {
    let is_sorted = ENGLISH_COMMON_WORDS.windows(2).all(|w| w[0] < w[1]);
    assert!(is_sorted, "ENGLISH_COMMON_WORDS must be strictly sorted for binary_search");
}

#[test]
fn test_romaji_to_hiragana_utf8_safe() {
    // Mixed Japanese Kana + Romaji must never panic on byte-boundary slicing
    assert_eq!(romaji_to_hiragana("あka", true), "あか");
    assert_eq!(romaji_to_hiragana("にほんgo", true), "にほんご");
    assert_eq!(romaji_to_hiragana("việt", true), "ゔぃệt");
    assert_eq!(romaji_to_hiragana("vệt", true), "vệt");
}

#[test]
fn test_tab_passthrough_in_en_only_and_code_apps() {
    let mut eng = TriKeyEngine::new(TriKeyConfig::default());

    // EnOnly: Tab must pass through
    eng.mode = InputMode::EnOnly;
    eng.handle_char('g');
    eng.handle_char('i');
    let act_en = eng.handle_tab();
    assert!(!act_en.consume_key);
    assert_eq!(eng.mode, InputMode::EnOnly);

    // Code/Terminal app in AutoViEn: Tab must pass through for autocomplete
    eng.set_active_app("windowsterminal.exe");
    eng.handle_char('c');
    eng.handle_char('d');
    let act_term = eng.handle_tab();
    assert!(!act_term.consume_key);
    assert_eq!(eng.mode, InputMode::AutoViEn);

    // Regular app in AutoViEn: Tab converts Japanese as expected
    eng.set_active_app("notepad.exe");
    for ch in "nihongo".chars() {
        eng.handle_char(ch);
    }
    let act_jp = eng.handle_tab();
    assert!(act_jp.consume_key);
    assert_eq!(eng.mode, InputMode::JpFlow);
    assert_eq!(eng.displayed_buffer, "日本語");
}

#[test]
fn test_japanese_compound_phrase_conversion() {
    let jp = ginkey::core::japanese::JapaneseConverter::new();
    assert_eq!(jp.get_candidates("otsukaresamadesu")[0], "お疲れ様です");
    assert_eq!(jp.get_candidates("otsukaresamadeshita")[0], "お疲れ様でした");
    assert_eq!(jp.get_candidates("kakuninshimashita")[0], "確認しました");
    assert_eq!(jp.get_candidates("shuuseionegaishimasu")[0], "修正お願いします");
    assert_eq!(jp.get_candidates("yoroshikuonegaishimasu")[0], "よろしくお願いします");
}

#[test]
fn test_japanese_external_tsv_dict_loading() {
    let mut jp = ginkey::core::japanese::JapaneseConverter::new();
    let added = jp.load_tsv_str("ぎんきー\tGinkey\nしんこう\t進行,信仰\n");
    assert!(added >= 2);
    assert_eq!(jp.get_candidates("ginki-")[0], "Ginkey");
    assert_eq!(jp.get_candidates("shinkou")[0], "進行");
}

#[test]
fn test_r_english_words_and_midword_rr_escape() {
    // Common English -rn / -rm words stay English directly
    for word in ["corn", "born", "horn", "torn", "burn", "turn", "norm", "harm", "term", "charm"] {
        assert_eq!(telex_process(word, true, true).0, word, "word={}", word);
    }

    // Mid-word double-r escape followed by consonant stays escaped (never "corrn" / "barrn" / "carrs")
    assert_eq!(telex_process("corrn", true, true).0, "corn");
    assert_eq!(telex_process("barrn", true, true).0, "barn");
    assert_eq!(telex_process("carrs", true, true).0, "cars");
    assert_eq!(telex_process("borrn", true, true).0, "born");
    assert_eq!(telex_process("turrn", true, true).0, "turn");

    // English double-r followed by vowel & double-s/f + consonant stay intact
    for word in ["carry", "borrow", "correct", "current", "carrot", "sorry", "password", "offline"] {
        assert_eq!(telex_process(word, true, true).0, word, "word={}", word);
    }

    // Vietnamese "điểm" (ddieemr / ddiemer / ddiemre) has no mid-word ddie flicker
    assert_eq!(telex_process("ddie", true, true).0, "đie");
    assert_eq!(telex_process("ddieemr", true, true).0, "điểm");
    assert_eq!(telex_process("ddiemer", true, true).0, "điểm");
    assert_eq!(telex_process("ddiemre", true, true).0, "điểm");
}

#[test]
fn test_telex_free_order_permutations_and_late_d() {
    let cases = [
        // All common permutations of "điểm" including late 'd'
        ("ddieemr", "điểm"),
        ("ddiemer", "điểm"),
        ("ddiemre", "điểm"),
        ("dieemrd", "điểm"),
        ("diemerd", "điểm"),
        ("diemred", "điểm"),
        ("dieermd", "điểm"),
        ("diremed", "điểm"),
        // Late 'd' with other Vietnamese words & orderings
        ("duocwjd", "được"),
        ("duocjwd", "được"),
        ("duowcjd", "được"),
        ("duongwfd", "đường"),
        ("duongfwd", "đường"),
        ("dongjod", "động"),
        ("dongojd", "động"),
        ("dienerd", "điển"),
        ("dienred", "điển"),
        ("dauafd", "đầu"),
        ("dangd", "đang"),
        ("depjd", "đẹp"),
        ("doifwd", "đời"),
        ("doifd", "đòi"),
        ("dungfd", "đùng"),
        ("dungwfd", "đừng"),
        // Uppercase late 'd'
        ("Dieemrd", "Điểm"),
        ("Duocwjd", "Được"),
        // Free-order tones & modifiers (non-đ words)
        ("tiengse", "tiếng"),
        ("tienges", "tiếng"),
        ("vieetj", "việt"),
        ("vietej", "việt"),
        ("vietje", "việt"),
        ("nguoiwf", "người"),
        ("nguoifw", "người"),
        ("truongwf", "trường"),
        ("truongfw", "trường"),
        ("chuongws", "chướng"),
        ("chuongsw", "chướng"),
        ("khuyeenx", "khuyễn"),
        ("khuyenex", "khuyễn"),
        ("khuyenxe", "khuyễn"),
        // English words starting & ending with 'd' stay English
        ("did", "did"),
        ("dad", "dad"),
        ("deed", "deed"),
        ("died", "died"),
        ("dead", "dead"),
        ("dread", "dread"),
        ("diamond", "diamond"),
        ("download", "download"),
        ("discord", "discord"),
        ("dashboard", "dashboard"),
        ("decided", "decided"),
        ("defined", "defined"),
        ("deleted", "deleted"),
        ("dumped", "dumped"),
    ];
    for &(raw, expected) in &cases {
        assert_eq!(telex_process(raw, true, true).0, expected, "raw={}", raw);
    }
}

#[test]
fn test_z_removes_tone_and_preserves_english_z_words() {
    assert_eq!(telex_process("casz", true, true).0, "ca");
    assert_eq!(telex_process("cafz", true, true).0, "ca");
    assert_eq!(telex_process("carz", true, true).0, "ca");
    assert_eq!(telex_process("caxz", true, true).0, "ca");
    assert_eq!(telex_process("cajz", true, true).0, "ca");
    assert_eq!(telex_process("banrz", true, true).0, "ban");
    assert_eq!(telex_process("tieengsz", true, true).0, "tiêng");
    assert_eq!(telex_process("ddieemrz", true, true).0, "điêm");
    assert_eq!(telex_process("caszs", true, true).0, "cá");

    for word in ["size", "zero", "zone", "lazy", "quiz", "crazy", "pizza", "amazing"] {
        assert_eq!(telex_process(word, true, true).0, word, "word={}", word);
    }
}

#[test]
fn test_unikey_word_restore_on_backspace_and_z_edit() {
    // Backspace into previous word ("bản ") then press 'z' -> "ban"
    let mut ed = SimEditor::new();
    ed.type_str("banr ");
    assert_eq!(ed.text, "bản ");
    ed.press_backspace();
    assert_eq!(ed.text, "bản");
    ed.type_str("z");
    assert_eq!(ed.text, "ban");

    // Backspace into "tieng " then add 'e' + 's' -> "tiếng"
    let mut ed2 = SimEditor::new();
    ed2.type_str("tieng ");
    assert_eq!(ed2.text, "tieng ");
    ed2.press_backspace();
    ed2.type_str("es");
    assert_eq!(ed2.text, "tiếng");

    // Double space: 1st Backspace leaves a space, 2nd Backspace restores the word
    let mut ed3 = SimEditor::new();
    ed3.type_str("cas  ");
    assert_eq!(ed3.text, "cá  ");
    ed3.press_backspace();
    assert_eq!(ed3.text, "cá ");
    ed3.press_backspace();
    assert_eq!(ed3.text, "cá");
    ed3.type_str("z");
    assert_eq!(ed3.text, "ca");
}

#[test]
fn test_shift_space_rollover_guard_after_period_and_uppercase() {
    let mut ed = SimEditor::new();
    ed.type_str("xong.");
    assert!(ed.engine.should_ignore_shift_space_toggle());
    // After inserting Space, rollover guard clears
    ed.type_str(" ");
    assert!(!ed.engine.should_ignore_shift_space_toggle());

    // After uppercase acronym "AI", Shift+Space rollover is guarded
    ed.type_str("AI");
    assert!(ed.engine.should_ignore_shift_space_toggle());
    ed.type_str(" ");
    assert!(!ed.engine.should_ignore_shift_space_toggle());
}

#[test]
fn test_full_audit_english_w_escape_tab_guard_and_extended_romaji() {
    // Common English words that previously collided with Vietnamese
    for word in [
        "has", "his", "now", "how", "row", "low", "box", "tax", "mix", "var", "dir",
        "bus", "gas", "cows", "rows", "lows", "runs", "tips", "maps", "bits", "bots",
        "dots", "pics", "sums", "nums", "it's", "don't", "he's",
    ] {
        assert_eq!(telex_process(word, true, true).0, word, "word={}", word);
    }

    // Mid-word 'ww' escape followed by consonant stays escaped
    assert_eq!(telex_process("cowws", true, true).0, "cows");
    assert_eq!(telex_process("bowws", true, true).0, "bows");
    assert_eq!(telex_process("rowws", true, true).0, "rows");

    // Tab in AutoViEn must NOT hijack non-Romaji usernames/English or Vietnamese words
    let mut eng = TriKeyEngine::new(TriKeyConfig::default());
    eng.set_active_app("chrome.exe");
    for ch in "sondv".chars() {
        eng.handle_char(ch);
    }
    let act1 = eng.handle_tab();
    assert!(!act1.consume_key);
    assert_eq!(eng.mode, InputMode::AutoViEn);

    for ch in "tieengs".chars() {
        eng.handle_char(ch);
    }
    let act2 = eng.handle_tab();
    assert!(!act2.consume_key);
    assert_eq!(eng.mode, InputMode::AutoViEn);

    // Pure Romaji in AutoViEn still converts on Tab
    for ch in "nihongo".chars() {
        eng.handle_char(ch);
    }
    let act3 = eng.handle_tab();
    assert!(act3.consume_key);
    assert_eq!(eng.mode, InputMode::JpFlow);
    assert_eq!(eng.displayed_buffer, "日本語");

    // Extended Romaji table
    assert_eq!(romaji_to_hiragana("jyaa", true), "じゃあ");
    assert_eq!(romaji_to_hiragana("jyanken", true), "じゃんけん");
    assert_eq!(romaji_to_hiragana("tsa", true), "つぁ");
    assert_eq!(romaji_to_hiragana("whi", true), "うぃ");
}

#[test]
fn test_uuw_to_uu_horn_and_escape() {
    for (raw, expected) in [
        ("Suuw", "Sưu"),
        ("suuw", "sưu"),
        ("SUUW", "SƯU"),
        ("luuw", "lưu"),
        ("huuw", "hưu"),
        ("muuw", "mưu"),
        ("buuw", "bưu"),
        ("cuuws", "cứu"),
        ("cuusw", "cứu"),
        ("huuwx", "hữu"),
        ("huuxw", "hữu"),
        ("tuuwj", "tựu"),
        ("tuujw", "tựu"),
        ("suuww", "suuw"),
    ] {
        assert_eq!(telex_process(raw, true, true).0, expected, "raw={}", raw);
    }
}
