"""Japanese Romaji -> Hiragana / Katakana / Kanji converter.

Inspired by fcitx5-sekka, Mozc, and Rime-Japanese:
- Complete Hepburn + Kunrei-shiki Romaji conversion (including sokuon & moraic n).
- Built-in practical everyday + IT/BrSE offline Kanji/Katakana dictionary.
- Extensible via user_dict.json.
"""
from __future__ import annotations

import json
from pathlib import Path
from typing import Dict, List, Optional, Tuple

ROMAJI_TO_HIRAGANA: Dict[str, str] = {
    # 3-letter & 4-letter combos
    "ltsu": "っ", "xtsu": "っ",
    "kya": "きゃ", "kyi": "きぃ", "kyu": "きゅ", "kye": "きぇ", "kyo": "きょ",
    "gya": "ぎゃ", "gyi": "ぎぃ", "gyu": "ぎゅ", "gye": "ぎぇ", "gyo": "ぎょ",
    "sha": "しゃ", "shi": "し", "shu": "しゅ", "she": "しぇ", "sho": "しょ",
    "sya": "しゃ", "syu": "しゅ", "syo": "しょ",
    "zha": "じゃ", "zhu": "じゅ", "zho": "じょ",
    "zya": "じゃ", "zyu": "じゅ", "zyo": "じょ",
    "cha": "ちゃ", "chi": "ち", "chu": "ちゅ", "che": "ちぇ", "cho": "ちょ",
    "tya": "ちゃ", "tyu": "ちゅ", "tyo": "ちょ",
    "cya": "ちゃ", "cyu": "ちゅ", "cyo": "ちょ",
    "tsu": "つ", "dzu": "づ",
    "tha": "てゃ", "thi": "てぃ", "thu": "てゅ", "the": "てぇ", "tho": "てょ",
    "dha": "でゃ", "dhi": "でぃ", "dhu": "でゅ", "dhe": "でぇ", "dho": "でょ",
    "nya": "にゃ", "nyi": "にぃ", "nyu": "にゅ", "nye": "にぇ", "nyo": "にょ",
    "hya": "ひゃ", "hyi": "ひぃ", "hyu": "ひゅ", "hye": "ひぇ", "hyo": "ひょ",
    "bya": "びゃ", "byi": "びぃ", "byu": "びゅ", "bye": "びぇ", "byo": "びょ",
    "pya": "ぴゃ", "pyi": "ぴぃ", "pyu": "ぴゅ", "pye": "ぴぇ", "pyo": "ぴょ",
    "mya": "みゃ", "myi": "みぃ", "myu": "みゅ", "mye": "みぇ", "myo": "みょ",
    "rya": "りゃ", "ryi": "りぃ", "ryu": "りゅ", "rye": "りぇ", "ryo": "りょ",
    "fya": "ふゃ", "fyu": "ふゅ", "fyo": "ふょ",
    "vya": "ゔゃ", "vyu": "ゔゅ", "vyo": "ゔょ",
    "xya": "ゃ", "xyu": "ゅ", "xyo": "ょ",
    "lya": "ゃ", "lyu": "ゅ", "lyo": "ょ",
    "xtu": "っ", "ltu": "っ",
    # 2-letter combos
    "ka": "か", "ki": "き", "ku": "く", "ke": "け", "ko": "こ",
    "ga": "が", "gi": "ぎ", "gu": "ぐ", "ge": "げ", "go": "ご",
    "sa": "さ", "si": "し", "su": "す", "se": "せ", "so": "そ",
    "za": "ざ", "zi": "じ", "zu": "ず", "ze": "ぜ", "zo": "ぞ",
    "ja": "じゃ", "ji": "じ", "ju": "じゅ", "je": "じぇ", "jo": "じょ",
    "ta": "た", "ti": "ち", "tu": "つ", "te": "て", "to": "と",
    "da": "だ", "di": "ぢ", "du": "づ", "de": "で", "do": "ど",
    "na": "な", "ni": "に", "nu": "ぬ", "ne": "ね", "no": "の",
    "ha": "は", "hi": "ひ", "hu": "ふ", "he": "へ", "ho": "ほ",
    "fa": "ふぁ", "fi": "ふぃ", "fu": "ふ", "fe": "ふぇ", "fo": "ふぉ",
    "ba": "ば", "bi": "び", "bu": "ぶ", "be": "べ", "bo": "ぼ",
    "pa": "ぱ", "pi": "ぴ", "pu": "ぷ", "pe": "ぺ", "po": "ぽ",
    "ma": "ま", "mi": "み", "mu": "む", "me": "め", "mo": "も",
    "ya": "や", "yu": "ゆ", "yo": "よ",
    "ra": "ら", "ri": "り", "ru": "る", "re": "れ", "ro": "ろ",
    "wa": "わ", "wi": "うぃ", "we": "うぇ", "wo": "を",
    "va": "ゔぁ", "vi": "ゔぃ", "vu": "ゔ", "ve": "ゔぇ", "vo": "ゔぉ",
    "xa": "ぁ", "xi": "ぃ", "xu": "ぅ", "xe": "ぇ", "xo": "ぉ",
    "la": "ぁ", "li": "ぃ", "lu": "ぅ", "le": "ぇ", "lo": "ぉ",
    "nn": "ん", "n'": "ん",
    # 1-letter vowels & punctuation
    "a": "あ", "i": "い", "u": "う", "e": "え", "o": "お",
    "-": "ー", ".": "。", ",": "、", "[": "「", "]": "」",
}

