//! Offline Japanese Romaji -> Hiragana / Katakana / Kanji converter in Rust.
//! Includes nn+vowel moraic-n handling (ninniku -> にんにく, konnichiwa -> こんにちは).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use super::lattice::{convert as viterbi_convert, convert_with_forced_len, DictBin, Segment};

const ROMAJI_TABLE: &[(&str, &str)] = &[
    ("ltsu", "っ"), ("xtsu", "っ"),
    ("kya", "きゃ"), ("kyi", "きぃ"), ("kyu", "きゅ"), ("kye", "きぇ"), ("kyo", "きょ"),
    ("gya", "ぎゃ"), ("gyi", "ぎぃ"), ("gyu", "ぎゅ"), ("gye", "ぎぇ"), ("gyo", "ぎょ"),
    ("sha", "しゃ"), ("shi", "し"), ("shu", "しゅ"), ("she", "しぇ"), ("sho", "しょ"),
    ("sya", "しゃ"), ("syi", "しぃ"), ("syu", "しゅ"), ("sye", "しぇ"), ("syo", "しょ"),
    ("zha", "じゃ"), ("zhu", "じゅ"), ("zho", "じょ"),
    ("zya", "じゃ"), ("zyi", "じぃ"), ("zyu", "じゅ"), ("zye", "じぇ"), ("zyo", "じょ"),
    ("jya", "じゃ"), ("jyi", "じぃ"), ("jyu", "じゅ"), ("jye", "じぇ"), ("jyo", "じょ"),
    ("cha", "ちゃ"), ("chi", "ち"), ("chu", "ちゅ"), ("che", "ちぇ"), ("cho", "ちょ"),
    ("tya", "ちゃ"), ("tyi", "ちぃ"), ("tyu", "ちゅ"), ("tye", "ちぇ"), ("tyo", "ちょ"),
    ("cya", "ちゃ"), ("cyi", "ちぃ"), ("cyu", "ちゅ"), ("cye", "ちぇ"), ("cyo", "ちょ"),
    ("tsa", "つぁ"), ("tsi", "つぃ"), ("tsu", "つ"), ("tse", "つぇ"), ("tso", "つぉ"),
    ("twu", "とぅ"), ("dwu", "どぅ"), ("dzu", "づ"),
    ("wha", "うぁ"), ("whi", "うぃ"), ("whe", "うぇ"), ("who", "うぉ"),
    ("tha", "てゃ"), ("thi", "てぃ"), ("thu", "てゅ"), ("the", "てぇ"), ("tho", "てょ"),
    ("dha", "でゃ"), ("dhi", "でぃ"), ("dhu", "でゅ"), ("dhe", "でぇ"), ("dho", "でょ"),
    ("nya", "にゃ"), ("nyi", "にぃ"), ("nyu", "にゅ"), ("nye", "にぇ"), ("nyo", "にょ"),
    ("hya", "ひゃ"), ("hyi", "ひぃ"), ("hyu", "ひゅ"), ("hye", "ひぇ"), ("hyo", "ひょ"),
    ("bya", "びゃ"), ("byi", "びぃ"), ("byu", "びゅ"), ("bye", "びぇ"), ("byo", "びょ"),
    ("pya", "ぴゃ"), ("pyi", "ぴぃ"), ("pyu", "ぴゅ"), ("pye", "ぴぇ"), ("pyo", "ぴょ"),
    ("mya", "みゃ"), ("myi", "みぃ"), ("myu", "みゅ"), ("mye", "みぇ"), ("myo", "みょ"),
    ("rya", "りゃ"), ("ryi", "りぃ"), ("ryu", "りゅ"), ("rye", "りぇ"), ("ryo", "りょ"),
    ("fya", "ふゃ"), ("fyu", "ふゅ"), ("fyo", "ふょ"),
    ("vya", "ゔゃ"), ("vyu", "ゔゅ"), ("vyo", "ゔょ"),
    ("xya", "ゃ"), ("xyu", "ゅ"), ("xyo", "ょ"),
    ("lya", "ゃ"), ("lyu", "ゅ"), ("lyo", "ょ"),
    ("xtu", "っ"), ("ltu", "っ"),
    ("ka", "か"), ("ki", "き"), ("ku", "く"), ("ke", "け"), ("ko", "こ"),
    ("ga", "が"), ("gi", "ぎ"), ("gu", "ぐ"), ("ge", "げ"), ("go", "ご"),
    ("sa", "さ"), ("si", "し"), ("su", "す"), ("se", "せ"), ("so", "そ"),
    ("za", "ざ"), ("zi", "じ"), ("zu", "ず"), ("ze", "ぜ"), ("zo", "ぞ"),
    ("ja", "じゃ"), ("ji", "じ"), ("ju", "じゅ"), ("je", "じぇ"), ("jo", "じょ"),
    ("ta", "た"), ("ti", "ち"), ("tu", "つ"), ("te", "て"), ("to", "と"),
    ("da", "だ"), ("di", "ぢ"), ("du", "づ"), ("de", "で"), ("do", "ど"),
    ("na", "な"), ("ni", "に"), ("nu", "ぬ"), ("ne", "ね"), ("no", "の"),
    ("ha", "は"), ("hi", "ひ"), ("hu", "ふ"), ("he", "へ"), ("ho", "ほ"),
    ("fa", "ふぁ"), ("fi", "ふぃ"), ("fu", "ふ"), ("fe", "ふぇ"), ("fo", "ふぉ"),
    ("ba", "ば"), ("bi", "び"), ("bu", "ぶ"), ("be", "べ"), ("bo", "ぼ"),
    ("pa", "ぱ"), ("pi", "ぴ"), ("pu", "ぷ"), ("pe", "ぺ"), ("po", "ぽ"),
    ("ma", "ま"), ("mi", "み"), ("mu", "む"), ("me", "め"), ("mo", "も"),
    ("ya", "や"), ("yu", "ゆ"), ("yo", "よ"),
    ("ra", "ら"), ("ri", "り"), ("ru", "る"), ("re", "れ"), ("ro", "ろ"),
    ("wa", "わ"), ("wi", "うぃ"), ("we", "うぇ"), ("wo", "を"),
    ("va", "ゔぁ"), ("vi", "ゔぃ"), ("vu", "ゔ"), ("ve", "ゔぇ"), ("vo", "ゔぉ"),
    ("xa", "ぁ"), ("xi", "ぃ"), ("xu", "ぅ"), ("xe", "ぇ"), ("xo", "ぉ"),
    ("la", "ぁ"), ("li", "ぃ"), ("lu", "ぅ"), ("le", "ぇ"), ("lo", "ぉ"),
    ("nn", "ん"), ("n'", "ん"),
    ("a", "あ"), ("i", "い"), ("u", "う"), ("e", "え"), ("o", "お"),
    ("-", "ー"), (".", "。"), (",", "、"), ("[", "「"), ("]", "」"),
];

