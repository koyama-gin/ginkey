//! Configuration & per-app language memory for TriKey Win11 (Rust).
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct TriKeyConfig {
    pub double_space_period: bool,
    pub double_space_on_hardware: bool,
    pub double_space_timeout_ms: u64,
    pub modern_tone_placement: bool,
    pub auto_english_restore: bool,
    pub auto_exit_jp_on_newline: bool,
    pub auto_return_to_vi_en_on_telex: bool,
    pub jp_enter_guard_ms: u64,
    pub jp_sentence_mode: bool,
    pub auto_disable_in_code_apps: bool,
    pub per_app_modes: HashMap<String, String>,
}

impl Default for TriKeyConfig {
    fn default() -> Self {
        Self {
            double_space_period: true,
            double_space_on_hardware: false,
            double_space_timeout_ms: 550,
            modern_tone_placement: true,
            auto_english_restore: true,
            auto_exit_jp_on_newline: true,
            auto_return_to_vi_en_on_telex: true,
            jp_enter_guard_ms: 350,
            jp_sentence_mode: true,
            auto_disable_in_code_apps: false,
            per_app_modes: HashMap::new(),
        }
    }
}
