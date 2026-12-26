//! Survey chambers. The latches are read from measured rays in the real
//! collision arena. Neither station number nor gate order encodes an answer.
use super::*;

pub(super) fn gallery(l: &mut Level, space: u16, z: f64, free: bool, colors: [u8; 2]) {
    let stone = if space == 0 { Ivory } else { Ink };
    l.room(
        space,
        (-4., 0., -z - 0.04),
        (4., 5., z + 0.04),
        Ink,
        stone,
        true,
    );
    for side in [-1., 1.] {
        let x = 3.65 * side;
        l.block(space, (x - 0.22, 0., -z), (x + 0.22, 0.38, z), stone);
        l.block(space, (x - 0.05, 0.38, -z), (x + 0.05, 0.41, z), Light);
        l.block(
            space,
            (side * 0.78 - 0.02, 0., -z),
            (side * 0.78 + 0.02, 0.006, z),
            Brass,
        );
        for d in -((z as i32) - 1)..(z as i32) {
            let t = d as f64;
            let x = side * 0.93;
            let r = if d % 2 == 0 { 0.18 } else { 0.09 };
            l.block(
                space,
                (x - r, 0., t - 0.023),
                (x + r, 0.006, t + 0.023),
                Brass,
            );
        }
        for t in [0., (z - 1.) * side] {
            l.block(
                space,
                (x - 0.18, 0.4, t - 0.14),
                (x + 0.18, 4.95, t + 0.14),
                Brass,
            );
            l.block(
                space,
                (x - 0.32, 3.9, t - 0.25),
                (x + 0.32, 4.07, t + 0.25),
                Light,
            );
        }
    }
    for side in [-1., 1.] {
        let t = side * (z - 0.2);
        l.block(
            space,
            (-3.92, 3.62, t - 0.16),
            (3.92, 3.85, t + 0.16),
            Brass,
        );
        l.block(
            space,
            (-1.52, 3.54, t - 0.07),
            (1.52, 3.62, t + 0.07),
            Light,
        );
    }
    let a = l.gate_in(
        space,
        at(0., EYE, -z),
        UP,
        V4::Z,
        1.25,
        1.5,
        colors[0],
        free,
    );
    let b = l.gate_in(space, at(0., EYE, z), UP, -V4::Z, 2.5, 3., colors[1], free);
    l.link(a, b);
}

fn bench(free: bool) -> Level {
    let mut l = Level::new("测站");
    l.places[0].mood = if free { Mood::Dusk } else { Mood::Deep };
    l.powers |= power::SURVEY | power::REWIND;
    gallery(&mut l, 0, 4., free, [3, 1]);
    l.goal.pos = at(0., 0.7, -2.65);
    l
}

pub(super) fn horizon() -> Level {
    let mut l = bench(false);
    l.intro = "同一条长廊，两个无穷。\n点量尺，给前后两座测站各留一印。".into();
    l.script = "尺规 1\n0 0 0 1.62 0 0 -Z 12\n1 0 0 1.62 0 0 +Z ∞".into();
    l.goal.logic = Logic::all(3);
    l.note(0, at(0., 0., -2.4), 1.35, "留齐两印，才可走向光心。");
    l
}

pub(super) fn spindle() -> Level {
    let mut l = bench(true);
    l.intro = "把另一间长廊缝进这一间。\n量到十六米，留印后走向光心。".into();
    l.powers |= power::FOLD;
    let other = l.space(UP, Mood::Ember);
    gallery(&mut l, other, 7., true, [4, 2]);
    l.script = "尺规 1\n0 0 0 1.62 0 0 -Z 16".into();
    l.goal.logic = Logic::all(1);
    l.note(
        0,
        at(0., 0., -2.4),
        1.35,
        "在量尺里点两扇门，把它们缝在一起。",
    );
    l
}

fn command(b: &mut Bot, cmd: Cmd) {
    b.go(Input {
        cmds: vec![cmd],
        ..Input::default()
    });
}
pub(super) fn survey(b: &mut Bot) -> Try {
    b.wait(30);
    command(b, Cmd::Survey(0));
    b.wait(45);
    command(b, Cmd::Survey(1));
    b.wait(20);
    b.finish()
}
pub(super) fn sew(b: &mut Bot) -> Try {
    b.wait(30);
    command(b, Cmd::Sew(0, 3));
    b.wait(40);
    command(b, Cmd::Sew(2, 1));
    b.wait(40);
    command(b, Cmd::Survey(0));
    b.wait(20);
    b.finish()
}
