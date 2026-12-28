//! Bounded input from system document providers. Size metadata may be
//! absent, stale or incorrect. Never forward a partial document.
use std::io::{self, Read};
// A picker belongs to the visit in which it was opened. The generation
// is checked on the provider thread and again on the game thread, where
// walking away may have overtaken the completed read in the event queue.
use std::sync::atomic::{AtomicU64, Ordering};

static VISIT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);
pub fn cancel() {
    VISIT.fetch_add(1, Ordering::Relaxed);
}

impl Ticket {
    pub fn current(self) -> bool {
        Self::visit() == self.0
    }

    /// A completed selection can be consumed only once on the game thread.
    pub fn finish(self) -> bool {
        Self::accept(self.0).is_some()
    }

    // Desktop dialogs run independently. Opening one supersedes the last.
    #[cfg(any(windows, target_os = "macos", target_os = "linux", test))]
    pub fn pick() -> Self {
        Self(VISIT.fetch_add(1, Ordering::Relaxed).wrapping_add(1))
    }

    // Mobile pickers enforce a single reader. A declined request while
    // busy must not invalidate the read which is already in progress.
    pub fn visit() -> u64 {
        VISIT.load(Ordering::Relaxed)
    }

    pub fn accept(visit: u64) -> Option<Self> {
        let next = visit.wrapping_add(1);
        VISIT
            .compare_exchange(visit, next, Ordering::Relaxed, Ordering::Relaxed)
            .ok()
            .map(|_| Self(next))
    }
}
#[derive(Clone, Copy)]
struct Meter {
    ticket: Ticket,
    received: usize,
    length: Option<usize>,
}

static METER: std::sync::Mutex<Option<Meter>> = std::sync::Mutex::new(None);
pub fn progress() -> Option<(usize, Option<usize>)> {
    METER
        .lock()
        .ok()?
        .filter(|m| m.ticket.current())
        .map(|m| (m.received, m.length))
}

struct Guard<R> {
    received: usize,
    length: Option<usize>,
    source: R,
    ticket: Option<Ticket>,
}
impl<R> Guard<R> {
    fn report(&self) {
        if let Some(ticket) = self.ticket
            && let Ok(mut m) = METER.lock()
            && ticket.current()
        {
            *m = Some(Meter {
                ticket,
                received: self.received,
                length: self.length,
            });
        }
    }
}
impl<R> Drop for Guard<R> {
    fn drop(&mut self) {
        if let Some(t) = self.ticket
            && let Ok(mut m) = METER.lock()
            && m.is_some_and(|p| p.ticket == t)
        {
            *m = None;
        }
    }
}

impl<R: Read> Read for Guard<R> {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        let valid = || {
            if self.ticket.is_some_and(|t| !t.current()) {
                Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "已离开原来的来信",
                ))
            } else {
                Ok(())
            }
        };
        valid()?;
        let n = self.source.read(dst)?;
        valid()?;
        if n > 0 && n <= dst.len() {
            self.received = self.received.saturating_add(n);
            if self.received <= LIMIT && self.length.is_none_or(|len| self.received <= len) {
                self.report()
            }
        }
        Ok(n)
    }
}
pub fn guarded(
    source: impl Read,
    known: Option<u64>,
    ticket: Option<Ticket>,
) -> io::Result<Vec<u8>> {
    let doc = Guard {
        source,
        ticket,
        received: 0,
        length: known.and_then(|n| n.try_into().ok()),
    };
    doc.report();
    read(doc, known)
}

pub const LIMIT: usize = 64 << 20;
pub const BLOCK: usize = 64 << 10;
fn too_long() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "存档过大")
}

fn size_changed() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "读取期间文件大小改变")
}

