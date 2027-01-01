//! The handmade chambers. Each has a solution played by a [`Bot`] with ordinary inputs, which the
//! tests run: a level whose solution fails is a broken build.

use crate::{bot::Bot, chamber::*, level::*};
use inf_core::{M4, V4, v3, v4};
use inf_dimension::maze::{Cell, Maze};

type Try = Result<(), String>;
mod optics;
mod chorus;
pub mod loom;
/// Rooms tied to the original seven laws. New field studies are optional.
pub const LAW_ROOMS: usize = 16;
pub struct Stage { pub id: &'static str, pub name: &'static str, /** What is learned here. */ pub about: &'static str, pub make: fn() -> Level, pub solve: fn(&mut Bot) -> Try }
pub const STAGES: &[Stage] = &[
    Stage { id: "wake", name: "醒来", about: "重量", make: wake, solve: wake_bot },
    Stage { id: "fold", name: "折叠", about: "拓扑", make: fold, solve: fold_bot },
    Stage { id: "inside", name: "内大于外", about: "非欧空间", make: inside, solve: inside_bot },
    Stage { id: "stairs", name: "不可能的楼梯", about: "循环", make: stairs, solve: stairs_bot },
    Stage { id: "walls", name: "落向墙壁", about: "重力方向", make: walls, solve: walls_bot },
    Stage { id: "fourth", name: "第四个方向", about: "四维切片", make: fourth, solve: fourth_bot },
    Stage { id: "key", name: "太长的钥匙", about: "四维旋转", make: key, solve: key_bot },
    Stage { id: "echo", name: "回声", about: "与过去共存", make: echo, solve: echo_bot },
    Stage { id: "loan", name: "因果借贷", about: "向未来借", make: loan, solve: loan_bot },
    Stage { id: "lines", name: "平行线", about: "两条时间线", make: lines, solve: lines_bot },
    Stage { id: "size", name: "大与小", about: "尺度", make: size, solve: size_bot },
    Stage { id: "light", name: "慢光", about: "光速", make: light, solve: light_bot },
    Stage { id: "tilt", name: "倾斜", about: "手中的重力", make: tilt, solve: tilt_bot },
    Stage { id: "law", name: "立法", about: "改写定律", make: law_level, solve: law_bot },
    Stage { id: "palm", name: "掌中", about: "自含之屋", make: palm, solve: palm_bot },
    Stage { id: "one", name: "归一", about: "一切", make: one, solve: one_bot },
    Stage { id: "horizon", name: "量到无穷", about: "闭路测量", make: optics::horizon, solve: optics::survey },
    Stage { id: "spindle", name: "换尺", about: "空间接线", make: optics::spindle, solve: optics::sew },
    Stage { id: "chime", name: "合唱时钟", about: "回声的周期", make: chorus::duet, solve: chorus::two },
    Stage { id: "tower", name: "双生钟楼", about: "与过去合奏", make: chorus::tower, solve: chorus::three },
];
pub fn stage(id: &str) -> Option<&'static Stage> { STAGES.iter().find(|s| s.id == id) }
pub fn build(s: &Stage) -> Level { let mut l = (s.make)(); l.name = s.name.into(); l }

use Stuff::*;
const UP: V4 = V4::Y;
fn neg(v: V4) -> V4 { v * -1.0 }

// 1 ------------------------------------------------------------------------------------------------

fn wake() -> Level {
    let mut l = Level::new("醒来");
    l.intro = "你醒来的时候，宇宙还没有大小。\n先学会一件小事：重量。".into();
    l.block(0, (-7.0, -1.0, -13.0), (7.0, 0.0, 8.0), Ivory);
    l.block(0, (-1.1, 0.0, -12.0), (1.1, 0.03, 7.0), Ink);
    l.columns(0, -5.2, -11.0, 6.0, 6, 0.0, 5.6, 0.36);
    l.columns(0, 5.2, -11.0, 6.0, 6, 0.0, 5.6, 0.36);
    for s in [-1.0, 1.0] { l.block(0, (s * 5.2 - 0.5, 5.6, -11.8), (s * 5.2 + 0.5, 6.3, 6.8), Ivory); l.block(0, (s * 6.9 - 0.3, 0.0, -13.0), (s * 6.9 + 0.3, 7.4, 8.0), Ivory); }
    l.block(0, (-6.6, 0.0, 7.6), (6.6, 7.4, 8.2), Ivory);
    l.block(0, (-6.6, 0.0, -13.4), (6.6, 7.4, -12.8), Ivory);
    l.wall_with_door(0, (-6.6, 6.6), (-5.6, -4.8), (0.0, 5.0), (-1.2, 1.2), 3.0, Ivory);
    l.block(0, (-1.4, 3.0, -4.8), (1.4, 3.2, -4.7), Brass);
    l.door(0, (-1.2, 0.0, -5.35), (1.2, 3.0, -5.1), V4::X * 2.5, Logic::all(1));
    l.plate(0, at(3.2, 0.0, -1.0), 0.75, 0);
    l.cube(0, at(-3.0, 0.35, 1.5), 0.35, 0);
    l.start.pos = at(0.0, 0.0, 5.0);
    l.goal.pos = at(0.0, 0.9, -9.5);
    l.note(0, at(-3.0, 0.5, 1.5), 3.0, "点一下方块，把它拿起来。再点一下，放下。");
    l.note(0, at(3.2, 0.0, -1.0), 2.6, "这块地面在等一份重量。");
    l
}
fn wake_bot(b: &mut Bot) -> Try { b.take(0)?; b.put(at(3.2, 0.0, -1.0))?; b.walk(0.0, -3.0)?; b.finish() }

// 2 ------------------------------------------------------------------------------------------------

fn plinth(l: &mut Level, s: u16, c: V4, r: f64) {
    l.block(s, (c.x - r, c.y - 0.7, c.z - r), (c.x + r, c.y, c.z + r), Ivory);
    l.block(s, (c.x - r + 0.25, c.y - 1.5, c.z - r + 0.25), (c.x + r - 0.25, c.y - 0.7, c.z + r - 0.25), Ink);
    l.block(s, (c.x - 0.45 * r, c.y - 9.0, c.z - 0.45 * r), (c.x + 0.45 * r, c.y - 1.5, c.z + 0.45 * r), Ivory);
}
fn fold() -> Level {
    let mut l = Level::new("折叠");
    l.intro = "两扇门之间没有距离。\n距离是缝合出来的。".into();
    l.places[0].mood = Mood::Void;
    l.powers |= power::FOLD;
    plinth(&mut l, 0, at(0.0, 0.0, 0.0), 3.2);
    plinth(&mut l, 0, at(0.0, 0.0, -17.0), 3.0);
    plinth(&mut l, 0, at(-1.0, 4.0, -8.0), 2.6);
    let a = l.gate(0, at(-1.9, 0.0, -2.6), V4::Z, 1.5, 2.5, 1, true);
    let b = l.gate(0, at(0.6, 0.0, -19.4), V4::Z, 1.5, 2.5, 1, true);
    let c = l.gate(0, at(-1.0, 4.0, -6.0), neg(V4::Z), 1.5, 2.5, 1, true);
    for g in [a, b, c] { l.frame(g) }
    l.start.pos = at(0.0, 0.0, 2.2);
    l.goal.pos = at(-1.0, 4.9, -9.2);
    l.note(0, at(0.0, 0.0, 0.0), 4.0, "点一扇门，再点另一扇，它们便缝在一起。");
    l.note(0, at(0.0, 0.0, -17.0), 4.0, "回头，向上看。");
    l
}
fn fold_bot(b: &mut Bot) -> Try {
    b.wait(10);
    let g = |b: &Bot, i: usize| b.s.now().ar.net.gates[i].pos;
    let (x, y, z) = (g(b, 0), g(b, 1), g(b, 2));
    b.tap(y)?;
    b.tap(x)?;
    b.enter(0)?;
    b.walk(0.0, -17.6)?;
    b.tap(z + at(0.0, 0.8, 0.0))?;
    if b.me().thread != Some(2) { return Err("the high gate is out of sight".into()) }
    b.tap(y)?;
    b.enter(1)?;
    b.finish()
}

// 3 ------------------------------------------------------------------------------------------------

fn inside() -> Level {
    let mut l = Level::new("内大于外");
    l.intro = "它从外面看只有两步宽。\n里面装着一座大殿。".into();
    l.places[0].mood = Mood::Dusk;
    l.block(0, (-9.0, -1.0, -11.0), (9.0, 0.0, 9.0), Ivory);
    for (x0, x1, z0, z1) in [(-9.0, 9.0, -11.6, -11.0), (-9.0, 9.0, 9.0, 9.6), (-9.6, -9.0, -11.6, 9.6)] { l.block(0, (x0, 0.0, z0), (x1, 4.4, z1), Ivory); }
    l.columns(0, -6.6, -8.0, 6.0, 4, 0.0, 3.6, 0.3);
    l.block(0, (-7.1, 3.6, -8.8), (-6.1, 4.2, 6.8), Ivory);
    // The kiosk: small, dark, free on all sides.
    l.block(0, (-1.25, 0.0, -3.5), (1.25, 2.75, -1.0), Ink);
    l.block(0, (-1.4, 2.75, -3.65), (1.4, 2.95, -0.85), Brass);
    let a = l.gate(0, at(0.0, 0.0, -0.98), V4::Z, 1.3, 2.3, 0, false);
    // A side room of the court, shut.
    l.block(0, (9.0, 0.0, -11.6), (9.6, 4.4, -4.6), Ivory);
    l.block(0, (9.0, 0.0, -2.2), (9.6, 4.4, 9.6), Ivory);
    l.block(0, (9.0, 2.8, -4.6), (9.6, 4.4, -2.2), Ivory);
    l.door(0, (9.15, 0.0, -4.6), (9.4, 2.8, -2.2), V4::Z * 2.45, Logic::all(1));
    l.block(0, (9.0, -1.0, -6.0), (15.0, 0.0, -0.8), Ivory);
    l.block(0, (9.6, 0.0, -6.6), (15.6, 4.4, -6.0), Ivory);
    l.block(0, (9.6, 0.0, -0.8), (15.6, 4.4, -0.2), Ivory);
    l.block(0, (15.0, 0.0, -6.0), (15.6, 4.4, -0.8), Ivory);
    l.plate(0, at(5.6, 0.0, -3.4), 0.8, 0);
    // The hall, eighty times the size of its shell.
    let h = l.space(UP, Mood::Deep);
    l.block(h, (-13.0, -1.0, -34.0), (13.0, 0.0, 3.0), Ink);
    l.block(h, (-1.5, 0.0, -33.0), (1.5, 0.04, 2.0), Ivory);
    for s in [-1.0, 1.0] { l.columns(h, s * 7.0, -31.0, 0.0, 6, 0.0, 15.0, 0.62); l.columns(h, s * 11.0, -31.0, 0.0, 6, 0.0, 15.0, 0.42); }
    l.block(h, (-13.6, 0.0, 2.4), (13.6, 18.0, 3.4), Ivory);
    l.block(h, (-14.0, 15.0, -34.0), (-6.0, 16.0, 3.0), Ivory);
    l.block(h, (6.0, 15.0, -34.0), (14.0, 16.0, 3.0), Ivory);
    let z = l.gate(h, at(0.0, 0.0, 2.38), neg(V4::Z), 1.3, 2.3, 0, false);
    l.link(a, z);
    l.block(h, (-2.0, 0.0, -29.0), (2.0, 0.5, -25.0), Ivory);
    l.block(h, (-1.0, 0.5, -28.0), (1.0, 0.8, -26.0), Brass);
    l.cube(h, at(0.0, 1.15, -27.0), 0.35, 1);
    l.start.pos = at(-3.0, 0.0, 6.0);
    l.start.yaw = 0.3;
    l.goal.pos = at(13.0, 0.9, -3.4);
    l.note(0, at(0.0, 0.0, 0.0), 2.8, "绕着它走一圈。它没有背面的房间。");
    l.note(h, at(0.0, 0.0, -20.0), 7.0, "空间不必符合它的外壳。");
    l
}
fn inside_bot(b: &mut Bot) -> Try {
    b.enter(0)?;
    b.walk(0.0, -10.0)?;
    b.walk(0.0, -24.0)?;
    b.take(0)?;
    b.walk(0.0, -10.0)?;
    b.enter(1)?;
    b.walk(3.0, 1.2)?;
    b.put(at(5.6, 0.0, -3.4))?;
    b.walk(7.4, -1.4)?;
    b.walk(7.9, -3.4)?;
    b.finish()
}

// 4 ------------------------------------------------------------------------------------------------

fn stairs() -> Level {
    let mut l = Level::new("不可能的楼梯");
    l.intro = "每一步都在向上。\n走完一圈，你回到了原处。".into();
    l.places[0].mood = Mood::Dawn;
    l.powers |= power::FOLD;
    let (inn, out) = (2.0, 3.8);
    let mid = 0.5 * (inn + out);
    let wide = out - inn;
    // The heart of the building.
    l.block(0, (-inn, -9.0, -inn), (inn, 5.4, inn), Ivory);
    l.block(0, (-inn - 0.12, 5.4, -inn - 0.12), (inn + 0.12, 5.7, inn + 0.12), Brass);
    for (i, (x, z)) in [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].into_iter().enumerate() {
        let y = i as f64;
        // A landing in every corner, then five steps to the next one.
        l.block(0, (x * mid - 0.5 * wide, y - 0.35, z * mid - 0.5 * wide), (x * mid + 0.5 * wide, y, z * mid + 0.5 * wide), Ink);
        l.block(0, (x * out - 0.3, y - 9.0, z * out - 0.3), (x * out + 0.3, y + 3.1, z * out + 0.3), Ivory);
        let d = [neg(V4::Z), neg(V4::X), V4::Z, V4::X][i];
        l.stairs(0, at(x * mid, y, z * mid) + d * (0.5 * wide), d, wide, 5, 0.2, 2.0 * inn / 5.0, 0.35, Ivory);
    }
    // Where the fourth flight ends, the first begins.
    let top = l.gate(0, at(inn - 0.02, 4.0, mid), neg(V4::X), wide, 2.6, 0, true);
    let low = l.gate(0, at(inn + 0.02, 0.0, mid), V4::X, wide, 2.6, 0, true);
    l.link(top, low);
    // A balcony that no step leads to.
    plinth(&mut l, 0, at(12.0, 3.0, 0.0), 2.6);
    let b = l.gate(0, at(13.9, 3.0, 0.0), neg(V4::X), wide, 2.6, 0, true);
    l.frame(b);
    l.start.pos = at(mid, 0.0, mid);
    l.goal.pos = at(11.0, 3.9, 0.0);
    l.note(0, at(mid, 0.0, mid), 1.6, "沿着楼梯走一圈。");
    l.note(0, at(mid, 1.0, -mid), 1.6, "东边有一座没有台阶的露台。");
    l.note(0, at(-mid, 3.0, mid), 1.8, "循环只是一道缝。缝可以拆开。");
    l
}
fn stairs_bot(b: &mut Bot) -> Try {
    let m = 2.9;
    // Once around, to see that it does not lead up.
    for (x, z) in [(m, -m), (-m, -m), (-m, m)] { b.walk(x, z)? }
    let y = b.me().feet.y;
    if (y - 3.0).abs() > 0.05 { return Err(format!("three flights lead to {y}")) }
    b.enter(0)?;
    b.walk(m, m)?;
    b.wait(20);
    if b.me().feet.y.abs() > 0.05 { return Err("the stairs did not close".into()) }
    let g = |b: &Bot, i: usize| b.s.now().ar.net.gates[i].pos;
    // The start of the stairs is right here; the balcony lies to the east.
    b.walk(3.4, m)?;
    let (low, far) = (g(b, 1), g(b, 2));
    b.tap(far)?;
    if b.me().thread != Some(2) { return Err("the balcony is out of sight".into()) }
    b.tap(low + at(0.0, -0.5, 0.0))?;
    b.enter(1)?;
    b.finish()
}

// 5 ------------------------------------------------------------------------------------------------

fn walls() -> Level {
    let mut l = Level::new("落向墙壁");
    l.intro = "「下」不是一个方向。\n「下」是一个地方的习惯。".into();
    // The same hall three times; only what pulls is different.
    let hall = |l: &mut Level, s: u16| {
        l.room(s, (-7.0, 0.0, -7.0), (7.0, 14.0, 7.0), Ivory, Ivory, true);
        for z in [-4.5, 4.5] { l.block(s, (-7.0, 0.0, z - 0.25), (-6.6, 14.0, z + 0.25), Ink); l.block(s, (6.6, 0.0, z - 0.25), (7.0, 14.0, z + 0.25), Ink); l.block(s, (-7.0, 13.6, z - 0.25), (7.0, 14.0, z + 0.25), Ink); }
        l.block(s, (-1.4, 0.0, -1.4), (1.4, 0.3, 1.4), Brass);
        l.block(s, (-1.6, 13.7, -5.2), (1.6, 14.0, -2.0), Brass);
        l.block(s, (-0.5, 10.6, 3.0), (0.5, 14.0, 4.0), Ink);
        l.block(s, (-0.35, 10.0, 3.15), (0.35, 10.6, 3.85), Light);
    };
    l.places[0].mood = Mood::Dawn;
    hall(&mut l, 0);
    let east = l.space(neg(V4::X), Mood::Dusk);
    hall(&mut l, east);
    let roof = l.space(neg(V4::Y), Mood::Night);
    hall(&mut l, roof);
    // From the floor through the east wall, onto the east wall.
    let a = l.gate(0, at(7.0, 0.0, 0.0), neg(V4::X), 1.6, 2.6, 0, false);
    let b = l.gate_in(east, at(7.0 - 1.3, 0.0, 0.0), neg(V4::X), V4::Y, 1.6, 2.6, 0, false);
    l.link(a, b);
    // From the wall through the ceiling, onto the ceiling.
    let c = l.gate_in(east, at(7.0 - 1.3, 14.0, 0.0), neg(V4::X), neg(V4::Y), 1.6, 2.6, 2, false);
    let d = l.gate_in(roof, at(7.0, 14.0 - 1.3, 0.0), neg(V4::Y), neg(V4::X), 1.6, 2.6, 2, false);
    l.link(c, d);
    l.start.pos = at(-3.0, 0.0, 3.0);
    l.start.yaw = 0.9;
    l.goal = Goal { space: roof, pos: at(0.0, 13.1, -3.6), reach: 0.9, logic: Logic::ALWAYS };
    l.note(0, at(-3.0, 0.0, 3.0), 3.0, "抬头。出口在天花板上。");
    l.note(east, at(7.0, 5.0, 0.0), 4.0, "同一座大殿，换了一种「下」。");
    l
}
fn walls_bot(b: &mut Bot) -> Try {
    b.enter(0)?;
    b.wait(60);
    if (b.me().up() + V4::X).len() > 1e-6 { return Err(format!("does not stand on the wall: {:?}", b.me().up())) }
    b.enter(2)?;
    b.wait(60);
    if (b.me().up() + V4::Y).len() > 1e-6 { return Err("does not stand on the ceiling".into()) }
    b.finish()
}

// 6 ------------------------------------------------------------------------------------------------

fn fourth() -> Level {
    let mut l = Level::new("第四个方向");
    l.intro = "这堵墙在你的世界里没有缺口。\n那就从你的世界之外绕过去。".into();
    l.four = true;
    l.powers |= power::TURN;
    let w = 7.0;
    l.block4(0, v4(-6.0, -1.0, -11.0, -w), v4(6.0, 0.0, 6.0, w), Ivory);
    // Two walls. The first stops at w = 2, the second begins at w = −2.
    l.block4(0, v4(-6.0, 0.0, -1.4, -w), v4(6.0, 3.4, -1.0, 2.0), Ink);
    l.block4(0, v4(-6.0, 0.0, -6.4, -2.0), v4(6.0, 3.4, -6.0, w), Ink);
    l.block4(0, v4(-6.0, 3.4, -1.5, -w), v4(6.0, 3.6, -0.9, 2.0), Brass);
    l.block4(0, v4(-6.0, 3.4, -6.5, -2.0), v4(6.0, 3.6, -5.9, w), Brass);
    // Lamps that mark where the walls end.
    for x in [-3.0, 3.0] {
        l.block4(0, v4(x - 0.12, 0.0, -1.32, 2.2), v4(x + 0.12, 2.0, -1.08, 2.5), Light);
        l.block4(0, v4(x - 0.12, 0.0, -6.32, -2.5), v4(x + 0.12, 2.0, -6.08, -2.2), Light);
    }
    for x in [-5.6, 5.6] { for z in [-10.4, 5.4] { for k in [-6.4, 0.0, 6.4] { l.block4(0, v4(x - 0.3, 0.0, z - 0.3, k - 0.3), v4(x + 0.3, 4.4, z + 0.3, k + 0.3), Ivory); } } }
    // A handrail around the whole four-dimensional floor.
    for (lo, hi) in [(v4(-6.0, 0.0, 5.8, -w), v4(6.0, 0.9, 6.0, w)), (v4(-6.0, 0.0, -11.0, -w), v4(6.0, 0.9, -10.8, w)), (v4(-6.0, 0.0, -11.0, -w), v4(-5.8, 0.9, 6.0, w)), (v4(5.8, 0.0, -11.0, -w), v4(6.0, 0.9, 6.0, w)), (v4(-6.0, 0.0, -11.0, w - 0.2), v4(6.0, 0.9, 6.0, w)), (v4(-6.0, 0.0, -11.0, -w), v4(6.0, 0.9, 6.0, 0.2 - w))] { l.block4(0, lo, hi, Ivory); }
    l.start.pos = at(0.0, 0.0, 3.5);
    l.goal.pos = at(0.0, 0.9, -8.6);
    l.note(0, at(0.0, 0.0, 2.0), 3.5, "转动第四维之环。你看见的世界，只是更大世界的一片切面。");
    l
}
fn fourth_bot(b: &mut Bot) -> Try {
    b.wait(5);
    b.turn(V4::X)?;
    b.walk4(0.0, 3.0, 4.0)?;
    b.walk4(0.0, -3.7, 4.0)?;
    b.walk4(0.0, -3.7, -4.0)?;
    b.walk4(0.0, -8.6, -4.0)?;
    b.walk4(0.0, -8.6, 0.0)?;
    b.turn(V4::W)?;
    b.finish()
}

// 7 ------------------------------------------------------------------------------------------------

fn key() -> Level {
    let mut l = Level::new("太长的钥匙");
    l.intro = "它比门更宽。\n把它转进你看不见的方向，它就不再宽了。".into();
    l.four = true;
    l.places[0].mood = Mood::Dusk;
    l.powers |= power::TURN;
    let w = 5.0;
    l.block4(0, v4(-6.0, -1.0, -10.0, -w), v4(6.0, 0.0, 6.0, w), Ivory);
    l.block4(0, v4(-6.0, 0.0, 5.6, -w), v4(6.0, 5.0, 6.0, w), Ivory);
    for x in [-6.0, 5.6] { l.block4(0, v4(x, 0.0, -10.0, -w), v4(x + 0.4, 5.0, 5.6, w), Ivory); }
    for k in [-w, w - 0.3] { l.block4(0, v4(-6.0, 0.0, -10.0, k), v4(6.0, 5.0, 6.0, k + 0.3), Ivory); }
    // The doorway is narrower than the key is long.
    l.block4(0, v4(-5.6, 0.0, -2.2, -w), v4(-0.65, 5.0, -1.4, w), Ink);
    l.block4(0, v4(0.65, 0.0, -2.2, -w), v4(5.6, 5.0, -1.4, w), Ink);
    l.block4(0, v4(-0.65, 2.5, -2.2, -w), v4(0.65, 5.0, -1.4, w), Ink);
    // Two plates that only one long thing can reach at once.
    for (i, x) in [-1.25, 1.25].into_iter().enumerate() { let p = l.plate(0, at(x, 0.0, -5.0), 0.4, i as u8); p.things = true; p.half.w = 0.5; }
    l.block4(0, v4(-5.6, 0.0, -8.0, -w), v4(5.6, 5.0, -7.6, w), Ivory);
    let b = l.blocks.len() - 1;
    l.blocks.remove(b);
    l.wall_with_door(0, (-5.6, 5.6), (-8.0, -7.6), (0.0, 5.0), (-1.0, 1.0), 2.6, Ivory);
    l.door(0, (-1.0, 0.0, -7.9), (1.0, 2.6, -7.7), V4::X * 2.1, Logic::all(3)).keep = true;
    l.thing(0, at(-2.0, 0.2, 2.0), v4(1.55, 0.2, 0.2, 0.2), Form::Cube, 55.0, 6);
    l.start.pos = at(1.5, 0.0, 4.4);
    l.goal.pos = at(0.0, 0.9, -9.1);
    l.note(0, at(-2.0, 0.0, 2.0), 2.6, "拿着它，再转动切面。你手里的东西会跟着你一起转。");
    l.note(0, at(0.0, 0.0, -5.0), 2.5, "两块地面，隔得比一个方块远。");
    l
}
fn key_bot(b: &mut Bot) -> Try {
    // Take it by the middle, so that it lies across the view.
    b.walk4(-2.0, 3.8, 0.0)?;
    b.face(at(-2.0, 0.2, 2.0));
    b.tap(at(-2.0, 0.2, 2.0))?;
    if b.me().held.is_none() { return Err("could not take the key".into()) }
    b.wait(20);
    // Turn its length out of the world, put it down, and pick up what is left to be seen.
    let flip = |b: &mut Bot| -> Try { b.turn(V4::X)?; b.act(Act::Drop); b.wait(60); b.turn(V4::W) };
    flip(b)?;
    let r = b.s.now().bodies[0].rot.mat().c[0];
    if r.w.abs() < 0.9 { return Err(format!("the key still lies in sight: {r:?}")) }
    b.take(0)?;
    b.walk4(0.0, 0.8, 0.0)?;
    b.walk4(0.0, -2.9, 0.0)?;
    // The same turn once more brings its length back, across both plates.
    b.face(at(0.0, 1.0, -9.0));
    flip(b)?;
    if b.s.now().sheets[0].signals & 3 != 3 { return Err(format!("the key lies at {:?} along {:?}", b.s.now().bodies[0].pos, b.s.now().bodies[0].rot.mat().c[0])) }
    b.walk4(3.4, -3.4, 0.0)?;
    b.walk4(3.4, -6.6, 0.0)?;
    b.walk4(0.0, -6.8, 0.0)?;
    b.finish()
}

// 8 ------------------------------------------------------------------------------------------------

fn echo() -> Level {
    let mut l = Level::new("回声");
    l.intro = "一扇门需要三个人。\n你只有你自己——和你做过的事。".into();
    l.places[0].mood = Mood::Mist;
    l.powers |= power::REWIND;
    l.lives = 4;
    l.block(0, (-8.0, -1.0, -12.0), (8.0, 0.0, 6.0), Ivory);
    l.block(0, (-8.4, 0.0, -12.4), (-8.0, 5.0, 6.4), Ivory);
    l.block(0, (8.0, 0.0, -12.4), (8.4, 5.0, 6.4), Ivory);
    l.block(0, (-8.0, 0.0, 6.0), (8.0, 5.0, 6.4), Ivory);
    l.block(0, (-8.0, 0.0, -12.4), (8.0, 5.0, -12.0), Ivory);
    l.wall_with_door(0, (-8.0, 8.0), (-6.8, -6.0), (0.0, 5.0), (-1.3, 1.3), 3.2, Ivory);
    l.door(0, (-1.3, 0.0, -6.55), (1.3, 3.2, -6.25), V4::Y * 3.15, Logic::all(3));
    for (s, k) in [(-1.0, 0), (1.0, 1)] {
        l.block(0, (s * 5.0 - 1.5, 0.0, -1.5), (s * 5.0 + 1.5, 0.35, 1.5), Ink);
        l.block(0, (s * 5.0 - s * 1.75 - 0.25, 0.0, -0.8), (s * 5.0 - s * 1.75 + 0.25, 0.18, 0.8), Ivory);
        l.plate(0, at(s * 5.2, 0.35, 0.0), 0.8, k);
        l.columns(0, s * 7.2, -4.5, 4.5, 3, 0.0, 4.4, 0.32);
    }
    l.start.pos = at(0.0, 0.0, 4.0);
    l.goal.pos = at(0.0, 0.9, -9.6);
    l.note(0, at(-5.0, 0.35, 0.0), 2.0, "站一会儿。然后按住沙漏，回到过去。");
    l.note(0, at(0.0, 0.0, 3.0), 2.5, "你留下的动作会再发生一次，由你的回声完成。");
    l
}
fn echo_bot(b: &mut Bot) -> Try {
    let t0 = b.s.tl.tick;
    b.walk(-5.2, 0.0)?;
    b.wait(900);
    let n = b.s.tl.tick - t0;
    b.back(n, false)?;
    b.walk(0.0, 2.0)?;
    b.walk(5.2, 0.0)?;
    b.wait(700);
    let n = b.s.tl.tick - t0 - 2;
    b.back(n, false)?;
    b.walk(0.0, 0.0)?;
    b.walk(0.0, -5.0)?;
    b.until("the door", |c| c.sheets[0].doors[0] >= 1.0)?;
    b.finish()
}

// 9 ------------------------------------------------------------------------------------------------

fn loan() -> Level {
    let mut l = Level::new("因果借贷");
    l.intro = "只有一只方块，却要压住两处。\n向未来借一只。记得还。".into();
    l.places[0].mood = Mood::Ember;
    l.powers |= power::REWIND | power::CARRY;
    l.lives = 2;
    l.room(0, (-7.0, 0.0, -7.0), (7.0, 6.0, 6.0), Ink, Ivory, false);
    l.block(0, (-7.0, 0.0, -13.0), (7.0, 0.0001, -7.6), Ink);
    l.blocks.pop();
    // Open the north wall for the door.
    let north = l.blocks.iter().position(|b| (b.center.z + 7.3).abs() < 0.01 && b.half.z < 0.4).unwrap();
    l.blocks.remove(north);
    l.wall_with_door(0, (-7.0, 7.0), (-7.6, -7.0), (0.0, 6.0), (-1.2, 1.2), 3.0, Ivory);
    l.block(0, (-3.0, -0.6, -13.0), (3.0, 0.0, -7.0), Ink);
    l.door(0, (-1.2, 0.0, -7.45), (1.2, 3.0, -7.15), V4::X * 2.45, Logic::all(3)).keep = true;
    for (x, k) in [(-3.8, 0), (3.8, 1)] {
        l.block(0, (x - 1.2, 0.0, -4.4), (x + 1.2, 0.25, -2.0), Ivory);
        l.plate(0, at(x, 0.25, -3.2), 0.6, k).things = true;
        l.block(0, (x - 0.2, 0.0, -6.9), (x + 0.2, 4.6, -6.5), Brass);
    }
    l.block(0, (-0.9, 0.0, 1.1), (0.9, 0.4, 2.9), Ivory);
    l.cube(0, at(0.0, 0.75, 2.0), 0.32, 0);
    l.start.pos = at(0.0, 0.0, 4.6);
    l.goal.pos = at(0.0, 0.9, -11.0);
    l.note(0, at(0.0, 0.4, 2.0), 2.2, "手里拿着东西回到过去，它会跟你一起回去。");
    l.note(0, at(3.8, 0.2, -3.2), 2.2, "若过去的你没有带走它，借来的那只就从未存在。");
    l
}
fn loan_bot(b: &mut Bot) -> Try {
    b.walk(1.8, 3.6)?;
    b.take(0)?;
    b.put(at(3.8, 0.25, -3.2))?;
    if b.s.now().sheets[0].signals & 2 == 0 { return Err("the first plate feels nothing".into()) }
    b.wait(700);
    b.take(0)?;
    b.wait(10);
    let n = b.s.tl.tick - 2;
    b.back(n, false)?;
    if b.s.now().bodies.len() != 2 { return Err("nothing came along".into()) }
    b.walk(-2.0, 2.6)?;
    b.put(at(-3.8, 0.25, -3.2))?;
    b.until("the door", |c| c.sheets[0].doors[0] >= 1.0)?;
    b.walk(0.0, -5.6)?;
    b.finish()
}

// 10 -----------------------------------------------------------------------------------------------

fn lines() -> Level {
    let mut l = Level::new("平行线");
    l.intro = "拉下它，一扇门打开，另一扇永远关上。\n两个选择都要。".into();
    l.powers |= power::REWIND | power::FORK;
    l.lives = 4;
    l.places[0].mood = Mood::Dawn;
    l.block(0, (-9.0, -1.0, -9.0), (9.0, 0.0, 7.0), Ivory);
    for (x0, x1, z0, z1) in [(-9.4, 9.4, 7.0, 7.4), (-9.4, -9.0, -9.0, 7.0), (9.0, 9.4, -9.0, 7.0)] { l.block(0, (x0, 0.0, z0), (x1, 5.0, z1), Ivory); }
    // West: a cell with a cube, opened by the lever. East: a cell with a plate, closed by it.
    for s in [-1.0, 1.0] {
        let x = |a: f64, b: f64| if s < 0.0 { (-b, -a) } else { (a, b) };
        let (x0, x1) = x(4.6, 9.0);
        l.block(0, (x0, 0.0, 2.6), (x1, 3.6, 3.0), Ink);
        l.block(0, (x0, 0.0, -3.0), (x1, 3.6, -2.6), Ink);
        let (a, b) = x(4.2, 4.6);
        l.block(0, (a, 0.0, 1.0), (b, 3.6, 3.0), Ink);
        l.block(0, (a, 0.0, -3.0), (b, 3.6, -1.0), Ink);
        l.block(0, (a, 2.8, -1.0), (b, 3.6, 1.0), Ink);
        let (a, b) = x(4.3, 4.5);
        l.door(0, (a, 0.0, -1.0), (b, 2.8, 1.0), V4::Z * 1.95, if s < 0.0 { Logic::all(1) } else { Logic::none(1) });
        let (a, b) = x(4.2, 9.0);
        l.block(0, (a, 3.6, -3.0), (b, 3.9, 3.0), Ivory);
    }
    l.cube(0, at(-6.8, 0.35, 0.0), 0.35, 0);
    l.plate(0, at(6.8, 0.0, 0.0), 0.7, 1).things = true;
    l.levers.push(Lever { space: 0, center: at(0.0, 0.45, 3.4), half: v4(0.28, 0.45, 0.28, FAR), signal: 0, once: true, lock: None });
    let (a, _) = l.rift(0, at(0.0, 0.0, -1.5), V4::Z, 1.6, 2.6, 4);
    l.frame(a);
    l.wall_with_door(0, (-9.0, 9.0), (-9.4, -9.0), (0.0, 5.0), (-1.2, 1.2), 3.0, Ivory);
    l.door(0, (-1.2, 0.0, -9.3), (1.2, 3.0, -9.1), V4::X * 2.45, Logic::all(2));
    l.block(0, (-3.0, -1.0, -14.0), (3.0, 0.0, -9.0), Ivory);
    l.start.pos = at(1.6, 0.0, 5.6);
    l.goal.pos = at(0.0, 0.9, -12.0);
    l.note(0, at(0.0, 0.9, 3.4), 2.0, "它只能拉一次。");
    l.note(0, at(0.0, 0.0, -1.5), 2.4, "一副空门框。当世界有了两条时间线，它会通向另一条。");
    l
}
fn lines_bot(b: &mut Bot) -> Try {
    b.walk(0.0, 5.0)?;
    let t = b.s.tl.tick;
    b.tap(at(0.0, 0.8, 3.4))?;
    if b.s.now().sheets[0].signals & 1 == 0 { return Err("the lever did not move".into()) }
    b.wait(120);
    let n = b.s.tl.tick - t + 2;
    b.back(n, true)?;
    if b.s.now().sheets.len() != 2 { return Err("no second timeline".into()) }
    b.walk(1.8, 3.0)?;
    b.walk(0.0, 0.6)?;
    b.enter(0)?;
    if b.me().space != 1 { return Err("the frame leads nowhere".into()) }
    b.walk(-2.6, -2.6)?;
    b.walk(-3.0, 0.0)?;
    b.walk(-5.2, 0.0)?;
    let id = b.s.now().bodies.iter().find(|x| x.space == 1).ok_or("no cube here")?.id;
    b.take(id)?;
    b.walk(-3.0, 0.0)?;
    b.walk(-2.6, -3.4)?;
    b.walk(0.0, -3.4)?;
    let g = b.s.now().level.portals.len() as u16;
    b.enter(g + 1)?;
    if b.me().space != 0 { return Err("did not come back".into()) }
    b.walk(2.8, 0.8)?;
    b.walk(3.2, 0.0)?;
    b.walk(4.9, 0.0)?;
    b.put(at(6.8, 0.0, 0.0))?;
    b.until("the last door", |c| c.sheets[0].doors[2] >= 1.0)?;
    b.walk(3.2, 0.0)?;
    b.walk(3.0, -6.0)?;
    b.walk(0.0, -7.6)?;
    b.finish()
}

// 11 -----------------------------------------------------------------------------------------------

fn size() -> Level {
    let mut l = Level::new("大与小");
    l.intro = "从大门进去的，从小门出来。\n反过来呢？".into();
    l.room(0, (-8.0, 0.0, -9.0), (8.0, 8.0, 8.0), Ivory, Ivory, false);
    // Behind a hole for mice lies the way out.
    let north = l.blocks.iter().position(|b| (b.center.z + 9.3).abs() < 0.01 && b.half.z < 0.4).unwrap();
    l.blocks.remove(north);
    l.wall_with_door(0, (-8.0, 8.0), (-9.6, -9.0), (0.0, 8.0), (3.0, 5.4), 3.2, Ivory);
    l.block(0, (2.0, -0.6, -15.0), (6.4, 0.0, -9.0), Ivory);
    l.door(0, (3.0, 0.0, -9.4), (5.4, 3.2, -9.2), V4::X * -2.45, Logic::all(1));
    // Great door in the west, small door in the east: three to one.
    l.block(0, (-8.0, 0.0, -4.2), (-6.4, 5.6, 1.0), Ink);
    l.block(0, (-8.0, 5.6, -4.4), (-6.2, 6.0, 1.2), Brass);
    let big = l.gate(0, at(-6.38, 0.0, -1.6), V4::X, 3.3, 4.2, 0, false);
    l.block(0, (5.4, 0.0, 2.2), (8.0, 2.0, 5.0), Ink);
    l.block(0, (5.2, 2.0, 2.0), (8.0, 2.2, 5.2), Brass);
    let small = l.gate(0, at(5.38, 0.0, 3.6), neg(V4::X), 1.1, 1.4, 0, false);
    l.link(big, small);
    let p = l.plate(0, at(-3.4, 0.0, -1.6), 2.0, 0);
    p.needs = 900.0;
    l.cube(0, at(0.0, 0.32, 4.0), 0.32, 0);
    l.start.pos = at(1.5, 0.0, 6.6);
    l.goal.pos = at(4.2, 0.9, -12.6);
    l.note(0, at(-3.4, 0.0, -1.6), 2.6, "它要九百公斤。你有七十。");
    l.note(0, at(5.4, 0.0, 3.6), 2.4, "放进小门的，会从大门出来。");
    l
}
fn size_bot(b: &mut Bot) -> Try {
    // Through the great door one becomes small, and back again.
    b.enter(0)?;
    if (b.me().size - 1.0 / 3.0).abs() > 1e-9 { return Err(format!("size {}", b.me().size)) }
    b.enter(1)?;
    if (b.me().size - 1.0).abs() > 1e-9 { return Err("did not grow back".into()) }
    b.walk(-1.0, 3.0)?;
    b.take(0)?;
    b.walk(2.6, 3.6)?;
    let g = b.s.now().ar.net.gates[1].pos;
    b.face(g + at(0.0, -0.15, 0.0));
    for _ in 0..240 {
        if b.s.now().bodies[0].mass > 900.0 { break }
        b.go(Input { walk: [0, 60], ..Input::default() });
    }
    for _ in 0..30 { b.go(Input { walk: [0, 40], ..Input::default() }) }
    b.act(Act::Drop);
    b.wait(120);
    if b.s.now().sheets[0].signals & 1 == 0 { return Err(format!("the plate feels too little: {:?} {}", b.s.now().bodies[0].pos, b.s.now().bodies[0].mass)) }
    b.walk(3.6, 0.0)?;
    b.walk(4.2, -7.0)?;
    b.finish()
}

// 12 -----------------------------------------------------------------------------------------------

fn light() -> Level {
    let mut l = Level::new("慢光");
    l.intro = "这里的光每秒只走九步。\n两束光必须同时到达。".into();
    l.places[0].mood = Mood::Night;
    l.powers |= power::FOLD;
    l.laws.light = 9.0;
    l.room(0, (-9.0, 0.0, -10.0), (9.0, 7.0, 9.0), Ink, Ivory, false);
    let north = l.blocks.iter().position(|b| (b.center.z + 10.3).abs() < 0.01 && b.half.z < 0.4).unwrap();
    l.blocks.remove(north);
    l.wall_with_door(0, (-9.0, 9.0), (-10.6, -10.0), (0.0, 7.0), (-1.2, 1.2), 3.0, Ivory);
    l.block(0, (-3.0, -0.6, -16.0), (3.0, 0.0, -10.0), Ink);
    // Both lamps flash together. One beam crosses the hall lengthwise and back through a fixed pair.
    l.pulses.push(Pulse { signal: 8, every: 4.0, on: 0.35, shift: 0.0 });
    let flash = Logic::all(1 << 8);
    l.lasers.push(Laser { space: 0, pos: at(-7.6, 1.5, 8.6), dir: neg(V4::Z), logic: flash });
    l.sensors.push(Sensor { space: 0, center: at(-7.6, 1.5, -9.8), half: v4(0.28, 0.28, 0.2, FAR), signal: 0 });
    // The other runs into a wall with a seam in it.
    l.lasers.push(Laser { space: 0, pos: at(7.6, 1.5, 8.6), dir: neg(V4::Z), logic: flash });
    l.block(0, (6.2, 0.0, 3.2), (9.0, 4.0, 4.2), Ivory);
    let a = l.gate(0, at(7.6, 0.0, 4.24), V4::Z, 1.6, 2.6, 5, true);
    // Two ways on: a short one and a long one. Both end on the same eye.
    l.block(0, (6.2, 0.0, -5.6), (9.0, 4.0, -4.6), Ivory);
    let b = l.gate(0, at(7.6, 0.0, -5.62), neg(V4::Z), 1.6, 2.6, 5, true);
    l.block(0, (2.0, 0.0, 7.0), (5.0, 4.0, 8.0), Ivory);
    let c = l.gate(0, at(3.4, 0.0, 6.98), neg(V4::Z), 1.6, 2.6, 5, true);
    let _ = (a, b, c);
    l.sensors.push(Sensor { space: 0, center: at(7.6, 1.5, -9.8), half: v4(0.28, 0.28, 0.2, FAR), signal: 1 });
    l.sensors.push(Sensor { space: 0, center: at(3.4, 1.5, -7.0), half: v4(0.28, 0.28, 0.2, FAR), signal: 1 });
    l.block(0, (2.9, 0.0, -7.4), (3.9, 2.2, -7.2), Brass);
    l.door(0, (-1.2, 0.0, -10.45), (1.2, 3.0, -10.15), V4::Y * 2.95, Logic::all(3)).keep = true;
    l.start.pos = at(0.0, 0.0, 6.0);
    l.goal.pos = at(0.0, 0.9, -13.6);
    l.note(0, at(0.0, 0.0, 4.0), 4.0, "看，光在走。两束同时出发，要同时抵达。");
    l.note(0, at(6.0, 0.0, 5.5), 3.0, "路越长，光到得越晚。把它缝到合适的长度。");
    l
}
fn light_bot(b: &mut Bot) -> Try {
    b.wait(10);
    let g = |b: &Bot, i: usize| b.s.now().ar.net.gates[i].pos;
    // The short way arrives too early.
    b.walk(5.0, 0.0)?;
    b.walk(3.4, -1.0)?;
    let c = g(b, 2);
    b.tap(c)?;
    b.walk(4.6, 5.4)?;
    b.walk(7.2, 6.0)?;
    let a = g(b, 0);
    b.tap(a + at(0.3, 0.0, 0.0))?;
    if b.s.now().sheets[0].links[0] != Some(2) { return Err(format!("not sewn: {:?}", b.s.now().sheets[0].links)) }
    b.walk(5.4, 6.6)?;
    b.walk(0.0, 0.0)?;
    b.walk(0.0, -8.0)?;
    b.until("both lights", |c| c.sheets[0].doors[0] >= 1.0)?;
    b.finish()
}

// 13 -----------------------------------------------------------------------------------------------

fn tilt() -> Level {
    let mut l = Level::new("倾斜");
    l.intro = "你站得很稳。\n倾斜的是世界。".into();
    l.places[0].mood = Mood::Deep;
    l.powers |= power::TILT;
    l.laws.grip = 1.0;
    l.block(0, (-6.0, -1.0, -10.0), (6.0, 0.0, 6.0), Ivory);
    for (x0, x1, z0, z1) in [(-6.0, 6.0, 6.0, 6.4), (-6.4, -6.0, -10.0, 6.4), (6.0, 6.4, -10.0, 6.4)] { l.block(0, (x0, -2.4, z0), (x1, 5.0, z1), Ivory); }
    // A sunken tray one looks into.
    let i = 0;
    l.blocks.remove(i);
    l.block(0, (-6.0, -1.0, 1.6), (6.0, 0.0, 6.0), Ivory);
    l.block(0, (-6.0, -2.4, -6.0), (6.0, -1.4, 1.6), Ink);
    l.block(0, (-6.0, -1.0, -10.0), (6.0, 0.0, -6.0), Ivory);
    l.block(0, (-6.0, -2.4, 1.5), (6.0, -1.0, 1.7), Ivory);
    for (x, z0, z1) in [(-3.0, -6.0, -1.0), (0.0, -3.4, 1.6), (3.0, -6.0, -1.0)] { l.block(0, (x - 0.12, -1.4, z0), (x + 0.12, -0.75, z1), Brass); }
    // A bridge along the side, shut by a door.
    l.block(0, (4.6, -1.0, -6.0), (6.0, 0.0, 1.6), Ivory);
    l.block(0, (4.5, 0.0, -6.0), (4.6, 0.9, 1.6), Brass);
    l.block(0, (4.5, 0.0, 1.4), (4.7, 4.0, 1.8), Ivory);
    l.block(0, (4.5, 3.0, 1.4), (6.0, 4.0, 1.8), Ivory);
    l.door(0, (4.7, 0.0, 1.5), (6.0, 3.0, 1.7), V4::Y * 2.9, Logic::all(1)).keep = true;
    l.block(0, (-6.4, 0.0, -10.4), (6.4, 5.0, -10.0), Ivory);
    l.things.push(Thing { space: 0, pos: at(-4.6, -0.9, -5.0), half: V4::splat(0.42), rot: None, form: Form::Ball, mass: 60.0, hue: 1, friction: 0.5, bounce: 0.2, carry: false });
    let p = l.plate(0, at(3.8, -1.4, -5.2), 0.75, 0);
    p.needs = 30.0;
    l.start.pos = at(0.0, 0.0, 3.6);
    l.goal.pos = at(0.0, 0.9, -8.0);
    l.note(0, at(0.0, 0.0, 3.6), 5.0, "倾斜手机，或拖动罗盘。让球滚到亮处。");
    l
}
fn lean(b: &mut Bot, x: i8, y: i8, ticks: u32) { for _ in 0..ticks { b.go(Input { tilt: [x, y], ..Input::default() }) } }
fn tilt_bot(b: &mut Bot) -> Try {
    // The ball weaves around three walls, exactly as the hand leans.
    for (x, y, n) in [(-20, -50, 170), (50, -30, 130), (20, 50, 170), (50, 30, 130), (10, -50, 170), (50, -20, 130), (30, 50, 220)] {
        lean(b, x, y, n);
        if b.s.now().sheets[0].signals & 1 == 1 { break }
    }
    if b.s.now().sheets[0].doors[0] == 0.0 { return Err(format!("the ball lies at {:?}", b.s.now().bodies[0].pos)) }
    b.wait(120);
    b.walk(5.3, 3.0)?;
    b.walk(5.3, -7.4)?;
    b.finish()
}

// 14 -----------------------------------------------------------------------------------------------

fn law_level() -> Level {
    let mut l = Level::new("立法");
    l.intro = "墙很高，门锁着。\n但定律握在你手里。".into();
    l.places[0].mood = Mood::Dusk;
    l.powers |= power::LAWS;
    l.room(0, (-6.0, 0.0, -16.0), (6.0, 7.4, 6.0), Ivory, Ivory, true);
    // Walls that stop short of the ceiling, and one that hangs from it.
    l.block(0, (-6.0, 0.0, -1.4), (6.0, 4.9, -0.8), Ink);
    l.block(0, (-6.0, 4.9, -1.5), (6.0, 5.1, -0.7), Brass);
    l.block(0, (-6.0, 2.6, -8.4), (6.0, 7.4, -7.8), Ink);
    l.block(0, (-6.0, 2.4, -8.5), (6.0, 2.6, -7.7), Brass);
    for x in [-5.6, 5.6] { for z in [-14.0, -4.6, 3.0] { l.block(0, (x - 0.4, 0.0, z - 0.4), (x + 0.4, 7.4, z + 0.4), Ivory); } }
    l.block(0, (-0.5, 7.2, 2.0), (0.5, 7.4, 3.0), Light);
    l.block(0, (-0.5, 7.2, -5.0), (0.5, 7.4, -4.0), Light);
    l.block(0, (-0.5, 0.0, -12.0), (0.5, 0.1, -11.0), Light);
    l.start.pos = at(0.0, 0.0, 4.4);
    l.goal.pos = at(0.0, 0.9, -14.0);
    l.note(0, at(0.0, 0.0, 4.0), 3.0, "打开律仪，把引力写成负数。");
    l.note(0, at(0.0, 7.0, 0.0), 4.0, "天花板也是一块地。");
    l
}
fn law_bot(b: &mut Bot) -> Try {
    b.wait(10);
    let set = |b: &mut Bot, v: f64| { b.go(Input { cmds: vec![Cmd::Law(0, v)], ..Input::default() }); b.wait(150) };
    set(b, -1.0);
    if b.me().up().y > -0.99 || !b.me().ground { return Err("did not fall upwards".into()) }
    b.walk(0.0, -4.0)?;
    set(b, 1.0);
    b.walk(0.0, -11.0)?;
    b.finish()
}

// 15 -----------------------------------------------------------------------------------------------

/// A room that contains itself, eight times smaller, on the floor beside you.
fn palm() -> Level {
    let mut l = Level::new("掌中");
    l.powers |= power::REWIND;
    l.intro = "地上有一间屋子的模型。\n低头看看，屋子里是谁。".into();
    l.places[0].mood = Mood::Dawn;
    let (h, k) = (9.6, 8.0);
    // Everything near the fixed point F is seen again near F, shrunk by k.
    let f = at(4.2, 0.0, -1.5);
    let mut shell = |s: f64, o: V4, thick: f64| {
        let q = |x: f64, y: f64, z: f64| { let p = o + (at(x, y, z) - o) * s; (p.x, p.y, p.z) };
        let t = thick;
        for (a, b, m) in [
            ((-7.0 - t, 0.0, -7.0 - t), (-7.0, h, 7.0 + t), Ivory), ((7.0, 0.0, -7.0 - t), (7.0 + t, h, 7.0 + t), Ivory),
            ((-7.0, 0.0, -7.0 - t), (7.0, h, -7.0), Ivory), ((-7.0, 0.0, 7.0), (7.0, h, 7.0 + t), Ivory),
            ((-7.0 - t, h, -7.0 - t), (-3.5, h + t, 7.0 + t), Ivory), ((3.5, h, -7.0 - t), (7.0 + t, h + t, 7.0 + t), Ivory),
            ((-3.5, h, -7.0 - t), (3.5, h + t, -3.5), Ivory), ((-3.5, h, 3.5), (3.5, h + t, 7.0 + t), Ivory),
        ] { l.block(0, q(a.0, a.1, a.2), q(b.0, b.1, b.2), m); }
    };
    shell(1.0, f, 0.8);
    let _ = &mut shell;
    l.block(0, (-7.0, -1.0, -7.0), (7.0, 0.0, 7.0), Ivory);
    // The model is solid outside; its inside is this very room, seen through its open roof.
    let m = |x: f64, z: f64| (f.x + (x - f.x) / k, f.z + (z - f.z) / k);
    let ((x0, z0), (x1, z1)) = (m(-7.8, -7.8), m(7.8, 7.8));
    l.block(0, (x0, 0.0, z0), (x1, h / k, z1), Ivory);
    l.block(0, (x0 - 0.05, 0.0, z0 - 0.05), (x1 + 0.05, 0.08, z1 + 0.05), Brass);
    let (cx, cz) = m(0.0, 0.0);
    let roof = l.gate_in(0, at(0.0, h, 0.0), V4::Z, neg(V4::Y), 7.0, 7.0, 0, false);
    let model = l.gate_in(0, at(cx, h / k, cz), neg(V4::Z), V4::Y, 7.0 / k, 7.0 / k, 0, false);
    l.link(roof, model);
    for x in [-6.4, 6.4] { l.columns(0, x, -5.6, 5.6, 3, 0.0, h, 0.4); }
    let p = l.plate(0, at(-0.4, 0.0, 0.0), 2.4, 0);
    p.needs = 5000.0;
    l.block(0, (-3.1, 0.0, -2.7), (2.3, 0.015, 2.7), Ink);
    l.cube(0, at(-3.6, 0.21, 3.2), 0.2, 0);
    l.things.last_mut().unwrap().mass = 24.0;
    // The way out is under the north wall.
    let north = l.blocks.iter().position(|b| (b.center.z + 7.4).abs() < 0.01 && b.half.x > 6.9 && b.center.y < h).unwrap();
    l.blocks.remove(north);
    l.wall_with_door(0, (-7.0, 7.0), (-7.8, -7.0), (0.0, h), (-5.0, -2.8), 2.9, Ivory);
    l.door(0, (-5.0, 0.0, -7.6), (-2.8, 2.9, -7.3), V4::X * 2.3, Logic::all(1)).keep = true;
    l.block(0, (-6.4, -1.0, -13.0), (-1.4, 0.0, -7.0), Ivory);
    l.start.pos = at(0.0, 0.0, 5.0);
    l.goal.pos = at(-3.9, 0.9, -10.6);
    l.note(0, at(cx, 0.0, cz), 2.4, "往里面看。再抬头看。");
    l.note(0, at(0.0, 0.0, 0.0), 2.2, "五千公斤。屋里没有这样重的东西——还没有。");
    l
}
fn palm_bot(b: &mut Bot) -> Try {
    b.walk(-3.0, 4.6)?;
    b.take(0)?;
    let m = b.s.now().ar.net.gates[1].pos;
    b.walk(1.0, 3.0)?;
    b.walk(m.x, m.z + 1.75)?;
    // Hold it over the open roof, then let go.
    b.face(m + at(0.0, 0.42, 0.0));
    for _ in 0..200 {
        let c = b.s.now().bodies[0].pos;
        if (c.x - m.x).abs() < 0.06 && (c.z - m.z).abs() < 0.09 { break }
        let dz = c.z - m.z;
        b.go(Input { walk: [((m.x - c.x) * 60.0) as i8, (dz * 70.0).clamp(-40.0, 40.0) as i8], ..Input::default() });
    }
    b.wait(40);
    b.act(Act::Drop);
    b.walk(4.6, 5.6)?;
    b.wait(240);
    let c = &b.s.now().bodies[0];
    if c.mass < 5000.0 { return Err(format!("the cube is still small, at {:?}", c.pos)) }
    if b.s.now().sheets[0].signals & 1 == 0 { return Err(format!("the plate does not feel the giant at {:?}", c.pos)) }
    b.walk(-5.0, 5.0)?;
    b.walk(-5.0, -5.4)?;
    b.walk(-3.9, -6.2)?;
    b.finish()
}

// 16 -----------------------------------------------------------------------------------------------

/// Everything at once: a seam, an echo, a turn in four dimensions, and a change of size.
fn one() -> Level {
    let mut l = Level::new("归一");
    l.intro = "空间、时间、尺度、维度。\n它们从来是同一件事。".into();
    l.four = true;
    l.places[0].mood = Mood::Void;
    l.powers |= power::TURN | power::FOLD | power::REWIND;
    l.lives = 3;
    let w = 6.0;
    // An island in four dimensions, split by a wall with one end.
    l.block4(0, v4(-6.0, -0.8, -5.0, -w), v4(6.0, 0.0, 6.0, w), Ivory);
    l.block4(0, v4(-5.0, -3.0, -4.0, -w + 1.0), v4(5.0, -0.8, 5.0, w - 1.0), Ink);
    l.block4(0, v4(-6.0, 0.0, -0.2, -w), v4(6.0, 3.2, 0.2, 2.2), Ink);
    l.block4(0, v4(-6.0, 3.2, -0.3, -w), v4(6.0, 3.4, 0.3, 2.2), Brass);
    for x in [-3.5, 3.5] { l.block4(0, v4(x - 0.12, 0.0, -0.12, 2.4), v4(x + 0.12, 2.2, 0.12, 2.7), Light); }
    // Beyond the wall a plate that must stay pressed.
    l.plate(0, at(3.0, 0.0, -2.8), 0.8, 0).half.w = 0.9;
    // It feeds the gate on this side.
    let a = l.gate(0, at(-3.6, 0.0, 0.24), V4::Z, 1.6, 2.6, 1, true);
    l.portals[a as usize].gate.half.z = 1.2;
    let far = l.space(UP, Mood::Night);
    l.block4(far, v4(-24.0, -1.0, -44.0, -w), v4(24.0, 0.0, 10.0, w), Ink);
    l.block4(far, v4(-3.0, 0.0, -42.0, -w), v4(3.0, 0.06, 8.0, w), Ivory);
    for s in [-1.0, 1.0] { l.columns(far, s * 12.0, -40.0, 4.0, 7, 0.0, 26.0, 1.3); }
    let b = l.gate(far, at(0.0, 0.0, 6.0), neg(V4::Z), 6.4, 10.4, 1, true);
    l.portals[b as usize].gate.half.z = 4.8;
    l.portals[b as usize].logic = Logic::all(1);
    l.portals[a as usize].logic = Logic::all(1);
    l.frame(b);
    l.block4(far, v4(-6.0, 0.0, -38.0, -w), v4(6.0, 1.2, -26.0, w), Ivory);
    l.stairs(far, at(0.0, 0.0, -20.4), neg(V4::Z), 8.0, 4, 0.3, 1.4, 0.4, Ivory);
    l.start.pos = at(0.0, 0.0, 3.6);
    l.goal = Goal { space: far, pos: at(0.0, 4.8, -32.0), reach: 4.0, logic: Logic::ALWAYS };
    l.note(0, at(0.0, 0.0, 3.6), 3.0, "墙的后面有一块需要你的地面。门的后面有一个需要你的世界。");
    l.note(far, at(0.0, 0.0, -10.0), 12.0, "你长大了。或者，世界变小了。它们是同一件事。");
    l
}
fn one_bot(b: &mut Bot) -> Try {
    b.wait(5);
    let t0 = b.s.tl.tick;
    b.turn(V4::X)?;
    b.walk4(0.0, 3.0, 4.0)?;
    b.walk4(0.0, -2.8, 4.0)?;
    b.walk4(0.0, -2.8, 0.0)?;
    b.turn(V4::W)?;
    b.walk4(3.0, -2.8, 0.0)?;
    b.wait(900);
    let n = b.s.tl.tick - t0;
    b.back(n, false)?;
    // One of me goes to hold the plate. The other walks back around the wall, sews, and enters.
    b.turn(V4::X)?;
    b.walk4(3.0, -2.8, 4.0)?;
    b.walk4(3.0, 3.4, 4.0)?;
    b.walk4(3.0, 3.4, 0.0)?;
    b.turn(V4::W)?;
    b.walk4(-3.6, 3.4, 0.0)?;
    b.until("my echo", |c| c.sheets[0].signals & 1 == 1)?;
    b.go(Input { cmds: vec![Cmd::Sew(0, 1)], ..Input::default() });
    b.enter(0)?;
    if (b.me().size - 4.0).abs() > 1e-6 { return Err(format!("size {}", b.me().size)) }
    b.walk4(0.0, -14.0, 0.0)?;
    b.finish()
}

// mazes --------------------------------------------------------------------------------------------

/// Side of a maze cell.
pub const CELL: f64 = 2.3;
pub(crate) const MAZE_PLATE: f64 = 0.02;
pub(crate) fn cell_at(m: &Maze, c: Cell) -> V4 {
    // Reverse the row in integer space. Negating 0.0 here would produce
    // -0.0 at spawn and +0.0 after the first idle step, changing the
    // coordinate reported by the game on a frame with no movement.
    let z = -i64::from(c[1]);
    v4((c[0] as f64 - 0.5 * (m.size[0] - 1) as f64) * CELL, 0.0, z as f64 * CELL, c[2] as f64 * CELL)
}
/// A four-dimensional maze that cannot be solved in three dimensions.
pub fn maze_level(seed: u64, size: Cell) -> (Level, Maze) {
    let m = Maze::generate(seed, size, 0.04, true);
    let mood = [Mood::Day, Mood::Dusk, Mood::Dawn, Mood::Night, Mood::Deep, Mood::Mist, Mood::Ember][(seed % 7) as usize];
    (maze_walls(&m, mood), m)
}

/// Construct the collision geometry from the open faces. Keep the original
/// order of the blocks for old maze replays and for the software renderer.
pub(crate) fn maze_walls(m: &Maze, mood: Mood) -> Level {
    let size = m.size;
    let mut l = Level::new("四维迷宫");
    l.intro = "在你的切面里，它没有出口。\n这是证明过的。".into();
    l.four = true;
    l.powers |= power::TURN;
    l.places[0].mood = mood;
    let (r, t, h) = (0.5 * CELL, 0.09, 2.5);
    let (lo, hi) = (cell_at(m, [0, size[1] - 1, 0]), cell_at(m, [size[0] - 1, 0, size[2] - 1]));
    l.block4(0, v4(lo.x - r, -0.8, lo.z - r, lo.w - r), v4(hi.x + r, 0.0, hi.z + r, hi.w + r), Ivory);
    let mut wall = |c: V4, k: usize, stuff: Stuff| { let mut e = v4(r + t, 0.5 * h, r + t, r + t); e[k] = t; let c = v4(c.x, 0.5 * h, c.z, c.w); l.block4(0, c - e, c + e, stuff); };
    for w in 0..size[2] { for z in 0..size[1] { for x in 0..size[0] {
        let c = [x, z, w];
        let p = cell_at(m, c);
        for (k, ax) in [(0, V4::X), (2, neg(V4::Z)), (3, V4::W)].into_iter().enumerate() {
            let (i, d) = ax;
            let last = c[k] + 1 >= size[k];
            if last || !m.passage(c, k, 1) { wall(p + d * r, i, if (x + z + w + k as i32) % 5 == 0 { Ink } else { Ivory }) }
            if c[k] == 0 { wall(p - d * r, i, Ivory) }
        }
    } } }
    l.start.pos = cell_at(m, m.start);
    l.goal.pos = cell_at(m, m.goal) + UP * 0.9;
    l.goal.reach = 0.8;
    for c in [m.start, m.goal] { let p = cell_at(m, c); l.block4(0, v4(p.x - 0.7, 0.0, p.z - 0.7, p.w - 0.7), v4(p.x + 0.7, MAZE_PLATE, p.z + 0.7, p.w + 0.7), Brass); }
    l
}
pub fn maze_bot(b: &mut Bot, m: &Maze) -> Try {
    for p in m.path.windows(2) {
        let to = cell_at(m, p[1]);
        let k = (0..3).find(|k| p[0][*k] != p[1][*k]).unwrap();
        let hid = b.me().frame.c[3];
        // Whatever is unseen cannot be walked along: hide another axis first.
        if hid[[0, 2, 3][k]].abs() > 0.5 { b.turn(if k == 2 { V4::X } else { V4::W })? }
        b.walk4(to.x, to.z, to.w)?;
    }
    if b.me().frame.c[3].w.abs() < 0.5 { b.turn(V4::W)? }
    b.finish()
}
#[allow(unused_imports)]
use {inf_core::V3, M4 as _M};
const _: fn(f64, f64, f64) -> V3 = v3;

#[cfg(test)]
mod tests {
    use super::*;
    use inf_core::Codec;
    fn play(l: Level, solve: impl FnOnce(&mut Bot) -> Try) -> Result<u64, String> {
        if let Some(f) = l.fault() { return Err(f.into()) }
        if Level::from_bytes(&l.to_bytes()).as_ref() != Ok(&l) { return Err("does not survive saving".into()) }
        let mut b = Bot::new(l);
        solve(&mut b)?;
        if !b.s.now().done { return Err("not finished".into()) }
        if !b.s.tl.verify() { return Err("replaying gives another result".into()) }
        Ok(b.s.tl.tick)
    }
    #[test] fn every_chamber_can_be_solved() {
        let only = std::env::var("STAGE").ok();
        let bad: Vec<String> = STAGES.iter().filter(|s| only.as_ref().is_none_or(|o| o == s.id)).filter_map(|s| match play(build(s), s.solve) {
            Ok(t) => { println!("{:8} {} 用时 {:.0} 秒", s.id, s.name, t as f64 * DT); None }
            Err(e) => Some(format!("{}: {e}", s.id)),
        }).collect();
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }
    #[test] fn mazes_are_solved_through_the_fourth_dimension() {
        for (seed, size) in [(1, [3, 3, 2]), (2, [4, 4, 3]), (77, [4, 4, 3]), (5, [5, 5, 3])] {
            let (l, m) = maze_level(seed, size);
            play(l, |b| maze_bot(b, &m)).unwrap_or_else(|e| panic!("maze {seed}: {e}"));
        }
    }
}