const BUILTIN_JP_DICT: &[(&str, &[&str])] = &[
    ("にほんご", &["日本語"]),
    ("にほん", &["日本"]),
    ("べとなむ", &["ベトナム", "越南"]),
    ("えいご", &["英語"]),
    ("わたし", &["私"]),
    ("ぼく", &["僕"]),
    ("きょう", &["今日"]),
    ("あした", &["明日"]),
    ("きのう", &["昨日", "機能"]),
    ("こんしゅう", &["今週"]),
    ("らいしゅう", &["来週"]),
    ("せんしゅう", &["先週"]),
    ("じかん", &["時間"]),
    ("よてい", &["予定"]),
    ("きげん", &["期限"]),
    ("しめきり", &["締切", "締め切り"]),
    ("こんにちは", &["こんにちは"]),
    ("こんにちわ", &["こんにちは"]),
    ("こんばんわ", &["こんばんは"]),
    ("つずける", &["つづける", "続ける"]),
    ("こんばんは", &["こんばんは"]),
    ("おはよう", &["おはよう", "おはようございます"]),
    ("ありがとう", &["ありがとう", "ありがとうございます"]),
    ("すみません", &["すみません", "済みません"]),
    ("よろしく", &["よろしく", "よろしくお願いします"]),
    ("おねがい", &["お願い"]),
    ("おねがいします", &["お願いします"]),
    ("おつかれさま", &["お疲れ様", "お疲れ様です"]),
    ("おつかれさまです", &["お疲れ様です", "お疲れ様"]),
    ("おつかれさまでした", &["お疲れ様でした"]),
    ("おはようございます", &["おはようございます"]),
    ("ありがとうございます", &["ありがとうございます"]),
    ("ありがとうございました", &["ありがとうございました"]),
    ("よろしくおねがいします", &["よろしくお願いします"]),
    ("よろしくおねがいいたします", &["よろしくお願いいたします"]),
    ("りょうかいしました", &["了解しました"]),
    ("しょうちしました", &["承知しました"]),
    ("しょうちいたしました", &["承知いたしました"]),
    ("りょうかい", &["了解", "了解しました"]),
    ("しょうち", &["承知", "承知しました"]),
    ("わかりました", &["分かりました", "わかりました"]),
    ("かくにん", &["確認"]),
    ("しゅうせい", &["修正"]),
    ("たいおう", &["対応"]),
    ("かいはつ", &["開発"]),
    ("せっけい", &["設計"]),
    ("きほんせっけい", &["基本設計"]),
    ("しょうさいせっけい", &["詳細設計"]),
    ("しよう", &["仕様", "使用"]),
    ("しようしょ", &["仕様書"]),
    ("かだい", &["課題"]),
    ("もんだい", &["問題"]),
    ("しんちょく", &["進捗"]),
    ("ほうこく", &["報告"]),
    ("れんらく", &["連絡"]),
    ("そうだん", &["相談"]),
    ("しつもん", &["質問"]),
    ("かいとう", &["回答"]),
    ("かいぎ", &["会議"]),
    ("うちあわせ", &["打ち合わせ"]),
    ("ぎじろく", &["議事録"]),
    ("かんりょう", &["完了"]),
    ("じっこう", &["実行"]),
    ("せってい", &["設定"]),
    ("がめん", &["画面"]),
    ("にゅうりょく", &["入力"]),
    ("しゅつりょく", &["出力"]),
    ("へんかん", &["変換"]),
    ("げんご", &["言語"]),
    ("きりかえ", &["切り替え"]),
    ("ひつよう", &["必要"]),
    ("かのう", &["可能"]),
    ("ふかのう", &["不可能"]),
    ("じょうたい", &["状態"]),
    ("けっか", &["結果"]),
    ("げんいん", &["原因"]),
    ("ちょうさ", &["調査"]),
    ("けんしょう", &["検証"]),
    ("ひんしつ", &["品質"]),
    ("あんけん", &["案件"]),
    ("みつもり", &["見積", "見積もり"]),
    ("けいやく", &["契約"]),
    ("のうひん", &["納品"]),
    ("ほんばん", &["本番"]),
    ("かんきょう", &["環境"]),
    ("てすと", &["テスト"]),
    ("ばぐ", &["バグ"]),
    ("えらー", &["エラー"]),
    ("でーた", &["データ"]),
    ("しすてむ", &["システム"]),
    ("ぷろじぇくと", &["プロジェクト"]),
    ("りりーす", &["リリース"]),
    ("れびゅー", &["レビュー"]),
    ("すけじゅーる", &["スケジュール"]),
    ("きーぼーど", &["キーボード"]),
    ("うぃんどうず", &["Windows", "ウィンドウズ"]),
    ("あぷり", &["アプリ"]),
    ("つーる", &["ツール"]),
    ("たすく", &["タスク"]),
    ("ちけっと", &["チケット"]),
    ("さーばー", &["サーバー"]),
    ("くらいあんと", &["クライアント"]),
    ("めーる", &["メール"]),
    ("ちゃっと", &["チャット"]),
    ("ふぁいる", &["ファイル"]),
    ("ふぉるだ", &["フォルダ"]),
    ("かんじ", &["漢字", "感じ"]),
    ("ひらがな", &["ひらがな", "平仮名"]),
    ("かたかな", &["カタカナ", "片仮名"]),
    ("べんきょう", &["勉強"]),
    ("しごと", &["仕事"]),
    ("かいしゃ", &["会社"]),
    ("でんわ", &["電話"]),
    ("ばしょ", &["場所"]),
    ("なまえ", &["名前"]),
    ("いみ", &["意味"]),
    ("りゆう", &["理由"]),
    ("ほうほう", &["方法"]),
    ("ないよう", &["内容"]),
    ("じょうほう", &["情報"]),
    ("ちゅうい", &["注意"]),
    ("じゅんび", &["準備"]),
    ("かいし", &["開始"]),
    ("しゅうりょう", &["終了"]),
    ("ついか", &["追加"]),
    ("さくじょ", &["削除"]),
    ("こうしん", &["更新"]),
    ("へんこう", &["変更"]),
    ("ほぞん", &["保存"]),
    ("そうしん", &["送信"]),
    ("じゅしん", &["受信"]),
    ("きどう", &["起動"]),
    ("さいきどう", &["再起動"]),
    ("はい", &["はい"]),
    ("いいえ", &["いいえ"]),
    ("です", &["です"]),
    ("ます", &["ます"]),
    ("します", &["します"]),
    ("しました", &["しました"]),
    ("ください", &["ください", "下さい"]),
    ("おねがいいたします", &["お願いいたします"]),
];

