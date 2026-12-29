//! A compact, reproducible reading of what travels. The postal mark is
//! for comparing files by eye. Never accept or reject a file on its hash.
use super::{FILES, Pack, Profile, required};
use inf_core::{Codec, StateHasher};
use std::borrow::Cow;

mod draw;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Present,
    New,
    Local,
    Changed,
    Same,
}

#[derive(Debug)]
struct Part {
    tag: &'static [u8; 4],
    file: Option<u64>,
    local: Option<u64>,
    state: State,
}

/// A preview owns its input. Retain neither a second save nor pointers
/// into a live timeline while the player is on the comparison page.
pub(super) struct Mark {
    pub code: u64,
    pub peer: Option<u64>,
    pub changes: usize,
    pub page: usize,
    pub flip: bool,
    pub inspect: Option<usize>,
    parts: Vec<Part>,
    incoming: bool,
    away: bool,
    omitted: bool,
    level: u16,
    items: usize,
}
const PAGE: usize = 4;

fn section<'a>(pack: &'a Pack, k: &[u8; 4]) -> Option<Cow<'a, [u8]>> {
    let bytes = pack.base.raw(k)?;
    if k == b"PROF" {
        // Pack::inspect already applied portable preferences. Use the
        // uncompressed record here. Its outer CRC and LZ representation
        // can depend on the clock even when the rest of the profile agrees.
        let mut p = Profile::load(bytes)?;
        p.played = 0.;
        Some(Cow::Owned(p.to_bytes()))
    } else {
        Some(Cow::Borrowed(bytes))
    }
}

fn begin(pack: &Pack) -> StateHasher {
    let mut h = StateHasher::new();
    h.bytes(b"INFINITY.POST.1")
        .u64(u64::from(required(&pack.base)));
    h
}

fn append(all: &mut StateHasher, k: &[u8; 4], bytes: &[u8]) -> u64 {
    all.bytes(k).bytes(bytes);
    StateHasher::new().bytes(k).bytes(bytes).finish()
}

impl Mark {
    pub fn open(pack: &Pack, other: Option<&Pack>, incoming: bool, away: bool) -> Self {
        let mut hash = begin(pack);
        let mut peer = other.map(begin);
        let mut parts = Vec::new();
        let mut tags = FILES.map(|(_, t, _)| t);
        tags.sort_unstable();
        let mut changes = 0;
        let mut items = 0;
        for tag in tags {
            let a = section(pack, tag);
            let b = other.and_then(|q| section(q, tag));
            // Compare complete payloads, even when the graphics happen
            // to coincide. Missing and present-but-empty are distinct.
            let state = match (&a, &b) {
                (None, None) => continue,
                (Some(_), None) if other.is_none() => State::Present,
                (Some(_), None) => State::New,
                (None, Some(_)) => State::Local,
                (Some(a), Some(b)) if a == b => State::Same,
                _ => State::Changed,
            };
            changes += usize::from(!matches!(state, State::Present | State::Same));
            items += usize::from(a.is_some());
            parts.push(Part {
                tag,
                file: a.map(|v| append(&mut hash, tag, &v)),
                local: b.zip(peer.as_mut()).map(|(v, h)| append(h, tag, &v)),
                state,
            })
        }
        parts.sort_by_key(|row| row.state == State::Same);
        Self {
            code: hash.finish(),
            peer: peer.map(|p| p.finish()),
            changes,
            page: 0,
            flip: false,
            inspect: None,
            incoming,
            away,
            level: required(&pack.base),
            omitted: pack.info.omitted || other.is_some_and(|s| s.info.omitted),
            parts,
            items,
        }
    }

    pub fn pages(&self) -> usize {
        self.parts.len().div_ceil(PAGE).max(1)
    }
    pub fn visible(&self) -> Option<u64> {
        if let Some(i) = self.inspect {
            let row = &self.parts[i];
            if self.flip { row.local } else { row.file }
        } else if self.flip {
            self.peer
        } else {
            Some(self.code)
        }
    }
    pub fn summary(mark: Option<&Self>) -> String {
        let Some(m) = mark else {
            return "null".into();
        };
        fn hex(q: Option<u64>) -> String {
            q.map_or("null".into(), |v| format!(r#""{v:016x}""#))
        }
        format!(
            r#"{{"code":"{:016x}","peer":{},"changes":{},"items":{},"level":{},"page":{},"pages":{},"flip":{},"tag":"{}","visible":{},"omitted":{}}}"#,
            m.code,
            hex(m.peer),
            m.changes,
            m.items,
            m.level,
            m.page,
            m.pages(),
            m.flip,
            m.inspect
                .map_or("", |i| std::str::from_utf8(m.parts[i].tag).unwrap()),
            hex(m.visible()),
            m.omitted
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_allowed_document_has_a_distinct_readable_name() {
        let mut names = FILES.map(|(_, tag, _)| draw::title(tag));
        names.sort_unstable();
        assert!(!names.contains(&"其他"));
        assert!(names.windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn document_boundaries_are_part_of_the_mark() {
        let mut a = StateHasher::new();
        let mut b = a.clone();
        assert_ne!(
            append(&mut a, b"POST", &[3]),
            append(&mut b, b"POST", &[3, 0])
        );
        assert_ne!(a.finish(), b.finish());
        let mut c = StateHasher::new();
        let mut d = c.clone();
        assert_ne!(append(&mut c, b"DRF1", &[]), append(&mut d, b"DRF2", &[]));
    }
}
