//! Unified Proposal-4 Smart Trilingual IME Engine in Rust.
//!
//! - AUTO_VI_EN default: Vietnamese Telex (late-w/late-tone, w=w) + smart English auto-restore.
//! - Tab selects & cycles Japanese candidates (entering JP_FLOW).
//! - Space ALWAYS commits and inserts a space (even in JP_FLOW).
//! - Touch-only Double-Space -> ". " / "。" (disabled on hardware keyboard by default).
//! - Safe Enter Guard (350ms) prevents accidental chat sends on Slack/Teams/Chatwork.
//! - Auto-return to AUTO_VI_EN on Vietnamese Telex patterns or Esc.

use std::time::Instant;

use super::config::TriKeyConfig;
use super::japanese::{is_japanese_char, romaji_to_hiragana, JapaneseConverter};
use super::jp_learn::JpLearner;
use super::lattice::Segment;
use super::vietnamese::{has_viet_diacritic, is_english_common, is_valid_vietnamese_syllable, telex_process};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowDir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone)]
pub struct ConvState {
    pub source_hira: String,
    pub segs: Vec<Segment>,
    pub focus: usize,
}

impl ConvState {
    pub fn joined_surface(&self) -> String {
        self.segs.iter().map(|s| s.surface.as_str()).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    AutoViEn,
    JpFlow,
    EnOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputAction {
    pub backspaces: usize,
    pub text: String,
    pub consume_key: bool,
}

impl OutputAction {
    pub fn passthrough() -> Self {
        Self { backspaces: 0, text: String::new(), consume_key: false }
    }
    pub fn emit(backspaces: usize, text: impl Into<String>) -> Self {
        Self { backspaces, text: text.into(), consume_key: true }
    }
}

fn looks_like_non_japanese_telex(raw: &str, modern_tone: bool) -> Option<String> {
    if raw.len() < 3 || !raw.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let hira = romaji_to_hiragana(raw, true);
    let unconverted = hira.chars().filter(|c| c.is_ascii_alphabetic()).count();
    let low = raw.to_lowercase();
    let has_impossible_jp = unconverted >= 2
        || low.contains("uow")
        || low.contains("uw")
        || low.contains("ow")
        || low.contains("aw");
    if !has_impossible_jp {
        return None;
    }
    let (vi, has_diac) = telex_process(raw, modern_tone, false);
    if has_diac && is_valid_vietnamese_syllable(&vi) {
        Some(vi)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
struct CommittedWord {
    raw: String,
    displayed: String,
    bypass_english: bool,
    trailing_spaces: usize,
}

pub struct TriKeyEngine {
    pub config: TriKeyConfig,
    pub jp: JapaneseConverter,
    pub mode: InputMode,
    pub active_app: String,
    pub raw_buffer: String,
    pub bypass_english_for_word: bool,
    pub displayed_buffer: String,
    pub jp_candidates: Vec<String>,
    pub selected_candidate_idx: usize,
    pub jp_selecting: bool,
    pub conv: Option<ConvState>,
    learner: JpLearner,
    committed_words: Vec<CommittedWord>,
    last_punct_at: Option<Instant>,
    last_jp_commit: Option<Instant>,
    last_committed_char: Option<char>,
    pending_double_space: bool,
    last_space_at: Option<Instant>,
    last_double_space_is_jp: bool,
    just_inserted_double_space: Option<&'static str>,
}

impl TriKeyEngine {
    pub fn new(config: TriKeyConfig) -> Self {
        Self {
            config,
            jp: JapaneseConverter::new(),
            mode: InputMode::AutoViEn,
            active_app: String::new(),
            raw_buffer: String::new(),
            bypass_english_for_word: false,
            displayed_buffer: String::new(),
            jp_candidates: Vec::new(),
            selected_candidate_idx: 0,
            jp_selecting: false,
            conv: None,
            learner: JpLearner::load(),
            committed_words: Vec::new(),
            last_punct_at: None,
            last_jp_commit: None,
            last_committed_char: None,
            pending_double_space: false,
            last_space_at: None,
            last_double_space_is_jp: false,
            just_inserted_double_space: None,
        }
    }

    /// Prevent accidental VI->JP switch from fast Shift+Space rollover right after
    /// sentence punctuation (e.g. ". " + Shift for capital letter) or uppercase acronyms (e.g. "AI ").
    pub fn should_ignore_shift_space_toggle(&self) -> bool {
        if self.mode != InputMode::AutoViEn {
            return false;
        }
        if let Some(ts) = self.last_punct_at {
            if ts.elapsed().as_millis() <= 600 {
                return true;
            }
        }
        self.raw_buffer
            .chars()
            .last()
            .map(|c| c.is_ascii_uppercase())
            .unwrap_or(false)
    }

    pub fn toggle_vi_jp(&mut self) -> InputMode {
        self.mode = if self.mode == InputMode::JpFlow {
            InputMode::AutoViEn
        } else {
            self.jp.start_load_bin_async();
            InputMode::JpFlow
        };
        self.reset_all_transient();
        self.mode
    }

    pub fn is_converting(&self) -> bool {
        self.conv.is_some()
    }

    pub fn conversion_state(&self) -> Option<(&[Segment], usize)> {
        self.conv.as_ref().map(|c| (c.segs.as_slice(), c.focus))
    }

    pub fn reset_word(&mut self) {
        self.raw_buffer.clear();
        self.displayed_buffer.clear();
        self.bypass_english_for_word = false;
        self.jp_candidates.clear();
        self.selected_candidate_idx = 0;
        self.jp_selecting = false;
        self.conv = None;
    }

    pub fn reset_all_transient(&mut self) {
        self.reset_word();
        self.committed_words.clear();
        self.last_punct_at = None;
        self.pending_double_space = false;
        self.just_inserted_double_space = None;
    }

    pub fn set_active_app(&mut self, app_name: &str) {
        let app_low = app_name.to_lowercase();
        if app_low == self.active_app {
            return;
        }
        self.active_app = app_low.clone();
        self.reset_all_transient();

        if let Some(mode_str) = self.config.per_app_modes.get(&app_low) {
            match mode_str.as_str() {
                "AUTO_VI_EN" => {
                    self.mode = InputMode::AutoViEn;
                    return;
                }
                "JP_FLOW" => {
                    self.mode = InputMode::JpFlow;
                    return;
                }
                "EN_ONLY" => {
                    self.mode = InputMode::EnOnly;
                    return;
                }
                _ => {}
            }
        }

        let is_code_app = matches!(
            app_low.as_str(),
            "code.exe"
                | "windowsterminal.exe"
                | "cmd.exe"
                | "powershell.exe"
                | "pwsh.exe"
                | "pycharm64.exe"
                | "idea64.exe"
                | "devenv.exe"
                | "sublime_text.exe"
        );
        if self.config.auto_disable_in_code_apps && is_code_app {
            self.mode = InputMode::EnOnly;
        } else {
            self.mode = InputMode::AutoViEn;
        }
    }

    fn diff_replace(old_text: &str, new_text: &str) -> OutputAction {
        let old_chars: Vec<char> = old_text.chars().collect();
        let new_chars: Vec<char> = new_text.chars().collect();
        let mut common = 0usize;
        let limit = old_chars.len().min(new_chars.len());
        while common < limit && old_chars[common] == new_chars[common] {
            common += 1;
        }
        let backspaces = old_chars.len() - common;
        let text: String = new_chars[common..].iter().collect();
        OutputAction::emit(backspaces, text)
    }

    fn can_double_space(&self, from_touch: bool) -> bool {
        if !self.config.double_space_period {
            return false;
        }
        if !from_touch && !self.config.double_space_on_hardware {
            return false;
        }
        true
    }

    pub fn handle_char(&mut self, ch: char) -> OutputAction {
        self.just_inserted_double_space = None;

        // Digit 1..=9 in whole-sentence converting mode: select candidate for focus & advance to next segment
        if let Some(ref mut conv) = self.conv {
            if ch.is_ascii_digit() {
                let d = ch.to_digit(10).unwrap_or(0) as usize;
                if d >= 1 && conv.focus < conv.segs.len() && d <= conv.segs[conv.focus].cands.len() {
                    conv.segs[conv.focus].select_idx(d - 1);
                    let new_disp = conv.joined_surface();
                    let act = Self::diff_replace(&self.displayed_buffer, &new_disp);
                    self.displayed_buffer = new_disp;
                    self.last_committed_char = self.displayed_buffer.chars().last();
                    if conv.focus + 1 < conv.segs.len() {
                        conv.focus += 1;
                    } else {
                        self.finalize_jp_selection();
                    }
                    return act;
                }
            }
        }

        // Digit 1..=6 commits selected single-word JP candidate
        if self.jp_selecting && self.conv.is_none() && ch.is_ascii_digit() {
            let d = ch.to_digit(10).unwrap_or(0) as usize;
            if d >= 1 && d <= self.jp_candidates.len() {
                return self.select_candidate(d - 1);
            }
        }

        if !ch.is_alphanumeric() && ch != '\'' && ch != '-' {
            return self.commit_and_punct(ch);
        }

        self.pending_double_space = false;

        match self.mode {
            InputMode::EnOnly => {
                self.raw_buffer.push(ch);
                self.displayed_buffer.push(ch);
                self.last_committed_char = Some(ch);
                OutputAction::emit(0, ch.to_string())
            }
            InputMode::JpFlow => {
                if self.jp_selecting || self.conv.is_some() {
                    self.finalize_jp_selection();
                }
                self.jp.start_load_bin_async();
                self.raw_buffer.push(ch);
                if self.config.auto_return_to_vi_en_on_telex && self.raw_buffer.len() <= 6 {
                    if let Some(vi) = looks_like_non_japanese_telex(&self.raw_buffer, self.config.modern_tone_placement) {
                        self.mode = InputMode::AutoViEn;
                        let act = Self::diff_replace(&self.displayed_buffer, &vi);
                        self.displayed_buffer = vi;
                        self.jp_candidates.clear();
                        self.jp_selecting = false;
                        self.last_committed_char = self.displayed_buffer.chars().last();
                        return act;
                    }
                }
                let new_disp = romaji_to_hiragana(&self.raw_buffer, false);
                let act = Self::diff_replace(&self.displayed_buffer, &new_disp);
                self.displayed_buffer = new_disp;
                self.jp_candidates = self.jp.get_candidates(&self.raw_buffer);
                self.selected_candidate_idx = 0;
                self.last_committed_char = self.displayed_buffer.chars().last();
                act
            }
            InputMode::AutoViEn => {
                self.raw_buffer.push(ch);
                let (new_disp, _) = telex_process(
                    &self.raw_buffer,
                    self.config.modern_tone_placement,
                    self.config.auto_english_restore && !self.bypass_english_for_word,
                );
                let act = Self::diff_replace(&self.displayed_buffer, &new_disp);
                self.displayed_buffer = new_disp;
                self.last_committed_char = self.displayed_buffer.chars().last();
                act
            }
        }
    }

    fn commit_and_punct(&mut self, ch: char) -> OutputAction {
        if self.mode == InputMode::JpFlow {
            let mapped = match ch {
                '.' => '。',
                ',' => '、',
                _ => ch,
            };
            let mut act = if !self.raw_buffer.is_empty() && !self.jp_selecting {
                let hira = romaji_to_hiragana(&self.raw_buffer, true);
                Self::diff_replace(&self.displayed_buffer, &hira)
            } else {
                OutputAction::emit(0, "")
            };
            act.text.push(mapped);
            self.reset_word();
            self.committed_words.clear();
            self.last_jp_commit = Some(Instant::now());
            self.last_committed_char = Some(mapped);
            self.pending_double_space = false;
            return act;
        }
        self.reset_word();
        self.committed_words.clear();
        if matches!(ch, '.' | '!' | '?' | ',' | ':' | ';') {
            self.last_punct_at = Some(Instant::now());
        }
        self.last_committed_char = Some(ch);
        self.pending_double_space = false;
        OutputAction::emit(0, ch.to_string())
    }

    /// Tab converts & cycles Japanese candidates.
    pub fn handle_tab(&mut self) -> OutputAction {
        self.just_inserted_double_space = None;
        self.pending_double_space = false;
        if self.mode == InputMode::EnOnly {
            self.reset_word();
            return OutputAction::passthrough();
        }
        if self.mode == InputMode::AutoViEn
            && matches!(
                self.active_app.as_str(),
                "code.exe"
                    | "windowsterminal.exe"
                    | "cmd.exe"
                    | "powershell.exe"
                    | "pwsh.exe"
                    | "pycharm64.exe"
                    | "idea64.exe"
                    | "devenv.exe"
                    | "sublime_text.exe"
            )
        {
            self.reset_word();
            return OutputAction::passthrough();
        }
        if self.raw_buffer.is_empty() {
            return OutputAction::passthrough();
        }
        let is_kana = self.raw_buffer.chars().next().map(is_japanese_char).unwrap_or(false);
        if self.mode == InputMode::AutoViEn && !is_kana {
            // Never hijack Tab on Vietnamese words or non-Romaji English/usernames (e.g. "sondv", "total", "tiếng")
            if has_viet_diacritic(&self.displayed_buffer)
                || romaji_to_hiragana(&self.raw_buffer, true)
                    .chars()
                    .any(|c| c.is_ascii_alphabetic())
            {
                self.reset_word();
                return OutputAction::passthrough();
            }
        }
        // Whole-sentence segment conversion cycling
        if let Some(ref mut conv) = self.conv {
            if let Some(seg) = conv.segs.get_mut(conv.focus) {
                seg.next_cand();
            }
            let target = conv.joined_surface();
            let act = Self::diff_replace(&self.displayed_buffer, &target);
            self.displayed_buffer = target;
            self.last_committed_char = self.displayed_buffer.chars().last();
            return act;
        }

        // Start whole-sentence Viterbi conversion when enabled and binary dict is loaded
        if self.config.jp_sentence_mode && self.jp.bin_dict().is_some() {
            let hira = if is_kana {
                self.raw_buffer.clone()
            } else {
                romaji_to_hiragana(&self.raw_buffer, true)
            };
            let mut segs = self.jp.convert_sentence(&hira);
            if !segs.is_empty() {
                self.learner.apply_to_segments(&mut segs);
                self.mode = InputMode::JpFlow;
                self.jp_selecting = true;
                let conv = ConvState {
                    source_hira: hira,
                    segs,
                    focus: 0,
                };
                let target = conv.joined_surface();
                let act = Self::diff_replace(&self.displayed_buffer, &target);
                self.displayed_buffer = target;
                self.last_committed_char = self.displayed_buffer.chars().last();
                self.conv = Some(conv);
                return act;
            }
        }

        let cands = if is_kana {
            self.jp.get_candidates_from_hiragana(&self.raw_buffer)
        } else {
            self.jp.get_candidates(&self.raw_buffer)
        };
        if cands.is_empty() {
            return OutputAction::passthrough();
        }
        self.mode = InputMode::JpFlow;
        self.jp_candidates = cands;
        if !self.jp_selecting {
            self.jp_selecting = true;
            self.selected_candidate_idx = 0;
        } else {
            self.selected_candidate_idx = (self.selected_candidate_idx + 1) % self.jp_candidates.len();
        }
        let target = self.jp_candidates[self.selected_candidate_idx].clone();
        let act = Self::diff_replace(&self.displayed_buffer, &target);
        self.displayed_buffer = target;
        self.last_committed_char = self.displayed_buffer.chars().last();
        act
    }

    /// Shift+Tab selects previous candidate for the focused segment (or previous whole-buffer candidate).
    pub fn handle_shift_tab(&mut self) -> OutputAction {
        if let Some(ref mut conv) = self.conv {
            if let Some(seg) = conv.segs.get_mut(conv.focus) {
                seg.prev_cand();
            }
            let target = conv.joined_surface();
            let act = Self::diff_replace(&self.displayed_buffer, &target);
            self.displayed_buffer = target;
            self.last_committed_char = self.displayed_buffer.chars().last();
            return act;
        }
        if self.jp_selecting && !self.jp_candidates.is_empty() {
            self.selected_candidate_idx = if self.selected_candidate_idx == 0 {
                self.jp_candidates.len() - 1
            } else {
                self.selected_candidate_idx - 1
            };
            let target = self.jp_candidates[self.selected_candidate_idx].clone();
            let act = Self::diff_replace(&self.displayed_buffer, &target);
            self.displayed_buffer = target;
            self.last_committed_char = self.displayed_buffer.chars().last();
            return act;
        }
        OutputAction::passthrough()
    }

    /// Arrow keys while converting: ←/→ move segment focus, Shift+←/→ resize boundary, ↑/↓ cycle candidates.
    pub fn handle_arrow(&mut self, dir: ArrowDir, shift: bool) -> OutputAction {
        let Some(ref mut conv) = self.conv else {
            return OutputAction::passthrough();
        };
        match (dir, shift) {
            (ArrowDir::Left, false) => {
                if conv.focus > 0 {
                    conv.focus -= 1;
                }
                OutputAction::emit(0, "")
            }
            (ArrowDir::Right, false) => {
                if conv.focus + 1 < conv.segs.len() {
                    conv.focus += 1;
                }
                OutputAction::emit(0, "")
            }
            (ArrowDir::Up, _) => {
                if let Some(seg) = conv.segs.get_mut(conv.focus) {
                    seg.prev_cand();
                }
                let target = conv.joined_surface();
                let act = Self::diff_replace(&self.displayed_buffer, &target);
                self.displayed_buffer = target;
                self.last_committed_char = self.displayed_buffer.chars().last();
                act
            }
            (ArrowDir::Down, _) => {
                if let Some(seg) = conv.segs.get_mut(conv.focus) {
                    seg.next_cand();
                }
                let target = conv.joined_surface();
                let act = Self::diff_replace(&self.displayed_buffer, &target);
                self.displayed_buffer = target;
                self.last_committed_char = self.displayed_buffer.chars().last();
                act
            }
            (ArrowDir::Left, true) | (ArrowDir::Right, true) => {
                let delta = if dir == ArrowDir::Right { 1 } else { -1 };
                let src = conv.source_hira.clone();
                let focus = conv.focus;
                let old_segs = conv.segs.clone();
                if let Some(new_segs) = self.jp.resize_segment(&src, &old_segs, focus, delta) {
                    conv.segs = new_segs;
                    let target = conv.joined_surface();
                    let act = Self::diff_replace(&self.displayed_buffer, &target);
                    self.displayed_buffer = target;
                    self.last_committed_char = self.displayed_buffer.chars().last();
                    return act;
                }
                OutputAction::emit(0, "")
            }
        }
    }

    pub fn select_candidate(&mut self, idx: usize) -> OutputAction {
        if idx >= self.jp_candidates.len() {
            return OutputAction::emit(0, "");
        }
        let target = self.jp_candidates[idx].clone();
        let act = Self::diff_replace(&self.displayed_buffer, &target);
        self.displayed_buffer = target;
        self.last_committed_char = self.displayed_buffer.chars().last();
        self.reset_word();
        self.last_jp_commit = Some(Instant::now());
        self.mode = InputMode::JpFlow;
        act
    }

    fn finalize_jp_selection(&mut self) {
        if let Some(conv) = self.conv.take() {
            for seg in &conv.segs {
                self.learner.record(&seg.reading, &seg.surface);
            }
            self.learner.save_if_dirty();
        }
        self.last_committed_char = self.displayed_buffer.chars().last();
        self.reset_word();
        self.last_jp_commit = Some(Instant::now());
    }

    /// Space ALWAYS commits & inserts a space (even in JP_FLOW).
    pub fn handle_space(&mut self, from_touch: bool) -> OutputAction {
        let now = Instant::now();
        self.just_inserted_double_space = None;
        self.last_punct_at = None;

        if self.mode == InputMode::JpFlow && !self.raw_buffer.is_empty() {
            // Smart English rescue for words like "is" -> "いs"
            if !self.jp_selecting
                && self.raw_buffer.len() >= 2
                && romaji_to_hiragana(&self.raw_buffer, true).chars().any(|c| c.is_ascii_alphabetic())
            {
                let restored = format!("{} ", self.raw_buffer);
                let act = Self::diff_replace(&self.displayed_buffer, &restored);
                self.reset_word();
                self.mode = InputMode::AutoViEn;
                self.last_committed_char = Some(' ');
                if self.can_double_space(from_touch) {
                    self.pending_double_space = true;
                    self.last_space_at = Some(now);
                    self.last_double_space_is_jp = false;
                }
                return act;
            }

            let last_ch = self.displayed_buffer.chars().last();
            let act = if self.jp_selecting {
                self.finalize_jp_selection();
                OutputAction::emit(0, " ")
            } else {
                let is_kana = self.raw_buffer.chars().next().map(is_japanese_char).unwrap_or(false);
                let final_text = if is_kana {
                    self.displayed_buffer.clone()
                } else {
                    romaji_to_hiragana(&self.raw_buffer, true)
                };
                let a = Self::diff_replace(&self.displayed_buffer, &format!("{} ", final_text));
                self.reset_word();
                self.last_jp_commit = Some(now);
                a
            };

            if let Some(lc) = last_ch {
                if self.can_double_space(from_touch) {
                    self.pending_double_space = true;
                    self.last_space_at = Some(now);
                    self.last_double_space_is_jp = is_japanese_char(lc);
                }
            }
            self.last_committed_char = Some(' ');
            return act;
        }

        // Touch Double-Space -> ". " or "。"
        if self.pending_double_space && self.raw_buffer.is_empty() && self.can_double_space(from_touch) {
            if let Some(prev) = self.last_space_at {
                if now.duration_since(prev).as_millis() as u64 <= self.config.double_space_timeout_ms {
                    self.pending_double_space = false;
                    if self.last_double_space_is_jp {
                        self.just_inserted_double_space = Some("。");
                        self.last_committed_char = Some('。');
                        return OutputAction::emit(1, "。");
                    } else {
                        self.just_inserted_double_space = Some(". ");
                        self.last_committed_char = Some(' ');
                        return OutputAction::emit(1, ". ");
                    }
                }
            }
        }

        let last_ch = self.displayed_buffer.chars().last().or(self.last_committed_char);
        if self.mode == InputMode::AutoViEn {
            if !self.raw_buffer.is_empty() {
                self.committed_words.push(CommittedWord {
                    raw: self.raw_buffer.clone(),
                    displayed: self.displayed_buffer.clone(),
                    bypass_english: self.bypass_english_for_word,
                    trailing_spaces: 1,
                });
                if self.committed_words.len() > 16 {
                    self.committed_words.remove(0);
                }
            } else if let Some(prev) = self.committed_words.last_mut() {
                prev.trailing_spaces += 1;
            }
        }
        self.reset_word();
        if let Some(lc) = last_ch {
            let is_word = lc.is_alphanumeric() || (is_japanese_char(lc) && !matches!(lc, '。' | '、' | '「' | '」'));
            if is_word && self.can_double_space(from_touch) {
                self.pending_double_space = true;
                self.last_space_at = Some(now);
                self.last_double_space_is_jp = is_japanese_char(lc);
            } else {
                self.pending_double_space = false;
            }
        } else {
            self.pending_double_space = false;
        }
        self.last_committed_char = Some(' ');
        OutputAction::emit(0, " ")
    }

    pub fn handle_enter(&mut self) -> OutputAction {
        self.just_inserted_double_space = None;
        self.pending_double_space = false;

        if self.mode == InputMode::JpFlow && !self.raw_buffer.is_empty() {
            if !self.jp_selecting {
                let hira = romaji_to_hiragana(&self.raw_buffer, true);
                let act = Self::diff_replace(&self.displayed_buffer, &hira);
                self.last_committed_char = hira.chars().last();
                self.reset_word();
                self.last_jp_commit = Some(Instant::now());
                return act;
            } else {
                self.finalize_jp_selection();
                return OutputAction::emit(0, "");
            }
        }

        // Safe Enter Guard (350ms)
        if let Some(ts) = self.last_jp_commit {
            if ts.elapsed().as_millis() as u64 <= self.config.jp_enter_guard_ms {
                return OutputAction::emit(0, "");
            }
        }

        self.reset_all_transient();
        self.last_committed_char = Some('\n');
        if self.mode == InputMode::JpFlow && self.config.auto_exit_jp_on_newline {
            self.mode = InputMode::AutoViEn;
        }
        OutputAction::passthrough()
    }

    pub fn handle_backspace(&mut self) -> OutputAction {
        self.pending_double_space = false;
        if let Some(inserted) = self.just_inserted_double_space.take() {
            return OutputAction::emit(inserted.chars().count(), "  ");
        }
        if self.raw_buffer.is_empty() {
            if self.mode == InputMode::AutoViEn {
                if let Some(last) = self.committed_words.last_mut() {
                    if last.trailing_spaces > 1 {
                        last.trailing_spaces -= 1;
                    } else if let Some(restored) = self.committed_words.pop() {
                        self.raw_buffer = restored.raw;
                        self.displayed_buffer = restored.displayed;
                        self.bypass_english_for_word = restored.bypass_english;
                        self.last_committed_char = self.displayed_buffer.chars().last();
                        return OutputAction::passthrough();
                    }
                }
            }
            self.last_committed_char = None;
            return OutputAction::passthrough();
        }
        if self.jp_selecting {
            self.jp_selecting = false;
            let hira = romaji_to_hiragana(&self.raw_buffer, false);
            let act = Self::diff_replace(&self.displayed_buffer, &hira);
            self.displayed_buffer = hira;
            return act;
        }
        if self.mode == InputMode::AutoViEn && is_english_common(&self.raw_buffer) {
            self.bypass_english_for_word = true;
        }
        self.raw_buffer.pop();
        if self.raw_buffer.is_empty() {
            let bs = self.displayed_buffer.chars().count();
            self.reset_word();
            self.last_committed_char = None;
            return OutputAction::emit(bs, "");
        }
        let new_disp = match self.mode {
            InputMode::JpFlow => {
                let d = romaji_to_hiragana(&self.raw_buffer, false);
                self.jp_candidates = self.jp.get_candidates(&self.raw_buffer);
                d
            }
            InputMode::EnOnly => self.raw_buffer.clone(),
            InputMode::AutoViEn => telex_process(
                &self.raw_buffer,
                self.config.modern_tone_placement,
                self.config.auto_english_restore && !self.bypass_english_for_word,
            ).0,
        };
        let act = Self::diff_replace(&self.displayed_buffer, &new_disp);
        self.displayed_buffer = new_disp;
        act
    }

    pub fn handle_escape(&mut self) -> OutputAction {
        self.pending_double_space = false;
        self.just_inserted_double_space = None;
        if self.conv.is_some() {
            let hira = self.conv.as_ref().map(|c| c.source_hira.clone()).unwrap_or_default();
            self.conv = None;
            self.jp_selecting = false;
            let act = Self::diff_replace(&self.displayed_buffer, &hira);
            self.displayed_buffer = hira;
            self.last_committed_char = self.displayed_buffer.chars().last();
            return act;
        }
        if !self.raw_buffer.is_empty() && self.displayed_buffer != self.raw_buffer {
            let raw = self.raw_buffer.clone();
            let act = Self::diff_replace(&self.displayed_buffer, &raw);
            self.reset_word();
            self.mode = InputMode::AutoViEn;
            self.last_committed_char = raw.chars().last();
            return act;
        }
        if self.mode == InputMode::JpFlow {
            self.reset_word();
            self.mode = InputMode::AutoViEn;
            return OutputAction::emit(0, "");
        }
        self.reset_word();
        OutputAction::passthrough()
    }
}
