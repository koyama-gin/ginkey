"""Vietnamese Telex engine with phonotactic validation & smart English auto-restore.

Inspired by OpenKey, VKey, and Vikey:
- Full Telex rules (aa/aw/ee/oo/ow/uw/w/dd, tones s/f/r/x/j/z, double-key escape).
- Modern/classic tone placement.
- Smart English detection & automatic keystroke restoration for English/IT words.
"""
from __future__ import annotations

import re
from typing import Dict, List, Optional, Tuple

# Base vowel -> [none, sac(s), huyen(f), hoi(r), nga(x), nang(j)]
VOWEL_TONES: Dict[str, List[str]] = {
    "a": ["a", "á", "à", "ả", "ã", "ạ"],
    "ă": ["ă", "ắ", "ằ", "ẳ", "ẵ", "ặ"],
    "â": ["â", "ấ", "ầ", "ẩ", "ẫ", "ậ"],
    "e": ["e", "é", "è", "ẻ", "ẽ", "ẹ"],
    "ê": ["ê", "ế", "ề", "ể", "ễ", "ệ"],
    "i": ["i", "í", "ì", "ỉ", "ĩ", "ị"],
    "o": ["o", "ó", "ò", "ỏ", "õ", "ọ"],
    "ô": ["ô", "ố", "ồ", "ổ", "ỗ", "ộ"],
    "ơ": ["ơ", "ớ", "ờ", "ở", "ỡ", "ợ"],
    "u": ["u", "ú", "ù", "ủ", "ũ", "ụ"],
    "ư": ["ư", "ứ", "ừ", "ử", "ữ", "ự"],
    "y": ["y", "ý", "ỳ", "ỷ", "ỹ", "ỵ"],
}

TONE_KEYS: Dict[str, int] = {"z": 0, "s": 1, "f": 2, "r": 3, "x": 4, "j": 5}

# Reverse lookup: accented char -> (base_vowel, tone_index)
CHAR_TO_BASE_TONE: Dict[str, Tuple[str, int]] = {}
for _base, _forms in VOWEL_TONES.items():
    for _idx, _ch in enumerate(_forms):
        CHAR_TO_BASE_TONE[_ch] = (_base, _idx)

VALID_INITIALS = {
    "", "b", "c", "ch", "d", "đ", "g", "gh", "gi", "h", "k", "kh",
    "l", "m", "n", "ng", "ngh", "nh", "p", "ph", "qu", "r", "s",
    "t", "th", "tr", "v", "x",
}

VALID_CODAS = {"", "c", "ch", "m", "n", "ng", "nh", "p", "t"}
STOP_CODAS = {"c", "ch", "p", "t"}  # Only allow sắc (1) or nặng (5)

VALID_NUCLEI = {
    "a", "ă", "â", "e", "ê", "i", "o", "ô", "ơ", "u", "ư", "y",
    "ai", "ao", "au", "ay", "âu", "ây", "eo", "êu", "ia", "iê", "iu",
    "oa", "oă", "oe", "oi", "ôi", "ơi", "oo", "ua", "uă", "uâ", "uê",
    "ui", "uo", "uô", "uơ", "uy", "ưa", "ưi", "ươ", "ưu", "yê",
    "iêu", "oai", "oao", "oay", "oeo", "uai", "uay", "uây", "uôi",
    "uya", "uyê", "uyu", "ươi", "ươu", "yêu",
}

