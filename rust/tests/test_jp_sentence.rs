//! Integration tests for Windows-IME-style whole-sentence Japanese conversion (Viterbi + Mozc matrix).

use std::path::Path;
use std::time::Instant;

use ginkey::core::japanese::{romaji_to_hiragana, JapaneseConverter};
use ginkey::core::lattice::{convert, DictBin};

#[test]
fn test_viterbi_real_mozc_sentences() {
    let bin_path = Path::new(r"target\release\jp_dict.bin");
    if !bin_path.exists() {
        eprintln!("Skipping test_viterbi_real_mozc_sentences: jp_dict.bin not built yet");
        return;
    }
    let t0 = Instant::now();
    let dict = DictBin::load(bin_path).expect("load jp_dict.bin");
    let load_ms = t0.elapsed().as_millis();
    eprintln!(
        "Loaded jp_dict.bin in {} ms ({} readings, {} entries)",
        load_ms,
        dict.reading_count(),
        dict.entry_count()
    );

    let cases = [
        ("watashiwagakkouniikimasu", "私は学校に行きます"),
        ("kyouhaamegafutteimasu", "今日は雨が降っています"),
        ("nihongoworenshuushiteimasu", "日本語を練習しています"),
        ("ashitakaishanimukaimasu", "明日会社に向かいます"),
        ("otsukaresamadesu", "お疲れ様です"),
        ("yoroshikuonegaishimasu", "よろしくお願いいたします"),
        ("kaigiwoshiteimasu", "会議をしています"),
        ("me-ruwookurimashita", "メールを送りました"),
    ];

    let mut exact = 0usize;
    for (romaji, expected) in cases {
        let hira = romaji_to_hiragana(romaji, true);
        let t = Instant::now();
        let segs = convert(&dict, &hira, &[]);
        let us = t.elapsed().as_micros();
        let joined: String = segs.iter().map(|s| s.surface.as_str()).collect();
        let seg_view: Vec<&str> = segs.iter().map(|s| s.surface.as_str()).collect();
        eprintln!("{} -> {} ({:?}) [{} us]", romaji, joined, seg_view, us);
        if joined == expected {
            exact += 1;
        }
    }
    eprintln!("Exact matches: {}/{}", exact, cases.len());
    assert!(exact >= 5, "Expected at least 5/8 exact Mozc Viterbi matches, got {}", exact);
}

#[test]
fn test_resize_segment_with_real_dict() {
    let bin_path = Path::new(r"target\release\jp_dict.bin");
    if !bin_path.exists() {
        return;
    }
    let jp = JapaneseConverter::new();
    assert!(jp.load_bin_sync(bin_path));
    let hira = romaji_to_hiragana("watashiwagakkouniikimasu", true);
    let segs = jp.convert_sentence(&hira);
    assert!(segs.len() >= 3);
    let resized = jp.resize_segment(&hira, &segs, 0, 1).expect("resize +1");
    assert_eq!(resized[0].reading.chars().count(), segs[0].reading.chars().count() + 1);
    let joined: String = resized.iter().map(|s| s.surface.as_str()).collect();
    let orig_joined: String = segs.iter().map(|s| s.surface.as_str()).collect();
    assert!(!joined.is_empty());
    eprintln!("orig={} -> resized={}", orig_joined, joined);
}

#[test]
fn test_engine_sentence_navigation_keys() {
    use ginkey::core::config::TriKeyConfig;
    use ginkey::core::engine::{ArrowDir, InputMode, TriKeyEngine};

    let bin_path = Path::new(r"target\release\jp_dict.bin");
    if !bin_path.exists() {
        return;
    }
    let mut eng = TriKeyEngine::new(TriKeyConfig::default());
    assert!(eng.jp.load_bin_sync(bin_path));
    eng.mode = InputMode::JpFlow;

    for ch in "watashihagakkouniikimasu".chars() {
        eng.handle_char(ch);
    }
    let act = eng.handle_tab();
    assert!(act.consume_key);
    assert!(eng.is_converting());
    let (segs, focus) = eng.conversion_state().unwrap();
    assert!(segs.len() >= 4, "expected >=4 segments, got {:?}", segs);
    assert_eq!(focus, 0);
    assert_eq!(eng.displayed_buffer, "私は学校に行きます");

    // Move focus right -> segment 1
    let mv = eng.handle_arrow(ArrowDir::Right, false);
    assert!(mv.consume_key);
    assert_eq!(eng.conversion_state().unwrap().1, 1);

    // Move focus left -> back to segment 0
    eng.handle_arrow(ArrowDir::Left, false);
    assert_eq!(eng.conversion_state().unwrap().1, 0);

    // Tab cycles candidate of segment 0
    let before = eng.displayed_buffer.clone();
    eng.handle_tab();
    assert_ne!(eng.displayed_buffer, before);

    // Shift+Tab restores previous candidate
    eng.handle_shift_tab();
    assert_eq!(eng.displayed_buffer, before);

    // Esc reverts back to hiragana (Composing, not Converting)
    eng.handle_escape();
    assert!(!eng.is_converting());
    assert_eq!(eng.displayed_buffer, "わたしはがっこうにいきます");

    // Tab again + Enter commits cleanly
    eng.handle_tab();
    assert!(eng.is_converting());
    eng.handle_enter();
    assert!(!eng.is_converting());
}
