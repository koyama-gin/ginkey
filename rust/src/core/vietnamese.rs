//! High-performance Vietnamese Telex engine with phonotactic validation & smart English restore.
//!
//! Includes:
//! - Late-tone & late-'w' support: ua (non-q) + w -> ưa (e.g. "nuaxw"/"nuawx" -> "nữa", never "nuẵ").
//! - Standalone 'w' stays literal 'w' (never converts to 'ư').
//! - Zero-flicker English detection & automatic restoration.

use std::collections::HashSet;

const VOWEL_TABLE: &[(char, [char; 6])] = &[
    ('a', ['a', 'á', 'à', 'ả', 'ã', 'ạ']),
    ('ă', ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ']),
    ('â', ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ']),
    ('e', ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ']),
    ('ê', ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ']),
    ('i', ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị']),
    ('o', ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ']),
    ('ô', ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ']),
    ('ơ', ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ']),
    ('u', ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ']),
    ('ư', ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự']),
    ('y', ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ']),
];

const VALID_INITIALS: &[&str] = &["", "b", "c", "ch", "d", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh", "nh", "p", "ph", "qu", "r", "s", "t", "th", "tr", "v", "x", "đ"];
const VALID_CODAS: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];
const VALID_NUCLEI: &[&str] = &["a", "ai", "ao", "au", "ay", "e", "eo", "i", "ia", "iu", "iê", "iêu", "o", "oa", "oai", "oao", "oay", "oe", "oeo", "oi", "oo", "oă", "u", "ua", "uai", "uay", "ui", "uo", "uy", "uya", "uyu", "uyê", "uâ", "uây", "uê", "uô", "uôi", "uă", "uơ", "y", "yê", "yêu", "â", "âu", "ây", "ê", "êu", "ô", "ôi", "ă", "ơ", "ơi", "ư", "ưa", "ưi", "ưu", "ươ", "ươi", "ươu"];

pub const ENGLISH_COMMON_WORDS: &[&str] = &[
    "about",
    "ad",
    "add",
    "after",
    "agent",
    "all",
    "also",
    "am",
    "an",
    "and",
    "any",
    "ar",
    "are",
    "area",
    "around",
    "array",
    "ask",
    "async",
    "at",
    "auto",
    "await",
    "awkward",
    "back",
    "bare",
    "be",
    "been",
    "big",
    "bits",
    "book",
    "boost",
    "boot",
    "bore",
    "born",
    "boss",
    "bots",
    "box",
    "boy",
    "branch",
    "brown",
    "buff",
    "buffer",
    "bug",
    "bugs",
    "build",
    "burn",
    "bus",
    "but",
    "by",
    "call",
    "can",
    "care",
    "cat",
    "chair",
    "char",
    "charm",
    "chars",
    "chat",
    "check",
    "class",
    "clean",
    "clear",
    "click",
    "client",
    "close",
    "code",
    "coffee",
    "come",
    "commit",
    "config",
    "const",
    "cook",
    "cool",
    "core",
    "corn",
    "could",
    "cows",
    "css",
    "cure",
    "cut",
    "cyber",
    "dad",
    "dare",
    "dark",
    "data",
    "day",
    "debug",
    "deed",
    "deep",
    "deploy",
    "design",
    "dev",
    "dict",
    "did",
    "died",
    "diff",
    "dir",
    "do",
    "doc",
    "docker",
    "dog",
    "done",
    "door",
    "dots",
    "down",
    "email",
    "end",
    "enter",
    "er",
    "error",
    "es",
    "even",
    "export",
    "false",
    "far",
    "fare",
    "fast",
    "feature",
    "fee",
    "feed",
    "feel",
    "few",
    "file",
    "files",
    "fire",
    "first",
    "fix",
    "flutter",
    "focus",
    "food",
    "foot",
    "for",
    "fore",
    "free",
    "from",
    "fun",
    "gas",
    "get",
    "git",
    "github",
    "give",
    "go",
    "good",
    "google",
    "got",
    "gown",
    "great",
    "had",
    "hare",
    "harm",
    "has",
    "have",
    "he",
    "hello",
    "help",
    "her",
    "here",
    "hide",
    "him",
    "hire",
    "his",
    "home",
    "horn",
    "host",
    "how",
    "html",
    "http",
    "https",
    "hyper",
    "id",
    "if",
    "import",
    "in",
    "info",
    "input",
    "into",
    "ir",
    "is",
    "issue",
    "it",
    "job",
    "json",
    "just",
    "keep",
    "key",
    "kiss",
    "know",
    "law",
    "less",
    "let",
    "license",
    "light",
    "like",
    "line",
    "lines",
    "linux",
    "list",
    "load",
    "log",
    "look",
    "loop",
    "loss",
    "lot",
    "low",
    "lower",
    "lows",
    "macos",
    "mail",
    "make",
    "makes",
    "man",
    "map",
    "maps",
    "mare",
    "mass",
    "match",
    "may",
    "me",
    "meet",
    "meeting",
    "merge",
    "mess",
    "miss",
    "mix",
    "mode",
    "model",
    "mood",
    "moon",
    "more",
    "most",
    "mouse",
    "my",
    "name",
    "need",
    "never",
    "new",
    "next",
    "nice",
    "no",
    "none",
    "noon",
    "norm",
    "not",
    "note",
    "notes",
    "now",
    "null",
    "nums",
    "of",
    "off",
    "ok",
    "okay",
    "old",
    "on",
    "one",
    "only",
    "open",
    "or",
    "order",
    "other",
    "our",
    "out",
    "output",
    "over",
    "own",
    "page",
    "paper",
    "pare",
    "pass",
    "path",
    "pay",
    "per",
    "phone",
    "pics",
    "please",
    "pool",
    "poor",
    "power",
    "press",
    "prev",
    "print",
    "pro",
    "project",
    "prompt",
    "puff",
    "pull",
    "pure",
    "push",
    "put",
    "python",
    "queen",
    "query",
    "rare",
    "raw",
    "react",
    "read",
    "readme",
    "red",
    "release",
    "report",
    "return",
    "review",
    "right",
    "room",
    "root",
    "row",
    "rows",
    "run",
    "runs",
    "rust",
    "save",
    "say",
    "score",
    "screen",
    "script",
    "search",
    "see",
    "seed",
    "sense",
    "server",
    "set",
    "share",
    "she",
    "shift",
    "should",
    "show",
    "sit",
    "sky",
    "smart",
    "so",
    "some",
    "soon",
    "sore",
    "sorry",
    "space",
    "spec",
    "sprint",
    "start",
    "status",
    "still",
    "stop",
    "store",
    "style",
    "sums",
    "sun",
    "super",
    "sure",
    "tab",
    "table",
    "tag",
    "take",
    "task",
    "tasks",
    "tax",
    "team",
    "ten",
    "term",
    "test",
    "tests",
    "text",
    "than",
    "thanks",
    "that",
    "the",
    "their",
    "them",
    "theme",
    "then",
    "there",
    "these",
    "they",
    "thing",
    "think",
    "this",
    "those",
    "time",
    "tip",
    "tips",
    "tire",
    "to",
    "token",
    "took",
    "top",
    "tore",
    "torn",
    "touch",
    "town",
    "tree",
    "true",
    "try",
    "turn",
    "two",
    "type",
    "under",
    "up",
    "update",
    "upper",
    "url",
    "use",
    "user",
    "users",
    "value",
    "var",
    "version",
    "very",
    "via",
    "view",
    "want",
    "war",
    "ware",
    "was",
    "water",
    "way",
    "we",
    "web",
    "week",
    "weird",
    "well",
    "were",
    "what",
    "when",
    "where",
    "which",
    "while",
    "who",
    "why",
    "will",
    "win",
    "windows",
    "wire",
    "with",
    "wood",
    "word",
    "words",
    "work",
    "world",
    "would",
    "write",
    "yaml",
    "year",
    "yes",
    "yet",
    "you",
    "your"
];

pub fn is_english_common(word: &str) -> bool {
    let low = word.to_lowercase();
    ENGLISH_COMMON_WORDS.binary_search(&low.as_str()).is_ok()
}

fn apply_case(ch: char, is_upper: bool) -> char {
    if is_upper {
        ch.to_uppercase().next().unwrap_or(ch)
    } else {
        ch.to_lowercase().next().unwrap_or(ch)
    }
}

fn strip_tone(ch: char) -> (char, usize, bool) {
    let is_upper = ch.is_uppercase();
    let low = ch.to_lowercase().next().unwrap_or(ch);
    for &(base, forms) in VOWEL_TABLE {
        for (idx, &f) in forms.iter().enumerate() {
            if f == low {
                return (base, idx, is_upper);
            }
        }
    }
    (low, 0, is_upper)
}

fn is_vowel_char(ch: char) -> bool {
    let low = ch.to_lowercase().next().unwrap_or(ch);
    VOWEL_TABLE.iter().any(|(_, forms)| forms.contains(&low))
}

fn with_tone(base: char, tone: usize, is_upper: bool) -> char {
    for &(b, forms) in VOWEL_TABLE {
        if b == base {
            return apply_case(forms[tone], is_upper);
        }
    }
    apply_case(base, is_upper)
}

fn tone_key_index(low: char) -> Option<usize> {
    match low {
        'z' => Some(0),
        's' => Some(1),
        'f' => Some(2),
        'r' => Some(3),
        'x' => Some(4),
        'j' => Some(5),
        _ => None,
    }
}

pub fn has_viet_diacritic(s: &str) -> bool {
    s.chars().any(|c| {
        let low = c.to_lowercase().next().unwrap_or(c);
        low == 'đ' || (!low.is_ascii() && is_vowel_char(low))
    })
}

pub fn is_valid_vietnamese_syllable(word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let low: Vec<char> = word.to_lowercase().chars().collect();
    if !low.iter().all(|c| c.is_alphabetic()) {
        return false;
    }

    let mut tone_count = 0usize;
    let mut tone = 0usize;
    let mut stripped: Vec<char> = Vec::with_capacity(low.len());
    for &ch in &low {
        let (base, t, _) = strip_tone(ch);
        if t != 0 {
            tone_count += 1;
            tone = t;
        }
        stripped.push(base);
    }
    if tone_count > 1 {
        return false;
    }

    let is_base_vowel = |c: char| VOWEL_TABLE.iter().any(|&(b, _)| b == c);

    let mut idx = 0usize;
    let initial: String = if stripped.len() > 2 && stripped[0] == 'q' && stripped[1] == 'u' && is_base_vowel(stripped[2]) {
        idx = 2;
        "qu".to_string()
    } else if stripped.len() > 2 && stripped[0] == 'g' && stripped[1] == 'i' && is_base_vowel(stripped[2]) {
        idx = 2;
        "gi".to_string()
    } else if stripped.len() >= 2 && stripped[0] == 'g' && stripped[1] == 'i' {
        idx = 1;
        "gi".to_string()
    } else {
        while idx < stripped.len() && !is_base_vowel(stripped[idx]) {
            idx += 1;
        }
        stripped[..idx].iter().collect()
    };

    if !VALID_INITIALS.contains(&initial.as_str()) {
        return false;
    }

    let v_start = idx;
    while idx < stripped.len() && is_base_vowel(stripped[idx]) {
        idx += 1;
    }
    let nucleus: String = stripped[v_start..idx].iter().collect();
    let coda: String = stripped[idx..].iter().collect();

    if nucleus.is_empty() || (!VALID_NUCLEI.contains(&nucleus.as_str()) && !(initial == "đ" && nucleus == "ie")) {
        return false;
    }
    if !VALID_CODAS.contains(&coda.as_str()) {
        return false;
    }

    // Stop codas only take sắc (1) or nặng (5)
    if matches!(coda.as_str(), "c" | "ch" | "p" | "t") && tone != 1 && tone != 5 {
        return false;
    }
    if matches!(nucleus.as_str(), "ă" | "â") && coda.is_empty() {
        return false;
    }

    let first_nuc = nucleus.chars().next().unwrap_or(' ');
    if matches!(initial.as_str(), "k" | "gh" | "ngh") && !matches!(first_nuc, 'e' | 'ê' | 'i' | 'y') {
        return false;
    }
    if matches!(initial.as_str(), "c" | "g" | "ng") && matches!(first_nuc, 'e' | 'ê' | 'i') {
        return false;
    }

    true
}

fn choose_tone_position(chars: &[char], modern: bool) -> Option<usize> {
    let mut v_indices: Vec<usize> = chars
        .iter()
        .enumerate()
        .filter_map(|(i, &c)| if is_vowel_char(c) { Some(i) } else { None })
        .collect();
    if v_indices.is_empty() {
        return None;
    }

    if v_indices.len() >= 2 {
        let f = v_indices[0];
        if f > 0 {
            let prev = chars[f - 1].to_lowercase().next().unwrap_or(' ');
            let curr = chars[f].to_lowercase().next().unwrap_or(' ');
            if (prev == 'q' && curr == 'u') || (prev == 'g' && curr == 'i') {
                v_indices.remove(0);
            }
        }
    }

    if v_indices.len() == 1 {
        return Some(v_indices[0]);
    }

    for &i in &v_indices {
        let (b, _, _) = strip_tone(chars[i]);
        if b == 'ê' || b == 'ơ' {
            return Some(i);
        }
    }
    for &i in &v_indices {
        let (b, _, _) = strip_tone(chars[i]);
        if matches!(b, 'ă' | 'â' | 'ô' | 'ư') {
            return Some(i);
        }
    }
    if v_indices.len() >= 3 {
        return Some(v_indices[1]);
    }

    let has_coda = *v_indices.last().unwrap() < chars.len() - 1;
    if has_coda {
        return Some(v_indices[1]);
    }

    let (b0, _, _) = strip_tone(chars[v_indices[0]]);
    let (b1, _, _) = strip_tone(chars[v_indices[1]]);
    if modern && matches!((b0, b1), ('o', 'a') | ('o', 'e') | ('u', 'y')) {
        return Some(v_indices[1]);
    }
    Some(v_indices[0])
}

/// Process a raw ASCII sequence using Vietnamese Telex rules.
/// Returns (output_text, has_vietnamese_diacritic).
pub fn telex_process(raw: &str, modern_tone: bool, auto_english_restore: bool) -> (String, bool) {
    if raw.is_empty() {
        return (String::new(), false);
    }

    // Programming / URL / alphanumeric / contractions / camelCase fast-path
    if raw.chars().any(|c| "_./:@#$%^&*+-='".contains(c) || c.is_ascii_digit()) {
        return (raw.to_string(), false);
    }
    let raw_chars: Vec<char> = raw.chars().collect();
    if raw_chars.windows(2).any(|w| w[0].is_lowercase() && w[1].is_uppercase()) {
        return (raw.to_string(), false);
    }

    if auto_english_restore && is_english_common(raw) {
        return (raw.to_string(), false);
    }

    let mut chars: Vec<char> = Vec::with_capacity(raw_chars.len());
    let mut tone: usize = 0;
    let mut modified = false;
    let mut escaped: HashSet<&'static str> = HashSet::new();
    let mut last_escape: Option<(usize, &'static str)> = None;

    for (raw_idx, &ch) in raw_chars.iter().enumerate() {
        let low = ch.to_lowercase().next().unwrap_or(ch);

        // dd -> đ (supports both adjacent "dd" and late "d" like "dieemrd" -> "điểm")
        if low == 'd' {
            let already_escaped_tone = escaped.contains("r")
                || escaped.contains("s")
                || escaped.contains("f")
                || escaped.contains("x")
                || escaped.contains("j")
                || escaped.contains("w");
            if !already_escaped_tone {
                if let Some(&first) = chars.first() {
                    let first_low = first.to_lowercase().next().unwrap_or(first);
                    if first_low == 'd' && !escaped.contains("dd") {
                        let u = first.is_uppercase();
                        chars[0] = apply_case('đ', u);
                        modified = true;
                        continue;
                    } else if first_low == 'đ' {
                        let u = first.is_uppercase();
                        chars[0] = apply_case('d', u);
                        chars.push(ch);
                        escaped.insert("dd");
                        last_escape = Some((raw_idx, "dd"));
                        continue;
                    }
                }
            }
        }

        // aa -> â, ee -> ê, oo -> ô
        if matches!(low, 'a' | 'e' | 'o') {
            let (target, esc_key) = match low {
                'a' => ('â', "aa"),
                'e' => ('ê', "ee"),
                _ => ('ô', "oo"),
            };
            if let Some(found_idx) = chars.iter().rposition(|&c| {
                let (b, _, _) = strip_tone(c);
                b == low || b == target
            }) {
                let (b, t, u) = strip_tone(chars[found_idx]);
                if b == low && !escaped.contains(esc_key) {
                    chars[found_idx] = with_tone(target, t, u);
                    modified = true;
                    continue;
                } else if b == target {
                    chars[found_idx] = with_tone(low, t, u);
                    chars.push(ch);
                    escaped.insert(esc_key);
                    last_escape = Some((raw_idx, esc_key));
                    continue;
                }
            }
        }

        // w modifier: uo->ươ, ua(non-q)->ưa (fixes nuaxw/nuawx -> nữa), aw->ă, ow->ơ, uw->ư
        // Standalone 'w' stays literal 'w'
        if low == 'w' {
            let bases: Vec<char> = chars.iter().map(|&c| strip_tone(c).0).collect();
            let mut applied = false;

            // 1) uo -> ươ
            if !escaped.contains("w") {
                for i in 0..bases.len().saturating_sub(1) {
                    if bases[i] == 'u' && bases[i + 1] == 'o' {
                        let (_, t0, u0) = strip_tone(chars[i]);
                        let (_, t1, u1) = strip_tone(chars[i + 1]);
                        chars[i] = with_tone('ư', t0, u0);
                        chars[i + 1] = with_tone('ơ', t1, u1);
                        modified = true;
                        applied = true;
                        break;
                    }
                }
            }
            if applied {
                continue;
            }

            // 2) ua (NOT preceded by 'q') -> ưa
            if !escaped.contains("w") {
                for i in 0..bases.len().saturating_sub(1) {
                    if bases[i] == 'u' && bases[i + 1] == 'a' {
                        let preceded_by_q = i > 0 && bases[i - 1] == 'q';
                        if !preceded_by_q {
                            let (_, t0, u0) = strip_tone(chars[i]);
                            chars[i] = with_tone('ư', t0, u0);
                            modified = true;
                            applied = true;
                            break;
                        }
                    }
                }
            }
            if applied {
                continue;
            }

            // 2b) uu -> ưu (e.g. Suuw -> Sưu, luuw -> lưu, cuuws -> cứu) and double-w escape (suuww -> suuw)
            for i in 0..bases.len().saturating_sub(1) {
                if bases[i] == 'u' && bases[i + 1] == 'u' && !escaped.contains("w") {
                    let (_, t0, u0) = strip_tone(chars[i]);
                    chars[i] = with_tone('ư', t0, u0);
                    modified = true;
                    applied = true;
                    break;
                } else if bases[i] == 'ư' && bases[i + 1] == 'u' {
                    let (_, t0, u0) = strip_tone(chars[i]);
                    chars[i] = with_tone('u', t0, u0);
                    chars.push(ch);
                    escaped.insert("w");
                    last_escape = Some((raw_idx, "w"));
                    applied = true;
                    break;
                }
            }
            if applied {
                continue;
            }

            // 3) Single vowel a/o/u -> ă/ơ/ư
            for i in (0..chars.len()).rev() {
                let (b, t, u) = strip_tone(chars[i]);
                let fwd = match b {
                    'a' => Some('ă'),
                    'o' => Some('ơ'),
                    'u' => Some('ư'),
                    _ => None,
                };
                let rev = match b {
                    'ă' => Some('a'),
                    'ơ' => Some('o'),
                    'ư' => Some('u'),
                    _ => None,
                };
                if let Some(nb) = fwd {
                    if !escaped.contains("w") {
                        chars[i] = with_tone(nb, t, u);
                        modified = true;
                        applied = true;
                        break;
                    }
                } else if let Some(rb) = rev {
                    chars[i] = with_tone(rb, t, u);
                    chars.push(ch);
                    escaped.insert("w");
                    last_escape = Some((raw_idx, "w"));
                    applied = true;
                    break;
                }
            }
            if applied {
                continue;
            }
            // 4) Standalone 'w' falls through as literal 'w'
        }

        // Tone keys: s, f, r, x, j, z
        if let Some(new_tone) = tone_key_index(low) {
            let already_escaped_tone = escaped.contains("r")
                || escaped.contains("s")
                || escaped.contains("f")
                || escaped.contains("x")
                || escaped.contains("j")
                || escaped.contains("w");
            if !already_escaped_tone && chars.iter().any(|&c| is_vowel_char(c)) {
                let esc_k = match low {
                    's' => "s",
                    'f' => "f",
                    'r' => "r",
                    'x' => "x",
                    'j' => "j",
                    _ => "z",
                };
                if new_tone == 0 {
                    if tone != 0 {
                        tone = 0;
                        modified = true;
                        continue;
                    }
                } else if tone == new_tone && !escaped.contains(esc_k) {
                    tone = 0;
                    chars.push(ch);
                    escaped.insert(esc_k);
                    last_escape = Some((raw_idx, esc_k));
                    continue;
                } else if !escaped.contains(esc_k) {
                    tone = new_tone;
                    modified = true;
                    continue;
                }
            }
        }

        chars.push(ch);
    }

    // Re-apply tone cleanly at the proper vowel position
    for c in &mut chars {
        if is_vowel_char(*c) {
            let (b, _, u) = strip_tone(*c);
            *c = with_tone(b, 0, u);
        }
    }
    if tone != 0 {
        if let Some(pos) = choose_tone_position(&chars, modern_tone) {
            let (b, _, u) = strip_tone(chars[pos]);
            chars[pos] = with_tone(b, tone, u);
        }
    }

    let result: String = chars.into_iter().collect();
    if auto_english_restore && modified && !is_valid_vietnamese_syllable(&result) {
        let keep_escape = if let Some((esc_idx, esc_key)) = last_escape {
            let prefix_chars_ok = esc_idx >= 1 && {
                let prefix: String = raw_chars[..esc_idx].iter().collect();
                let (prev_vi, prev_diac) = telex_process(&prefix, modern_tone, false);
                prev_diac && is_valid_vietnamese_syllable(&prev_vi)
            };
            if !prefix_chars_ok {
                false
            } else if esc_idx + 1 == raw_chars.len() {
                true
            } else if matches!(esc_key, "r" | "x" | "j" | "w") {
                let next_low = raw_chars[esc_idx + 1].to_ascii_lowercase();
                !matches!(next_low, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
            } else {
                false
            }
        } else {
            false
        };
        if !keep_escape {
            return (raw.to_string(), false);
        }
    }

    let has_diac = has_viet_diacritic(&result);
    (result, has_diac)
}
