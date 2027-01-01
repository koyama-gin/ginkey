//! AI Bilingual Writing Coach (EN/JP natural & grammatical suggestions) + WinHTTP client.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelPreset {
    pub id: &'static str,
    pub provider: &'static str,
    pub model: &'static str,
    pub label: &'static str,
}

pub const MODEL_PRESETS: &[ModelPreset] = &[
    ModelPreset {
        id: "gemini_25_lite",
        provider: "gemini",
        model: "gemini-2.5-flash-lite",
        label: "Gemini 2.5 Flash-Lite (Mặc định · Rẻ & Nhanh $0.10/1M)",
    },
    ModelPreset {
        id: "gemini_25_flash",
        provider: "gemini",
        model: "gemini-2.5-flash",
        label: "Gemini 2.5 Flash",
    },
    ModelPreset {
        id: "openai_nano",
        provider: "openai",
        model: "gpt-5-nano",
        label: "OpenAI GPT-5 Nano (Rẻ & Nhanh)",
    },
    ModelPreset {
        id: "groq_oss20b",
        provider: "groq",
        model: "openai/gpt-oss-20b",
        label: "Groq GPT-OSS 20B (Siêu nhanh LPU)",
    },
    ModelPreset {
        id: "openrouter_lite",
        provider: "openrouter",
        model: "google/gemini-2.5-flash-lite",
        label: "OpenRouter: Gemini 2.5 Flash-Lite",
    },
];

pub fn is_sensitive_app(app: &str) -> bool {
    matches!(
        app.trim().to_ascii_lowercase().as_str(),
        "1password.exe"
            | "bitwarden.exe"
            | "keepass.exe"
            | "keepassxc.exe"
            | "enpass.exe"
            | "lastpass.exe"
            | "dashlane.exe"
            | "cmd.exe"
            | "powershell.exe"
            | "pwsh.exe"
            | "windowsterminal.exe"
            | "putty.exe"
            | "mstsc.exe"
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiCoachConfig {
    pub enabled: bool,
    pub provider: String,
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub click_through: bool,
    pub always_on_top: bool,
    pub output_mode: String,
    pub opacity: u8,
    pub vocab_interval_sec: u64,
    pub monthly_budget_vnd: u64,
    pub jp_vocab_enabled: bool,
    pub switch_hotkey: String,
    pub jp_sentence_mode: bool,
}

impl Default for AiCoachConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            provider: "gemini".to_string(),
            api_key: String::new(),
            model: "gemini-2.5-flash-lite".to_string(),
            base_url: String::new(),
            click_through: true,
            always_on_top: true,
            output_mode: "both".to_string(),
            opacity: 185,
            vocab_interval_sec: 60,
            monthly_budget_vnd: 5000,
            jp_vocab_enabled: true,
            switch_hotkey: "alt_space".to_string(),
            jp_sentence_mode: true,
        }
    }
}

pub fn data_dir() -> PathBuf {
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        if !home.trim().is_empty() {
            let new_dir = PathBuf::from(&home).join(".ginkey");
            let legacy_dir = PathBuf::from(&home).join(".trikey_win11");
            if !new_dir.exists() && legacy_dir.exists() && fs::create_dir_all(&new_dir).is_ok() {
                for fname in [
                    "ai_coach.json",
                    "jp_vocab.json",
                    "snippets.json",
                    "ai_usage.json",
                    "ai_history.json",
                ] {
                    let src = legacy_dir.join(fname);
                    let dst = new_dir.join(fname);
                    if src.exists() && !dst.exists() {
                        let _ = fs::copy(&src, &dst);
                    }
                }
            }
            return new_dir;
        }
    }
    PathBuf::from(".")
}

pub fn write_atomic_retry(path: &std::path::Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, content)?;
    for attempt in 0..5 {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(_) if attempt < 4 => {
                thread::sleep(std::time::Duration::from_millis(15));
            }
            Err(_) => break,
        }
    }
    let res = fs::write(path, content);
    let _ = fs::remove_file(&tmp);
    res
}

pub fn config_path() -> PathBuf {
    data_dir().join("ai_coach.json")
}

pub fn suggestion_path() -> PathBuf {
    data_dir().join("ai_suggestion.json")
}

pub fn history_path() -> PathBuf {
    data_dir().join("ai_history.json")
}

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

