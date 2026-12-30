//! What a native system offers the game: files, threads, sound, and whatever [`crate::os`] knows.

use crate::{files::Files, os, pool::Pool, voice::Voice};
use inf_audio::Cmd;
use inf_game::app::{Caps, Event, Host, ask::Question, work::{Done, Task}};
use std::{cell::RefCell, rc::Rc, sync::Mutex};

/// The page that opens a shared world in a browser. Every edition of the game shares this address,
/// so whoever receives it can open it without installing anything.
pub const HOME: &str = "https://deepshawn.github.io/project-infinity/";
/// The code in an address, or in text that is nothing but a code.
pub fn code(text: &str) -> Option<&str> {
    let t = text.trim();
    let c = t.split_once("#w=").map_or(t, |x| x.1);
    let c = c.split(|c: char| c.is_whitespace()).next()?;
    (c.len() > 16 && c.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))).then_some(c)
}

/// What came from the system since the last frame, from whichever thread it came.
static MAIL: Mutex<Vec<Mail>> = Mutex::new(vec![]);
#[derive(Clone, Debug)]
pub enum Mail {
    Selection(crate::intake::Ticket, String, Vec<u8>),
    /** Something for the game. */ Game(Event), /** An address or a code to open. */ Open(String), /** Covered edges in points: left, top, right, bottom. Only phones have them. */ #[cfg_attr(not(target_os = "android"), allow(dead_code))] Safe([f32; 4]),
    #[cfg(any(target_os = "android", target_os = "ios"))]
    Power(inf_game::app::Power),
    #[cfg(any(target_os = "android", target_os = "ios"))]
    Memory,
}
pub fn selected(ticket: crate::intake::Ticket, name: String, data: Vec<u8>) {
    if let Ok(mut q) = MAIL.lock() && ticket.current() {
        // A suspended window need not retain old files until its next frame.
        q.retain(|m| !matches!(m, Mail::Selection(..)));
        q.push(Mail::Selection(ticket, name, data));
    }
}
fn cancel_selection() {
    crate::intake::cancel();
    if let Ok(mut q) = MAIL.lock() {
        q.retain(|m| !matches!(m, Mail::Selection(t, ..) if !t.current()));
    }
}
pub fn post(m: Mail) { if let Ok(mut q) = MAIL.lock() { q.push(m) } }
pub fn mail() -> Vec<Mail> { MAIL.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default() }

/// Things the game wants from its window.
#[derive(Default)]
pub struct Wishes { pub full: bool }

