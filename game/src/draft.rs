//! The paper model of a chamber. A page is a slab along W, not a teleport destination.
//! It compiles into the very same Level and continuous collision geometry as the campaign.

use crate::level::{Door, FAR, Level, Logic, Mood, Stuff, power};
use inf_core::{
    V4, codec_struct,
    save::{Kind, Save},
    v4,
};
use inf_life::town::{House, PITCH, Town};

pub const WIDTH: usize = 7;
pub const PAGE: usize = WIDTH * WIDTH;
pub const COUNT: usize = 3 * PAGE;
pub(crate) const CELL: f64 = 2.8;
const EDITION: u8 = 1;
pub const TITLES: [&str; 4] = ["空白", "纸背", "两扇门", "借影"];

// Four consecutive values per gate, clockwise from the bottom of the page.
pub mod ink {
    pub const EMPTY: u8 = 0;
    pub const WALL: u8 = 1;
    pub const START: u8 = 2;
    pub const GOAL: u8 = 3;
    pub const CUBE: u8 = 4;
    pub const PLATE: u8 = 5;
    pub const DOOR: u8 = 6;
    pub const GOLD: u8 = 7;
    pub const BLUE: u8 = 11;
    pub const fn kind(tile: u8) -> u8 {
        if tile >= BLUE {
            BLUE
        } else if tile >= GOLD {
            GOLD
        } else {
            tile
        }
    }
}
use ink::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    version: u8,
    pub name: String,
    pub four: bool,
    pub echo: bool,
    pub mood: u8,
    pub paper: [u8; COUNT],
}
codec_struct!(Plan { version, name, four, echo, mood, paper });
pub const fn cell(x: usize, z: usize, page: usize) -> usize {
    page * PAGE + z * WIDTH + x
}

fn pos(i: usize) -> V4 {
    v4((i % WIDTH) as f64 - 3.0, 0.0, ((i / WIDTH) % WIDTH) as f64 - 3.0, (i / PAGE) as f64 - 1.0) * CELL
}

fn clean(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || ('\u{3400}'..='\u{9fff}').contains(c) || "· -∞".contains(*c))
        .take(8)
        .collect::<String>()
        .trim()
        .to_owned()
}

impl Plan {
    pub fn example(index: usize) -> Self {
        let mut p = Plan {
            version: EDITION,
            name: TITLES.get(index).unwrap_or(&TITLES[0]).to_string(),
            four: index == 1,
            echo: index == 3,
            mood: [0, 2, 3, 6].get(index).copied().unwrap_or(0),
            paper: [EMPTY; COUNT],
        };
        p.paper[cell(3, 5, 1)] = START;
        p.paper[cell(3, 1, 1)] = GOAL;
        if (1..=3).contains(&index) {
            for x in 0..WIDTH {
                p.paper[cell(x, 3, 1)] = WALL
            }
        }
        match index {
            1 => {
                for w in [0, 2] {
                    for x in [0, 1, 5, 6] {
                        for z in [2, 4] {
                            p.paper[cell(x, z, w)] = WALL
                        }
                    }
                }
            }
            2 => {
                p.paper[cell(3, 3, 1)] = GOLD;
                p.paper[cell(3, 2, 1)] = GOLD + 2;
                p.paper[cell(3, 1, 1)] = EMPTY;
                p.paper[cell(3, 0, 1)] = GOAL;
            }
            3 => {
                p.paper[cell(3, 3, 1)] = DOOR;
                p.paper[cell(1, 5, 1)] = PLATE;
            }
            _ => {}
        }
        p
    }

    /// A town in three ages. The avenue always stays clear; the centre stone has
    /// become a wall on the present page. The exit is on the third page.
    pub fn rubbing(name: &str, pages: [&Town; 3]) -> Self {
        let mut p = Self::example(0);
        p.rename(&format!("{}·城印", name));
        p.four = true;
        p.mood = if pages[1].age >= 7 { Mood::Night as u8 } else { Mood::Dusk as u8 };
        p.paper.fill(EMPTY);
        for (w, t) in pages.into_iter().enumerate() {
            for q in &t.plots {
                if matches!(q.house, House::Lamp | House::Ruin) {
                    continue;
                }
                let x = (q.at.x / PITCH).round() as i32 + 3;
                let z = (q.at.z / PITCH).round() as i32 + 3;
                if (0..7).contains(&x) && (0..7).contains(&z) && x != 3 {
                    p.paper[cell(x as usize, z as usize, w)] = WALL
                }
            }
        }
        for x in 0..WIDTH {
            p.paper[cell(x, 3, 1)] = WALL
        }
        p.paper[cell(3, 5, 1)] = START;
        p.paper[cell(3, 1, 2)] = GOAL;
        p
    }