pub fn json_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            match chars[i + 1] {
                '"' => {
                    out.push('"');
                    i += 2;
                    continue;
                }
                '\\' => {
                    out.push('\\');
                    i += 2;
                    continue;
                }
                '/' => {
                    out.push('/');
                    i += 2;
                    continue;
                }
                'n' => {
                    out.push('\n');
                    i += 2;
                    continue;
                }
                'r' => {
                    out.push('\r');
                    i += 2;
                    continue;
                }
                't' => {
                    out.push('\t');
                    i += 2;
                    continue;
                }
                'u' if i + 5 < chars.len() => {
                    let hex: String = chars[i + 2..i + 6].iter().collect();
                    if let Ok(code) = u16::from_str_radix(&hex, 16) {
                        if (0xD800..=0xDBFF).contains(&code)
                            && i + 11 < chars.len()
                            && chars[i + 6] == '\\'
                            && chars[i + 7] == 'u'
                        {
                            let hex2: String = chars[i + 8..i + 12].iter().collect();
                            if let Ok(low) = u16::from_str_radix(&hex2, 16) {
                                if (0xDC00..=0xDFFF).contains(&low) {
                                    let combined = 0x10000
                                        + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                    if let Some(c) = char::from_u32(combined) {
                                        out.push(c);
                                        i += 12;
                                        continue;
                                    }
                                }
                            }
                        }
                        if let Some(c) = char::from_u32(code as u32) {
                            out.push(c);
                            i += 6;
                            continue;
                        }
                    }
                }
                _ => {}
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn find_json_key_value_start(json: &str, key: &str) -> Option<usize> {
    let needle = format!("\"{}\"", key);
    let mut search_from = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    let bytes = json.as_bytes();

    // Scan while tracking string literals so we match actual object keys
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            if json[i..].starts_with(&needle) {
                let after_key = i + needle.len();
                let rest = &json[after_key..];
                let trimmed_len = rest.len() - rest.trim_start().len();
                let after_ws = after_key + trimmed_len;
                if json.as_bytes().get(after_ws) == Some(&b':') {
                    let val_rest = &json[after_ws + 1..];
                    let val_ws = val_rest.len() - val_rest.trim_start().len();
                    return Some(after_ws + 1 + val_ws);
                }
            }
            in_str = true;
        }
        let _ = search_from;
        search_from = i;
        i += 1;
    }
    None
}

pub fn extract_json_string_field(json: &str, key: &str) -> Option<String> {
    let start = find_json_key_value_start(json, key)?;
    let bytes = json.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut i = start + 1;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
        } else if b == b'\\' {
            escaped = true;
        } else if b == b'"' {
            return Some(json_unescape(&json[start + 1..i]));
        }
        i += 1;
    }
    None
}

pub fn extract_last_json_string_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let mut offset = 0usize;
    let mut last_val: Option<String> = None;
    while offset < json.len() {
        let slice = &json[offset..];
        let Some(rel) = slice.find(&needle) else { break };
        if let Some(val) = extract_json_string_field(&json[offset + rel..], key) {
            last_val = Some(val);
        }
        offset += rel + needle.len();
    }
    last_val
}

