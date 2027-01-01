//! Unit tests for the AI Bilingual Writing Coach module.

use ginkey::core::ai_coach::{
    build_request_spec, estimate_cost_milli_vnd, extract_response_text, extract_token_usage,
    format_vnd, is_sensitive_app, parse_ai_suggestion, parse_history_json, AiCoachConfig,
    AiSuggestion, AiUsageStats, SentenceTracker, MODEL_PRESETS,
};
use ginkey::core::snippets::{
    default_snippets, match_snippet_suffix, match_snippet_with_telex, snippets_from_json,
    snippets_to_json,
};
use ginkey::miniapps::jp_vocab::{
    vocab_add, vocab_delete, vocab_from_json, vocab_to_json, vocab_update, VocabEntry,
};

#[test]
fn test_ai_coach_default_config_uses_cheapest_fast_model() {
    let cfg = AiCoachConfig::default();
    assert!(cfg.enabled);
    assert!(cfg.click_through);
    assert!(cfg.always_on_top);
    assert!(cfg.jp_vocab_enabled);
    assert_eq!(cfg.switch_hotkey, "alt_space");
    assert!(cfg.jp_sentence_mode);
    assert_eq!(cfg.provider, "gemini");
    assert_eq!(cfg.model, "gemini-2.5-flash-lite");
    assert!(!MODEL_PRESETS.is_empty());
    assert_eq!(MODEL_PRESETS[0].provider, "gemini");
    assert_eq!(MODEL_PRESETS[0].model, "gemini-2.5-flash-lite");
}

#[test]
fn test_ai_coach_config_json_roundtrip() {
    let cfg = AiCoachConfig {
        enabled: false,
        provider: "openai".to_string(),
        api_key: "sk-test-\"quote\"\\slash".to_string(),
        model: "gpt-5-nano".to_string(),
        base_url: "https://custom.example.com/v1/chat/completions".to_string(),
        click_through: false,
        always_on_top: false,
        output_mode: "en".to_string(),
        opacity: 115,
        vocab_interval_sec: 90,
        monthly_budget_vnd: 10000,
        jp_vocab_enabled: false,
        switch_hotkey: "alt_shift_space".to_string(),
        jp_sentence_mode: false,
    };
    let json = cfg.to_json();
    let parsed = AiCoachConfig::from_json(&json);
    assert_eq!(parsed, cfg);
}

#[test]
fn test_sentence_tracker_triggers_filters_and_resets() {
    let mut tr = SentenceTracker::new();

    // Accumulate words + backspaces
    assert_eq!(tr.apply_action(0, "hom nay "), None);
    assert_eq!(tr.apply_action(0, "toi "), None);
    assert_eq!(tr.apply_action(0, "lam "), None);
    assert_eq!(tr.apply_action(2, "m "), None);
    assert_eq!(
        tr.apply_action(0, "viec."),
        Some("hom nay toi lam viec.".to_string())
    );

    // Deduplicate identical consecutive sentence
    assert_eq!(tr.apply_action(0, "hom nay toi lam viec."), None);

    // Too short / single word skipped
    assert_eq!(tr.apply_action(0, "ok."), None);

    // URL skipped
    assert_eq!(tr.apply_action(0, "https://example.com/test."), None);

    // Windows path skipped
    assert_eq!(tr.apply_action(0, "C:\\Users\\test\\file."), None);

    // Enter triggers Japanese sentence (>= 4 chars)
    assert_eq!(tr.apply_action(0, "明日の会議"), None);
    assert_eq!(tr.on_enter(), Some("明日の会議".to_string()));

    // Reset clears buffer
    assert_eq!(tr.apply_action(0, "unfinished sentence"), None);
    tr.on_reset();
    assert_eq!(tr.on_enter(), None);
}

#[test]
fn test_build_request_spec_all_providers() {
    let mut cfg = AiCoachConfig {
        api_key: "AIzaTestKey".to_string(),
        ..Default::default()
    };

    // Gemini
    let g = build_request_spec(&cfg, "Hôm nay họp lúc mấy giờ?").unwrap();
    assert_eq!(g.host, "generativelanguage.googleapis.com");
    assert_eq!(g.port, 443);
    assert!(g.use_https);
    assert!(g.path.contains("gemini-2.5-flash-lite:generateContent"));
    assert!(g.headers.iter().any(|(k, v)| k == "x-goog-api-key" && v == "AIzaTestKey"));
    assert!(g.body.contains("Hôm nay họp lúc mấy giờ?"));
    assert!(g.body.contains("\"thinkingBudget\":0"));

    // OpenAI
    cfg.provider = "openai".to_string();
    cfg.model = "gpt-5-nano".to_string();
    let o = build_request_spec(&cfg, "Check this.").unwrap();
    assert_eq!(o.host, "api.openai.com");
    assert_eq!(o.path, "/v1/chat/completions");
    assert!(o.headers.iter().any(|(k, v)| k == "Authorization" && v == "Bearer AIzaTestKey"));

    // Groq
    cfg.provider = "groq".to_string();
    cfg.model = "openai/gpt-oss-20b".to_string();
    let q = build_request_spec(&cfg, "Check this.").unwrap();
    assert_eq!(q.host, "api.groq.com");
    assert_eq!(q.path, "/openai/v1/chat/completions");

    // OpenRouter
    cfg.provider = "openrouter".to_string();
    let r = build_request_spec(&cfg, "Check this.").unwrap();
    assert_eq!(r.host, "openrouter.ai");
    assert_eq!(r.path, "/api/v1/chat/completions");

    // Custom base_url
    cfg.provider = "custom".to_string();
    cfg.base_url = "http://localhost:11434/v1/chat/completions".to_string();
    let c = build_request_spec(&cfg, "Check this.").unwrap();
    assert!(!c.use_https);
    assert_eq!(c.host, "localhost");
    assert_eq!(c.port, 11434);
    assert_eq!(c.path, "/v1/chat/completions");
}

