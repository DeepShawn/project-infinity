//! Compact binary encoding, a small LZ compressor and text-safe share codes.
//!
//! The byte format is little-endian and independent of platform, so a save made on Android opens
//! on Windows and in a browser. Decoding never panics: every length is checked against the input.

use crate::math::{Biv4, Quat, Rot4, V3, V4};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError { Eof, BadValue(&'static str), BadChecksum, NewerVersion(u16), NotASave }
impl core::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DecodeError::Eof => write!(f, "数据不完整"),
            DecodeError::BadValue(s) => write!(f, "数据无效：{s}"),
            DecodeError::BadChecksum => write!(f, "校验失败，内容可能已损坏"),
            DecodeError::NewerVersion(v) => write!(f, "来自更新的版本（格式 {v}）"),
            DecodeError::NotASave => write!(f, "这不是掌中无限的数据"),
        }
    }
}
type R<T> = Result<T, DecodeError>;

#[derive(Default, Clone, Debug)]
pub struct Writer { pub buf: Vec<u8> }
impl Writer {
    pub fn new() -> Self { Self::default() }
    pub fn u8(&mut self, v: u8) { self.buf.push(v) }
    pub fn bool(&mut self, v: bool) { self.u8(v as u8) }
    /// LEB128: small numbers take one byte.
    pub fn uint(&mut self, mut v: u64) { while v >= 0x80 { self.buf.push(v as u8 | 0x80); v >>= 7 } self.buf.push(v as u8) }
    pub fn int(&mut self, v: i64) { self.uint(((v << 1) ^ (v >> 63)) as u64) }
    pub fn u32le(&mut self, v: u32) { self.buf.extend_from_slice(&v.to_le_bytes()) }
    pub fn u64le(&mut self, v: u64) { self.buf.extend_from_slice(&v.to_le_bytes()) }
    pub fn f32(&mut self, v: f32) { self.buf.extend_from_slice(&v.to_le_bytes()) }
    pub fn f64(&mut self, v: f64) { self.buf.extend_from_slice(&v.to_le_bytes()) }
    /// A number that is usually a small multiple of 1/64: editor coordinates cost one or two bytes.
    pub fn grid(&mut self, v: f64) {
        let q = (v * 64.0).round();
        if q / 64.0 == v && q.abs() < 1e12 { self.int((q as i64) << 1) } else { self.int(1); self.f64(v) }
    }
    pub fn bytes(&mut self, v: &[u8]) { self.uint(v.len() as u64); self.buf.extend_from_slice(v) }
    pub fn str(&mut self, v: &str) { self.bytes(v.as_bytes()) }
}

#[derive(Clone, Debug)]
pub struct Reader<'a> { b: &'a [u8], p: usize }
impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Self { Reader { b, p: 0 } }
    pub fn left(&self) -> usize { self.b.len() - self.p }
    pub fn take(&mut self, n: usize) -> R<&'a [u8]> {
        if n > self.left() { return Err(DecodeError::Eof) }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    pub fn u8(&mut self) -> R<u8> { Ok(self.take(1)?[0]) }
    pub fn bool(&mut self) -> R<bool> { match self.u8()? { 0 => Ok(false), 1 => Ok(true), _ => Err(DecodeError::BadValue("bool")) } }
    pub fn uint(&mut self) -> R<u64> {
        let (mut v, mut s) = (0u64, 0);
        loop {
            let b = self.u8()?;
            if s >= 63 && b > 1 { return Err(DecodeError::BadValue("varint")) }
            v |= ((b & 0x7F) as u64) << s;
            if b & 0x80 == 0 { return Ok(v) }
            s += 7;
        }
    }
    pub fn int(&mut self) -> R<i64> { let v = self.uint()?; Ok((v >> 1) as i64 ^ -((v & 1) as i64)) }
    pub fn u32le(&mut self) -> R<u32> { Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap())) }
    pub fn u64le(&mut self) -> R<u64> { Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap())) }
    pub fn f32(&mut self) -> R<f32> { Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap())) }
    pub fn f64(&mut self) -> R<f64> { Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap())) }
    /// For untrusted numbers: rejects NaN and infinities.
    pub fn finite(&mut self) -> R<f64> { let v = self.f64()?; if v.is_finite() { Ok(v) } else { Err(DecodeError::BadValue("非有限数")) } }
    pub fn grid(&mut self) -> R<f64> { let v = self.int()?; if v & 1 == 0 { Ok((v >> 1) as f64 / 64.0) } else { self.finite() } }
    /// A length that must be plausible: at least `min` bytes of input remain for each element.
    pub fn len(&mut self, min: usize) -> R<usize> {
        let n = usize::dec(self)?;
        if n.saturating_mul(min.max(1)) > self.left() { return Err(DecodeError::Eof) }
        Ok(n)
    }
    pub fn bytes(&mut self) -> R<&'a [u8]> { let n = self.len(1)?; self.take(n) }
    pub fn str(&mut self) -> R<String> { String::from_utf8(self.bytes()?.to_vec()).map_err(|_| DecodeError::BadValue("utf-8")) }
}