pub fn extract_json_bool_field(json: &str, key: &str) -> Option<bool> {
    let start = find_json_key_value_start(json, key)?;
    let rest = &json[start..];
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

pub fn extract_json_u64_field(json: &str, key: &str) -> Option<u64> {
    let start = find_json_key_value_start(json, key)?;
    let rest = &json[start..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<u64>().ok()
    }
}

impl AiCoachConfig {
    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"enabled\": {},\n  \"provider\": \"{}\",\n  \"api_key\": \"{}\",\n  \"model\": \"{}\",\n  \"base_url\": \"{}\",\n  \"click_through\": {},\n  \"always_on_top\": {},\n  \"output_mode\": \"{}\",\n  \"opacity\": {},\n  \"vocab_interval_sec\": {},\n  \"monthly_budget_vnd\": {},\n  \"jp_vocab_enabled\": {},\n  \"switch_hotkey\": \"{}\",\n  \"jp_sentence_mode\": {}\n}}\n",
            self.enabled,
            json_escape(&self.provider),
            json_escape(&self.api_key),
            json_escape(&self.model),
            json_escape(&self.base_url),
            self.click_through,
            self.always_on_top,
            json_escape(&self.output_mode),
            self.opacity,
            self.vocab_interval_sec,
            self.monthly_budget_vnd,
            self.jp_vocab_enabled,
            json_escape(&self.switch_hotkey),
            self.jp_sentence_mode,
        )
    }

    pub fn from_json(s: &str) -> Self {
        let mut cfg = Self::default();
        if let Some(v) = extract_json_bool_field(s, "enabled") {
            cfg.enabled = v;
        }
        if let Some(v) = extract_json_string_field(s, "provider") {
            if !v.trim().is_empty() {
                cfg.provider = v.trim().to_ascii_lowercase();
            }
        }
        if let Some(v) = extract_json_string_field(s, "api_key") {
            cfg.api_key = v.trim().to_string();
        }
        if let Some(v) = extract_json_string_field(s, "model") {
            if !v.trim().is_empty() {
                cfg.model = v.trim().to_string();
            }
        }
        if let Some(v) = extract_json_string_field(s, "base_url") {
            cfg.base_url = v.trim().to_string();
        }
        if let Some(v) = extract_json_bool_field(s, "click_through") {
            cfg.click_through = v;
        }
        if let Some(v) = extract_json_bool_field(s, "always_on_top") {
            cfg.always_on_top = v;
        }
        if let Some(v) = extract_json_string_field(s, "output_mode") {
            let m = v.trim().to_ascii_lowercase();
            if matches!(m.as_str(), "both" | "en" | "jp") {
                cfg.output_mode = m;
            }
        }
        if let Some(v) = extract_json_u64_field(s, "opacity") {
            cfg.opacity = v.clamp(80, 255) as u8;
        }
        if let Some(v) = extract_json_u64_field(s, "vocab_interval_sec") {
            if v >= 5 {
                cfg.vocab_interval_sec = v;
            }
        }
        if let Some(v) = extract_json_u64_field(s, "monthly_budget_vnd") {
            cfg.monthly_budget_vnd = v;
        }
        if let Some(v) = extract_json_bool_field(s, "jp_vocab_enabled") {
            cfg.jp_vocab_enabled = v;
        }
        if let Some(v) = extract_json_string_field(s, "switch_hotkey") {
            let k = v.trim().to_ascii_lowercase();
            if matches!(k.as_str(), "alt_space" | "alt_shift_space" | "shift_space" | "ctrl_alt_m") {
                cfg.switch_hotkey = k;
            }
        }
        if let Some(v) = extract_json_bool_field(s, "jp_sentence_mode") {
            cfg.jp_sentence_mode = v;
        }
        cfg
    }

    pub fn load_or_create() -> Self {
        let path = config_path();
        if let Ok(content) = fs::read_to_string(&path) {
            return Self::from_json(&content);
        }
        let def = Self::default();
        let _ = def.save();
        def
    }

    pub fn save(&self) -> std::io::Result<()> {
        write_atomic_retry(&config_path(), &self.to_json())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequestSpec {
    pub host: String,
    pub port: u16,
    pub path: String,
    pub use_https: bool,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

pub fn parse_url(url: &str) -> Option<(bool, String, u16, String)> {
    let trimmed = url.trim();
    let (use_https, rest, default_port) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r, 443u16)
    } else {
        let r = trimmed.strip_prefix("http://")?;
        (false, r, 80u16)
    };

    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if host_port.is_empty() {
        return None;
    }
    let (host, port) = match host_port.rfind(':') {
        Some(idx) => {
            let p = host_port[idx + 1..].parse::<u16>().ok()?;
            (&host_port[..idx], p)
        }
        None => (host_port, default_port),
    };
    Some((use_https, host.to_string(), port, path.to_string()))
}