#[test]
fn test_extract_response_text_and_parse_suggestion() {
    let gemini_resp = r#"{
      "candidates": [{
        "content": {
          "parts": [{
            "text": "EN: What time is today's meeting?\nJP: \u4eca\u65e5\u306e\u4f1a\u8b70\u306f\u4f55\u6642\u3067\u3059\u304b\u3002"
          }]
        }
      }]
    }"#;
    let raw = extract_response_text("gemini", gemini_resp).unwrap();
    let sug = parse_ai_suggestion("Hôm nay họp lúc mấy giờ?", "gemini-2.5-flash-lite", &raw);
    assert_eq!(sug.en, "What time is today's meeting?");
    assert_eq!(sug.jp, "今日の会議は何時ですか。");
    assert_eq!(sug.status, "ready");

    let openai_resp = r#"{
      "choices": [{
        "message": {
          "role": "assistant",
          "content": "- EN: I will check the spec today.\n- IPA: /aɪ wɪl tʃɛk ðə spɛk təˈdeɪ/\n- JP: 本日中に仕様を確認いたします。"
        }
      }]
    }"#;
    let raw2 = extract_response_text("openai", openai_resp).unwrap();
    let mut sug2 = parse_ai_suggestion("nay check spec", "gpt-5-nano", &raw2);
    sug2.last_milli_vnd = 420;
    assert_eq!(sug2.en, "I will check the spec today.");
    assert_eq!(sug2.ipa, "/aɪ wɪl tʃɛk ðə spɛk təˈdeɪ/");
    assert_eq!(sug2.jp, "本日中に仕様を確認いたします。");

    // Roundtrip AiSuggestion JSON
    let json = sug2.to_json();
    let round = AiSuggestion::from_json(&json);
    assert_eq!(round.en, sug2.en);
    assert_eq!(round.ipa, sug2.ipa);
    assert_eq!(round.jp, sug2.jp);
    assert_eq!(round.last_milli_vnd, 420);
    assert_eq!(round.model, "gpt-5-nano");
    assert_eq!(round.status, "ready");
}

#[test]
fn test_gemini_thought_part_ignored_and_sensitive_apps() {
    let gemini_with_thought = r#"{
      "candidates": [{
        "content": {
          "parts": [
            { "thought": true, "text": "Thinking about translation..." },
            { "text": "EN: Let's review this tomorrow.\nJP: 明日こちらを確認しましょう。" }
          ]
        }
      }]
    }"#;
    let raw = extract_response_text("gemini", gemini_with_thought).unwrap();
    let sug = parse_ai_suggestion("mai review", "gemini-3.5-flash-lite", &raw);
    assert_eq!(sug.en, "Let's review this tomorrow.");
    assert_eq!(sug.jp, "明日こちらを確認しましょう。");

    assert!(is_sensitive_app("1password.exe"));
    assert!(is_sensitive_app("Bitwarden.exe"));
    assert!(is_sensitive_app("keepassxc.exe"));
    assert!(is_sensitive_app("powershell.exe"));
    assert!(is_sensitive_app("windowsterminal.exe"));
    assert!(is_sensitive_app("cmd.exe"));
    assert!(!is_sensitive_app("notepad.exe"));
    assert!(!is_sensitive_app("code.exe"));
}

#[test]
fn test_sentence_tracker_passthrough_backspace_and_ctrl_backspace() {
    let mut tr = SentenceTracker::new();
    assert_eq!(tr.apply_action(0, "hiện tại có chayju "), None);
    // Simulate 7 passthrough Backspaces (deleting "chayju ")
    for _ in 0..7 {
        assert_eq!(tr.apply_action(1, ""), None);
    }
    assert_eq!(
        tr.apply_action(0, "chạy không."),
        Some("hiện tại có chạy không.".to_string())
    );

    // Ctrl+Backspace deletes last word
    assert_eq!(tr.apply_action(0, "hôm nay đi làm "), None);
    tr.delete_last_word();
    assert_eq!(
        tr.apply_action(0, "chơi."),
        Some("hôm nay đi chơi.".to_string())
    );
}

