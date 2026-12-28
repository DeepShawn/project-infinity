//! Standalone Linux boundary test for the two mobile document readers.
//! Their actual JNI and C entry points are compiled unchanged. Only the
//! game thread's mailbox is replaced by a byte-for-byte verifier.
#![cfg(target_os = "linux")]

#[path = "../../platforms/native/src/os/android/document.rs"]
mod android;
#[path = "../../platforms/native/src/os/ios/document.rs"]
mod apple;
#[allow(dead_code)]
#[path = "../../platforms/native/src/intake.rs"]
mod intake;

use jni::{EnvUnowned, objects::JClass, sys::jlong};
use std::sync::atomic::{AtomicI64, Ordering};

static DELIVERIES: AtomicI64 = AtomicI64::new(0);
static LENGTH: AtomicI64 = AtomicI64::new(-1);

mod host {
    use super::*;

    pub fn selected(ticket: intake::Ticket, name: String, data: Vec<u8>) {
        if !ticket.finish() {
            return;
        }
        let matching = data.iter().enumerate().all(|(i, &b)| b == i as u8);
        let valid_name = data.is_empty() || name.is_empty() || name == "来信 ∞.infinity";
        LENGTH.store(
            if matching && valid_name {
                data.len() as i64
            } else {
                -2
            },
            Ordering::Relaxed,
        );
        DELIVERIES.fetch_add(1, Ordering::Relaxed);
    }
}

/// Observations for the independent C caller and the JVM, in separate
/// processes. A negative length means no delivery or an invalid payload.
#[unsafe(no_mangle)]
pub extern "C" fn intake_control(which: i64) -> i64 {
    match which {
        0 => intake::Ticket::visit() as i64,
        1 => {
            intake::cancel();
            0
        }
        2 => DELIVERIES.load(Ordering::Relaxed),
        3 => intake::progress().map_or(-1, |p| p.0 as i64),
        4 => LENGTH.swap(-1, Ordering::Relaxed),
        _ => -1,
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_deepshawn_infinity_EngineCheck_control(
    _: EnvUnowned<'_>,
    _: JClass<'_>,
    which: jlong,
) -> jlong {
    intake_control(which)
}
