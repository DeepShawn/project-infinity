//! Letters made of dots, for the little screen: GNU Unifont (SIL Open Font License 1.1).

static DATA: &[u8] = include_bytes!("../../../assets/fonts/pixel.bin");
const ASCII: usize = 95 * 16;

/// The width of a character, 8 or 16, and its sixteen rows, the leftmost dot in the highest bit.
pub fn glyph(c: char) -> (i32, [u16; 16]) {
    let code = c as u32;
    if (0x20..0x7F).contains(&code) { let at = (code as usize - 0x20) * 16; return (8, std::array::from_fn(|i| (DATA[at + i] as u16) << 8)) }
    let n = u16::from_le_bytes([DATA[ASCII], DATA[ASCII + 1]]) as usize;
    let codes = &DATA[ASCII + 2..ASCII + 2 + n * 2];
    let (mut lo, mut hi) = (0, n);
    while lo < hi { let mid = (lo + hi) / 2; if (u16::from_le_bytes([codes[mid * 2], codes[mid * 2 + 1]]) as u32) < code { lo = mid + 1 } else { hi = mid } }
    if lo < n && u16::from_le_bytes([codes[lo * 2], codes[lo * 2 + 1]]) as u32 == code { let at = ASCII + 2 + n * 2 + lo * 32; return (16, std::array::from_fn(|i| u16::from_be_bytes([DATA[at + i * 2], DATA[at + i * 2 + 1]]))) }
    // An empty square for what it does not know.
    (16, std::array::from_fn(|i| match i { 2 | 13 => 0x3FFC, 3..=12 => 0x2004, _ => 0 }))
}
