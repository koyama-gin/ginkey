//! Zero-copy binary Mozc dictionary (`jp_dict.bin`, GKJD v1) + Viterbi sentence converter.

use std::fs;
use std::io;
use std::path::Path;

use super::japanese::hiragana_to_katakana;

const MAGIC: &[u8; 4] = b"GKJD";
const VERSION: u16 = 1;
const HEADER_SIZE: usize = 56;
const ENTRY_SIZE: usize = 12;
const MAX_WORD_CHARS: usize = 16;
const MAX_CANDS_PER_SEG: usize = 9;
const UNK_CHAR_COST: i32 = 12000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cand {
    pub surface: String,
    pub lid: u16,
    pub rid: u16,
    pub cost: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub reading: String,
    pub surface: String,
    pub cands: Vec<Cand>,
    pub sel: usize,
}

impl Segment {
    pub fn from_single(reading: String, surface: String, lid: u16, rid: u16, cost: i32) -> Self {
        let mut cands = Vec::with_capacity(3);
        cands.push(Cand {
            surface: surface.clone(),
            lid,
            rid,
            cost,
        });
        let hira = reading.clone();
        if !cands.iter().any(|c| c.surface == hira) {
            cands.push(Cand {
                surface: hira,
                lid,
                rid,
                cost: cost + 1,
            });
        }
        let kata = hiragana_to_katakana(&reading);
        if !kata.is_empty() && !cands.iter().any(|c| c.surface == kata) {
            cands.push(Cand {
                surface: kata,
                lid,
                rid,
                cost: cost + 2,
            });
        }
        Self {
            reading,
            surface,
            cands,
            sel: 0,
        }
    }

    pub fn current_lid(&self) -> u16 {
        self.cands.get(self.sel).map(|c| c.lid).unwrap_or(0)
    }

    pub fn current_rid(&self) -> u16 {
        self.cands.get(self.sel).map(|c| c.rid).unwrap_or(0)
    }

    pub fn select_idx(&mut self, idx: usize) {
        if idx < self.cands.len() {
            self.sel = idx;
            self.surface = self.cands[idx].surface.clone();
        }
    }

    pub fn next_cand(&mut self) {
        if !self.cands.is_empty() {
            let next = (self.sel + 1) % self.cands.len();
            self.select_idx(next);
        }
    }