/// Allocate the Rust buffer on demand. An exact-limit file only needs a
/// one-byte EOF probe in the scratch block, never another large allocation.
pub fn read(source: impl Read, known: Option<u64>) -> io::Result<Vec<u8>> {
    collect(source, known, LIMIT)
}
fn collect(mut source: impl Read, known: Option<u64>, limit: usize) -> io::Result<Vec<u8>> {
    if known.is_some_and(|s| s > limit as u64) {
        return Err(too_long());
    }
    // A small file growing under our feet must not make us read to the
    // global maximum. Even there one additional byte is decisive.
    let bound = known.map_or(limit, |s| s as usize);
    let mut out = Vec::new();
    let mut block = vec![0u8; BLOCK];
    loop {
        let room = bound - out.len();
        let requested = room.saturating_add(1).min(BLOCK);
        let n = match source.read(&mut block[..requested]) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            value => value?,
        };
        if n == 0 {
            break;
        }
        if known.is_some() && n > room {
            return Err(size_changed());
        }
        if n > room || n > requested {
            return Err(too_long());
        }
        let next = out.len() + n;
        if next > out.capacity() {
            let capacity = if known.is_some() {
                bound
            } else {
                next.next_power_of_two().max(4096).min(limit)
            };
            out.try_reserve_exact(capacity - out.len())
                .map_err(|_| io::Error::other("内存不足"))?;
        }
        out.extend_from_slice(&block[..n]);
    }
    if known.is_some_and(|s| s != out.len() as u64) {
        return Err(size_changed());
    }
    Ok(out)
}

#[cfg(any(not(target_os = "android"), test))]
pub fn file(p: &std::path::Path, ticket: Option<Ticket>) -> io::Result<Vec<u8>> {
    if ticket.is_some_and(|t| !t.current()) {
        return Err(io::Error::new(
            io::ErrorKind::ConnectionAborted,
            "已离开原来的来信",
        ));
    }
    if !p.metadata()?.is_file() {
        return Err(io::Error::other("请选择存档文件"));
    }
    let src = std::fs::File::open(p)?;
    let meta = src.metadata()?;
    if !meta.is_file() {
        return Err(io::Error::other("请选择存档文件"));
    }
    guarded(src, Some(meta.len()), ticket)
}