pub trait Codec: Sized {
    fn enc(&self, w: &mut Writer);
    fn dec(r: &mut Reader) -> R<Self>;
    fn to_bytes(&self) -> Vec<u8> { let mut w = Writer::new(); self.enc(&mut w); w.buf }
    fn from_bytes(b: &[u8]) -> R<Self> { Self::dec(&mut Reader::new(b)) }
}
macro_rules! prim { ($($t:ty, $e:ident, $d:ident, $as:ty);+) => { $(impl Codec for $t {
    fn enc(&self, w: &mut Writer) { w.$e(*self as $as) }
    fn dec(r: &mut Reader) -> R<Self> { <$t>::try_from(r.$d()?).map_err(|_| DecodeError::BadValue(stringify!($t))) }
})+ } }
prim!(u8, uint, uint, u64; i8, int, int, i64; u16, uint, uint, u64; u32, uint, uint, u64; u64, uint, uint, u64; i16, int, int, i64; i32, int, int, i64; i64, int, int, i64);
impl Codec for usize { fn enc(&self, w: &mut Writer) { w.uint(*self as u64) } fn dec(r: &mut Reader) -> R<Self> { usize::try_from(r.uint()?).map_err(|_| DecodeError::BadValue("usize")) } }
impl Codec for bool { fn enc(&self, w: &mut Writer) { w.bool(*self) } fn dec(r: &mut Reader) -> R<Self> { r.bool() } }
impl Codec for f32 { fn enc(&self, w: &mut Writer) { w.f32(*self) } fn dec(r: &mut Reader) -> R<Self> { r.f32() } }
impl Codec for f64 { fn enc(&self, w: &mut Writer) { w.f64(*self) } fn dec(r: &mut Reader) -> R<Self> { r.f64() } }
impl Codec for String { fn enc(&self, w: &mut Writer) { w.str(self) } fn dec(r: &mut Reader) -> R<Self> { r.str() } }
impl<T: Codec> Codec for Option<T> {
    fn enc(&self, w: &mut Writer) { match self { None => w.u8(0), Some(v) => { w.u8(1); v.enc(w) } } }
    fn dec(r: &mut Reader) -> R<Self> { if r.bool()? { Ok(Some(T::dec(r)?)) } else { Ok(None) } }
}
impl<T: Codec> Codec for Vec<T> {
    fn enc(&self, w: &mut Writer) { w.uint(self.len() as u64); for v in self { v.enc(w) } }
    fn dec(r: &mut Reader) -> R<Self> { let n = r.len(1)?; (0..n).map(|_| T::dec(r)).collect() }
}
impl<T: Codec + Copy + Default, const N: usize> Codec for [T; N] {
    fn enc(&self, w: &mut Writer) { for v in self { v.enc(w) } }
    fn dec(r: &mut Reader) -> R<Self> { let mut o = [T::default(); N]; for v in &mut o { *v = T::dec(r)? } Ok(o) }
}
impl<A: Codec, B: Codec, C: Codec> Codec for (A, B, C) { fn enc(&self, w: &mut Writer) { self.0.enc(w); self.1.enc(w); self.2.enc(w) } fn dec(r: &mut Reader) -> R<Self> { Ok((A::dec(r)?, B::dec(r)?, C::dec(r)?)) } }
impl<A: Codec, B: Codec, C: Codec, D: Codec> Codec for (A, B, C, D) { fn enc(&self, w: &mut Writer) { self.0.enc(w); self.1.enc(w); self.2.enc(w); self.3.enc(w) } fn dec(r: &mut Reader) -> R<Self> { Ok((A::dec(r)?, B::dec(r)?, C::dec(r)?, D::dec(r)?)) } }
impl<A: Codec, B: Codec> Codec for (A, B) { fn enc(&self, w: &mut Writer) { self.0.enc(w); self.1.enc(w) } fn dec(r: &mut Reader) -> R<Self> { Ok((A::dec(r)?, B::dec(r)?)) } }

