//! Builds compact binary `jp_dict.bin` (GKJD v1) from Google Mozc OSS dictionary data.
//! Usage:
//!   dictgen <mozc_data_dir> <out_jp_dict.bin> [max_cost] [max_per_reading]

use std::collections::{BTreeMap, HashMap};
use std::env;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;

const MAGIC: &[u8; 4] = b"GKJD";
const VERSION: u16 = 1;
const UNK_POS_FALLBACK: u32 = 1851; // 名詞,一般,*,*,*,*,*

#[derive(Clone)]
struct RawEntry {
    surface: String,
    lid: u16,
    rid: u16,
    cost: u16,
}

fn find_unk_pos_id(id_def_path: &Path) -> u32 {
    if let Ok(file) = File::open(id_def_path) {
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if let Some((id_str, rest)) = trimmed.split_once(' ') {
                if rest == "名詞,一般,*,*,*,*,*" {
                    if let Ok(id) = id_str.parse::<u32>() {
                        return id;
                    }
                }
            }
        }
    }
    UNK_POS_FALLBACK
}

fn read_connection_matrix(path: &Path) -> (u32, Vec<u16>) {
    let file = File::open(path).expect("failed to open connection_single_column.txt");
    let mut lines = BufReader::new(file).lines();
    let n: usize = lines
        .next()
        .expect("empty connection file")
        .expect("read header line")
        .trim()
        .parse()
        .expect("invalid matrix dimension");
    let expected = n * n;
    let mut data = Vec::with_capacity(expected);
    for line in lines.map_while(Result::ok) {
        let s = line.trim();
        if s.is_empty() {
            continue;
        }
        let v: i32 = s.parse().expect("invalid matrix cost");
        data.push(v.clamp(0, u16::MAX as i32) as u16);
    }
    assert_eq!(
        data.len(),
        expected,
        "matrix size mismatch: got {}, expected {}",
        data.len(),
        expected
    );
    (n as u32, data)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: dictgen <mozc_data_dir> <out_jp_dict.bin> [max_cost] [max_per_reading]");
        std::process::exit(1);
    }
    let data_dir = Path::new(&args[1]);
    let out_path = Path::new(&args[2]);
    let max_cost: u16 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9500);
    let max_per_reading: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(10);

    let unk_pos_id = find_unk_pos_id(&data_dir.join("id.def"));
    println!("[1/4] Reading connection matrix (unk_pos_id={})...", unk_pos_id);
    let (matrix_size, matrix) = read_connection_matrix(&data_dir.join("connection_single_column.txt"));
    println!("      matrix_size={} ({} entries)", matrix_size, matrix.len());

    println!("[2/4] Reading dictionary00..09.txt (max_cost={})...", max_cost);
    // reading -> (surface, lid, rid) -> min cost
    let mut by_reading: BTreeMap<String, HashMap<(String, u16, u16), u16>> = BTreeMap::new();
    let mut total_lines = 0usize;
    let mut kept_lines = 0usize;

    for idx in 0..=9 {
        let p = data_dir.join(format!("dictionary{:02}.txt", idx));
        if !p.exists() {
            continue;
        }
        let file = File::open(&p).expect("failed to open dictionary file");
        let reader = BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            total_lines += 1;
            let mut parts = line.trim_end_matches('\r').split('\t');
            let (Some(reading), Some(lid_s), Some(rid_s), Some(cost_s), Some(surface)) =
                (parts.next(), parts.next(), parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if reading.is_empty() || surface.is_empty() {
                continue;
            }
            let (Ok(lid), Ok(rid), Ok(cost_i)) =
                (lid_s.parse::<u16>(), rid_s.parse::<u16>(), cost_s.parse::<i32>())
            else {
                continue;
            };
            let cost = cost_i.clamp(0, u16::MAX as i32) as u16;
            // Always keep very short grammatical/particle entries regardless of cost threshold
            let is_short = reading.chars().count() <= 2;
            if cost > max_cost && !is_short {
                continue;
            }
            if (lid as u32) >= matrix_size || (rid as u32) >= matrix_size {
                continue;
            }
            kept_lines += 1;
            let map = by_reading.entry(reading.to_string()).or_default();
            let key = (surface.to_string(), lid, rid);
            map.entry(key)
                .and_modify(|c| {
                    if cost < *c {
                        *c = cost;
                    }
                })
                .or_insert(cost);
        }
    }
    println!(
        "      total_lines={}, kept_lines={}, unique_readings={}",
        total_lines,
        kept_lines,
        by_reading.len()
    );

    println!("[3/4] Sorting, pruning, and pooling UTF-8 strings...");
    let mut keys_idx: Vec<u32> = Vec::with_capacity(by_reading.len() + 1);
    let mut keys_pool: Vec<u8> = Vec::with_capacity(by_reading.len() * 12);
    let mut groups: Vec<u32> = Vec::with_capacity(by_reading.len() + 1);
    let mut entries_raw: Vec<(u32, u16, u16, u16, u16)> = Vec::new(); // (surf_off, lid, rid, cost, surf_len)
    let mut string_offsets: HashMap<String, u32> = HashMap::new();
    let mut strings_pool: Vec<u8> = Vec::new();

    for (reading, map) in by_reading {
        let mut list: Vec<RawEntry> = map
            .into_iter()
            .map(|((surface, lid, rid), cost)| RawEntry {
                surface,
                lid,
                rid,
                cost,
            })
            .collect();
        list.sort_by_key(|e| e.cost);

        // Keep more variants for short readings (particles, verb endings, single kanji)
        let cap = if reading.chars().count() <= 2 {
            max_per_reading.max(16)
        } else {
            max_per_reading
        };
        list.truncate(cap);

        if list.is_empty() {
            continue;
        }
        keys_idx.push(keys_pool.len() as u32);
        keys_pool.extend_from_slice(reading.as_bytes());
        groups.push(entries_raw.len() as u32);

        for e in list {
            let surf_len = e.surface.len();
            if surf_len > u16::MAX as usize {
                continue;
            }
            let surf_off = *string_offsets.entry(e.surface.clone()).or_insert_with(|| {
                let off = strings_pool.len() as u32;
                strings_pool.extend_from_slice(e.surface.as_bytes());
                off
            });
            entries_raw.push((surf_off, e.lid, e.rid, e.cost, surf_len as u16));
        }
    }
    keys_idx.push(keys_pool.len() as u32);
    groups.push(entries_raw.len() as u32);

    let reading_count = (keys_idx.len() - 1) as u32;
    let entry_count = entries_raw.len() as u32;
    let strings_len = strings_pool.len() as u32;

    // Align sections to 4 bytes
    let align4 = |v: usize| (v + 3) & !3;
    let header_size = 56usize;
    let matrix_offset = header_size;
    let matrix_bytes_len = matrix.len() * 2;
    let keys_idx_offset = align4(matrix_offset + matrix_bytes_len);
    let keys_idx_bytes_len = keys_idx.len() * 4;
    let keys_pool_offset = align4(keys_idx_offset + keys_idx_bytes_len);
    let groups_offset = align4(keys_pool_offset + keys_pool.len());
    let groups_bytes_len = groups.len() * 4;
    let entries_offset = align4(groups_offset + groups_bytes_len);
    let entries_bytes_len = entries_raw.len() * 12;
    let strings_offset = align4(entries_offset + entries_bytes_len);

    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).ok();
    }
    let out_file = File::create(out_path).expect("failed to create output jp_dict.bin");
    let mut w = BufWriter::new(out_file);

    // Header (56 bytes = 14 u32-sized slots)
    w.write_all(MAGIC).unwrap();
    w.write_all(&VERSION.to_le_bytes()).unwrap();
    w.write_all(&0u16.to_le_bytes()).unwrap();
    w.write_all(&matrix_size.to_le_bytes()).unwrap();
    w.write_all(&unk_pos_id.to_le_bytes()).unwrap();
    w.write_all(&reading_count.to_le_bytes()).unwrap();
    w.write_all(&entry_count.to_le_bytes()).unwrap();
    w.write_all(&(matrix_offset as u32).to_le_bytes()).unwrap();
    w.write_all(&(keys_idx_offset as u32).to_le_bytes()).unwrap();
    w.write_all(&(keys_pool_offset as u32).to_le_bytes()).unwrap();
    w.write_all(&(groups_offset as u32).to_le_bytes()).unwrap();
    w.write_all(&(entries_offset as u32).to_le_bytes()).unwrap();
    w.write_all(&(strings_offset as u32).to_le_bytes()).unwrap();
    w.write_all(&strings_len.to_le_bytes()).unwrap();
    w.write_all(&(keys_pool.len() as u32).to_le_bytes()).unwrap();

    let mut pos = header_size;
    let write_pad = |w: &mut BufWriter<File>, cur: &mut usize, target: usize| {
        while *cur < target {
            w.write_all(&[0]).unwrap();
            *cur += 1;
        }
    };

    write_pad(&mut w, &mut pos, matrix_offset);
    for v in &matrix {
        w.write_all(&v.to_le_bytes()).unwrap();
    }
    pos += matrix_bytes_len;

    write_pad(&mut w, &mut pos, keys_idx_offset);
    for v in &keys_idx {
        w.write_all(&v.to_le_bytes()).unwrap();
    }
    pos += keys_idx_bytes_len;

    write_pad(&mut w, &mut pos, keys_pool_offset);
    w.write_all(&keys_pool).unwrap();
    pos += keys_pool.len();

    write_pad(&mut w, &mut pos, groups_offset);
    for v in &groups {
        w.write_all(&v.to_le_bytes()).unwrap();
    }
    pos += groups_bytes_len;

    write_pad(&mut w, &mut pos, entries_offset);
    for &(surf_off, lid, rid, cost, surf_len) in &entries_raw {
        w.write_all(&surf_off.to_le_bytes()).unwrap();
        w.write_all(&lid.to_le_bytes()).unwrap();
        w.write_all(&rid.to_le_bytes()).unwrap();
        w.write_all(&cost.to_le_bytes()).unwrap();
        w.write_all(&surf_len.to_le_bytes()).unwrap();
    }
    pos += entries_bytes_len;

    write_pad(&mut w, &mut pos, strings_offset);
    w.write_all(&strings_pool).unwrap();
    w.flush().unwrap();

    let size = fs::metadata(out_path).unwrap().len();
    println!(
        "[4/4] Wrote {} ({:.2} MB, {} readings, {} entries, {} unique surfaces)",
        out_path.display(),
        size as f64 / 1_048_576.0,
        reading_count,
        entry_count,
        string_offsets.len()
    );
}
