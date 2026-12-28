//! The document coordinator owns the access grant for the duration of
//! this synchronous call. Do not retain its URL or read after return.
use std::{
    ffi::{CStr, OsStr, c_char},
    os::unix::ffi::OsStrExt,
    path::Path,
};

/// # Safety
/// The coordinator provides a NUL-terminated file system path or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn infinity_read_document(path: *const c_char, visit: u64) {
    let Some(ticket) = crate::intake::Ticket::accept(visit) else {
        return;
    };
    if path.is_null() {
        crate::host::selected(ticket, String::new(), Vec::new());
        return;
    }
    // SAFETY: the bridge owns the path for the duration of this call.
    let raw = unsafe { CStr::from_ptr(path) };
    let file = Path::new(OsStr::from_bytes(raw.to_bytes()));
    let data = crate::intake::file(file, Some(ticket)).unwrap_or_default();
    let name = file.file_name().map(|s| s.to_string_lossy().into_owned());
    crate::host::selected(ticket, name.unwrap_or_default(), data);
}
