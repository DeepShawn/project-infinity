//! iOS: `Bridge.m` does what only Objective-C can do, and calls back with `said` and `felt`.

use super::{felt, said};
use std::{ffi::{CStr, CString, c_char}, path::PathBuf};

unsafe extern "C" { fn inf_call(what: *const c_char, a: *const c_char, b: *const c_char, data: *const u8, n: usize) -> bool; }
fn call(what: &str, a: &str, b: &str, data: &[u8]) -> bool {
    let c = |s: &str| CString::new(s.replace('\0', "")).expect("no zero is left");
    let (w, a, b) = (c(what), c(a), c(b));
    // SAFETY: the texts and the bytes live until the call returns, and it copies what it keeps.
    unsafe { inf_call(w.as_ptr(), a.as_ptr(), b.as_ptr(), data.as_ptr(), data.len()) }
}
/// # Safety
/// `what` is a text that ends in zero; `text` is one as well, or null; `data` has `n` bytes, or is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn infinity_said(what: *const c_char, text: *const c_char, data: *const u8, n: usize) {
    let read = |p: *const c_char| (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned());
    let data = if data.is_null() { vec![] } else { unsafe { std::slice::from_raw_parts(data, n) }.to_vec() };
    if let Some(w) = read(what) { said(&w, read(text), data) }
}
#[unsafe(no_mangle)]
pub extern "C" fn infinity_felt(kind: i32, x: f32, y: f32, z: f32, quarters: i32) { felt(kind, [x, y, z], quarters) }

/// The part of the app's own folder that is kept in backups.
pub fn data() -> PathBuf { std::env::home_dir().unwrap_or_else(std::env::temp_dir).join("Library/Application Support/Infinity") }
pub fn buzz(ms: u32) { call("buzz", &ms.to_string(), "", &[]); }
pub fn copy(text: &str) -> bool { call("copy", text, "", &[]) }
pub fn paste() -> Option<String> { None }
pub fn share(title: &str, text: &str) -> bool { call("share", title, text, &[]) }
pub fn ask(title: &str, text: &str, long: bool) -> bool { call(if long { "ask long" } else { "ask" }, title, text, &[]) }
pub fn motion() { call("motion", "", "", &[]); }
pub fn end_motion() { call("end_motion", "", "", &[]); }
pub fn photo(name: &str, data: Vec<u8>) { call("photo", name, "", &data); }
pub fn export(name: &str, data: Vec<u8>) -> bool { call("export", name, "", &data) }
pub fn import() { call("import", "", "", &[]); }