    pub fn prev_cand(&mut self) {
        if !self.cands.is_empty() {
            let prev = if self.sel == 0 {
                self.cands.len() - 1
            } else {
                self.sel - 1
            };
            self.select_idx(prev);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RawDictEntry<'a> {
    pub surface: &'a str,
    pub lid: u16,
    pub rid: u16,
    pub cost: u16,
}

pub struct DictBin {
    data: Vec<u8>,
    matrix_size: usize,
    pub unk_pos_id: u16,
    reading_count: usize,
    entry_count: usize,
    matrix_offset: usize,
    keys_idx_offset: usize,
    keys_pool_offset: usize,
    groups_offset: usize,
    entries_offset: usize,
    strings_offset: usize,
    strings_len: usize,
    keys_pool_len: usize,
}

#[inline]
fn read_u16_le(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

impl DictBin {
    pub fn load(path: &Path) -> io::Result<Self> {
        let data = fs::read(path)?;
        Self::from_bytes(data)
    }

    pub fn from_bytes(data: Vec<u8>) -> io::Result<Self> {
        if data.len() < HEADER_SIZE {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "jp_dict.bin too small"));
        }
        if &data[0..4] != MAGIC {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid jp_dict.bin magic"));
        }
        let version = read_u16_le(&data, 4);
        if version != VERSION {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported jp_dict.bin version"));
        }
        let matrix_size = read_u32_le(&data, 8) as usize;
        let unk_pos_id = read_u32_le(&data, 12) as u16;
        let reading_count = read_u32_le(&data, 16) as usize;
        let entry_count = read_u32_le(&data, 20) as usize;
        let matrix_offset = read_u32_le(&data, 24) as usize;
        let keys_idx_offset = read_u32_le(&data, 28) as usize;
        let keys_pool_offset = read_u32_le(&data, 32) as usize;
        let groups_offset = read_u32_le(&data, 36) as usize;
        let entries_offset = read_u32_le(&data, 40) as usize;
        let strings_offset = read_u32_le(&data, 44) as usize;
        let strings_len = read_u32_le(&data, 48) as usize;
        let keys_pool_len = read_u32_le(&data, 52) as usize;

        // Bounds validation
        let matrix_end = matrix_offset + matrix_size * matrix_size * 2;
        let keys_idx_end = keys_idx_offset + (reading_count + 1) * 4;
        let keys_pool_end = keys_pool_offset + keys_pool_len;
        let groups_end = groups_offset + (reading_count + 1) * 4;
        let entries_end = entries_offset + entry_count * ENTRY_SIZE;
        let strings_end = strings_offset + strings_len;
        let need = matrix_end
            .max(keys_idx_end)
            .max(keys_pool_end)
            .max(groups_end)
            .max(entries_end)
            .max(strings_end);
        if need > data.len() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "truncated jp_dict.bin"));
        }

        Ok(Self {
            data,
            matrix_size,
            unk_pos_id,
            reading_count,
            entry_count,
            matrix_offset,
            keys_idx_offset,
            keys_pool_offset,
            groups_offset,
            entries_offset,
            strings_offset,
            strings_len,
            keys_pool_len,
        })
    }

    pub fn reading_count(&self) -> usize {
        self.reading_count
    }

    pub fn entry_count(&self) -> usize {
        self.entry_count
    }

    #[inline]
    pub fn conn(&self, rid_left: u16, lid_right: u16) -> i32 {
        let r = rid_left as usize;
        let l = lid_right as usize;
        if r >= self.matrix_size || l >= self.matrix_size {
            return 0;
        }
        let off = self.matrix_offset + (r * self.matrix_size + l) * 2;
        read_u16_le(&self.data, off) as i32
    }

    #[inline]
    fn key_at(&self, idx: usize) -> &str {
        let s = read_u32_le(&self.data, self.keys_idx_offset + idx * 4) as usize;
        let e = read_u32_le(&self.data, self.keys_idx_offset + (idx + 1) * 4) as usize;
        let bytes = &self.data[self.keys_pool_offset + s..self.keys_pool_offset + e.min(self.keys_pool_len)];
        std::str::from_utf8(bytes).unwrap_or("")
    }

    pub fn lookup(&self, reading: &str) -> Vec<RawDictEntry<'_>> {
        let mut lo = 0usize;
        let mut hi = self.reading_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match self.key_at(mid).cmp(reading) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => {
                    let g_start = read_u32_le(&self.data, self.groups_offset + mid * 4) as usize;
                    let g_end = read_u32_le(&self.data, self.groups_offset + (mid + 1) * 4) as usize;
                    let mut out = Vec::with_capacity(g_end.saturating_sub(g_start));
                    for ei in g_start..g_end.min(self.entry_count) {
                        let off = self.entries_offset + ei * ENTRY_SIZE;
                        let surf_off = read_u32_le(&self.data, off) as usize;
                        let lid = read_u16_le(&self.data, off + 4);
                        let rid = read_u16_le(&self.data, off + 6);
                        let cost = read_u16_le(&self.data, off + 8);
                        let surf_len = read_u16_le(&self.data, off + 10) as usize;
                        if surf_off + surf_len <= self.strings_len {
                            let sb = &self.data[self.strings_offset + surf_off..self.strings_offset + surf_off + surf_len];
                            if let Ok(surface) = std::str::from_utf8(sb) {
                                out.push(RawDictEntry {
                                    surface,
                                    lid,
                                    rid,
                                    cost,
                                });
                            }
                        }
                    }
                    return out;
                }
            }
        }
        Vec::new()
    }

    pub fn build_candidates(&self, reading: &str, best_surface: &str, best_lid: u16, best_rid: u16, best_cost: i32) -> Vec<Cand> {
        let mut cands: Vec<Cand> = Vec::with_capacity(MAX_CANDS_PER_SEG);
        cands.push(Cand {
            surface: best_surface.to_string(),
            lid: best_lid,
            rid: best_rid,
            cost: best_cost,
        });
        for e in self.lookup(reading) {
            if cands.len() >= MAX_CANDS_PER_SEG {
                break;
            }
            if !cands.iter().any(|c| c.surface == e.surface) {
                cands.push(Cand {
                    surface: e.surface.to_string(),
                    lid: e.lid,
                    rid: e.rid,
                    cost: e.cost as i32,
                });
            }
        }
        if cands.len() < MAX_CANDS_PER_SEG && !cands.iter().any(|c| c.surface == reading) {
            cands.push(Cand {
                surface: reading.to_string(),
                lid: self.unk_pos_id,
                rid: self.unk_pos_id,
                cost: best_cost + 500,
            });
        }
        let kata = hiragana_to_katakana(reading);
        if cands.len() < MAX_CANDS_PER_SEG && !kata.is_empty() && !cands.iter().any(|c| c.surface == kata) {
            cands.push(Cand {
                surface: kata,
                lid: self.unk_pos_id,
                rid: self.unk_pos_id,
                cost: best_cost + 600,
            });
        }
        cands
    }
}

#[derive(Clone)]
struct ViterbiNode {
    start: usize,
    end: usize,
    surface: String,
    lid: u16,
    rid: u16,
    word_cost: i32,
    total_cost: i32,
    prev_node: Option<usize>,
}

/// Convert a hiragana string into optimal segments using Viterbi with Mozc connection matrix.
/// `fixed_prefix` locks earlier segments (e.g. during boundary resize).
pub fn convert(dict: &DictBin, hira: &str, fixed_prefix: &[Segment]) -> Vec<Segment> {
    convert_with_forced_len(dict, hira, fixed_prefix, None)
}