# Common English + IT/dev words that can collide with Telex (e.g., more, this, for, var, class, ...)
ENGLISH_COMMON_WORDS = {
    "been", "host", "gown", "queen", "door", "poor", "boost", "ar", "er", "ir", "ur", "are", "area", "here", "were", "core", "sore",
    "tore", "bore", "fore", "care", "bare", "dare", "fare", "hare", "mare",
    "pare", "rare", "ware", "share", "store", "score", "sure", "pure", "cure",
    "fire", "hire", "tire", "wire", "bee", "fee", "free", "tree", "need",
    "feed", "seed", "week", "keep", "deep", "feel", "boo", "pool", "food",
    "mood", "wood", "book", "cook", "took", "room", "soon", "moon", "noon",
    "loop", "root", "boot", "foot", "cow", "bow", "tow", "down", "town",
    "brown", "order", "around", "array", "error", "issue",
    "is", "as", "if", "of", "or", "us", "os", "es", "id", "ad", "in", "on",
    "at", "to", "so", "do", "go", "up", "by", "my", "we", "he", "me", "be",
    "an", "am", "it", "yes", "set", "run", "try", "add", "any", "ask", "big",
    "box", "car", "cat", "cut", "dev", "doc", "dog", "end", "far", "few",
    "fun", "got", "job", "key", "law", "log", "lot", "low", "man", "map",
    "mix", "off", "own", "pay", "per", "pro", "raw", "red", "row", "sir",
    "sit", "six", "sky", "sun", "tab", "tag", "tax", "ten", "tip", "top",
    "url", "via", "war", "web", "why", "win", "yet",
    "the", "and", "for", "are", "but", "not", "you", "all", "can", "had",
    "her", "was", "one", "our", "out", "day", "get", "has", "him", "his",
    "how", "its", "may", "new", "now", "old", "see", "two", "way", "who",
    "boy", "did", "let", "put", "say", "she", "too", "use", "more", "this",
    "that", "with", "have", "from", "they", "will", "what", "when", "make",
    "makes", "like", "time", "just", "know", "take", "into", "year", "your",
    "good", "some", "them", "than", "then", "look", "only", "come", "over",
    "also", "back", "work", "well", "even", "want", "give", "most", "very",
    "after", "thing", "think", "sense", "where", "there", "these", "those",
    "about", "would", "could", "should", "which", "their", "other", "first",
    "right", "still", "great", "never", "under", "world", "while", "where",
    "windows", "touch", "smart", "space", "enter", "shift", "click", "press",
    "focus", "input", "output", "error", "debug", "build", "tests", "test",
    "code", "file", "files", "path", "user", "users", "data", "json", "yaml",
    "html", "css", "http", "https", "const", "var", "class", "async", "await",
    "return", "import", "export", "print", "true", "false", "null", "none",
    "git", "push", "pull", "merge", "branch", "commit", "issue", "review",
    "sprint", "deploy", "server", "client", "docker", "linux", "macos",
    "python", "rust", "react", "flutter", "script", "config", "style",
    "theme", "light", "dark", "mode", "auto", "fast", "clean", "clear",
    "start", "stop", "open", "close", "save", "load", "read", "write",
    "list", "dict", "type", "name", "value", "check", "match", "score",
    "word", "words", "text", "char", "chars", "line", "lines", "buffer",
    "hello", "thanks", "sorry", "please", "ok", "okay", "yes", "no", "nice",
    "cool", "sure", "done", "next", "prev", "back", "home", "page", "view",
    "show", "hide", "help", "info", "note", "notes", "task", "tasks",
    "email", "mail", "chat", "call", "meet", "meeting", "team", "project",
    "report", "status", "update", "version", "release", "fix", "bug", "bugs",
    "feature", "design", "spec", "docs", "readme", "license", "github",
    "google", "search", "query", "model", "agent", "prompt", "token",
    "awkward", "weird", "power", "lower", "upper", "super", "hyper", "cyber",
    "coffee", "water", "paper", "table", "chair", "phone", "screen", "mouse",
}

# Vietnamese words that also look like short English words should stay Vietnamese when accented
VIET_DIACRITIC_CHARS = set("ăâđêôơưáàảãạắằẳẵặấầẩẫậéèẻẽẹếềểễệíìỉĩịóòỏõọốồổỗộớờởỡợúùủũụứừửữựýỳỷỹỵ")


def _apply_case(char: str, is_upper: bool) -> str:
    return char.upper() if is_upper else char.lower()


def _strip_tone(ch: str) -> Tuple[str, int, bool]:
    is_upper = ch.isupper()
    low = ch.lower()
    if low in CHAR_TO_BASE_TONE:
        base, tone = CHAR_TO_BASE_TONE[low]
        return base, tone, is_upper
    return low, 0, is_upper


def _with_tone(base: str, tone: int, is_upper: bool) -> str:
    ch = VOWEL_TONES[base][tone]
    return _apply_case(ch, is_upper)


def is_valid_vietnamese_syllable(word: str) -> bool:
    """Validate whether a converted word obeys Vietnamese phonotactics."""
    if not word:
        return False
    low = word.lower()
    if not all(ch.isalpha() for ch in low):
        return False

    # Extract tone & strip tones to check structure
    tones_found = []
    stripped = []
    for ch in low:
        if ch in CHAR_TO_BASE_TONE:
            base, tone = CHAR_TO_BASE_TONE[ch]
            if tone:
                tones_found.append(tone)
            stripped.append(base)
        else:
            stripped.append(ch)

    if len(tones_found) > 1:
        return False
    tone = tones_found[0] if tones_found else 0
    s = "".join(stripped)

    # Split into initial + nucleus + coda
    vowel_set = set(VOWEL_TONES.keys())
    # Special handling for 'qu' and 'gi'
    idx = 0
    if s.startswith("qu") and len(s) > 2 and s[2] in vowel_set:
        initial = "qu"
        idx = 2
    elif s.startswith("gi") and len(s) > 2 and s[2] in vowel_set:
        initial = "gi"
        idx = 2
    else:
        while idx < len(s) and s[idx] not in vowel_set:
            idx += 1
        initial = s[:idx]

    if initial not in VALID_INITIALS:
        return False

    v_start = idx
    while idx < len(s) and s[idx] in vowel_set:
        idx += 1
    nucleus = s[v_start:idx]
    coda = s[idx:]

    if not nucleus or nucleus not in VALID_NUCLEI:
        return False
    if coda not in VALID_CODAS:
        return False

    # Stop codas (c, ch, p, t) only allow sắc (1) or nặng (5)
    if coda in STOP_CODAS and tone not in (1, 5):
        return False

    # Short vowels ă, â cannot stand alone without a coda
    if nucleus in ("ă", "â") and not coda:
        return False

    # Spelling rules: k/gh/ngh before e/ê/i/y; c/g/ng not before e/ê/i
    if initial in ("k", "gh", "ngh") and nucleus[0] not in ("e", "ê", "i", "y"):
        return False
    if initial in ("c", "g", "ng") and nucleus[0] in ("e", "ê", "i"):
        return False

    return True