/// Implements [`Codec`] field by field, in the order written. Changing the list is a format change.
#[macro_export]
macro_rules! codec_struct { ($t:ty { $($f:ident),+ $(,)? }) => {
    impl $crate::Codec for $t {
        fn enc(&self, w: &mut $crate::Writer) { $($crate::Codec::enc(&self.$f, w);)+ }
        fn dec(r: &mut $crate::Reader) -> Result<Self, $crate::DecodeError> { Ok(Self { $($f: $crate::Codec::dec(r)?),+ }) }
    }
} }
/// Implements [`Codec`] for a fieldless enum with `ALL: &[Self]`; values are stored as one byte.
#[macro_export]
macro_rules! codec_enum { ($t:ty) => {
    impl $crate::Codec for $t {
        fn enc(&self, w: &mut $crate::Writer) { w.u8(<$t>::ALL.iter().position(|v| v == self).unwrap() as u8) }
        fn dec(r: &mut $crate::Reader) -> Result<Self, $crate::DecodeError> {
            <$t>::ALL.get(r.u8()? as usize).copied().ok_or($crate::DecodeError::BadValue(stringify!($t)))
        }
    }
} }
codec_struct!(V3 { x, y, z });
codec_struct!(V4 { x, y, z, w });
codec_struct!(Quat { x, y, z, w });
codec_struct!(Rot4 { l, r });
codec_struct!(Biv4 { xy, xz, xw, yz, yw, zw });
codec_struct!(crate::Rng { state, inc });
codec_struct!(crate::math::M4 { c });
codec_struct!(crate::math::Sim4 { s, r, t });

