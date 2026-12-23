//! An AudioWorklet cannot load wasm-bindgen's glue, so this module speaks in plain numbers.
#![cfg(target_arch = "wasm32")]

use inf_audio::{Cmd, Synth};
use inf_core::Codec;
use std::cell::RefCell;

struct Desk { synth: Synth, out: Vec<f32>, inbox: Vec<u8> }
thread_local! { static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) } }

#[unsafe(no_mangle)]
pub extern "C" fn start(rate: f32) { DESK.with(|d| *d.borrow_mut() = Some(Desk { synth: Synth::new(rate), out: vec![0.0; 2048], inbox: vec![] })) }
/// Makes room for a message and says where to put it.
#[unsafe(no_mangle)]
pub extern "C" fn inbox(len: usize) -> *mut u8 { DESK.with(|d| d.borrow_mut().as_mut().map_or(core::ptr::null_mut(), |d| { d.inbox.clear(); d.inbox.resize(len.min(1 << 20), 0); d.inbox.as_mut_ptr() })) }
/// Obeys the message in the inbox.
#[unsafe(no_mangle)]
pub extern "C" fn deliver() { DESK.with(|d| if let Some(d) = d.borrow_mut().as_mut() && let Ok(c) = Vec::<Cmd>::from_bytes(&d.inbox) { for c in c { d.synth.apply(c) } }) }
/// Computes `n` stereo samples and says where they are, interleaved.
#[unsafe(no_mangle)]
pub extern "C" fn render(n: usize) -> *const f32 { DESK.with(|d| d.borrow_mut().as_mut().map_or(core::ptr::null(), |d| { let n = n.min(1024); d.synth.render(&mut d.out[..2 * n]); d.out.as_ptr() })) }