def _choose_tone_position(chars: List[str], modern: bool = True) -> int:
    """Choose the index of the vowel that should carry the tone mark."""
    vowel_indices = [i for i, ch in enumerate(chars) if ch.lower() in CHAR_TO_BASE_TONE]
    if not vowel_indices:
        return -1

    # Skip 'u' in 'qu' and 'i' in 'gi' if followed by another vowel
    if len(vowel_indices) >= 2:
        first_i = vowel_indices[0]
        if first_i > 0 and chars[first_i - 1].lower() == "q" and chars[first_i].lower() == "u":
            vowel_indices = vowel_indices[1:]
        elif first_i > 0 and chars[first_i - 1].lower() == "g" and chars[first_i].lower() == "i":
            vowel_indices = vowel_indices[1:]

    if len(vowel_indices) == 1:
        return vowel_indices[0]

    # Priority 1: ê or ơ always takes the tone
    for i in vowel_indices:
        base, _, _ = _strip_tone(chars[i])
        if base in ("ê", "ơ"):
            return i

    # Priority 2: any modified vowel (ă, â, ô, ư)
    for i in vowel_indices:
        base, _, _ = _strip_tone(chars[i])
        if base in ("ă", "â", "ô", "ư"):
            return i

    # Priority 3: 3-vowel cluster -> middle vowel
    if len(vowel_indices) >= 3:
        return vowel_indices[1]

    # Priority 4: 2-vowel cluster
    has_coda = vowel_indices[-1] < len(chars) - 1
    if has_coda:
        return vowel_indices[1]

    # Open 2-vowel cluster: oa, oe, uy -> modern puts on 2nd; others on 1st
    b0, _, _ = _strip_tone(chars[vowel_indices[0]])
    b1, _, _ = _strip_tone(chars[vowel_indices[1]])
    pair = b0 + b1
    if modern and pair in ("oa", "oe", "uy"):
        return vowel_indices[1]
    return vowel_indices[0]


