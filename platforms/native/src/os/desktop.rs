//! Windows, macOS and Linux.

use crate::{host::{Mail, post, selected}, intake::Ticket};
use inf_game::app::Event;
use std::{cell::RefCell, path::{Path, PathBuf}};

fn home() -> PathBuf { std::env::home_dir().unwrap_or_else(|| ".".into()) }
fn var(name: &str) -> Option<PathBuf> { std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from) }
/// Where saved things go. `INFINITY_DATA` can name another place.
pub fn data() -> PathBuf {
    var("INFINITY_DATA").unwrap_or_else(|| if cfg!(windows) { var("APPDATA").unwrap_or_else(home).join("Project Infinity") } else if cfg!(target_os = "macos") { home().join("Library/Application Support/Project Infinity") } else { var("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share")).join("project-infinity") })
}
/// A name that does not overwrite anything.
fn free(dir: &Path, name: &str) -> PathBuf {
    // Some of these signs mean something to Windows.
    let name: String = name.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '·' } else { c }).collect();
    let (stem, ext) = name.rsplit_once('.').unwrap_or((&name, ""));
    (1..).map(|i| dir.join(if i == 1 { name.clone() } else { format!("{stem} {i}.{ext}") })).find(|p| !p.exists()).expect("some name is free")
}
fn keep(dir: &Path, name: &str, data: &[u8]) -> bool {
    let p = free(dir, name);
    match std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&p, data)) { Ok(()) => { log::info!("写入 {}", p.display()); true } Err(e) => { log::warn!("无法写入 {}：{e}", p.display()); false } }
}

/// Lets a program without a console of its own speak in the one that started it.
pub fn console() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")] unsafe extern "system" { fn AttachConsole(process: u32) -> i32; fn SetConsoleOutputCP(page: u32) -> i32; }
        // SAFETY: both only take numbers: the parent process, and UTF-8.
        unsafe { AttachConsole(u32::MAX); SetConsoleOutputCP(65001); }
    }
}
/// Tells the player why there is no game.
pub fn regret(why: &str) {
    #[cfg(any(windows, target_os = "macos"))]
    { rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("掌中无限").set_description(format!("无法开始：{why}\n更新显卡驱动通常可以解决。")).show(); }
    #[cfg(target_os = "linux")]
    { eprintln!("掌中无限无法开始：{why}") }
}

pub fn buzz(_ms: u32) {}
thread_local! { static BOARD: RefCell<Option<arboard::Clipboard>> = const { RefCell::new(None) } }
/// The clipboard lives as long as the game: on Linux, what was copied goes away with it.
fn board<T>(f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>) -> Option<T> {
    BOARD.with(|b| { let mut b = b.borrow_mut(); if b.is_none() { *b = arboard::Clipboard::new().ok() } f(b.as_mut()?).ok() })
}
pub fn copy(text: &str) -> bool { board(|b| b.set_text(text)).is_some() }
pub fn paste() -> Option<String> { board(|b| b.get_text()) }
pub fn share(_title: &str, text: &str) -> bool { copy(text) }
/// Computers have keyboards, so the game itself puts the question.
pub fn ask(_title: &str, _text: &str, _long: bool) -> bool { false }
pub fn motion() {}
pub fn end_motion() {}
pub fn photo(name: &str, data: Vec<u8>) {
    let dir = var("XDG_PICTURES_DIR").unwrap_or_else(|| home().join("Pictures"));
    keep(&dir.join("掌中无限"), name, &data);
}
/// A command-line file is delivered before the first window exists.
pub fn read(p: &Path) { load(p, None) }

/// A drop is a new choice even if the dropped file turns out to be
/// unreadable. Supersede an outstanding dialog before starting IO.
pub fn dropped(p: PathBuf) {
    let ticket = Ticket::pick();
    if std::thread::Builder::new()
        .name("dropped-document".into())
        .spawn(move || chosen(&p, ticket))
        .is_err()
    {
        selected(ticket, String::new(), Vec::new());
    }
}
fn chosen(p: &Path, ticket: Ticket) { load(p, Some(ticket)) }
fn load(p: &Path, ticket: Option<Ticket>) {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let data = match crate::intake::file(p, ticket) {
        Ok(data) => data,
        Err(_) if ticket.is_some_and(|t| !t.current()) => { log::info!("已忽略过期的文件选择"); return }
        Err(e) => { log::warn!("无法读取来信：{e}"); Vec::new() }
    };
    if let Some(t) = ticket { selected(t, name, data) }
    else { post(Mail::Game(Event::File { name, data })) }
}

#[cfg(any(windows, target_os = "macos"))]
fn dialog() -> rfd::FileDialog { rfd::FileDialog::new().add_filter("掌中无限", &["infinity"]) }
/// Windows shows its dialogs from any thread, macOS only from the first one.
#[cfg(windows)]
fn aside(f: impl FnOnce() + Send + 'static) { let _ = std::thread::Builder::new().name("dialog".into()).spawn(f); }
#[cfg(target_os = "macos")]
fn aside(f: impl FnOnce()) { f() }

#[cfg(any(windows, target_os = "macos"))]
pub fn export(name: &str, data: Vec<u8>) -> bool {
    let name = name.to_string();
    aside(move || if let Some(p) = dialog().set_file_name(name).save_file() { if let Err(e) = std::fs::write(&p, &data) { log::warn!("无法写入 {}：{e}", p.display()) } });
    true
}
#[cfg(any(windows, target_os = "macos"))]
pub fn import() {
    let ticket = Ticket::pick();
    aside(move || if let Some(p) = dialog().pick_file() { chosen(&p, ticket) })
}

#[cfg(target_os = "linux")]
fn downloads() -> PathBuf { var("XDG_DOWNLOAD_DIR").unwrap_or_else(|| home().join("Downloads")) }
#[cfg(target_os = "linux")]
pub fn export(name: &str, data: Vec<u8>) -> bool { keep(&downloads(), name, &data) }
/// Desktops on Linux differ; these two helpers are on most of them. Files can be dropped onto the
/// window as well.
#[cfg(target_os = "linux")]
pub fn import() {
    let ticket = Ticket::pick();
    let _ = std::thread::Builder::new().name("dialog".into()).spawn(move || {
        let from = format!("{}/", downloads().display());
        for (tool, args) in [("zenity", vec!["--file-selection".to_string(), format!("--filename={from}"), "--file-filter=*.infinity".into()]), ("kdialog", vec!["--getopenfilename".into(), from.clone(), "*.infinity".into()])] {
            let Ok(o) = std::process::Command::new(tool).args(&args).output() else { continue };
            let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if o.status.success() && !p.is_empty() { chosen(Path::new(&p), ticket) }
            return;
        }
        log::warn!("没有找到选择文件的窗口；可以把文件拖进来");
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn nothing_is_overwritten() {
        let d = std::env::temp_dir().join(format!("infinity-free-{}", std::process::id()));
        assert!(keep(&d, "星系: 一.infinity", b"a") && keep(&d, "星系: 一.infinity", b"b"));
        assert_eq!((std::fs::read(d.join("星系· 一.infinity")).unwrap(), std::fs::read(d.join("星系· 一 2.infinity")).unwrap()), (b"a".to_vec(), b"b".to_vec()));
        std::fs::remove_dir_all(d).unwrap();
    }
}
