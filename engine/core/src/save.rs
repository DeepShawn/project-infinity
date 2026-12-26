//! The versioned save container shared by every platform.
//!
//! Layout: `∞` in UTF-8 (3 bytes), a kind byte, format version, CRC-32 of the body, then the
//! compressed body: a list of tagged chunks. Unknown chunks are kept, so an older build that
//! opens and re-saves a newer *minor* addition does not destroy it.

use crate::{Codec, DecodeError, Reader, Writer, codec, hash::crc32};

/// Bumped when existing chunks change meaning. Adding a chunk does not need a bump.
pub const FORMAT: u16 = 1;
const MAGIC: [u8; 3] = [0xE2, 0x88, 0x9E];
/// Refuse to inflate anything larger than this, whatever the header claims.
const LIMIT: usize = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Profile, World, Chamber, Script, Replay }
impl Kind {
    pub const ALL: &'static [Kind] = &[Kind::Profile, Kind::World, Kind::Chamber, Kind::Script, Kind::Replay];
    fn byte(self) -> u8 { b"PWCSR"[self as usize] }
    fn from_byte(b: u8) -> Option<Kind> { Kind::ALL.iter().copied().find(|k| k.byte() == b) }
}

/// Upgrades a container by one version. `migrations[i]` turns version `i + 1` into `i + 2`.
pub type Migration = fn(&mut Save) -> Result<(), DecodeError>;

#[derive(Clone, Debug, PartialEq)]
pub struct Save { pub kind: Kind, pub version: u16, pub chunks: Vec<(u32, Vec<u8>)> }
/// A readable chunk tag: `tag(b"LAWS")`.
pub const fn tag(t: &[u8; 4]) -> u32 { u32::from_le_bytes(*t) }

