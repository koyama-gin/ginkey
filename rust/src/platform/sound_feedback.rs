//! Zero-disk-I/O in-memory synthesized tactile WAV playback via Win32 PlaySoundW(SND_MEMORY).
use std::f32::consts::PI;

pub fn synthesize_click_wav(freq_start: f32, freq_end: f32, duration_ms: f32, volume: f32) -> Vec<u8> {
    let sample_rate: u32 = 22050;
    let n_samples = ((sample_rate as f32) * (duration_ms / 1000.0)).max(1.0) as usize;
    let data_bytes = (n_samples * 2) as u32;

    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..n_samples {
        let t = i as f32 / sample_rate as f32;
        let p = i as f32 / n_samples as f32;
        let attack = (i as f32 / (sample_rate as f32 * 0.0015).max(1.0)).min(1.0);
        let decay = (-7.5 * p).exp();
        let freq = freq_start + (freq_end - freq_start) * p.powf(0.7);
        let tone = (2.0 * PI * freq * t).sin();
        let harmonic = 0.30 * (2.0 * PI * (freq * 2.15) * t).sin() * (-12.0 * p).exp();
        let s = ((tone + harmonic) * attack * decay * volume).clamp(-1.0, 1.0);
        wav.extend_from_slice(&((s * 32767.0) as i16).to_le_bytes());
    }
    wav
}

pub struct TouchSoundFeedback {
    pub enabled: bool,
    tap_wav: Vec<u8>,
    space_wav: Vec<u8>,
    action_wav: Vec<u8>,
}

impl TouchSoundFeedback {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            tap_wav: synthesize_click_wav(1080.0, 560.0, 17.0, 0.28),
            space_wav: synthesize_click_wav(520.0, 260.0, 24.0, 0.36),
            action_wav: synthesize_click_wav(820.0, 440.0, 16.0, 0.26),
        }
    }

    pub fn play(&self, kind: &str) {
        if !self.enabled {
            return;
        }
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
            let buf = match kind {
                "space" => &self.space_wav,
                "action" => &self.action_wav,
                _ => &self.tap_wav,
            };
            PlaySoundW(buf.as_ptr() as *const u16, std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
        #[cfg(not(windows))]
        let _ = (&self.tap_wav, &self.space_wav, &self.action_wav, kind);
    }
}