pub fn build_request_spec(cfg: &AiCoachConfig, sentence: &str) -> Result<HttpRequestSpec, String> {
    let api_key = cfg.api_key.trim();
    if api_key.is_empty() {
        return Err("Chưa có API Key".to_string());
    }

    let prompt = match cfg.output_mode.trim().to_ascii_lowercase().as_str() {
        "en" => format!(
            "You are a concise English writing coach.\n\
             For the user's input (Vietnamese, English, Japanese, or mixed), \
             provide the most natural, grammatically correct English AND its IPA pronunciation.\n\
             Reply with EXACTLY 2 plain lines (no markdown, no bullets, no explanations):\n\
             EN: <natural English>\n\
             IPA: <IPA pronunciation of the English sentence>\n\n\
             Input: {}",
            sentence
        ),
        "jp" => format!(
            "You are a concise Japanese writing coach.\n\
             For the user's input (Vietnamese, English, Japanese, or mixed), \
             provide the most natural polite Japanese.\n\
             Reply with EXACTLY 1 plain line (no markdown, no bullets, no explanations):\n\
             JP: <natural polite Japanese>\n\n\
             Input: {}",
            sentence
        ),
        _ => format!(
            "You are a concise bilingual English and Japanese writing coach.\n\
             For the user's input (which may be Vietnamese, English, Japanese, or mixed), \
             provide the most natural, grammatically correct English, its IPA pronunciation, AND natural polite Japanese.\n\
             Reply with EXACTLY 3 plain lines (no markdown, no bullets, no explanations):\n\
             EN: <natural English>\n\
             IPA: <IPA pronunciation of the English sentence>\n\
             JP: <natural polite Japanese>\n\n\
             Input: {}",
            sentence
        ),
    };

    let prov = cfg.provider.trim().to_ascii_lowercase();
    if prov == "gemini" {
        let default_url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
            cfg.model.trim()
        );
        let url = if cfg.base_url.trim().is_empty() {
            default_url
        } else {
            cfg.base_url.trim().to_string()
        };
        let (use_https, host, port, path) =
            parse_url(&url).ok_or_else(|| "URL Gemini không hợp lệ".to_string())?;
        let body = format!(
            "{{\"contents\":[{{\"parts\":[{{\"text\":\"{}\"}}]}}],\"generationConfig\":{{\"temperature\":0.2,\"maxOutputTokens\":200,\"thinkingConfig\":{{\"thinkingBudget\":0}}}}}}",
            json_escape(&prompt)
        );
        return Ok(HttpRequestSpec {
            host,
            port,
            path,
            use_https,
            headers: vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                ("x-goog-api-key".to_string(), api_key.to_string()),
            ],
            body,
        });
    }

    let endpoint = if !cfg.base_url.trim().is_empty() {
        cfg.base_url.trim().to_string()
    } else {
        match prov.as_str() {
            "openai" => "https://api.openai.com/v1/chat/completions".to_string(),
            "groq" => "https://api.groq.com/openai/v1/chat/completions".to_string(),
            "openrouter" => "https://openrouter.ai/api/v1/chat/completions".to_string(),
            _ => return Err("Provider custom cần base_url".to_string()),
        }
    };

    let (use_https, host, port, path) =
        parse_url(&endpoint).ok_or_else(|| "URL endpoint không hợp lệ".to_string())?;
    let body = format!(
        "{{\"model\":\"{}\",\"messages\":[{{\"role\":\"user\",\"content\":\"{}\"}}],\"temperature\":0.2,\"max_tokens\":200}}",
        json_escape(cfg.model.trim()),
        json_escape(&prompt)
    );
    Ok(HttpRequestSpec {
        host,
        port,
        path,
        use_https,
        headers: vec![
            ("Content-Type".to_string(), "application/json".to_string()),
            ("Authorization".to_string(), format!("Bearer {}", api_key)),
        ],
        body,
    })
}