/// LZ77 with a 64 KiB window: `[literal count][literals][match length][distance]…`, varint coded.
pub fn compress(src: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.uint(src.len() as u64);
    let mut head = vec![u32::MAX; 1 << 13];
    let mut prev = vec![u32::MAX; src.len()];
    let key = |i: usize| (u32::from_le_bytes([src[i], src[i + 1], src[i + 2], src[i + 3]]).wrapping_mul(2_654_435_761) >> 19) as usize;
    let (mut i, mut lit) = (0, 0);
    while i < src.len() {
        let (mut bl, mut bd) = (0, 0);
        if i + 4 <= src.len() {
            let mut c = head[key(i)];
            let mut tries = 24;
            while c != u32::MAX && tries > 0 {
                let c0 = c as usize;
                if i - c0 > 65_535 { break }
                let mut l = 0;
                while i + l < src.len() && src[c0 + l] == src[i + l] { l += 1 }
                if l > bl { bl = l; bd = i - c0 }
                c = prev[c0];
                tries -= 1;
            }
        }
        if bl >= 5 {
            w.uint((i - lit) as u64);
            w.buf.extend_from_slice(&src[lit..i]);
            w.uint(bl as u64);
            w.uint(bd as u64);
            let end = i + bl;
            while i < end { if i + 4 <= src.len() { let k = key(i); prev[i] = head[k]; head[k] = i as u32 } i += 1 }
            lit = i;
        } else {
            if i + 4 <= src.len() { let k = key(i); prev[i] = head[k]; head[k] = i as u32 }
            i += 1;
        }
    }
    w.uint((src.len() - lit) as u64);
    w.buf.extend_from_slice(&src[lit..]);
    w.buf
}
pub fn decompress(b: &[u8], limit: usize) -> R<Vec<u8>> {
    let mut r = Reader::new(b);
    let n = usize::dec(&mut r)?;
    if n > limit { return Err(DecodeError::BadValue("过大")) }
    let mut o = Vec::with_capacity(n.min(1 << 20));
    loop {
        let l = usize::dec(&mut r)?;
        if l > n - o.len() { return Err(DecodeError::BadValue("lz")) }
        o.extend_from_slice(r.take(l)?);
        if o.len() >= n { break }
        let (m, d) = (usize::dec(&mut r)?, usize::dec(&mut r)?);
        if d == 0 || d > o.len() || m > n - o.len() { return Err(DecodeError::BadValue("lz")) }
        let s = o.len() - d;
        for k in 0..m { o.push(o[s + k]) }
        if o.len() >= n && r.left() == 0 { break }
    }
    if o.len() == n && r.left() == 0 { Ok(o) } else { Err(DecodeError::BadValue("lz")) }
}

/// `b ^ base`, run-length coded: what changed between two snapshots of similar layout.
pub fn delta(base: &[u8], b: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.uint(b.len() as u64);
    let x = |i: usize| b[i] ^ base.get(i).copied().unwrap_or(0);
    let mut i = 0;
    while i < b.len() {
        let z0 = i;
        while i < b.len() && x(i) == 0 { i += 1 }
        let l0 = i;
        // Stop a literal run only at two zeros in a row, where a new zero run pays for itself.
        while i < b.len() && !(x(i) == 0 && (i + 1 >= b.len() || x(i + 1) == 0)) { i += 1 }
        w.uint((l0 - z0) as u64);
        w.uint((i - l0) as u64);
        for k in l0..i { w.u8(x(k)) }
    }
    w.buf
}
pub fn undelta(base: &[u8], d: &[u8]) -> R<Vec<u8>> {
    let mut r = Reader::new(d);
    let n = usize::dec(&mut r)?;
    if n > 64 << 20 { return Err(DecodeError::BadValue("delta")) }
    let mut o = Vec::with_capacity(n.min(1 << 20));
    while o.len() < n {
        let (z, l) = (usize::dec(&mut r)?, usize::dec(&mut r)?);
        if z > n - o.len() || l > n - o.len() - z || (z == 0 && l == 0) { return Err(DecodeError::BadValue("delta")) }
        for _ in 0..z { o.push(base.get(o.len()).copied().unwrap_or(0)) }
        for v in r.take(l)? { o.push(v ^ base.get(o.len()).copied().unwrap_or(0)) }
    }
    if r.left() == 0 { Ok(o) } else { Err(DecodeError::BadValue("delta")) }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// URL-safe Base64 without padding: survives chat apps and address bars.
pub fn to_base64(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 4 / 3 + 3);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() { s.push(B64[(v >> (18 - 6 * i) & 63) as usize] as char) }
    }
    s
}
pub fn from_base64(s: &str) -> R<Vec<u8>> {
    let (mut o, mut v, mut n) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for c in s.bytes() {
        let d = match c {
            b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62, b'_' | b'/' => 63, b'=' | b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return Err(DecodeError::BadValue("分享码字符")),
        };
        v = v << 6 | d as u32;
        n += 6;
        if n >= 8 { n -= 8; o.push((v >> n) as u8); v &= (1 << n) - 1 }
    }
    Ok(o)
}

