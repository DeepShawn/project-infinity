//! Two rooms built around sounding rods. Every return is a real switch signal.
//! The second needs a living pressure contact on both sides of the aisle.
use super::*;

fn hall(echo: bool) -> Level {
    let mut l = Level::new(if echo { "双生钟楼" } else { "合唱时钟" });
    l.intro = if echo {
        "钟声能回来，脚步也能。\n让两个你站上门前的两块踏板。"
    } else {
        "敲下的这一拍，会在每一圈回来。\n让两道回声一起敲响星门。"
    }
    .into();
    l.places[0].mood = if echo { Mood::Dusk } else { Mood::Night };
    l.powers = power::CHIME | power::REWIND;
    l.lives = 5;
    l.script = if echo {
        "合唱 1\n18 24 20\n4 6 8"
    } else {
        "合唱 1\n18 12 9\n3 4"
    }
    .into();
    let count = if echo { 3 } else { 2 };
    let mask = if echo { 0b11_1111 } else { 0b111 };
    l.room(0, (-5., 0., -8.5), (5., 6.4, 6.), Ivory, Ink, false);
    l.start.pos = at(0., 0., 3.2);
    l.goal.pos = at(0., 0.9, -6.45);
    l.wall_with_door(
        0,
        (-5., 5.),
        (-3.6, -3.),
        (0., 6.4),
        (-1.18, 1.18),
        3.8,
        Ink,
    );
    let lock = l.door(
        0,
        (-1.18, 0., -3.4),
        (1.18, 3.8, -3.18),
        V4::Y * 4.1,
        Logic::all(mask),
    );
    lock.keep = true;
    lock.speed = 1.65;
    for side in [-1., 1.] {
        let x = 1.28 * side;
        l.block(0, (x - 0.09, 0., -3.01), (x + 0.09, 4., -2.88), Brass);
        l.block(0, (x - 0.025, 0., -2.88), (x + 0.025, 3.86, -2.86), Light);
        for k in 0..=12 {
            let z = 3.5 - k as f64 * 0.5;
            let extent = if k % 3 == 0 { 0.39 } else { 0.16 };
            let m = x + side * extent * 0.5;
            l.block(
                0,
                (m - extent * 0.5, 0., z - 0.018),
                (m + extent * 0.5, 0.006, z + 0.018),
                Brass,
            );
        }
        for k in 0..7 {
            let z = 4.7 - k as f64 * 1.95;
            let x = 4.37 * side;
            let h = 2. + (k % 4) as f64 * 1.11;
            l.block(0, (x - 0.26, 0., z - 0.28), (x + 0.26, h, z + 0.28), Ivory);
            l.block(
                0,
                (x - 0.29, h, z - 0.29),
                (x + 0.29, h + 0.11, z + 0.29),
                Light,
            );
            l.block(
                0,
                (x - 0.17, h + 0.11, z - 0.16),
                (x + 0.17, h + 0.77, z + 0.16),
                Brass,
            );
        }
    }
    l.block(0, (-1.4, 3.8, -3.), (1.4, 4., -2.83), Brass);
    for i in 0..count {
        let (x, z) = [(-1.38, 1.45), (1.38, 1.45), (-1.83, 0.88)][i];
        let y = 1.13 + 0.28 * i as f64;
        l.block(
            0,
            (x - 0.14, 0., z - 0.14),
            (x + 0.14, y - 0.17, z + 0.14),
            Brass,
        );
        for k in 0..=i {
            let band = y - 0.29 - k as f64 * 0.16;
            l.block(
                0,
                (x - 0.17, band, z - 0.17),
                (x + 0.17, band + 0.055, z + 0.17),
                Light,
            );
        }
        l.levers.push(Lever {
            space: 0,
            center: at(x, y, z),
            half: v4(0.18, 0.18, 0.18, 0.18),
            signal: i as u8,
            lock: None,
            once: false,
        });
    }
    if echo {
        l.plate(0, at(0., 0., 3.2), 0.71, 4);
        l.plate(0, at(2.72, 0., 3.2), 0.82, 5);
        l.note(
            0,
            l.start.pos,
            1.5,
            "先在这里合奏。倒回首拍，让回声站在原地。",
        );
        l.note(0, at(2.72, 0., 3.2), 1.0, "钟声重合时，两块踏板都要有人。");
    } else {
        l.note(
            0,
            l.start.pos,
            1.8,
            "点「时钟」，试着让两圈回声同时经过星门。",
        );
    }
    l
}

pub(super) fn duet() -> Level {
    hall(false)
}
pub(super) fn tower() -> Level {
    hall(true)
}

fn score(b: &mut Bot, notes: &[u8]) {
    for &key in notes {
        b.go(Input {
            cmds: vec![Cmd::Strike(key)],
            ..Input::default()
        });
        b.wait(17);
    }
}
pub(super) fn two(b: &mut Bot) -> Try {
    score(b, &[0, 1]);
    b.until("star aperture", |c| c.sheets[0].doors[0] >= 1.)?;
    b.finish()
}
pub(super) fn three(b: &mut Bot) -> Try {
    let t = b.s.tl.tick;
    let rest = crate::chime::REST;
    score(b, &[0, rest, 1, rest, 2]);
    b.wait(18 * 18);
    if b.s.now().sheets[0].doors[0] > 0. {
        return Err("one actor pressed both plates".into());
    }
    b.back(b.s.tl.tick - t, false)?;
    b.walk(2.72, 3.2)?;
    b.until("two pressure contacts", |c| c.sheets[0].doors[0] >= 1.)?;
    b.walk(0., 3.2)?;
    b.finish()
}
