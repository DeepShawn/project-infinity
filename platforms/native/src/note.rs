//! What happens is written down: to the console, and on computers into a file that a player can
//! send along with a complaint.

use std::{fs::File, io::Write, path::Path, sync::{Mutex, OnceLock}, time::Instant};

struct Notes { from: Instant, file: Mutex<Option<File>> }
static NOTES: OnceLock<Notes> = OnceLock::new();
impl log::Log for Notes {
    fn enabled(&self, m: &log::Metadata) -> bool { m.level() <= if m.target().starts_with("inf") { log::Level::Info } else { log::Level::Warn } }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) { return }
        let l = format!("[{:8.3}] {:5} {}\n", self.from.elapsed().as_secs_f64(), r.level(), r.args());
        // The console may be gone; that is no reason to stop.
        let _ = std::io::stderr().write_all(l.as_bytes());
        if let Ok(mut f) = self.file.lock() && let Some(f) = f.as_mut() { let _ = f.write_all(l.as_bytes()); }
    }
    fn flush(&self) {}
}
/// Starts writing. Only the first call counts.
pub fn begin(dir: Option<&Path>) {
    let file = dir.and_then(|d| { std::fs::create_dir_all(d).ok()?; let p = d.join("log.txt"); let _ = std::fs::rename(&p, d.join("log.old.txt")); File::create(p).ok() });
    let n = NOTES.get_or_init(|| Notes { from: Instant::now(), file: Mutex::new(file) });
    if log::set_logger(n).is_ok() { log::set_max_level(log::LevelFilter::Info) }
    std::panic::set_hook(Box::new(|p| log::error!("程序中断：{p}\n{}", std::backtrace::Backtrace::force_capture())));
}