/// JSON string literal for measurements and inspection. Level names, titles
/// and graphics adapter strings can all come from outside the application.
pub fn quoted(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => { out.push('\\'); out.push(c) }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
fn names_can_be_inspected_verbatim() {
    assert_eq!(quoted("门\"\\\u{0}\r\n\t∞"), "\"门\\\"\\\\\\u0000\\r\\n\\t∞\"");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rng;
    fn sample(r: &mut Rng, n: usize, vary: u32) -> Vec<u8> { (0..n).map(|_| r.below(vary) as u8).collect() }

    #[test] fn varints_and_grid_numbers_round_trip() {
        let mut w = Writer::new();
        let ints = [0i64, 1, -1, 63, -64, 64, i64::MAX, i64::MIN];
        for v in ints { w.int(v) }
        let gs = [0.0, 0.5, -3.25, 1e9, 0.1, -7.0 / 3.0];
        for v in gs { w.grid(v) }
        let mut r = Reader::new(&w.buf);
        for v in ints { assert_eq!(r.int().unwrap(), v) }
        for v in gs { assert_eq!(r.grid().unwrap(), v) }
        assert_eq!(r.left(), 0);
    }
    #[test] fn compression_round_trips_on_every_kind_of_data() {
        let mut r = Rng::new(4);
        for (n, v) in [(0, 2), (1, 2), (3, 2), (4, 1), (5000, 2), (5000, 256), (70_000, 3), (300, 1)] {
            let s = sample(&mut r, n, v);
            assert_eq!(decompress(&compress(&s), 1 << 20).unwrap(), s, "n={n} v={v}");
        }
        assert!(compress(&vec![7; 10_000]).len() < 20);
    }
    #[test] fn delta_round_trips_and_is_small_for_small_changes() {
        let mut r = Rng::new(8);
        let a = sample(&mut r, 8000, 256);
        let mut b = a.clone();
        for _ in 0..40 { let i = r.below(8000) as usize; b[i] = r.below(256) as u8 }
        let d = delta(&a, &b);
        assert!(d.len() < 250, "{}", d.len());
        assert_eq!(undelta(&a, &d).unwrap(), b);
        for (x, y) in [(&a[..], &b[..100]), (&a[..10], &b[..]), (&[][..], &b[..]), (&a[..], &[][..])] {
            assert_eq!(undelta(x, &delta(x, y)).unwrap(), y);
        }
    }
    #[test] fn base64_round_trips() {
        let mut r = Rng::new(2);
        for n in 0..40 { let s = sample(&mut r, n, 256); assert_eq!(from_base64(&to_base64(&s)).unwrap(), s) }
        assert!(from_base64("ab*c").is_err());
    }
    #[test] fn length_fields_are_bounded_before_allocating_or_adding() {
        let mut w = Writer::new();
        w.uint(u64::MAX);
        assert!(undelta(&[], &w.buf).is_err());
        let mut next = vec![4,1,b'a'];
        next.extend_from_slice(&w.buf);
        next.push(1);
        assert!(decompress(&next, 8).is_err());
        assert!(undelta(&[], &next).is_err());
        assert!(decompress(&[1,3,1,2,3],1).is_err());
        assert!(decompress(&[1,1,7,0],1).is_err());
    }
    #[test] fn damaged_input_is_an_error_not_a_panic() {
        let mut r = Rng::new(13);
        let good = compress(&sample(&mut r, 3000, 4));
        for _ in 0..3000 {
            let mut b = good.clone();
            for _ in 0..3 { let i = r.below(b.len() as u32) as usize; b[i] = r.below(256) as u8 }
            b.truncate(r.below(b.len() as u32 + 1) as usize);
            let _ = decompress(&b, 1 << 16);
            let _ = undelta(&good, &b);
            let _ = Vec::<String>::from_bytes(&b);
            let _ = Vec::<Option<V4>>::from_bytes(&b);
        }
    }
}
