//! What the game remembers about its player. Private unless explicitly exported as a portable journey.

use inf_core::{Codec, codec_struct, save::{Kind, Save}};

#[derive(Clone, Debug, PartialEq)]
pub struct Solved { pub id: String, pub ticks: u64, pub lives: u8 }
codec_struct!(Solved { id, ticks, lives });
/// A place worth returning to: a path through the scales of the universe.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark { pub name: String, pub code: String }
codec_struct!(Mark { name, code });

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// 0 to 3, or 4 to let the device decide.
    pub quality: u8, pub sound: f32, pub music: f32, pub buzz: bool, pub gyro: bool, pub sense: f32, pub flip: bool, pub calm: bool,
    pub seed: u64, pub solved: Vec<Solved>, /** Longest chain of mazes. */ pub mazes: u32,
    /// Laws found in the world, one bit each.
    pub cores: u32, pub marks: Vec<Mark>, /** How often the ring of scales has been closed. */ pub loops: u32, pub told: u64, pub played: f64,
}
codec_struct!(Profile { quality, sound, music, buzz, gyro, sense, flip, calm, seed, solved, mazes, cores, marks, loops, told, played });
impl Default for Profile { fn default() -> Self { Profile { quality: 4, sound: 0.8, music: 0.7, buzz: true, gyro: false, sense: 1.0, flip: false, calm: false, seed: 7, solved: vec![], mazes: 0, cores: 0, marks: vec![], loops: 0, told: 0, played: 0.0 } } }
impl Profile {
    pub fn load(b: &[u8]) -> Option<Profile> { Save::decode(b, &[]).ok()?.get(b"PROF").ok()? }
    pub fn store(&self) -> Vec<u8> { let mut s = Save::new(Kind::Profile); s.put(b"PROF", self); s.encode() }
    pub fn has(&self, id: &str) -> Option<&Solved> { self.solved.iter().find(|s| s.id == id) }
    /// Notes a solution. Returns whether it is the first or a better one.
    pub fn solve(&mut self, id: &str, ticks: u64, lives: u8) -> bool {
        match self.solved.iter_mut().find(|s| s.id == id) {
            None => { self.solved.push(Solved { id: id.into(), ticks, lives }); true }
            Some(s) if ticks < s.ticks => { (s.ticks, s.lives) = (ticks, lives); true }
            _ => false,
        }
    }
    /// Says something only once. Returns whether it is the first time.
    pub fn once(&mut self, bit: u8) -> bool { let new = self.told >> bit & 1 == 0; self.told |= 1 << bit; new }
}
#[allow(unused)] fn _is_codec(p: &Profile) -> Vec<u8> { p.to_bytes() }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn remembers() {
        let mut p = Profile::default();
        assert!(p.solve("wake", 900, 1) && !p.solve("wake", 1000, 1) && p.solve("wake", 500, 2));
        assert_eq!(Profile::load(&p.store()), Some(p.clone()));
        assert!(p.once(3) && !p.once(3));
        assert_eq!(Profile::load(b"nonsense"), None);
    }
}