pub fn extract_response_text(provider: &str, response_body: &str) -> Result<String, String> {
    let prov = provider.trim().to_ascii_lowercase();
    if prov == "gemini" {
        if let Some(pos) = response_body.find("\"candidates\"") {
            if let Some(txt) = extract_last_json_string_field(&response_body[pos..], "text") {
                return Ok(txt);
            }
        }
        if let Some(txt) = extract_last_json_string_field(response_body, "text") {
            return Ok(txt);
        }
    } else {
        if let Some(pos) = response_body.find("\"choices\"") {
            if let Some(txt) = extract_json_string_field(&response_body[pos..], "content") {
                return Ok(txt);
            }
        }
        if let Some(txt) = extract_json_string_field(response_body, "content") {
            return Ok(txt);
        }
    }

    if let Some(err) = extract_json_string_field(response_body, "message") {
        let short: String = err.chars().take(120).collect();
        return Err(short);
    }
    Err("Không đọc được phản hồi từ AI".to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AiSuggestion {
    pub source: String,
    pub en: String,
    pub ipa: String,
    pub jp: String,
    pub model: String,
    pub status: String,
    pub error: String,
    pub last_milli_vnd: u64,
    pub updated_at: u64,
}

fn clean_suggestion_line(line: &str) -> String {
    line.trim()
        .trim_start_matches('-')
        .trim_start_matches('*')
        .trim()
        .trim_matches('`')
        .trim()
        .to_string()
}

pub fn parse_ai_suggestion(source: &str, model: &str, raw: &str) -> AiSuggestion {
    let mut en = String::new();
    let mut ipa = String::new();
    let mut jp = String::new();
    for line in raw.lines() {
        let cleaned = clean_suggestion_line(line);
        let upper = cleaned.to_ascii_uppercase();
        if upper.starts_with("EN:") || upper.starts_with("EN：") {
            let idx = cleaned.find(':').or_else(|| cleaned.find('：')).unwrap_or(2);
            let skip = if cleaned[idx..].starts_with('：') { '：'.len_utf8() } else { 1 };
            en = cleaned[idx + skip..].trim().to_string();
        } else if upper.starts_with("IPA:") || upper.starts_with("IPA：") {
            let idx = cleaned.find(':').or_else(|| cleaned.find('：')).unwrap_or(3);
            let skip = if cleaned[idx..].starts_with('：') { '：'.len_utf8() } else { 1 };
            ipa = cleaned[idx + skip..].trim().to_string();
        } else if upper.starts_with("JP:") || upper.starts_with("JP：") {
            let idx = cleaned.find(':').or_else(|| cleaned.find('：')).unwrap_or(2);
            let skip = if cleaned[idx..].starts_with('：') { '：'.len_utf8() } else { 1 };
            jp = cleaned[idx + skip..].trim().to_string();
        }
    }

    if en.is_empty() && jp.is_empty() {
        en = raw.trim().lines().next().unwrap_or("").trim().to_string();
    }

    AiSuggestion {
        source: source.to_string(),
        en,
        ipa,
        jp,
        model: model.to_string(),
        status: "ready".to_string(),
        error: String::new(),
        last_milli_vnd: 0,
        updated_at: now_unix_ms(),
    }
}

impl AiSuggestion {
    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"source\": \"{}\",\n  \"en\": \"{}\",\n  \"ipa\": \"{}\",\n  \"jp\": \"{}\",\n  \"model\": \"{}\",\n  \"status\": \"{}\",\n  \"error\": \"{}\",\n  \"last_milli_vnd\": {},\n  \"updated_at\": {}\n}}\n",
            json_escape(&self.source),
            json_escape(&self.en),
            json_escape(&self.ipa),
            json_escape(&self.jp),
            json_escape(&self.model),
            json_escape(&self.status),
            json_escape(&self.error),
            self.last_milli_vnd,
            self.updated_at,
        )
    }

    pub fn from_json(s: &str) -> Self {
        Self {
            source: extract_json_string_field(s, "source").unwrap_or_default(),
            en: extract_json_string_field(s, "en").unwrap_or_default(),
            ipa: extract_json_string_field(s, "ipa").unwrap_or_default(),
            jp: extract_json_string_field(s, "jp").unwrap_or_default(),
            model: extract_json_string_field(s, "model").unwrap_or_default(),
            status: extract_json_string_field(s, "status").unwrap_or_default(),
            error: extract_json_string_field(s, "error").unwrap_or_default(),
            last_milli_vnd: extract_json_u64_field(s, "last_milli_vnd").unwrap_or(0),
            updated_at: extract_json_u64_field(s, "updated_at").unwrap_or(0),
        }
    }

    pub fn save_atomic(&self) -> std::io::Result<()> {
        write_atomic_retry(&suggestion_path(), &self.to_json())
    }

    pub fn load() -> Option<Self> {
        let content = fs::read_to_string(suggestion_path()).ok()?;
        Some(Self::from_json(&content))
    }

    pub fn append_history(&self) -> std::io::Result<()> {
        let path = history_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut items = fs::read_to_string(&path)
            .map(|c| parse_history_json(&c))
            .unwrap_or_default();
        items.push(self.clone());
        if items.len() > 50 {
            let drain = items.len() - 50;
            items.drain(0..drain);
        }
        let mut out = String::from("[\n");
        for (i, item) in items.iter().enumerate() {
            let compact = item.to_json().trim().replace('\n', " ");
            let comma = if i + 1 < items.len() { "," } else { "" };
            out.push_str(&format!("  {}{}\n", compact, comma));
        }
        out.push_str("]\n");
        write_atomic_retry(&path, &out)
    }
}

pub fn parse_history_json(s: &str) -> Vec<AiSuggestion> {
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
                        res.push(AiSuggestion::from_json(&s[start..=i]));
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    res
}

#[derive(Debug, Default)]
pub struct SentenceTracker {
    buf: String,
    last_sent: String,
}