/// Convert with an optional forced length (in chars) for the very first segment after `fixed_prefix`.
pub fn convert_with_forced_len(
    dict: &DictBin,
    hira: &str,
    fixed_prefix: &[Segment],
    forced_first_len: Option<usize>,
) -> Vec<Segment> {
    let mut out = fixed_prefix.to_vec();
    let prefix_chars: usize = fixed_prefix.iter().map(|s| s.reading.chars().count()).sum();
    let all_chars: Vec<char> = hira.chars().collect();
    if prefix_chars >= all_chars.len() {
        return out;
    }

    let tail_chars = &all_chars[prefix_chars..];
    let n = tail_chars.len();

    // Nodes grouped by end position `0..=n`
    let mut nodes: Vec<ViterbiNode> = Vec::with_capacity(n * 8 + 2);
    let mut at_end: Vec<Vec<usize>> = vec![Vec::new(); n + 1];

    // BOS node (or last fixed_prefix segment's rid)
    let bos_rid = fixed_prefix.last().map(|s| s.current_rid()).unwrap_or(0);
    nodes.push(ViterbiNode {
        start: 0,
        end: 0,
        surface: String::new(),
        lid: 0,
        rid: bos_rid,
        word_cost: 0,
        total_cost: 0,
        prev_node: None,
    });
    at_end[0].push(0);

    for start in 0..n {
        if at_end[start].is_empty() {
            continue;
        }
        let max_len = if start == 0 {
            if let Some(flen) = forced_first_len {
                flen.min(n).max(1)
            } else {
                (n - start).min(MAX_WORD_CHARS)
            }
        } else {
            (n - start).min(MAX_WORD_CHARS)
        };
        let min_len = if start == 0 {
            forced_first_len.map(|flen| flen.min(n).max(1)).unwrap_or(1)
        } else {
            1
        };

        for len in min_len..=max_len {
            let end = start + len;
            let sub: String = tail_chars[start..end].iter().collect();
            let entries = dict.lookup(&sub);
            let mut added_any = false;

            for e in entries {
                added_any = true;
                let mut best_prev = None;
                let mut best_cost = i32::MAX / 4;
                for &pidx in &at_end[start] {
                    let prev = &nodes[pidx];
                    let score = prev.total_cost + dict.conn(prev.rid, e.lid) + e.cost as i32;
                    if score < best_cost {
                        best_cost = score;
                        best_prev = Some(pidx);
                    }
                }
                if let Some(prev_node) = best_prev {
                    let idx = nodes.len();
                    nodes.push(ViterbiNode {
                        start,
                        end,
                        surface: e.surface.to_string(),
                        lid: e.lid,
                        rid: e.rid,
                        word_cost: e.cost as i32,
                        total_cost: best_cost,
                        prev_node: Some(prev_node),
                    });
                    at_end[end].push(idx);
                }
            }

            // Unknown-word fallback: single char always, or forced span when resizing
            let want_unk = !added_any && (len == 1 || (start == 0 && forced_first_len.is_some()));
            if want_unk {
                let is_ascii = sub.chars().all(|c| c.is_ascii_alphanumeric());
                let w_cost = if is_ascii { 3000 } else { UNK_CHAR_COST * len as i32 };
                let unk_id = dict.unk_pos_id;
                let mut best_prev = None;
                let mut best_cost = i32::MAX / 4;
                for &pidx in &at_end[start] {
                    let prev = &nodes[pidx];
                    let score = prev.total_cost + dict.conn(prev.rid, unk_id) + w_cost;
                    if score < best_cost {
                        best_cost = score;
                        best_prev = Some(pidx);
                    }
                }
                if let Some(prev_node) = best_prev {
                    let idx = nodes.len();
                    nodes.push(ViterbiNode {
                        start,
                        end,
                        surface: sub,
                        lid: unk_id,
                        rid: unk_id,
                        word_cost: w_cost,
                        total_cost: best_cost,
                        prev_node: Some(prev_node),
                    });
                    at_end[end].push(idx);
                }
            }
        }
    }

    // Pick best path ending at EOS (id = 0)
    let mut best_last: Option<usize> = None;
    let mut best_final = i32::MAX / 4;
    for &idx in &at_end[n] {
        let node = &nodes[idx];
        let score = node.total_cost + dict.conn(node.rid, 0);
        if score < best_final {
            best_final = score;
            best_last = Some(idx);
        }
    }

    let mut path = Vec::new();
    let mut cur = best_last;
    while let Some(idx) = cur {
        let node = &nodes[idx];
        if node.prev_node.is_none() {
            break;
        }
        path.push(node.clone());
        cur = node.prev_node;
    }
    path.reverse();

    for node in path {
        let reading: String = tail_chars[node.start..node.end].iter().collect();
        let cands = dict.build_candidates(&reading, &node.surface, node.lid, node.rid, node.word_cost);
        out.push(Segment {
            reading,
            surface: node.surface,
            cands,
            sel: 0,
        });
    }
    out
}