impl Save {
    pub fn new(kind: Kind) -> Save { Save { kind, version: FORMAT, chunks: Vec::new() } }
    pub fn put<T: Codec>(&mut self, t: &[u8; 4], v: &T) {
        let (t, b) = (tag(t), v.to_bytes());
        match self.chunks.iter_mut().find(|c| c.0 == t) { Some(c) => c.1 = b, None => self.chunks.push((t, b)) }
    }
    pub fn raw(&self, t: &[u8; 4]) -> Option<&[u8]> { let t = tag(t); self.chunks.iter().find(|c| c.0 == t).map(|c| &c.1[..]) }
    pub fn get<T: Codec>(&self, t: &[u8; 4]) -> Result<Option<T>, DecodeError> { self.raw(t).map(T::from_bytes).transpose() }
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.uint(self.chunks.len() as u64);
        for (t, b) in &self.chunks { w.u32le(*t); w.bytes(b) }
        let body = codec::compress(&w.buf);
        let mut o = Writer::new();
        o.buf.extend_from_slice(&MAGIC);
        o.u8(self.kind.byte());
        o.uint(self.version as u64);
        o.u32le(crc32(&body));
        o.buf.extend_from_slice(&body);
        o.buf
    }
    pub fn decode(b: &[u8], migrations: &[Migration]) -> Result<Save, DecodeError> {
        Self::bounded(b, migrations, LIMIT)
    }
    /// Links and drawings have smaller budgets than a complete timeline.
    pub fn bounded(b: &[u8], migrations: &[Migration], limit: usize) -> Result<Save, DecodeError> {
        if b.len() > LIMIT { return Err(DecodeError::BadValue("过大")) }
        let mut r = Reader::new(b);
        if r.take(3).map_err(|_| DecodeError::NotASave)? != MAGIC { return Err(DecodeError::NotASave) }
        let kind = Kind::from_byte(r.u8()?).ok_or(DecodeError::BadValue("类型"))?;
        let version = r.uint()?;
        if version == 0 || version > FORMAT as u64 { return Err(DecodeError::NewerVersion(version.min(u16::MAX as u64) as u16)) }
        let crc = r.u32le()?;
        let n = r.left();
        let body = r.take(n)?;
        if crc32(body) != crc { return Err(DecodeError::BadChecksum) }
        let raw = codec::decompress(body, limit.min(LIMIT))?;
        let mut r = Reader::new(&raw);
        let n = r.len(5)?;
        if n > 256 { return Err(DecodeError::BadValue("块数")) }
        let mut chunks = Vec::with_capacity(n);
        for _ in 0..n {
            let t = r.u32le()?;
            if chunks.iter().any(|(tag,_)| *tag == t) { return Err(DecodeError::BadValue("重复块")) }
            chunks.push((t, r.bytes()?.to_vec()))
        }
        if r.left() != 0 { return Err(DecodeError::BadValue("多余数据")) }
        let mut s = Save { kind, version: version as u16, chunks };
        while s.version < FORMAT {
            let f = migrations.get(s.version as usize - 1).ok_or(DecodeError::BadValue("缺少迁移"))?;
            f(&mut s)?;
            s.version += 1;
        }
        Ok(s)
    }
    /// A share code: plain text that survives chat apps, and fits in a link's `#` fragment.
    pub fn to_code(&self) -> String { codec::to_base64(&self.encode()) }
    /// Accepts a bare code, or a whole link with the code after `#`/`=`.
    pub fn from_code(s: &str, migrations: &[Migration]) -> Result<Save, DecodeError> {
        let s = s.trim();
        let s = s.rsplit_once('#').map_or(s, |x| x.1);
        let s = s.rsplit_once('=').filter(|x| !x.1.is_empty()).map_or(s, |x| x.1);
        if s.len() > 1 << 20 { return Err(DecodeError::BadValue("分享码过长")) }
        Save::bounded(&codec::from_base64(s)?, migrations, 4 << 20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Save {
        let mut s = Save::new(Kind::World);
        s.put(b"NAME", &"沉默的鲸群".to_string());
        s.put(b"NUMS", &(0..500).map(|i| (i % 7) as f64).collect::<Vec<f64>>());
        s
    }
    #[test] fn imported_data_has_its_own_budget_and_unique_chunk_tags() {
        let mut s = sample();
        let b = s.encode();
        assert!(Save::bounded(&b, &[], 512).is_err());
        assert_eq!(Save::decode(&b, &[]).unwrap(), s);
        s.chunks.push(s.chunks[0].clone());
        assert!(Save::decode(&s.encode(), &[]).is_err());
        assert!(Save::from_code(&"x".repeat((1 << 20) + 1), &[]).is_err());
    }
    #[test] fn round_trip_binary_code_and_link() {
        let s = sample();
        assert_eq!(Save::decode(&s.encode(), &[]).unwrap(), s);
        assert_eq!(Save::from_code(&s.to_code(), &[]).unwrap(), s);
        let link = format!("https://example.test/project-infinity/#w={}", s.to_code());
        let t = Save::from_code(&link, &[]).unwrap();
        assert_eq!(t.get::<String>(b"NAME").unwrap().unwrap(), "沉默的鲸群");
        assert_eq!(t.get::<String>(b"NONE").unwrap(), None);
        assert!(s.encode().len() < 700, "compressed {}", s.encode().len());
    }
    #[test] fn any_flipped_bit_is_noticed() {
        let b = sample().encode();
        for i in 0..b.len() { for k in [0, 5] { let mut c = b.clone(); c[i] ^= 1 << k; assert_ne!(Save::decode(&c, &[]).ok(), Some(sample())) } }
    }
    #[test] fn newer_and_foreign_files_are_refused_politely() {
        let mut s = sample();
        s.version = FORMAT + 1;
        assert_eq!(Save::decode(&s.encode(), &[]), Err(DecodeError::NewerVersion(FORMAT + 1)));
        assert_eq!(Save::decode(b"hello", &[]), Err(DecodeError::NotASave));
        assert_eq!(Save::decode(b"", &[]), Err(DecodeError::NotASave));
    }
}