# Built-in offline Kanji / Katakana dictionary (everyday + IT/BrSE workplace)
BUILTIN_JP_DICT: Dict[str, List[str]] = {
    "にほんご": ["日本語"],
    "にほん": ["日本"],
    "べとなむ": ["ベトナム", "越南"],
    "えいご": ["英語"],
    "わたし": ["私"],
    "ぼく": ["僕"],
    "きょう": ["今日"],
    "あした": ["明日"],
    "きのう": ["昨日", "機能"],
    "こんしゅう": ["今週"],
    "らいしゅう": ["来週"],
    "せんしゅう": ["先週"],
    "じかん": ["時間"],
    "よてい": ["予定"],
    "きげん": ["期限"],
    "しめきり": ["締切", "締め切り"],
    "こんにちは": ["こんにちは"],
    "こんにちわ": ["こんにちは"],
    "こんばんわ": ["こんばんは"],
    "つずける": ["つづける", "続ける"],
    "こんばんは": ["こんばんは"],
    "おはよう": ["おはよう", "おはようございます"],
    "ありがとう": ["ありがとう", "ありがとうございます"],
    "すみません": ["すみません", "済みません"],
    "よろしく": ["よろしく", "よろしくお願いします"],
    "おねがい": ["お願い"],
    "おねがいします": ["お願いします"],
    "おつかれさま": ["お疲れ様", "お疲れ様です"],
    "りょうかい": ["了解", "了解しました"],
    "しょうち": ["承知", "承知しました"],
    "わかりました": ["分かりました", "わかりました"],
    "かくにん": ["確認"],
    "しゅうせい": ["修正"],
    "たいおう": ["対応"],
    "かいはつ": ["開発"],
    "せっけい": ["設計"],
    "きほんせっけい": ["基本設計"],
    "しょうさいせっけい": ["詳細設計"],
    "しよう": ["仕様", "使用"],
    "しようしょ": ["仕様書"],
    "かだい": ["課題"],
    "もんだい": ["問題"],
    "しんちょく": ["進捗"],
    "ほうこく": ["報告"],
    "れんらく": ["連絡"],
    "そうだん": ["相談"],
    "しつもん": ["質問"],
    "かいとう": ["回答"],
    "かいぎ": ["会議"],
    "うちあわせ": ["打ち合わせ"],
    "ぎじろく": ["議事録"],
    "かんりょう": ["完了"],
    "じっこう": ["実行"],
    "せってい": ["設定"],
    "がめん": ["画面"],
    "にゅうりょく": ["入力"],
    "しゅつりょく": ["出力"],
    "へんかん": ["変換"],
    "げんご": ["言語"],
    "きりかえ": ["切り替え"],
    "ひつよう": ["必要"],
    "かのう": ["可能"],
    "ふかのう": ["不可能"],
    "じょうたい": ["状態"],
    "けっか": ["結果"],
    "げんいん": ["原因"],
    "ちょうさ": ["調査"],
    "けんしょう": ["検証"],
    "ひんしつ": ["品質"],
    "あんけん": ["案件"],
    "みつもり": ["見積", "見積もり"],
    "けいやく": ["契約"],
    "のうひん": ["納品"],
    "ほんばん": ["本番"],
    "かんきょう": ["環境"],
    "てすと": ["テスト"],
    "ばぐ": ["バグ"],
    "えらー": ["エラー"],
    "でーた": ["データ"],
    "しすてむ": ["システム"],
    "ぷろじぇくと": ["プロジェクト"],
    "りりーす": ["リリース"],
    "れびゅー": ["レビュー"],
    "すけじゅーる": ["スケジュール"],
    "きーぼーど": ["キーボード"],
    "うぃんどうず": ["Windows", "ウィンドウズ"],
    "あぷり": ["アプリ"],
    "つーる": ["ツール"],
    "たすく": ["タスク"],
    "ちけっと": ["チケット"],
    "さーばー": ["サーバー"],
    "くらいあんと": ["クライアント"],
    "めーる": ["メール"],
    "ちゃっと": ["チャット"],
    "ふぁいる": ["ファイル"],
    "ふぉるだ": ["フォルダ"],
    "かんじ": ["漢字", "感じ"],
    "ひらがな": ["ひらがな", "平仮名"],
    "かたかな": ["カタカナ", "片仮名"],
    "べんきょう": ["勉強"],
    "しごと": ["仕事"],
    "かいしゃ": ["会社"],
    "でんわ": ["電話"],
    "ばしょ": ["場所"],
    "なまえ": ["名前"],
    "いみ": ["意味"],
    "りゆう": ["理由"],
    "ほうほう": ["方法"],
    "ないよう": ["内容"],
    "じょうほう": ["情報"],
    "ちゅうい": ["注意"],
    "じゅんび": ["準備"],
    "かいし": ["開始"],
    "しゅうりょう": ["終了"],
    "ついか": ["追加"],
    "さくじょ": ["削除"],
    "こうしん": ["更新"],
    "へんこう": ["変更"],
    "ほぞん": ["保存"],
    "そうしん": ["送信"],
    "じゅしん": ["受信"],
    "きどう": ["起動"],
    "さいきどう": ["再起動"],
    "はい": ["はい"],
    "いいえ": ["いいえ"],
    "です": ["です"],
    "ます": ["ます"],
    "します": ["します"],
    "しました": ["しました"],
    "ください": ["ください", "下さい"],
    "おねがいいたします": ["お願いいたします"],
}