pub fn hiragana_to_katakana(text: &str) -> String {
    text.chars()
        .map(|ch| {
            let code = ch as u32;
            if (0x3041..=0x3096).contains(&code) {
                char::from_u32(code + 0x60).unwrap_or(ch)
            } else {
                ch
            }
        })
        .collect()
}

pub fn is_japanese_char(ch: char) -> bool {
    let code = ch as u32;
    (0x3040..=0x309F).contains(&code)
        || (0x30A0..=0x30FF).contains(&code)
        || (0x4E00..=0x9FFF).contains(&code)
        || matches!(ch, 'ー' | '。' | '、' | '「' | '」')
}

pub fn romaji_to_hiragana(romaji: &str, finalize: bool) -> String {
    let s = romaji.to_lowercase();
    let bytes = s.as_bytes();
    let n = bytes.len();
    let mut out = String::with_capacity(n * 3);
    let mut i = 0;

    let is_vowel = |b: u8| matches!(b, b'a' | b'e' | b'i' | b'o' | b'u');
    let is_sokuon_c = |b: u8| matches!(b, b'b'..=b'd' | b'f'..=b'h' | b'j'..=b'm' | b'p'..=b't' | b'v'..=b'x' | b'z');

    while i < n {
        if bytes[i] >= 0x80 {
            if let Some(ch) = s[i..].chars().next() {
                out.push(ch);
                i += ch.len_utf8();
                continue;
            }
        }

        // Sokuon: double consonant (except n) -> っ
        if i + 1 < n && bytes[i] == bytes[i + 1] && is_sokuon_c(bytes[i]) {
            out.push('っ');
            i += 1;
            continue;
        }

        // Moraic 'n' before n+vowel or n+y (e.g. ninniku -> にんにく, konnichiwa -> こんにちわ)
        if bytes[i] == b'n' && i + 2 < n && bytes[i + 1] == b'n' && (is_vowel(bytes[i + 2]) || bytes[i + 2] == b'y') {
            out.push('ん');
            i += 1;
            continue;
        }

        // Longest match 4 -> 1
        let mut matched = false;
        for len in (1..=4).rev() {
            if i + len <= n && s.is_char_boundary(i + len) {
                let chunk = &s[i..i + len];
                if let Some(&(_, kana)) = ROMAJI_TABLE.iter().find(|&&(k, _)| k == chunk) {
                    out.push_str(kana);
                    i += len;
                    matched = true;
                    break;
                }
            }
        }
        if matched {
            continue;
        }

        // Moraic 'n' before consonant or at end when finalizing
        if bytes[i] == b'n' {
            if i + 1 < n && !is_vowel(bytes[i + 1]) && bytes[i + 1] != b'y' && bytes[i + 1] != b'n' {
                out.push('ん');
                i += 1;
                continue;
            }
            if finalize && i + 1 == n {
                out.push('ん');
                i += 1;
                continue;
            }
        }

        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

pub struct JapaneseConverter {
    dict: HashMap<String, Vec<String>>,
    bin_dict: Arc<OnceLock<Option<Arc<DictBin>>>>,
}

impl Default for JapaneseConverter {
    fn default() -> Self {
        Self::new()
    }
}

impl JapaneseConverter {
    pub fn new() -> Self {
        let mut dict = HashMap::with_capacity(BUILTIN_JP_DICT.len());
        for &(k, vals) in BUILTIN_JP_DICT {
            dict.insert(k.to_string(), vals.iter().map(|v| v.to_string()).collect());
        }
        let mut conv = Self {
            dict,
            bin_dict: Arc::new(OnceLock::new()),
        };
        for path in Self::external_dict_paths() {
            if path.exists() {
                conv.load_tsv_file(&path);
                break;
            }
        }
        conv
    }

    pub fn external_bin_dict_paths() -> Vec<PathBuf> {
        let mut paths = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                paths.push(dir.join("jp_dict.bin"));
            }
        }
        paths.push(crate::core::ai_coach::data_dir().join("jp_dict.bin"));
        paths
    }

    /// Spawn a background thread to load `jp_dict.bin` without blocking the keyboard hook.
    pub fn start_load_bin_async(&self) {
        let slot = Arc::clone(&self.bin_dict);
        if slot.get().is_some() {
            return;
        }
        std::thread::spawn(move || {
            let loaded = Self::external_bin_dict_paths()
                .into_iter()
                .find(|p| p.exists())
                .and_then(|p| DictBin::load(&p).ok())
                .map(Arc::new);
            let _ = slot.set(loaded);
        });
    }

    /// Load a specific `jp_dict.bin` synchronously (useful for tests / tools).
    pub fn load_bin_sync(&self, path: &std::path::Path) -> bool {
        if let Ok(d) = DictBin::load(path) {
            let _ = self.bin_dict.set(Some(Arc::new(d)));
            return true;
        }
        false
    }

    pub fn bin_dict(&self) -> Option<&Arc<DictBin>> {
        self.bin_dict.get().and_then(|o| o.as_ref())
    }

    /// Whole-sentence conversion into selectable segments (Viterbi if `jp_dict.bin` is loaded,
    /// otherwise fallback single-segment using existing `jp_dict.tsv` greedy conversion).
    pub fn convert_sentence(&self, hira: &str) -> Vec<Segment> {
        if hira.is_empty() {
            return Vec::new();
        }
        if let Some(bin) = self.bin_dict() {
            return viterbi_convert(bin, hira, &[]);
        }
        let cands = self.get_candidates_from_hiragana(hira);
        let best = cands.first().cloned().unwrap_or_else(|| hira.to_string());
        let mut seg = Segment::from_single(hira.to_string(), best, 0, 0, 0);
        for c in cands {
            if !seg.cands.iter().any(|x| x.surface == c) {
                seg.cands.push(super::lattice::Cand {
                    surface: c,
                    lid: 0,
                    rid: 0,
                    cost: 100,
                });
            }
        }
        vec![seg]
    }

    /// Resize segment `focus` by `delta` characters (-1 or +1) and re-run Viterbi on the tail.
    pub fn resize_segment(&self, hira: &str, segs: &[Segment], focus: usize, delta: isize) -> Option<Vec<Segment>> {
        let bin = self.bin_dict()?;
        if focus >= segs.len() {
            return None;
        }
        let cur_len = segs[focus].reading.chars().count() as isize;
        let new_len = cur_len + delta;
        let prefix_chars: usize = segs[..focus].iter().map(|s| s.reading.chars().count()).sum();
        let total_chars = hira.chars().count();
        let max_allowed = total_chars.saturating_sub(prefix_chars) as isize;
        if new_len < 1 || new_len > max_allowed {
            return None;
        }
        let new_segs = convert_with_forced_len(bin, hira, &segs[..focus], Some(new_len as usize));
        if new_segs.len() > focus {
            Some(new_segs)
        } else {
            None
        }
    }

    pub fn external_dict_paths() -> Vec<std::path::PathBuf> {
        let mut paths = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                paths.push(dir.join("jp_dict.tsv"));
            }
        }
        paths.push(crate::core::ai_coach::data_dir().join("jp_dict.tsv"));
        paths
    }

    pub fn load_tsv_str(&mut self, content: &str) -> usize {
        let mut added = 0usize;
        for line in content.lines() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((reading, vals_str)) = line.split_once('\t') else { continue };
            if reading.is_empty() || vals_str.is_empty() {
                continue;
            }
            let entry = self.dict.entry(reading.to_string()).or_default();
            for val in vals_str.split(',') {
                let v = val.trim();
                if !v.is_empty() && !entry.iter().any(|existing| existing == v) {
                    entry.push(v.to_string());
                    added += 1;
                }
            }
        }
        added
    }

    pub fn load_tsv_file(&mut self, path: &std::path::Path) -> usize {
        match std::fs::read_to_string(path) {
            Ok(content) => self.load_tsv_str(&content),
            Err(_) => 0,
        }
    }

    pub fn get_candidates(&self, romaji: &str) -> Vec<String> {
        if romaji.is_empty() {
            return Vec::new();
        }
        let hira = romaji_to_hiragana(romaji, true);
        let mut cands = self.get_candidates_from_hiragana(&hira);
        if !cands.iter().any(|c| c == romaji) {
            cands.push(romaji.to_string());
        }
        cands.truncate(6);
        cands
    }

    pub fn segment_and_convert(&self, hira: &str) -> Option<String> {
        let chars: Vec<char> = hira.chars().collect();
        let n = chars.len();
        if n == 0 {
            return None;
        }
        let mut out = String::with_capacity(hira.len());
        let mut i = 0usize;
        let mut any_converted = false;

        while i < n {
            let max_len = (n - i).min(16);
            let mut matched = false;
            for len in (1..=max_len).rev() {
                let sub: String = chars[i..i + len].iter().collect();
                if let Some(entries) = self.dict.get(&sub) {
                    if let Some(best) = entries.first() {
                        if best != &sub {
                            any_converted = true;
                        }
                        out.push_str(best);
                        i += len;
                        matched = true;
                        break;
                    }
                }
            }
            if !matched {
                out.push(chars[i]);
                i += 1;
            }
        }

        if any_converted && out != hira {
            Some(out)
        } else {
            None
        }
    }

    pub fn get_candidates_from_hiragana(&self, hira: &str) -> Vec<String> {
        if hira.is_empty() {
            return Vec::new();
        }
        let kata = hiragana_to_katakana(hira);
        let mut cands: Vec<String> = Vec::new();
        if let Some(entries) = self.dict.get(hira) {
            for e in entries {
                if !cands.contains(e) {
                    cands.push(e.clone());
                }
            }
        } else if let Some(segmented) = self.segment_and_convert(hira) {
            cands.push(segmented);
        }
        for item in [hira.to_string(), kata] {
            if !item.is_empty() && !cands.contains(&item) {
                cands.push(item);
            }
        }
        cands.truncate(6);
        cands
    }
}