impl SentenceTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply_action(&mut self, backspaces: usize, text: &str) -> Option<String> {
        for _ in 0..backspaces {
            self.buf.pop();
        }
        self.buf.push_str(text);

        if self.buf.chars().count() > 360 {
            let trimmed: String = self
                .buf
                .chars()
                .rev()
                .take(240)
                .collect::<Vec<char>>()
                .into_iter()
                .rev()
                .collect();
            self.buf = trimmed;
        }

        if let Some(last) = self.buf.chars().last() {
            if matches!(last, '.' | '!' | '?' | '。' | '！' | '？') {
                return self.take_ready_sentence();
            }
        }
        None
    }

    pub fn on_enter(&mut self) -> Option<String> {
        self.take_ready_sentence()
    }

    pub fn on_reset(&mut self) {
        self.buf.clear();
    }

    pub fn buffer(&self) -> &str {
        &self.buf
    }

    pub fn delete_last_word(&mut self) {
        while self.buf.ends_with(' ') {
            self.buf.pop();
        }
        while let Some(c) = self.buf.chars().last() {
            if c == ' ' {
                break;
            }
            self.buf.pop();
        }
    }

    fn take_ready_sentence(&mut self) -> Option<String> {
        let sentence = self.buf.trim().to_string();
        self.buf.clear();

        if sentence.is_empty() {
            return None;
        }
        let low = sentence.to_ascii_lowercase();
        if low.contains("http://") || low.contains("https://") || low.contains("www.") || sentence.contains(":\\") {
            return None;
        }

        let has_cjk = sentence.chars().any(|c| (c as u32) >= 0x3040);
        let has_alpha = sentence.chars().any(|c| c.is_alphabetic());
        if !has_alpha && !has_cjk {
            return None;
        }

        let char_count = sentence.chars().count();
        if has_cjk {
            if char_count < 4 {
                return None;
            }
        } else if char_count < 6 || !sentence.contains(' ') {
            return None;
        }

        if sentence == self.last_sent {
            return None;
        }
        self.last_sent = sentence.clone();
        Some(sentence)
    }
}

#[cfg(windows)]
fn winhttp_post_json(spec: &HttpRequestSpec) -> Result<String, String> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
        WinHttpSendRequest, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD,
        WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe {
        const WINHTTP_ACCESS_AUTO_PROXY: u32 = 4;
        const MAX_RESP_BYTES: usize = 256 * 1024;
        let agent = wide("Ginkey/1.0");
        let mut h_session = WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_AUTO_PROXY,
            null(),
            null(),
            0,
        );
        if h_session.is_null() {
            h_session = WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                null(),
                null(),
                0,
            );
        }
        if h_session.is_null() {
            return Err("WinHttpOpen thất bại".to_string());
        }
        WinHttpSetTimeouts(h_session, 4000, 4000, 6000, 12000);

        let host_w = wide(&spec.host);
        let h_connect = WinHttpConnect(h_session, host_w.as_ptr(), spec.port, 0);
        if h_connect.is_null() {
            WinHttpCloseHandle(h_session);
            return Err("WinHttpConnect thất bại".to_string());
        }

        let verb_w = wide("POST");
        let path_w = wide(&spec.path);
        let flags = if spec.use_https { WINHTTP_FLAG_SECURE } else { 0 };
        let h_request = WinHttpOpenRequest(
            h_connect,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null_mut(),
            flags,
        );
        if h_request.is_null() {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
            return Err("WinHttpOpenRequest thất bại".to_string());
        }

        for (k, v) in &spec.headers {
            let hdr_w = wide(&format!("{}: {}\r\n", k, v));
            WinHttpAddRequestHeaders(h_request, hdr_w.as_ptr(), u32::MAX, WINHTTP_ADDREQ_FLAG_ADD);
        }

        let body_bytes = spec.body.as_bytes();
        let sent = WinHttpSendRequest(
            h_request,
            null(),
            0,
            body_bytes.as_ptr() as *mut _,
            body_bytes.len() as u32,
            body_bytes.len() as u32,
            0,
        );
        if sent == 0 || WinHttpReceiveResponse(h_request, null_mut()) == 0 {
            WinHttpCloseHandle(h_request);
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
            return Err("Gửi request AI thất bại".to_string());
        }

        let mut status_code: u32 = 0;
        let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            h_request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut u32 as *mut _,
            &mut status_len,
            null_mut(),
        );

        let mut resp = Vec::new();
        loop {
            if resp.len() >= MAX_RESP_BYTES {
                break;
            }
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_request, &mut avail) == 0 || avail == 0 {
                break;
            }
            let to_read = (avail as usize).min(MAX_RESP_BYTES - resp.len()) as u32;
            let mut chunk = vec![0u8; to_read as usize];
            let mut read: u32 = 0;
            if WinHttpReadData(h_request, chunk.as_mut_ptr() as *mut _, to_read, &mut read) == 0 || read == 0 {
                break;
            }
            resp.extend_from_slice(&chunk[..read as usize]);
        }

        WinHttpCloseHandle(h_request);
        WinHttpCloseHandle(h_connect);
        WinHttpCloseHandle(h_session);

        let body_str = String::from_utf8_lossy(&resp).to_string();
        if status_code >= 400 {
            if let Some(msg) = extract_json_string_field(&body_str, "message") {
                let short: String = msg.chars().take(120).collect();
                return Err(format!("HTTP {}: {}", status_code, short));
            }
            return Err(format!("HTTP {}", status_code));
        }
        Ok(body_str)
    }
}