#[test]
fn test_vnd_usage_estimation_formatting_and_stats() {
    // 2.5-flash-lite: $0.10/1M in, $0.40/1M out, 25,500 VND/USD
    // 1,000,000 in + 1,000,000 out = $0.50 = 12,750 VND = 12,750,000 milli-VND
    let mv = estimate_cost_milli_vnd("gemini-2.5-flash-lite", 1_000_000, 1_000_000);
    assert_eq!(mv, 12_750_000);

    assert_eq!(format_vnd(0), "0đ");
    assert_eq!(format_vnd(400), "~0.4đ");
    assert_eq!(format_vnd(25_400), "~25đ");
    assert_eq!(format_vnd(1_250_000), "~1,250đ");

    let gem_json = r#"{"usageMetadata":{"promptTokenCount":120,"candidatesTokenCount":35}}"#;
    assert_eq!(extract_token_usage("gemini", gem_json, 300, 60), (120, 35));

    let oai_json = r#"{"usage":{"prompt_tokens":90,"completion_tokens":22}}"#;
    assert_eq!(extract_token_usage("openai", oai_json, 300, 60), (90, 22));

    // Fallback when usage missing
    assert_eq!(extract_token_usage("gemini", "{}", 90, 30), (30, 10));

    let mut stats = AiUsageStats::default();
    stats.record("gemini-2.5-flash-lite", 1000, 200);
    let json = stats.to_json();
    let parsed = AiUsageStats::from_json(&json);
    assert_eq!(parsed, stats);
    assert_eq!(parsed.total_requests, 1);
}

#[test]
fn test_snippets_roundtrip_and_matching() {
    let items = default_snippets();
    let json = snippets_to_json(&items);
    let parsed = snippets_from_json(&json);
    assert_eq!(parsed, items);

    assert_eq!(
        match_snippet_suffix(";ty", &items),
        Some((3, "Thank you very much!".to_string()))
    );
    assert_eq!(
        match_snippet_suffix("hello ;ots", &items),
        Some((4, "お疲れ様です。".to_string()))
    );
    // Must not match inside another word
    assert_eq!(match_snippet_suffix("abc;ty", &items), None);

    // Telex-transformed trigger ";ots" -> ";ót" still matches!
    assert_eq!(
        match_snippet_with_telex("hello ;ót", "ots", "ót", &items),
        Some((3, "お疲れ様です。".to_string()))
    );
}

#[test]
fn test_parse_history_json_multiline() {
    let raw = r#"[
      {
        "source": "xin chao.",
        "en": "Hello.",
        "ipa": "/həˈloʊ/",
        "jp": "こんにちは。",
        "model": "gemini-3.5-flash-lite",
        "status": "ready",
        "error": "",
        "last_milli_vnd": 100,
        "updated_at": 123456
      },
      {
        "source": "tam biet.",
        "en": "Goodbye.",
        "ipa": "/ɡʊdˈbaɪ/",
        "jp": "さようなら。",
        "model": "gemini-3.5-flash-lite",
        "status": "ready",
        "error": "",
        "last_milli_vnd": 110,
        "updated_at": 123457
      }
    ]"#;
    let items = parse_history_json(raw);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].en, "Hello.");
    assert_eq!(items[1].jp, "さようなら。");
}

#[test]
fn test_jp_vocab_crud_and_json_roundtrip() {
    let mut entries = vec![VocabEntry {
        word: "進捗".to_string(),
        reading: "しんちょく".to_string(),
        meaning: "Tiến độ".to_string(),
        tag: "N2 · IT".to_string(),
    }];

    // Reject empty word
    assert!(!vocab_add(
        &mut entries,
        VocabEntry {
            word: "   ".to_string(),
            reading: "".to_string(),
            meaning: "".to_string(),
            tag: "".to_string(),
        }
    ));

    // Add valid entry
    assert!(vocab_add(
        &mut entries,
        VocabEntry {
            word: "仕様書".to_string(),
            reading: "しようしょ".to_string(),
            meaning: "Tài liệu \"Spec\"".to_string(),
            tag: "IT".to_string(),
        }
    ));
    assert_eq!(entries.len(), 2);

    // Update
    assert!(vocab_update(
        &mut entries,
        1,
        VocabEntry {
            word: "仕様書".to_string(),
            reading: "しようしょ".to_string(),
            meaning: "Đặc tả kỹ thuật".to_string(),
            tag: "N2 · BrSE".to_string(),
        }
    ));
    assert_eq!(entries[1].meaning, "Đặc tả kỹ thuật");

    // JSON roundtrip
    let json = vocab_to_json(&entries);
    let parsed = vocab_from_json(&json);
    assert_eq!(parsed, entries);

    // Delete
    assert!(vocab_delete(&mut entries, 0));
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].word, "仕様書");
    assert!(!vocab_delete(&mut entries, 99));
}