def telex_process(raw: str, modern_tone: bool = True, auto_english_restore: bool = True) -> Tuple[str, bool]:
    """Process a raw ASCII keystroke sequence with Telex rules.

    Returns (output_text, was_vietnamese_modified).
    If auto_english_restore is True and the word is clearly English/code,
    restores the original raw ASCII text.
    """
    if not raw:
        return "", False

    low_raw = raw.lower()

    # Fast-path programming/URL/mixed tokens: never mangle snake_case, digits, camelCase
    if any(ch in raw for ch in "_./:@#$%^&*+-=") or any(ch.isdigit() for ch in raw):
        return raw, False
    if len(raw) >= 2 and any(c.isupper() for c in raw[1:]) and any(c.islower() for c in raw):
        # camelCase like myVar or getUser
        return raw, False

    # Fast-path known English words
    if auto_english_restore and low_raw in ENGLISH_COMMON_WORDS:
        return raw, False

    chars: List[str] = []
    tone: int = 0
    modified = False
    escaped_keys = set()

    for ch in raw:
        low = ch.lower()
        is_upper = ch.isupper()

        # Check double-d -> đ
        if low == "d" and chars and chars[-1].lower() == "d" and "dd" not in escaped_keys:
            chars[-1] = _apply_case("đ", chars[-1].isupper())
            modified = True
            continue
        if low == "d" and chars and chars[-1].lower() == "đ":
            chars[-1] = _apply_case("d", chars[-1].isupper())
            chars.append(ch)
            escaped_keys.add("dd")
            continue

        # Check vowel doubling: aa->â, ee->ê, oo->ô
        if low in ("a", "e", "o"):
            target_map = {"a": "â", "e": "ê", "o": "ô"}
            target = target_map[low]
            # Find last matching base vowel in chars
            found_idx = -1
            for i in range(len(chars) - 1, -1, -1):
                b, _, _ = _strip_tone(chars[i])
                if b == low or b == target:
                    found_idx = i
                    break
            if found_idx != -1:
                b, t, u = _strip_tone(chars[found_idx])
                if b == low and (low + low) not in escaped_keys:
                    chars[found_idx] = _with_tone(target, t, u)
                    modified = True
                    continue
                elif b == target:
                    # Escape: â + a -> aa
                    chars[found_idx] = _with_tone(low, t, u)
                    chars.append(ch)
                    escaped_keys.add(low + low)
                    continue

        # Check 'w' modifier: uo->ươ, ua(non-q)->ưa (fixes nua+w+x -> nữa!), aw->ă, ow->ơ, uw->ư
        # Standalone 'w' stays literal 'w' (never converts to 'ư')
        if low == "w":
            bases = [_strip_tone(c)[0] for c in chars]
            applied_w = False

            # 1) uo -> ươ (e.g. duocw -> được, truongwf -> trường)
            for i in range(len(chars) - 1):
                if bases[i] == "u" and bases[i + 1] == "o" and "w" not in escaped_keys:
                    _, t0, u0 = _strip_tone(chars[i])
                    _, t1, u1 = _strip_tone(chars[i + 1])
                    chars[i] = _with_tone("ư", t0, u0)
                    chars[i + 1] = _with_tone("ơ", t1, u1)
                    modified = True
                    applied_w = True
                    break
            if applied_w:
                continue

            # 2) ua (NOT preceded by 'q') -> ưa (e.g. nuaxw/nuawx -> nữa, cuarw -> cửa, muaw -> mưa)
            for i in range(len(chars) - 1):
                if bases[i] == "u" and bases[i + 1] == "a" and "w" not in escaped_keys:
                    preceded_by_q = (i > 0 and bases[i - 1] == "q")
                    if not preceded_by_q:
                        _, t0, u0 = _strip_tone(chars[i])
                        chars[i] = _with_tone("ư", t0, u0)
                        modified = True
                        applied_w = True
                        break
            if applied_w:
                continue

            # 3) Single vowel a/o/u -> ă/ơ/ư (or double-w escape back to literal w)
            w_map = {"a": "ă", "o": "ơ", "u": "ư"}
            w_rev = {"ă": "a", "ơ": "o", "ư": "u"}
            for i in range(len(chars) - 1, -1, -1):
                b, t, u = _strip_tone(chars[i])
                if b in w_map and "w" not in escaped_keys:
                    chars[i] = _with_tone(w_map[b], t, u)
                    modified = True
                    applied_w = True
                    break
                elif b in w_rev:
                    chars[i] = _with_tone(w_rev[b], t, u)
                    chars.append(ch)
                    escaped_keys.add("w")
                    applied_w = True
                    break
            if applied_w:
                continue

            # 4) Standalone 'w' stays literal 'w' (no conversion to 'ư')

        # Check tone keys: s, f, r, x, j, z
        if low in TONE_KEYS and any(c.lower() in CHAR_TO_BASE_TONE for c in chars):
            new_tone = TONE_KEYS[low]
            if new_tone == 0:  # z removes tone
                if tone != 0:
                    tone = 0
                    modified = True
                    continue
            elif tone == new_tone and low not in escaped_keys:
                # Double tone key escapes: e.g., as + s -> ass
                tone = 0
                chars.append(ch)
                escaped_keys.add(low)
                continue
            elif low not in escaped_keys:
                tone = new_tone
                modified = True
                continue

        chars.append(ch)

    # Apply tone to the chosen vowel position
    if tone != 0:
        # First clear any existing tones on vowels
        for i, c in enumerate(chars):
            if c.lower() in CHAR_TO_BASE_TONE:
                b, _, u = _strip_tone(c)
                chars[i] = _with_tone(b, 0, u)
        pos = _choose_tone_position(chars, modern=modern_tone)
        if pos != -1:
            b, _, u = _strip_tone(chars[pos])
            chars[pos] = _with_tone(b, tone, u)
    else:
        for i, c in enumerate(chars):
            if c.lower() in CHAR_TO_BASE_TONE:
                b, _, u = _strip_tone(c)
                chars[i] = _with_tone(b, 0, u)

    result = "".join(chars)

    # Smart English restore: if Telex modified the word, verify it's a valid Vietnamese syllable
    if auto_english_restore and modified:
        if not is_valid_vietnamese_syllable(result):
            return raw, False

    has_viet_diacritic = any(c.lower() in VIET_DIACRITIC_CHARS for c in result)
    return result, has_viet_diacritic
