//! Text Snippet / Macro expansion module (e.g. ";ty" -> "Thank you very much!").

use crate::core::ai_coach::{data_dir, extract_json_string_field, json_escape};
use std::fs;
use std::path::PathBuf;

pub fn snippets_path() -> PathBuf {
    data_dir().join("snippets.json")
}

pub fn default_snippets() -> Vec<(String, String)> {
    vec![
        (";ty".to_string(), "Thank you very much!".to_string()),
        (";ots".to_string(), "お疲れ様です。".to_string()),
        (";yor".to_string(), "よろしくお願いいたします。".to_string()),
        (";ack".to_string(), "承知いたしました。".to_string()),
        (";ok".to_string(), "了解しました。".to_string()),
    ]
}

pub fn snippets_to_json(items: &[(String, String)]) -> String {
    let mut out = String::from("[\n");
    for (i, (trigger, expansion)) in items.iter().enumerate() {
        let comma = if i + 1 < items.len() { "," } else { "" };
        out.push_str(&format!(
            "  {{\"trigger\": \"{}\", \"text\": \"{}\"}}{}\n",
            json_escape(trigger),
            json_escape(expansion),
            comma
        ));
    }
    out.push_str("]\n");
    out
}

pub fn snippets_from_json(s: &str) -> Vec<(String, String)> {
    let mut res = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut depth = 0i32;
    let mut obj_start: Option<usize> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    obj_start = Some(i);
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(start) = obj_start.take() {
                        let obj = &s[start..=i];
                        let trigger = extract_json_string_field(obj, "trigger").unwrap_or_default();
                        let text = extract_json_string_field(obj, "text").unwrap_or_default();
                        if !trigger.trim().is_empty() && !text.is_empty() {
                            res.push((trigger.trim().to_string(), text));
                        }
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    res
}

pub fn load_snippets_or_init() -> Vec<(String, String)> {
    let path = snippets_path();
    if let Ok(content) = fs::read_to_string(&path) {
        let parsed = snippets_from_json(&content);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    let def = default_snippets();
    let _ = save_snippets(&def);
    def
}

pub fn save_snippets(items: &[(String, String)]) -> std::io::Result<()> {
    let path = snippets_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, snippets_to_json(items))?;
    fs::rename(&tmp, &path)
}

/// Check if `buf` ends with a snippet trigger (bounded by start-of-string or whitespace).
/// Returns `(backspaces_needed, expansion_text)`.
pub fn match_snippet_suffix(buf: &str, snippets: &[(String, String)]) -> Option<(usize, String)> {
    for (trigger, expansion) in snippets {
        if trigger.is_empty() {
            continue;
        }
        if buf.ends_with(trigger.as_str()) {
            let prefix_len = buf.len() - trigger.len();
            let valid_boundary = prefix_len == 0
                || buf[..prefix_len]
                    .chars()
                    .last()
                    .map(|c| c.is_whitespace())
                    .unwrap_or(true);
            if valid_boundary {
                return Some((trigger.chars().count(), expansion.clone()));
            }
        }
    }
    None
}

/// Match snippet suffix even when Vietnamese Telex transformed the active word (e.g. ";ots" -> ";ót").
pub fn match_snippet_with_telex(
    displayed_buf: &str,
    raw_word: &str,
    displayed_word: &str,
    snippets: &[(String, String)],
) -> Option<(usize, String)> {
    if let Some(hit) = match_snippet_suffix(displayed_buf, snippets) {
        return Some(hit);
    }
    if !raw_word.is_empty() && displayed_buf.ends_with(displayed_word) {
        let prefix = &displayed_buf[..displayed_buf.len() - displayed_word.len()];
        let raw_candidate = format!("{}{}", prefix, raw_word);
        if let Some((raw_bs, expansion)) = match_snippet_suffix(&raw_candidate, snippets) {
            let screen_bs = raw_bs.saturating_sub(raw_word.chars().count()) + displayed_word.chars().count();
            return Some((screen_bs, expansion));
        }
    }
    None
}