pub struct Local { cabin: inf_game::app::journey::Cabin, caps: Caps, files: Rc<RefCell<Files>>, pool: Pool, voice: Rc<RefCell<Voice>>, wishes: Rc<RefCell<Wishes>>, question: Option<Question> }
impl Local {
    pub fn new(files: Rc<RefCell<Files>>, voice: Rc<RefCell<Voice>>, wishes: Rc<RefCell<Wishes>>) -> Local {
        // Reopening the application after a surface loss may reuse its voice.
        voice.borrow().reading(false);
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        // One core draws, one belongs to the system and the sound.
        let pool = Pool::new(cores.saturating_sub(2).clamp(1, if cfg!(any(target_os = "android", target_os = "ios")) { 3 } else { 12 }));
        let phone = cfg!(any(target_os = "android", target_os = "ios"));
        let caps = Caps { mouse: !phone, phone, motion: phone, threads: pool.threads, memory: memory(), lab: false, wiki: true, platform: std::env::consts::OS.into() };
        Local { cabin: Default::default(), caps, files, pool, voice, wishes, question: None }
    }
}
impl Drop for Local {
    fn drop(&mut self) {
        // The graphics surface may be recreated while a provider is still waiting.
        cancel_selection();
    }
}
impl Host for Local {
    fn caps(&self) -> &Caps { &self.caps }
    fn cabin(&self) -> &inf_game::app::journey::Cabin { &self.cabin }
    fn cabin_mut(&mut self) -> &mut inf_game::app::journey::Cabin { &mut self.cabin }
    fn read_disk(&self, key: &str) -> Option<Vec<u8>> { self.files.borrow().load(key) }
    fn write_disk(&mut self, key: &str, data: Option<&[u8]>) { self.files.borrow_mut().save(key, data) }
    fn sound(&mut self, cmds: Vec<Cmd>) { self.voice.borrow_mut().send(cmds) }
    fn reading(&mut self, active: bool) { self.voice.borrow().reading(active) }
    fn buzz(&mut self, ms: u32) { os::buzz(ms) }
    fn copy(&mut self, text: &str) -> bool { os::copy(text) }
    fn share(&mut self, title: &str, text: &str) -> bool { os::share(title, text) }
    fn link(&self, code: &str) -> String { format!("{HOME}#w={code}") }
    fn ask(&mut self, title: &str, text: &str, long: bool) { if !os::ask(title, text, long) { self.question = Some((title.into(), text.into(), long)) } }
    fn asked(&mut self) -> Option<Question> { self.question.take() }
    fn paste(&mut self) -> Option<String> { os::paste() }
    fn export(&mut self, name: &str, data: &[u8]) -> bool { os::export(name, data.to_vec()) }
    fn picture(&mut self, name: &str, w: u32, h: u32, rgba: Vec<u8>) {
        let name = format!("{name}.png");
        let _ = std::thread::Builder::new().name("photo".into()).spawn(move || match png(w, h, &rgba) { Ok(d) => os::photo(&name, d), Err(e) => log::warn!("无法保存照片：{e}") });
    }
    fn import(&mut self) { os::import() }
    fn cancel_import(&mut self) { cancel_selection() }
    fn import_progress(&self) -> Option<(usize, Option<usize>)> { crate::intake::progress() }
    fn want_motion(&mut self, _interactive: bool) -> bool { os::motion(); false }
    fn end_motion(&mut self) { os::end_motion() }
    fn fullscreen(&mut self) { self.wishes.borrow_mut().full ^= true }
    fn submit(&mut self, id: u64, t: Task) { self.pool.submit(id, t) }
    fn poll(&mut self) -> Option<(u64, Done)> { self.pool.poll() }
    fn clock(&self) -> f64 { static FROM: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now); FROM.elapsed().as_secs_f64() }
}
pub fn png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    // A picture of the game has no holes in it.
    let solid: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    let mut w = e.write_header()?;
    w.write_image_data(&solid)?;
    w.finish()?;
    Ok(out)
}
/// Gigabytes of memory, 0 if the system does not say.
pub fn memory() -> f32 {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    { std::fs::read_to_string("/proc/meminfo").ok().and_then(|s| s.lines().find_map(|l| l.strip_prefix("MemTotal:").and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<f32>().ok()))).map_or(0.0, |k| k / 1_048_576.0) }
    #[cfg(windows)]
    {
        #[link(name = "kernel32")] unsafe extern "system" { fn GetPhysicallyInstalledSystemMemory(kb: *mut u64) -> i32; }
        let mut kb = 0u64;
        // SAFETY: the function only writes one number to the place it is given.
        if unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) } != 0 { kb as f32 / 1_048_576.0 } else { 0.0 }
    }
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        unsafe extern "C" { fn sysctlbyname(name: *const std::ffi::c_char, old: *mut u64, len: *mut usize, new: *const u8, n: usize) -> i32; }
        let (mut v, mut n) = (0u64, 8usize);
        // SAFETY: `v` has room for the eight bytes that `n` promises.
        if unsafe { sysctlbyname(c"hw.memsize".as_ptr(), &mut v, &mut n, std::ptr::null(), 0) } == 0 { v as f32 / 1_073_741_824.0 } else { 0.0 }
    }
    #[cfg(not(any(target_os = "linux", target_os = "android", windows, target_os = "macos", target_os = "ios")))]
    { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_documents_are_released_without_losing_other_events() {
        use crate::intake::{TEST_VISITS, Ticket};
        let _lock = TEST_VISITS.lock().unwrap();
        let old = Ticket::pick();
        selected(old, "first".into(), vec![1, 2, 3]);
        post(Mail::Game(Event::Hide));
        let new = Ticket::pick();
        selected(new, "second".into(), vec![9]);
        // A provider may complete out of order while the window is suspended.
        selected(old, "late".into(), vec![4]);
        let events = mail();
        assert!(matches!(events.as_slice(), [
            Mail::Game(Event::Hide),
            Mail::Selection(t, name, data)
        ] if *t == new && name == "second" && data == &[9]));
        assert!(new.finish());
        assert!(!new.finish());
        let closing = Ticket::pick();
        selected(closing, "large".into(), vec![0; 1 << 20]);
        post(Mail::Game(Event::Show));
        cancel_selection();
        selected(closing, "stale".into(), vec![7]);
        assert!(matches!(mail().as_slice(), [Mail::Game(Event::Show)]));
        assert!(!closing.finish());
    }

    #[test] fn codes_are_found_in_what_people_paste() {
        let c = "AbCd-_0123456789xyz";
        assert_eq!(code(&format!("看这个宇宙 {HOME}#w={c}\n")), Some(c));
        assert_eq!(code(&format!("  {c} ")), Some(c));
        assert_eq!(code(&format!("{HOME}?tier=2#w={c}")), Some(c));
        assert_eq!((code("你好"), code(""), code("hello world")), (None, None, None));
    }
    #[test] fn a_picture_survives() {
        let px: Vec<u8> = (0..5 * 3 * 4).map(|i| i as u8).collect();
        let d = png(5, 3, &px).unwrap();
        let mut r = png::Decoder::new(std::io::Cursor::new(d)).read_info().unwrap();
        let mut out = vec![0; r.output_buffer_size().unwrap()];
        r.next_frame(&mut out).unwrap();
        assert!(out.chunks_exact(4).zip(px.chunks_exact(4)).all(|(a, b)| a[..3] == b[..3] && a[3] == 255));
    }
    #[test] fn memory_is_known_here() { assert!(cfg!(not(target_os = "linux")) || memory() > 0.2) }
}