VOWELS = set("aeiou")
CONSONANTS_FOR_SOKUON = set("bcdfghjklmpqrstvwxz")


def hiragana_to_katakana(text: str) -> str:
    out = []
    for ch in text:
        code = ord(ch)
        if 0x3041 <= code <= 0x3096:
            out.append(chr(code + 0x60))
        else:
            out.append(ch)
    return "".join(out)


def is_japanese_char(ch: str) -> bool:
    if not ch:
        return False
    code = ord(ch)
    return (
        (0x3040 <= code <= 0x309F)   # Hiragana
        or (0x30A0 <= code <= 0x30FF)  # Katakana
        or (0x4E00 <= code <= 0x9FFF)  # CJK Unified Ideographs
        or ch in "ー。、「」"
    )


def romaji_to_hiragana(romaji: str, finalize: bool = False) -> str:
    """Convert a Romaji string into Hiragana."""
    s = romaji.lower()
    out: List[str] = []
    i = 0
    n = len(s)

    while i < n:
        # Sokuon: double consonant (except 'n') -> っ
        if (
            i + 1 < n
            and s[i] == s[i + 1]
            and s[i] in CONSONANTS_FOR_SOKUON
        ):
            out.append("っ")
            i += 1
            continue

        # Moraic 'n' before n+vowel or n+y (e.g. ninniku -> にんにく, konnichiwa -> こんにちわ)
        if (
            s[i] == "n"
            and i + 2 < n
            and s[i + 1] == "n"
            and s[i + 2] in (VOWELS | {"y"})
        ):
            out.append("ん")
            i += 1
            continue

        # Try longest match (4 -> 1)
        matched = False
        for length in (4, 3, 2, 1):
            if i + length <= n:
                chunk = s[i:i + length]
                if chunk in ROMAJI_TO_HIRAGANA:
                    out.append(ROMAJI_TO_HIRAGANA[chunk])
                    i += length
                    matched = True
                    break
        if matched:
            continue

        # Moraic 'n' before non-vowel/non-y or at end when finalizing
        if s[i] == "n":
            if i + 1 < n and s[i + 1] not in (VOWELS | {"y", "n"}):
                out.append("ん")
                i += 1
                continue
            if finalize and i + 1 == n:
                out.append("ん")
                i += 1
                continue

        out.append(s[i])
        i += 1

    return "".join(out)


