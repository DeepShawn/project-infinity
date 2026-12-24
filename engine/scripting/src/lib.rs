//! 律文 — the language of laws.
//!
//! A player writes a few lines on a telephone, and they become part of a universe. That asks for a
//! language that reads like Chinese (every word also has an English twin), that can do no harm
//! (no files, no network, a fixed ration of steps and memory), and that computes the same bits on
//! every machine. A running program is a plain value: it can be copied, saved, compared and hashed,
//! so whatever is written in it can be turned back in time without its author doing anything.
//!
//! ```text
//! 令 分 = 0
//! 律 触碰(处) { 造(恒星, 处, 向量(0, 0, 1), 0.5)  分 += 1  题("星 " + 分) }
//! ```

pub mod compile;
pub mod font;
pub mod lex;
pub mod tidy;
pub mod vm;

pub use compile::{Program, compile};
pub use lex::{Key, Tok, Token, scan};
pub use tidy::{HOLE, Look, Piece, pieces, tidy};
pub use vm::{Api, COLOURS, Heap, Host, Machine, NAMES, NATIVES, Quiet, RATION, SCREEN, Value};

#[cfg(test)]
mod tests;

/// Something wrong, and the line it is in, counted from one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault { pub line: u32, pub text: String }
inf_core::codec_struct!(Fault { line, text });
