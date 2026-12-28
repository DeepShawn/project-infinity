//! The phase sea. A sample's reading is the *power at that point*, divided
//! by the mean over all relative phases for the current shoreline.
use inf_physics::membrane::{Sea, Shore};

pub const W: usize = 49;
pub const H: usize = 33;
pub const N: usize = W * H;
pub const ROOMS: usize = 3;
pub const SOURCE: [usize; 2] = [cell(6, 7), cell(6, 25)];
pub const fn cell(x: usize, y: usize) -> usize {
    y * W + x
}

/// Missing edges along the central wall acquire a new, distant neighbour.
/// A pair of five-cell mouths has a correspondence, not a broadcast.
pub fn pairs(which: usize) -> Option<Vec<(usize, usize)>> {
    let exits = match which {
        0 => return Some(vec![]),
        1 => [8, 24],
        2 => [8, 17],
        3 => [25, 14],
        _ => return None,
    };
    let mut list = Vec::with_capacity(10);
    for (inlet, outlet) in [8, 24].into_iter().zip(exits) {
        for j in 0..5 {
            list.push((cell(23, inlet - 2 + j), cell(25, outlet - 2 + j)));
        }
    }
    Some(list)
}
pub fn shore(room: usize, which: usize) -> Option<Shore> {
    if room >= ROOMS || (room != 2 && which != 0) {
        return None;
    }
    let mut wet = [true; N];
    if room != 0 {
        for y in 0..H {
            let gap = y.abs_diff(8) <= 2 || y.abs_diff(24) <= 2;
            wet[cell(24, y)] = room == 1 && gap;
        }
    }
    Shore::new(W, H, &wet, &pairs(which)?)
}
pub fn build(room: usize, which: usize) -> Option<Sea> {
    Sea::new(shore(room, which)?, SOURCE)
}