class JapaneseConverter:
    """Offline Romaji -> Kana/Kanji candidate generator with user dictionary support."""

    def __init__(self, user_dict_path: Optional[Path] = None) -> None:
        self.dictionary: Dict[str, List[str]] = {k: list(v) for k, v in BUILTIN_JP_DICT.items()}
        self.user_dict_path = user_dict_path
        if user_dict_path and user_dict_path.exists():
            self.load_user_dict(user_dict_path)

    def load_user_dict(self, path: Path) -> None:
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
            for reading, words in data.items():
                if isinstance(words, list):
                    existing = self.dictionary.setdefault(reading, [])
                    for w in words:
                        if w not in existing:
                            existing.insert(0, w)
        except Exception:
            pass

    def add_user_word(self, reading_hiragana: str, surface: str) -> None:
        entries = self.dictionary.setdefault(reading_hiragana, [])
        if surface in entries:
            entries.remove(surface)
        entries.insert(0, surface)
        if self.user_dict_path:
            self.user_dict_path.parent.mkdir(parents=True, exist_ok=True)
            user_data = {}
            if self.user_dict_path.exists():
                try:
                    user_data = json.loads(self.user_dict_path.read_text(encoding="utf-8"))
                except Exception:
                    user_data = {}
            u_list = user_data.setdefault(reading_hiragana, [])
            if surface not in u_list:
                u_list.insert(0, surface)
            self.user_dict_path.write_text(
                json.dumps(user_data, ensure_ascii=False, indent=2),
                encoding="utf-8",
            )

    def get_candidates(self, romaji: str) -> List[str]:
        """Return ordered candidate list for a Romaji string."""
        if not romaji:
            return []
        hira = romaji_to_hiragana(romaji, finalize=True)
        kata = hiragana_to_katakana(hira)

        candidates: List[str] = []

        # Exact dictionary matches first
        if hira in self.dictionary:
            for w in self.dictionary[hira]:
                if w not in candidates:
                    candidates.append(w)

        # Greedy multi-word dictionary segmentation for longer phrases (e.g. "nihongowakakunin")
        if not candidates and len(hira) >= 4:
            segmented = self._greedy_segment(hira)
            if segmented != hira and segmented not in candidates:
                candidates.append(segmented)

        # Always include Hiragana, Katakana, and raw Romaji as fallback options
        for item in (hira, kata, romaji):
            if item and item not in candidates:
                candidates.append(item)

        return candidates[:6]


    def get_candidates_from_hiragana(self, hira: str) -> List[str]:
        """Return ordered Kanji/Hiragana/Katakana candidates directly from Hiragana (for Flick input)."""
        if not hira:
            return []
        kata = hiragana_to_katakana(hira)
        candidates: List[str] = []
        if hira in self.dictionary:
            for w in self.dictionary[hira]:
                if w not in candidates:
                    candidates.append(w)
        if not candidates and len(hira) >= 4:
            segmented = self._greedy_segment(hira)
            if segmented != hira and segmented not in candidates:
                candidates.append(segmented)
        for item in (hira, kata):
            if item and item not in candidates:
                candidates.append(item)
        return candidates[:6]

    def _greedy_segment(self, hira: str) -> str:
        out: List[str] = []
        i = 0
        n = len(hira)
        while i < n:
            matched = False
            for end in range(n, i + 1, -1):
                sub = hira[i:end]
                if sub in self.dictionary:
                    out.append(self.dictionary[sub][0])
                    i = end
                    matched = True
                    break
            if not matched:
                out.append(hira[i])
                i += 1
        return "".join(out)
