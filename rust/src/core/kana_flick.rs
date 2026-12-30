//! Japanese 12-key (9+3) Kana Flick layout & dakuten/handakuten/small-kana cycler.

pub const FLICK_KEY_MAP: &[(char, [char; 5])] = &[
    ('あ', ['あ', 'い', 'う', 'え', 'お']),
    ('か', ['か', 'き', 'く', 'け', 'こ']),
    ('さ', ['さ', 'し', 'す', 'せ', 'そ']),
    ('た', ['た', 'ち', 'つ', 'て', 'と']),
    ('な', ['な', 'に', 'ぬ', 'ね', 'の']),
    ('は', ['は', 'ひ', 'ふ', 'へ', 'ほ']),
    ('ま', ['ま', 'み', 'む', 'め', 'も']),
    ('や', ['や', '「', 'ゆ', '」', 'よ']),
    ('ら', ['ら', 'り', 'る', 'れ', 'ろ']),
    ('わ', ['わ', 'を', 'ん', 'ー', '〜']),
    ('、', ['、', '。', '？', '！', '…']),
];

const KANA_CYCLES: &[&[char]] = &[
    &['あ', 'ぁ'], &['い', 'ぃ'], &['う', 'ぅ', 'ゔ'], &['え', 'ぇ'], &['お', 'ぉ'],
    &['か', 'が'], &['き', 'ぎ'], &['く', 'ぐ'], &['け', 'げ'], &['こ', 'ご'],
    &['さ', 'ざ'], &['し', 'じ'], &['す', 'ず'], &['せ', 'ぜ'], &['そ', 'ぞ'],
    &['た', 'だ'], &['ち', 'ぢ'], &['つ', 'っ', 'づ'], &['て', 'で'], &['と', 'ど'],
    &['は', 'ば', 'ぱ'], &['ひ', 'び', 'ぴ'], &['ふ', 'ぶ', 'ぷ'], &['へ', 'べ', 'ぺ'], &['ほ', 'ぼ', 'ぽ'],
    &['や', 'ゃ'], &['ゆ', 'ゅ'], &['よ', 'ょ'], &['わ', 'ゎ'],
];

pub fn resolve_flick_direction(dx: f32, dy: f32, threshold: f32) -> usize {
    if dx.abs() < threshold && dy.abs() < threshold {
        return 0;
    }
    if dx.abs() >= dy.abs() {
        if dx < 0.0 { 1 } else { 3 }
    } else if dy < 0.0 {
        2
    } else {
        4
    }
}

pub fn resolve_flick_char(key_id: char, dx: f32, dy: f32, threshold: f32) -> char {
    if let Some(&(_, ring)) = FLICK_KEY_MAP.iter().find(|&&(k, _)| k == key_id) {
        ring[resolve_flick_direction(dx, dy, threshold)]
    } else {
        key_id
    }
}

pub fn cycle_kana_modifier(ch: char) -> Option<char> {
    for &ring in KANA_CYCLES {
        if let Some(pos) = ring.iter().position(|&c| c == ch) {
            return Some(ring[(pos + 1) % ring.len()]);
        }
    }
    None
}