use inf_physics::membrane::{END, PERIOD, Phase};
pub const SLOT: &str = "tideglass";
pub const DARK: u16 = 30;
pub const BRIGHT: u16 = 170;
pub const NAMES: [&str; ROOMS] = ["一线无声", "双缝之夜", "隔海相接"];
pub const PROBES: [[usize; 2]; ROOMS] = [
    [cell(37, 16), cell(38, 9)],
    [cell(38, 7), cell(39, 23)],
    [cell(37, 17), cell(40, 24)],
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Setting {
    pub port: usize,
    pub phase: usize,
}
impl Setting {
    fn decode(code: u8) -> Option<Self> {
        let code = usize::from(code);
        (code < 4 * PERIOD).then_some(Self {
            port: code / PERIOD,
            phase: code % PERIOD,
        })
    }
    fn pack(self) -> u8 {
        (self.port * PERIOD + self.phase) as u8
    }
}
pub struct Bench {
    pub sea: Sea,
    pub room: usize,
    pub setting: Setting,
    pub cursor: usize,
    pub playing: bool,
    pub probe: usize,
    carry: f64,
}

impl Bench {
    pub fn new(room: usize, q: Setting) -> Option<Self> {
        if q.phase >= PERIOD {
            return None;
        }
        Some(Self {
            sea: build(room, q.port)?,
            room,
            setting: q,
            cursor: 0,
            playing: true,
            probe: PROBES[room][0],
            carry: 0.,
        })
    }
    /// Discard the prior medium completely. The same clock phase can be
    /// tried on the other shore without moving either of the probes.
    pub fn connect(&mut self, port: usize) -> bool {
        if port == self.setting.port {
            return false;
        }
        let Some(s) = build(self.room, port) else {
            return false;
        };
        self.setting.port = port;
        self.cursor = 0;
        self.carry = 0.;
        self.playing = true;
        self.sea = s;
        true
    }
    pub fn phase(&self) -> Phase {
        Phase::new(self.setting.phase)
    }
    pub fn turn(&mut self, steps: i32) {
        self.setting.phase =
            (self.setting.phase as i64 + i64::from(steps)).rem_euclid(PERIOD as i64) as usize;
    }
    pub fn seek(&mut self, tick: usize) {
        self.playing = false;
        self.cursor = tick.min(self.sea.tick());
        self.carry = 0.;
    }
    pub fn toggle(&mut self) {
        self.playing = !self.playing;
        if self.playing && self.cursor == END {
            self.cursor = 0;
        }
        self.carry = 0.;
    }
    pub fn update(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        // Keep integrating for the probes even when viewing an older
        // slice. Changing the dial never requires another solve.
        self.sea.advance(6);
        if self.playing {
            self.carry += f64::from(dt.min(0.1)) * 56.;
            let advance = self.carry.floor() as usize;
            self.carry -= advance as f64;
            self.cursor = (self.cursor + advance).min(self.sea.tick());
            if self.cursor == END {
                self.playing = false;
            }
        }
    }
    pub fn focus(&mut self, i: usize) -> bool {
        if !self.sea.shore.water(i) {
            return false;
        }
        self.probe = i;
        true
    }
    pub fn power(&self, index: usize) -> Option<u16> {
        self.sea.reading(index)?.percent(self.phase())
    }
    pub fn lights(&self) -> [Option<u16>; 2] {
        PROBES[self.room].map(|i| self.power(i))
    }
    pub fn solved(&self) -> bool {
        let [dim, lit] = self.lights();
        dim.is_some_and(|p| p <= DARK) && (self.room == 0 || lit.is_some_and(|p| p >= BRIGHT))
    }
}

/// Store witnesses, not the tape or a cleared flag. Once the policy is
/// fixed the four-byte page is portable, with 255 for an unseen solution.
#[derive(Default, PartialEq, Eq, Debug, Clone)]
pub struct Plates([Option<Setting>; ROOMS]);
impl Plates {
    pub fn read(d: &[u8]) -> Option<Self> {
        if d.len() != ROOMS + 1 || d[0] != 1 {
            return None;
        }
        let mut v = Self::default();
        for (i, &b) in d[1..].iter().enumerate() {
            if b == 255 {
                continue;
            }
            let mut puzzle = Bench::new(i, Setting::decode(b)?)?;
            puzzle.sea.advance(END);
            if !v.collect(&puzzle) {
                return None;
            }
        }
        Some(v)
    }
    pub fn write(&self) -> [u8; 4] {
        let [a, b, c] = self.0.map(|q| q.map_or(255, Setting::pack));
        [1, a, b, c]
    }
    pub fn count(&self) -> usize {
        self.0.iter().flatten().count()
    }
    pub fn start(&self) -> usize {
        self.0.iter().position(Option::is_none).unwrap_or(0)
    }
    pub fn setting(&self, room: usize) -> Option<Setting> {
        self.0.get(room).copied().flatten()
    }
    pub fn collect(&mut self, b: &Bench) -> bool {
        if !b.solved() || b.setting.phase >= PERIOD {
            return false;
        }
        self.0[b.room] = Some(b.setting);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_room_has_a_distinct_solution_set() {
        for room in 0..ROOMS {
            let mut solutions = vec![];
            for port in 0..4 {
                let Some(mut b) = Bench::new(room, Setting { port, phase: 0 }) else {
                    continue;
                };
                assert!(!b.solved());
                b.sea.advance(END);
                for p in 0..PERIOD {
                    if b.solved() {
                        solutions.push((port, p))
                    }
                    b.turn(1)
                }
            }
            println!("room {room} {solutions:?}");
            if room == 1 {
                assert_eq!(solutions, vec![(0, 5), (0, 6), (0, 7), (0, 8)])
            }
            if room == 2 {
                assert_eq!(solutions, vec![(3, 19), (3, 20), (3, 21)])
            }
            if room == 0 {
                assert!(solutions.contains(&(0, 12)) && !solutions.contains(&(0, 0)))
            }
        }
    }
    #[test]
    fn the_past_changes_only_with_new_driving_conditions() {
        let mut b = Bench::new(2, Setting::default()).unwrap();
        assert!(!b.connect(4) && !b.focus(cell(24, 16)));
        b.sea.advance(END);
        assert_eq!(b.lights(), [None, None]);
        assert!(b.connect(3));
        assert_eq!(b.sea.tick(), 0);
        b.seek(99);
        assert_eq!(b.cursor, 0);
        for _ in 0..32 {
            b.update(0.016)
        }
        assert!(!b.playing && b.sea.ready());
        b.seek(147);
        let slice = b.sea.slice(b.cursor).unwrap();
        let old = slice[b.probe];
        let v = b.phase().value(old);
        b.turn(-4);
        assert_ne!(v, b.phase().value(old));
        assert_eq!(b.cursor, 147);
        assert_eq!(old, b.sea.slice(b.cursor).unwrap()[b.probe]);
        assert_eq!(b.lights(), [Some(7), Some(189)]);
        b.toggle();
        for _ in 0..11 {
            b.update(0.1)
        }
        assert!(!b.playing && b.cursor == END);
        b.toggle();
        assert!(b.playing && b.cursor == 0);
    }
    #[test]
    fn plates_recompute_instead_of_trusting_a_claim() {
        let mut v = Plates::default();
        for (room, code) in [12, 6, 92].into_iter().enumerate() {
            assert_eq!(v.start(), room);
            let mut b = Bench::new(room, Setting::decode(code).unwrap()).unwrap();
            b.sea.advance(END);
            println!("witness {room} {:?}", b.lights());
            assert!(v.collect(&b));
        }
        assert_eq!(v.count(), 3);
        assert_eq!(v.write(), [1, 12, 6, 92]);
        assert_eq!(Plates::read(&v.write()), Some(v));
        for bytes in [
            [0, 255, 255, 255],
            [1, 0, 255, 255],
            [1, 255, 255, 20],
            [1, 24, 255, 255],
            [1, 255, 255, 254],
        ] {
            assert!(Plates::read(&bytes).is_none())
        }
        assert!(Plates::read(&[1, 12, 6, 92, 255]).is_none())
    }
}
