"""Curated Japanese vocabulary deck (IT / BrSE / JLPT N3-N2 / Daily) + custom JSON loader."""
from __future__ import annotations

import json
import random
from dataclasses import dataclass
from pathlib import Path
from typing import List, Optional


@dataclass(frozen=True)
class VocabCard:
    word: str
    reading: str
    meaning: str
    tag: str


BUILTIN_JP_VOCAB: List[VocabCard] = [
    VocabCard("進捗", "しんちょく", "Tiến độ", "N2 · IT"),
    VocabCard("仕様書", "しようしょ", "Tài liệu đặc tả (Spec)", "N2 · IT"),
    VocabCard("確認", "かくにん", "Xác nhận", "N3 · Work"),
    VocabCard("修正", "しゅうせい", "Chỉnh sửa / Fix", "N2 · IT"),
    VocabCard("対応", "たいおう", "Xử lý / Đáp ứng", "N2 · Work"),
    VocabCard("検証", "けんしょう", "Kiểm chứng / Verify", "N1 · QA"),
    VocabCard("品質", "ひんしつ", "Chất lượng", "N2 · QA"),
    VocabCard("見積もり", "みつもり", "Ước lượng / Báo giá", "N2 · BrSE"),
    VocabCard("納品", "のうひん", "Bàn giao sản phẩm", "N2 · BrSE"),
    VocabCard("本番環境", "ほんばんかんきょう", "Môi trường Production", "IT"),
    VocabCard("議事録", "ぎじろく", "Biên bản cuộc họp", "N2 · Work"),
    VocabCard("打ち合わせ", "うちあわせ", "Họp trao đổi", "N3 · Work"),
    VocabCard("締切", "しめきり", "Hạn chót (Deadline)", "N3 · Work"),
    VocabCard("課題", "かだい", "Vấn đề / Issue", "N3 · IT"),
    VocabCard("再現", "さいげん", "Tái hiện lỗi (Repro)", "N1 · QA"),
    VocabCard("原因", "げんいん", "Nguyên nhân", "N3 · QA"),
    VocabCard("影響範囲", "えいきょうはんい", "Phạm vi ảnh hưởng", "IT · BrSE"),
    VocabCard("切り分け", "きりわけ", "Khoanh vùng lỗi", "IT · QA"),
    VocabCard("要件定義", "ようけんていぎ", "Định nghĩa yêu cầu", "IT · BrSE"),
    VocabCard("基本設計", "きほんせっけい", "Thiết kế cơ bản (BD)", "IT · BrSE"),
    VocabCard("詳細設計", "しょうさいせっけい", "Thiết kế chi tiết (DD)", "IT · BrSE"),
    VocabCard("承知しました", "しょうちしました", "Tôi đã rõ (kính ngữ)", "Keigo"),
    VocabCard("お疲れ様です", "おつかれさまです", "Cảm ơn bạn đã vất vả", "Work"),
    VocabCard("お手数ですが", "おてすうですが", "Phiền bạn một chút...", "Keigo"),
    VocabCard("念のため", "ねんのため", "Để chắc chắn hơn", "N2 · Work"),
    VocabCard("早速", "さっそく", "Ngay lập tức", "N2 · Work"),
    VocabCard("共有", "きょうゆう", "Chia sẻ (Share)", "N2 · Work"),
    VocabCard("相談", "そうだん", "Trao đổi / Bàn bạc", "N3 · Work"),
    VocabCard("報告", "ほうこく", "Báo cáo", "N3 · Work"),
    VocabCard("連絡", "れんらく", "Liên lạc", "N4 · Work"),
    VocabCard("調整", "ちょうせい", "Điều phối / Sắp xếp", "N2 · BrSE"),
    VocabCard("優先度", "ゆうせんど", "Độ ưu tiên (Priority)", "IT"),
    VocabCard("不具合", "ふぐあい", "Lỗi phần mềm (Bug)", "IT · QA"),
    VocabCard("改善", "かいぜん", "Cải thiện (Kaizen)", "N2 · Work"),
    VocabCard("効率", "こうりつ", "Hiệu suất", "N2 · Work"),
    VocabCard("自動化", "じどうか", "Tự động hóa", "IT · QA"),
    VocabCard("切り替え", "きりかえ", "Chuyển đổi (Switch)", "N2 · IT"),
    VocabCard("設定", "せってい", "Cài đặt (Config)", "N2 · IT"),
    VocabCard("更新", "こうしん", "Cập nhật (Update)", "N2 · IT"),
    VocabCard("保存", "ほぞん", "Lưu lại (Save)", "N3 · IT"),
]


class VocabDeck:
    """Random non-repeating Japanese vocabulary deck with custom JSON override."""

    def __init__(self, custom_path: Optional[Path] = None) -> None:
        self.cards: List[VocabCard] = list(BUILTIN_JP_VOCAB)
        if custom_path and custom_path.exists():
            self._load_custom(custom_path)
        self._last_index: int = -1

    def _load_custom(self, path: Path) -> None:
        try:
            items = json.loads(path.read_text(encoding="utf-8"))
            if isinstance(items, list):
                for it in items:
                    if isinstance(it, dict) and "word" in it and "meaning" in it:
                        self.cards.append(
                            VocabCard(
                                word=str(it["word"]),
                                reading=str(it.get("reading", "")),
                                meaning=str(it["meaning"]),
                                tag=str(it.get("tag", "Custom")),
                            )
                        )
        except Exception:
            pass

    def next_random(self) -> VocabCard:
        if len(self.cards) <= 1:
            return self.cards[0]
        idx = self._last_index
        while idx == self._last_index:
            idx = random.randrange(len(self.cards))
        self._last_index = idx
        return self.cards[idx]
