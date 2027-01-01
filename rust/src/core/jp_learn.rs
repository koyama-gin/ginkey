//! Lightweight persistent user-preference learner for Japanese segment conversions (`~/.ginkey/jp_learn.json`).

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use super::ai_coach::data_dir;
use super::lattice::Segment;

const MAX_ENTRIES: usize = 5000;

#[derive(Debug, Default)]
pub struct JpLearner {
    /// Key: "reading\tsurface" -> selection count
    counts: HashMap<String, u32>,
    dirty: bool,
}

pub fn learn_path() -> PathBuf {
    data_dir().join("jp_learn.json")
}

impl JpLearner {
    pub fn load() -> Self {
        let p = learn_path();
        let Ok(raw) = fs::read_to_string(&p) else {
            return Self::default();
        };
        let mut counts = HashMap::new();
        for line in raw.lines() {
            let t = line.trim().trim_end_matches(',');
            if let Some((k, v)) = t.split_once("\":") {
                if let Some(key) = k.strip_prefix('"') {
                    if let Ok(n) = v.trim().parse::<u32>() {
                        if n > 0 {
                            counts.insert(key.replace("\\t", "\t").replace("\\\"", "\"").replace("\\\\", "\\"), n);
                        }
                    }
                }
            }
        }
        Self {
            counts,
            dirty: false,
        }
    }

    pub fn record(&mut self, reading: &str, surface: &str) {
        if reading.is_empty() || surface.is_empty() || reading == surface {
            return;
        }
        let key = format!("{}\t{}", reading, surface);
        if self.counts.len() >= MAX_ENTRIES && !self.counts.contains_key(&key) {
            // Simple eviction: drop one entry with count == 1
            if let Some(evict) = self
                .counts
                .iter()
                .find(|(_, &c)| c <= 1)
                .map(|(k, _)| k.clone())
            {
                self.counts.remove(&evict);
            } else {
                return;
            }
        }
        *self.counts.entry(key).or_insert(0) += 1;
        self.dirty = true;
    }

    pub fn boost_score(&self, reading: &str, surface: &str) -> u32 {
        let key = format!("{}\t{}", reading, surface);
        self.counts.get(&key).copied().unwrap_or(0)
    }

    /// Re-order candidates in each segment so frequently chosen surfaces float to the top.
    pub fn apply_to_segments(&self, segs: &mut [Segment]) {
        if self.counts.is_empty() {
            return;
        }
        for seg in segs.iter_mut() {
            if seg.cands.len() <= 1 {
                continue;
            }
            let reading = seg.reading.clone();
            let mut best_idx = 0usize;
            let mut best_boost = self.boost_score(&reading, &seg.cands[0].surface);
            for (i, c) in seg.cands.iter().enumerate().skip(1) {
                let b = self.boost_score(&reading, &c.surface);
                if b > best_boost {
                    best_boost = b;
                    best_idx = i;
                }
            }
            if best_idx > 0 && best_boost > 0 {
                let picked = seg.cands.remove(best_idx);
                seg.cands.insert(0, picked);
                seg.sel = 0;
                seg.surface = seg.cands[0].surface.clone();
            }
        }
    }

    pub fn save_if_dirty(&mut self) {
        if !self.dirty {
            return;
        }
        let p = learn_path();
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let mut out = String::from("{\n");
        let mut items: Vec<(&String, &u32)> = self.counts.iter().collect();
        items.sort_by(|a, b| b.1.cmp(a.1));
        for (i, (k, v)) in items.iter().enumerate() {
            let esc = k.replace('\\', "\\\\").replace('"', "\\\"").replace('\t', "\\t");
            let comma = if i + 1 < items.len() { "," } else { "" };
            out.push_str(&format!("  \"{}\": {}{}\n", esc, v, comma));
        }
        out.push_str("}\n");
        let tmp = p.with_extension("json.tmp");
        if fs::write(&tmp, out.as_bytes()).is_ok() {
            let _ = fs::rename(&tmp, &p);
            self.dirty = false;
        }
    }
}