#[cfg(test)]
pub static TEST_VISITS: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    #[test]
    fn a_late_provider_never_returns_to_a_new_visit_or_supersedes_a_new_read() {
        let _lock = TEST_VISITS.lock().unwrap();
        let old = Ticket::pick();
        assert!(old.current());
        let picked = Ticket::pick();
        assert!(!old.current());
        // Cancellation after the last read and before dispatch.
        assert_eq!(guarded(&b"abc"[..], Some(3), Some(picked)).unwrap(), b"abc");
        cancel();
        assert!(!picked.current());

        let dialog = Ticket::visit();
        cancel();
        assert!(Ticket::accept(dialog).is_none());
        let visit = Ticket::visit();
        let active = Ticket::accept(visit).unwrap();
        assert!(Ticket::accept(visit).is_none());
        assert!(active.current());

        struct Late(usize);
        impl Read for Late {
            fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => {
                        assert_eq!(progress(), Some((0, None)));
                        Ok(dst.len())
                    }
                    2 => {
                        assert_eq!(progress(), Some((BLOCK, None)));
                        cancel();
                        assert_eq!(progress(), None);
                        Ok(1)
                    }
                    _ => panic!("provider called again after cancellation"),
                }
            }
        }
        let mut late = Late(0);
        let err = guarded(&mut late, None, Some(active)).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::ConnectionAborted);
        assert_eq!(late.0, 2);
        assert!(!active.current());
        assert_eq!(progress(), None);
        let fresh = Ticket::pick();
        assert!(fresh.finish());
        assert!(!fresh.finish());
        let fresh = Ticket::pick();
        assert_eq!(guarded(&b"next"[..], None, Some(fresh)).unwrap(), b"next");
    }

    use super::*;
    use std::{
        fs,
        io::{Cursor, ErrorKind},
    };
    struct Source {
        available: usize,
        consumed: usize,
        asks: Vec<usize>,
        hiccup: bool,
        broken: bool,
    }
    impl Source {
        fn new(n: usize) -> Self {
            Self {
                available: n,
                consumed: 0,
                asks: vec![],
                hiccup: false,
                broken: false,
            }
        }
    }
    impl Read for Source {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.asks.push(b.len());
            if std::mem::take(&mut self.hiccup) {
                return Err(ErrorKind::Interrupted.into());
            }
            if self.broken && self.consumed > 0 {
                return Err(ErrorKind::ConnectionReset.into());
            }
            let n = self.available.min(b.len()).min(12341);
            for (i, v) in b[..n].iter_mut().enumerate() {
                *v = (self.consumed + i) as u8
            }
            self.available -= n;
            self.consumed += n;
            Ok(n)
        }
    }
    #[test]
    fn known_size_is_checked_before_read_and_again_at_eof() {
        let mut f = Source::new(1024);
        assert!(read(&mut f, Some(u64::MAX)).is_err());
        assert!(f.asks.is_empty());
        assert!(read(f, Some(4096)).is_err());
        let mut growing = Source::new(usize::MAX);
        assert!(read(&mut growing, Some(9)).is_err());
        assert_eq!(growing.consumed, 10);
        let mut exact = Source::new(BLOCK + 3);
        let data = read(&mut exact, Some((BLOCK + 3) as u64)).unwrap();
        assert_eq!(data.capacity(), BLOCK + 3);
        assert_eq!(exact.asks.last(), Some(&1));
        assert_eq!(read(Cursor::new(b"abcd"), Some(4)).unwrap(), b"abcd");
    }
    #[test]
    fn short_reads_and_interruptions_preserve_every_byte() {
        for n in [0, 1, 4095, 4096, BLOCK - 1, BLOCK, BLOCK + 1, BLOCK * 4] {
            let mut f = Source::new(n);
            f.hiccup = true;
            let data = collect(&mut f, None, BLOCK * 4).unwrap();
            assert_eq!(n, data.len());
            assert!(data.iter().enumerate().all(|(i, &v)| v == i as u8));
            assert!(data.capacity() <= BLOCK * 4);
            assert!(f.asks.iter().all(|&x| x <= BLOCK));
            if n == BLOCK * 4 {
                assert_eq!(f.asks.last(), Some(&1))
            }
        }
    }
    #[test]
    fn stop_on_the_first_extra_byte_and_never_return_a_prefix() {
        for cap in [0, 1, 4096, BLOCK - 1, BLOCK, BLOCK + 1, 3 * BLOCK] {
            let mut f = Source::new(usize::MAX);
            assert_eq!(
                collect(&mut f, None, cap).unwrap_err().kind(),
                ErrorKind::InvalidData
            );
            assert_eq!(f.consumed, cap + 1);
        }
        let mut f = Source::new(4 * BLOCK);
        f.broken = true;
        assert_eq!(
            read(&mut f, None).unwrap_err().kind(),
            ErrorKind::ConnectionReset
        );
        assert_eq!(f.consumed, 12341);
    }
    #[test]
    fn path_rejects_a_directory_and_a_sparse_large_file() {
        let d = std::env::temp_dir().join(format!(
            "infinity-source-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&d).unwrap();
        let p = d.join("来信.infinity");
        let sample = [0, 32, 127, 128, 255];
        fs::write(&p, sample).unwrap();
        assert_eq!(file(&p, None).unwrap(), sample);
        assert!(file(&d, None).is_err());
        fs::OpenOptions::new()
            .write(true)
            .open(&p)
            .unwrap()
            .set_len(LIMIT as u64 + 1)
            .unwrap();
        assert_eq!(file(&p, None).unwrap_err().kind(), ErrorKind::InvalidData);
        fs::remove_file(p).unwrap();
        fs::remove_dir(d).unwrap();
    }
}