#[cfg(not(windows))]
fn winhttp_post_json(_spec: &HttpRequestSpec) -> Result<String, String> {
    Err("WinHTTP chỉ hỗ trợ trên Windows".to_string())
}

const USD_TO_VND: f64 = 25_500.0;

pub fn model_price_usd_per_1m(model: &str) -> (f64, f64) {
    let m = model.trim().to_ascii_lowercase();
    if m.contains("2.5-flash-lite") {
        (0.10, 0.40)
    } else if m.contains("2.5-flash") || m.contains("3.5-flash-lite") {
        (0.30, 2.50)
    } else if m.contains("3.6-flash") {
        (0.50, 3.00)
    } else if m.contains("gpt-5-nano") || m.contains("gpt-5.4-nano") {
        (0.05, 0.40)
    } else if m.contains("gpt-4.1-nano") {
        (0.10, 0.40)
    } else if m.contains("gpt-4o-mini") {
        (0.15, 0.60)
    } else if m.contains("gpt-oss-20b") {
        (0.075, 0.30)
    } else if m.contains("gpt-oss-120b") {
        (0.15, 0.60)
    } else if m.contains("llama-3.1-8b") {
        (0.05, 0.08)
    } else {
        (0.20, 0.80)
    }
}

pub fn estimate_cost_milli_vnd(model: &str, input_tokens: u64, output_tokens: u64) -> u64 {
    let (in_usd, out_usd) = model_price_usd_per_1m(model);
    let usd = (input_tokens as f64 / 1_000_000.0) * in_usd
        + (output_tokens as f64 / 1_000_000.0) * out_usd;
    (usd * USD_TO_VND * 1_000.0).round() as u64
}

pub fn extract_token_usage(
    provider: &str,
    response_body: &str,
    prompt_len_chars: usize,
    resp_len_chars: usize,
) -> (u64, u64) {
    let prov = provider.trim().to_ascii_lowercase();
    let (in_tok, out_tok) = if prov == "gemini" {
        (
            extract_json_u64_field(response_body, "promptTokenCount").unwrap_or(0),
            extract_json_u64_field(response_body, "candidatesTokenCount").unwrap_or(0),
        )
    } else {
        (
            extract_json_u64_field(response_body, "prompt_tokens").unwrap_or(0),
            extract_json_u64_field(response_body, "completion_tokens").unwrap_or(0),
        )
    };
    let final_in = if in_tok > 0 {
        in_tok
    } else {
        (prompt_len_chars as u64 / 3).max(1)
    };
    let final_out = if out_tok > 0 {
        out_tok
    } else {
        (resp_len_chars as u64 / 3).max(1)
    };
    (final_in, final_out)
}

pub fn format_vnd(milli_vnd: u64) -> String {
    if milli_vnd == 0 {
        return "0đ".to_string();
    }
    if milli_vnd < 10_000 {
        return format!("~{:.1}đ", milli_vnd as f64 / 1000.0);
    }
    let rounded = (milli_vnd + 500) / 1000;
    let digits = rounded.to_string();
    let mut with_commas = String::with_capacity(digits.len() + 4);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            with_commas.push(',');
        }
        with_commas.push(ch);
    }
    let formatted: String = with_commas.chars().rev().collect();
    format!("~{}đ", formatted)
}

