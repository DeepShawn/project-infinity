//! Seed mixing and state hashing.

/// SplitMix64's finaliser: a good bijective scrambler of 64 bits.
#[inline] pub const fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
/// Derives a child seed. Every generated thing in the universe is addressed by a chain of these.
#[inline] pub const fn seed(parent: u64, k: u64) -> u64 { mix64(parent ^ mix64(k.wrapping_add(0x9E37_79B9_7F4A_7C15))) }
#[inline] pub const fn seed3(parent: u64, x: i64, y: i64, z: i64) -> u64 { seed(seed(seed(parent, x as u64), y as u64), z as u64) }

/// Order-sensitive 64-bit hash of simulation state, used to prove that replays agree bit for bit.
#[derive(Clone, Debug)]
pub struct StateHasher(u64);
impl Default for StateHasher { fn default() -> Self { Self::new() } }
impl StateHasher {
    pub fn new() -> Self { StateHasher(0xCBF2_9CE4_8422_2325) }
    #[inline] pub fn u64(&mut self, v: u64) -> &mut Self { self.0 = mix64(self.0.rotate_left(5) ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15); self }
    /// Hashes the bit pattern; -0.0 and 0.0 count as equal because they behave the same.
    #[inline] pub fn f64(&mut self, v: f64) -> &mut Self { self.u64(if v == 0.0 { 0 } else { v.to_bits() }) }
    pub fn f64s(&mut self, v: &[f64]) -> &mut Self { for x in v { self.f64(*x); } self }
    pub fn bytes(&mut self, v: &[u8]) -> &mut Self {
        for c in v.chunks(8) { let mut b = [0u8; 8]; b[..c.len()].copy_from_slice(c); self.u64(u64::from_le_bytes(b)); }
        self.u64(v.len() as u64)
    }
    pub fn finish(&self) -> u64 { mix64(self.0) }
}

/// CRC-32 (IEEE), for spotting damaged saves and mistyped share codes.
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 { c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 } }
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn crc_matches_the_standard_check_value() { assert_eq!(crc32(b"123456789"), 0xCBF4_3926) }
    #[test] fn hash_depends_on_order_and_length() {
        let h = |v: &[f64]| { let mut s = StateHasher::new(); s.f64s(v); s.finish() };
        assert_ne!(h(&[1.0, 2.0]), h(&[2.0, 1.0]));
        assert_eq!(h(&[0.0]), h(&[-0.0]));
        assert_ne!(h(&[0.0]), h(&[0.0, 0.0]));
    }
}