    pub fn rename(&mut self, name: &str) -> bool {
        let name = clean(name);
        if name.is_empty() || self.name == name {
            return false;
        }
        self.name = name;
        true
    }
    pub fn count(&self, brush: u8) -> usize {
        self.paper.iter().filter(|v| kind(**v) == brush).count()
    }
    pub fn start_page(&self) -> usize {
        self.paper.iter().position(|c| *c == START).unwrap_or(PAGE) / PAGE
    }
    pub fn flat(&self) -> bool {
        self.paper[..PAGE].iter().chain(&self.paper[2 * PAGE..]).all(|b| *b == EMPTY)
    }

    /// Paint a single cell. Entrances can be moved, but never covered or erased.
    /// Incomplete pairs are allowed in a notebook, never in a running chamber.
    pub fn paint(&mut self, i: usize, brush: u8) -> Result<bool, &'static str> {
        if i >= COUNT || (!self.four && i / PAGE != 1) || brush > BLUE || kind(brush) != brush {
            return Err("请选择图纸上的一格");
        }
        let old = self.paper[i];
        if old == brush && brush < GOLD {
            return Ok(false);
        }
        if matches!(old, START | GOAL) {
            return Err("选择起点或终点，再点空格可移位");
        }
        if kind(old) == brush && brush >= GOLD {
            self.paper[i] = brush + ((old - brush + 1) % 4);
            return Ok(true);
        }
        let limit = match brush {
            GOLD | BLUE => 2,
            PLATE => 8,
            DOOR => 16,
            CUBE => 20,
            _ => COUNT,
        };
        if self.count(brush) >= limit {
            return Err(if brush >= GOLD {
                "同色门已成对。点原门转向，擦掉可重画"
            } else {
                "这类机关已达上限"
            });
        }
        if matches!(brush, START | GOAL) {
            let was = self.paper.iter().position(|&b| b == brush).ok_or("缺少起点或终点")?;
            self.paper[was] = EMPTY;
        }
        self.paper[i] = brush;
        Ok(true)
    }

    fn intact(&self) -> bool {
        self.version == EDITION
            && self.mood < Mood::ALL.len() as u8
            && !self.name.is_empty()
            && self.name == clean(&self.name)
            && (self.four || self.flat())
            && self.paper.iter().all(|b| *b < BLUE + 4)
            && self.count(START) == 1
            && self.count(GOAL) == 1
            && self.count(CUBE) <= 20
            && self.count(PLATE) <= 8
            && self.count(DOOR) <= 16
            && self.count(GOLD) <= 2
            && self.count(BLUE) <= 2
    }
    pub fn issue(&self) -> Option<&'static str> {
        if !self.intact() {
            return Some("图纸超出范围");
        }
        if self.count(GOLD) == 1 {
            return Some("还差一扇金门");
        }
        if self.count(BLUE) == 1 {
            return Some("还差一扇蓝门");
        }
        if self.count(DOOR) > 0 && self.count(PLATE) == 0 {
            return Some("闸门需要至少一块踏板");
        }
        None
    }

    /// The compact draft travels in links. Files may also carry a complete LEVL chunk
    /// so players on older versions can still open the finished room.
    pub fn save(&self, expanded: bool) -> Save {
        let mut s = Save::new(Kind::Chamber);
        s.put(b"PLAN", self);
        if expanded && let Ok(level) = self.level() {
            s.put(b"LEVL", &level);
        }
        s
    }
    pub fn read(s: &Save) -> Option<Self> {
        if s.kind != Kind::Chamber || s.raw(b"PLAN")?.len() > 256 {
            return None;
        }
        let p = s.get::<Plan>(b"PLAN").ok()??;
        p.intact().then_some(p)
    }
    pub fn from_bytes(b: &[u8]) -> Option<Self> {
        if b.len() > 256 * 1024 {
            return None;
        }
        Self::read(&Save::bounded(b, &[], 512 * 1024).ok()?)
    }
    pub fn from_code(text: &str) -> Option<Self> {
        let code = text.trim().split_once("#w=").map_or(text.trim(), |v| v.1).split('&').next()?;
        if code.len() > 4096 {
            return None;
        }
        Self::read(&Save::from_code(code, &[]).ok()?)
    }

    pub fn level(&self) -> Result<Level, &'static str> {
        if let Some(e) = self.issue() {
            return Err(e);
        }
        let mut l = Level::new(&self.name);
        l.four = self.four;
        if self.echo {
            l.powers |= power::REWIND;
        }
        if self.four {
            l.powers |= power::TURN;
        }
        l.places[0].mood = Mood::ALL[self.mood as usize];
        let pads = self.count(PLATE);
        let logic = Logic::all((1u64 << pads) - 1);
        l.goal.logic = logic;
        l.intro = match (pads > 0, self.echo, self.four, self.count(GOLD) + self.count(BLUE)) {
            (true, true, _, _) => "让过去的自己踩住踏板，\n再去找出口。",
            (true, _, _, _) => "同时压下所有踏板，\n出口才会亮起。",
            (_, _, true, _) => "三张纸叠成了一个房间。\n轻点或滑动圆盘，试着走到纸背。",
            (_, _, _, 4) => "两种颜色，两条路。\n也可以重新连接这些门。",
            (_, _, _, 2) => "穿过一道门，\n走到墙的另一侧。",
            _ => "找到发光的出口。",
        }
        .to_owned();

        let r = CELL * 0.5;
        let end = WIDTH as f64 * r;
        let edge = if self.four { 3.0 * r } else { FAR };
        let height = 3.7;
        let half = v4(end, 0.35, end, edge);
        l.block4(0, -half - V4::Y * 0.35, half - V4::Y * 0.35, Stuff::Ivory);
        l.block4(0, -half + V4::Y * (height + 0.35), half + V4::Y * (height + 0.35), Stuff::Ivory);
        for axis in [0, 2, 3] {
            if axis == 3 && !self.four {
                continue;
            }
            let mut h = v4(end, height * 0.5, end, edge);
            let far = h[axis];
            h[axis] = 0.25;
            for side in [-1.0, 1.0] {
                let mut p = V4::Y * (height * 0.5);
                p[axis] = side * (far + 0.25);
                l.block4(0, p - h, p + h, if axis == 3 { Stuff::Ink } else { Stuff::Ivory });
            }
        }
        let thick = if self.four { r } else { FAR };
        let mut pairs = [None; 2];
        let free = self.count(GOLD) + self.count(BLUE) == 4;
        if free {
            l.powers |= power::FOLD;
        }
        for (i, &b) in self.paper.iter().enumerate().filter(|(_, b)| **b != EMPTY) {
            let p = pos(i);
            let wall = v4(r, height * 0.5, r, thick);
            let centre = p + V4::Y * (height * 0.5);
            match kind(b) {
                WALL => {
                    l.block4(0, centre - wall, centre + wall, if i / PAGE == 1 { Stuff::Ivory } else { Stuff::Ink });
                }
                START | GOAL => {
                    if b == START {
                        l.start.pos = p
                    } else {
                        l.goal.pos = p + V4::Y * 0.9;
                    }
                    let low = v4(0.73, 0.0, 0.73, 0.73);
                    l.block4(0, p - low, p + low + V4::Y * 0.015, Stuff::Brass);
                }
                CUBE => {
                    l.cube(0, p + V4::Y * 0.42, 0.36, (i % 6) as u8);
                }
                PLATE => {
                    let signal = l.plates.len() as u8;
                    l.plate(0, p, 0.85, signal).half.w = if self.four { 0.85 } else { FAR };
                }
                DOOR => l.doors.push(Door {
                    space: 0,
                    center: centre,
                    half: wall,
                    slide: V4::Y * height,
                    logic,
                    speed: 1.5,
                    keep: false,
                }),
                GOLD | BLUE => {
                    let j = usize::from(kind(b) == BLUE);
                    let out = [V4::Z, -V4::X, -V4::Z, V4::X][(b - kind(b)) as usize];
                    l.block4(0, centre - wall, centre + wall, Stuff::Ink);
                    let g = l.gate(0, p + out * r, out, 1.98, 2.82, if j == 0 { 1 } else { 4 }, free);
                    if self.four {
                        l.portals[g as usize].gate.half.z = 1.15
                    }
                    l.frame(g);
                    if let Some(other) = pairs[j] { l.link(g, other) } else { pairs[j] = Some(g) }
                }
                _ => return Err("无法辨认的机关"),
            }
        }
        if let Some(why) = l.fault() {
            return Err(why);
        }
        Ok(l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::Bot;
    use inf_core::Codec;

    fn play(template: usize) -> Bot {
        let p = Plan::example(template);
        let file = p.save(true);
        let code = p.save(false).to_code();
        let from_link = Plan::from_code(&format!("https://example.org/game/#w={code}")).unwrap();
        let level = from_link.level().unwrap();
        assert_eq!(from_link, p);
        assert_eq!(Plan::from_bytes(&file.encode()).unwrap(), p);
        assert_eq!(file.get::<Level>(b"LEVL").unwrap(), Some(level.clone()));
        assert_eq!(level, Level::from_bytes(&level.to_bytes()).unwrap());
        assert!(code.len() < 400);
        Bot::new(level)
    }

    #[test]
    fn reach_the_light_on_a_blank_page() {
        let mut b = play(0);
        b.finish().unwrap();
        assert!(b.s.now().done);
    }

    #[test]
    fn a_wall_from_edge_to_edge_can_be_bypassed_in_w() {
        let mut b = play(1);
        b.limit = 330;
        assert!(b.finish().is_err());
        assert!(!b.s.now().done && b.me().feet.z > 0.0 && b.me().feet.w.abs() < 1e-5);
        b.walk(0.0, CELL).unwrap();
        b.turn(V4::X).unwrap();
        b.walk4(0.0, CELL, CELL).unwrap();
        b.walk4(0.0, -CELL, CELL).unwrap();
        b.walk4(0.0, -CELL, 0.0).unwrap();
        b.turn(V4::W).unwrap();
        b.finish().unwrap();
        assert!(b.s.now().done);
    }

    #[test]
    fn two_brush_strokes_cut_a_real_doorway() {
        let mut b = play(2);
        let gates = &b.s.level().portals;
        assert_eq!(gates.len(), 2);
        assert_eq!(gates[0].gate.link, Some(1));
        assert_eq!(gates[1].gate.link, Some(0));
        b.enter(1).unwrap();
        assert!(b.me().feet.z < -CELL);
        b.finish().unwrap();
        assert!(b.s.now().done);
    }

    #[test]
    fn another_life_holds_the_gate_open() {
        let mut b = play(3);
        b.wait(240);
        b.walk(-2.0 * CELL, 2.0 * CELL).unwrap();
        b.wait(720);
        assert_eq!(b.s.now().sheets[0].signals, 1);
        b.back(b.s.tl.tick, false).unwrap();
        // Time travel keeps the traveller's position. Walk off the plate
        // before the recording reaches it, then wait at the closed door.
        assert_eq!(b.s.now().sheets[0].signals, 1);
        b.walk(0.0, CELL).unwrap();
        assert_eq!(b.s.now().sheets[0].signals, 0);
        b.until("somebody else presses it", |c| c.sheets[0].doors[0] >= 1.0).unwrap();
        assert!(b.me().feet.z > 0.0 && b.me().feet.x.abs() < 0.1);
        b.finish().unwrap();
        assert!(b.s.now().done && b.s.now().lives.len() == 2);
    }

    #[test]
    fn a_door_can_lead_directly_across_pages() {
        let mut p = Plan::example(2);
        p.four = true;
        p.paper[cell(3, 2, 1)] = EMPTY;
        p.paper[cell(3, 2, 0)] = GOLD + 2;
        p.paint(cell(3, 0, 0), GOAL).unwrap();
        let mut b = Bot::new(p.level().unwrap());
        b.enter(1).unwrap();
        assert!((b.me().feet.w + CELL).abs() < 0.05);
        b.finish().unwrap();
        assert!(b.s.now().done);
    }

    #[test]
    fn the_editor_keeps_drafts_but_never_runs_bad_inputs() {
        let mut p = Plan::example(0);
        let i = cell(0, 0, 1);
        assert!(p.paint(COUNT, WALL).is_err());
        assert!(p.paint(0, WALL).is_err());
        assert!(p.paint(cell(3, 5, 1), WALL).is_err());
        assert!(p.paint(cell(3, 5, 1), GOAL).is_err());
        assert!(p.paint(i, START).unwrap());
        assert_eq!(p.count(START), 1);
        assert!(p.paint(i + 1, GOLD).unwrap());
        assert!(p.level().is_err());
        assert_eq!(Plan::from_bytes(&p.save(false).encode()).unwrap(), p);
        for dir in [1, 2, 3, 0] {
            p.paint(i + 1, GOLD).unwrap();
            assert_eq!(p.paper[i + 1], GOLD + dir);
        }
        p.paint(i + 2, GOLD).unwrap();
        assert!(p.paint(i + 3, GOLD).is_err());
        p.paint(i + 3, BLUE).unwrap();
        p.paint(i + 4, BLUE).unwrap();
        assert_ne!(p.level().unwrap().powers & power::FOLD, 0);
        p.paint(i + 5, DOOR).unwrap();
        assert!(p.level().is_err());
        for j in 14..22 {
            p.paint(i + j, PLATE).unwrap();
        }
        assert!(p.paint(i + 22, PLATE).is_err());
        assert_eq!(p.level().unwrap().goal.logic.on, 255);
        for field in 0..7 {
            let mut bad = p.clone();
            match field {
                0 => bad.version += 1,
                1 => bad.name.clear(),
                2 => bad.paper[i] = EMPTY,
                3 => bad.paper[i] = 255,
                4 => bad.paper[0] = WALL,
                5 => bad.mood = 99,
                _ => bad.name = "x".repeat(300),
            }
            assert!(bad.level().is_err());
            assert!(Plan::read(&bad.save(false)).is_none());
        }
        assert!(Plan::from_code(&"y".repeat(5000)).is_none());
        assert!(Plan::from_bytes(&vec![0; 256 * 1024 + 1]).is_none());
    }
}