pub fn usage_path() -> PathBuf {
    data_dir().join("ai_usage.json")
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AiUsageStats {
    pub total_requests: u64,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_milli_vnd: u64,
}

impl AiUsageStats {
    pub fn to_json(&self) -> String {
        format!(
            "{{\n  \"total_requests\": {},\n  \"total_input_tokens\": {},\n  \"total_output_tokens\": {},\n  \"total_milli_vnd\": {}\n}}\n",
            self.total_requests, self.total_input_tokens, self.total_output_tokens, self.total_milli_vnd
        )
    }

    pub fn from_json(s: &str) -> Self {
        Self {
            total_requests: extract_json_u64_field(s, "total_requests").unwrap_or(0),
            total_input_tokens: extract_json_u64_field(s, "total_input_tokens").unwrap_or(0),
            total_output_tokens: extract_json_u64_field(s, "total_output_tokens").unwrap_or(0),
            total_milli_vnd: extract_json_u64_field(s, "total_milli_vnd").unwrap_or(0),
        }
    }

    pub fn load() -> Self {
        fs::read_to_string(usage_path())
            .map(|c| Self::from_json(&c))
            .unwrap_or_default()
    }

    pub fn save_atomic(&self) -> std::io::Result<()> {
        write_atomic_retry(&usage_path(), &self.to_json())
    }

    pub fn record(&mut self, model: &str, in_tok: u64, out_tok: u64) -> u64 {
        let delta = estimate_cost_milli_vnd(model, in_tok, out_tok);
        self.total_requests += 1;
        self.total_input_tokens += in_tok;
        self.total_output_tokens += out_tok;
        self.total_milli_vnd += delta;
        delta
    }
}

pub struct AiCoachWorker {
    slot: Arc<(Mutex<Option<String>>, Condvar)>,
}

impl Default for AiCoachWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl AiCoachWorker {
    pub fn new() -> Self {
        let slot = Arc::new((Mutex::new(None::<String>), Condvar::new()));
        let worker_slot = Arc::clone(&slot);
        thread::spawn(move || loop {
            let sentence = {
                let (lock, cv) = &*worker_slot;
                let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                while guard.is_none() {
                    guard = cv.wait(guard).unwrap_or_else(|e| e.into_inner());
                }
                guard.take()
            };

            let Some(sentence) = sentence else { continue };
            let cfg = AiCoachConfig::load_or_create();
            if !cfg.enabled {
                continue;
            }

            if cfg.api_key.trim().is_empty() {
                let _ = AiSuggestion {
                    source: sentence,
                    en: String::new(),
                    ipa: String::new(),
                    jp: String::new(),
                    model: cfg.model.clone(),
                    status: "no_key".to_string(),
                    error: String::new(),
                    last_milli_vnd: 0,
                    updated_at: now_unix_ms(),
                }
                .save_atomic();
                continue;
            }

            let _ = AiSuggestion {
                source: sentence.clone(),
                en: String::new(),
                ipa: String::new(),
                jp: String::new(),
                model: cfg.model.clone(),
                status: "loading".to_string(),
                error: String::new(),
                last_milli_vnd: 0,
                updated_at: now_unix_ms(),
            }
            .save_atomic();

            let outcome = build_request_spec(&cfg, &sentence).and_then(|spec| {
                let prompt_len = spec.body.chars().count();
                let body = winhttp_post_json(&spec)?;
                let raw = extract_response_text(&cfg.provider, &body)?;
                let (in_tok, out_tok) =
                    extract_token_usage(&cfg.provider, &body, prompt_len, raw.chars().count());
                let mut usage = AiUsageStats::load();
                let delta = usage.record(&cfg.model, in_tok, out_tok);
                let _ = usage.save_atomic();
                let mut sug = parse_ai_suggestion(&sentence, &cfg.model, &raw);
                sug.last_milli_vnd = delta;
                Ok(sug)
            });

            let suggestion = match outcome {
                Ok(sug) => sug,
                Err(err) => AiSuggestion {
                    source: sentence,
                    en: String::new(),
                    ipa: String::new(),
                    jp: String::new(),
                    model: cfg.model.clone(),
                    status: "error".to_string(),
                    error: err,
                    last_milli_vnd: 0,
                    updated_at: now_unix_ms(),
                },
            };
            let _ = suggestion.save_atomic();
            if suggestion.status == "ready" {
                let _ = suggestion.append_history();
            }
        });
        Self { slot }
    }

    pub fn submit(&self, sentence: String) {
        let (lock, cv) = &*self.slot;
        let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(sentence);
        cv.notify_one();
    }
}
