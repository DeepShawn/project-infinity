//! Export complete INK2 payloads, counters, open faces and paths to an
//! independent reconstruction. The solver consumes no generated level ID.
use inf_core::save::{Kind, Save, tag};
use inf_game::{
    fix::Pair,
    foldway::Crossings,
    parallax::VISITS,
    windpost::{
        Street, TURN, Wind,
        airmail::{KEY, Postcard},
        walk::Map,
    },
};
use inf_physics::ink::{MARKS, PAGE, WIDTH};
use std::fmt::Write;

fn sample() -> Postcard {
    let (world, history, _) = VISITS[0].reconstruct().unwrap();
    let p = world.here.land.as_ref().unwrap();
    let pair = Pair::find(0, p.seed, p.radius, &history).unwrap();
    let streets = Street::pair(&pair, &Crossings::at(&pair, &history).unwrap());
    let mut w = Wind::new(streets);
    assert!(w.send());
    for _ in 0..TURN {
        assert!(w.tick());
    }
    assert!((0..MARKS).any(|k| w.set(k) && w.aligned() == w.read().paper));
    assert!(w.invert());
    for _ in 0..TURN {
        assert!(w.tick());
    }
    assert!(w.reply());
    w.signature();
    w.postcard().unwrap()
}

fn drawing(id: usize) -> Postcard {
    let mut save = Save::new(Kind::World);
    let mut data = vec![0; 3 + PAGE / 4];
    data[0] = 1;
    data[1] = (id % 3) as u8;
    data[2] = (id % 2) as u8;
    let mut dab = |i: usize, v: u8| data[3 + i / 4] |= v << (2 * (i % 4));
    if id < 256 {
        let mid = |i: usize| (i % 4) * 12 + 5 + (i / 4 * 11 + 5) * WIDTH;
        dab(mid(id % 16), 1);
        dab(mid(id / 16), 2);
    } else if id == 256 {
        data[3..].fill(255)
    } else {
        let k = id - 256;
        for i in 0..PAGE {
            let (x, y) = (i % WIDTH, i / WIDTH);
            let a = (x * x + y * k + 5 * k) % 37 < k % 16 + 2;
            let b = (y * y + 3 * k * x + 11 * k) % 43 < k % 20 + 2;
            dab(i, u8::from(a) + (u8::from(b) << 1));
        }
        // Both authors must have left at least one mark.
        dab(k * 11 % PAGE, 1);
        dab(k * 13 % PAGE, 2);
    }
    save.chunks.push((tag(KEY), data));
    Postcard::read(&save).unwrap()
}

#[path = "inkwalk/duet.rs"]
mod duet;
#[path = "inkwalk/shadow.rs"]
mod shadow;

fn main() {
    let mode = std::env::args().nth(1);
    for id in 0..386 {
        let card = if id == 385 { sample() } else { drawing(id) };
        let map = Map::from_letter(&card).unwrap();
        let mut line = format!("{id} ");
        for b in card.save().raw(KEY).unwrap() {
            write!(line, "{b:02x}").unwrap();
        }
        if mode.as_deref() == Some("--duet") {
            duet::report(&map, &line);
            continue;
        }
        if mode.as_deref() == Some("--shadow") {
            shadow::report(&map, &line);
            continue;
        }
        for tile in &map.tiles {
            for v in [
                tile.pigment[0],
                tile.pigment[1],
                tile.overlap,
                tile.right[0],
                tile.right[1],
                tile.down[0],
                tile.down[1],
            ] {
                write!(line, " {v}").unwrap()
            }
        }
        let graph = &map.weave.maze;
        for bits in &graph.open {
            let [x, z, w] = bits.map(u8::from);
            write!(line, " {}", x + 2 * z + 4 * w).unwrap();
        }
        for i in &map.weave.shafts {
            write!(line, " {i}").unwrap()
        }
        for [x, z, w] in &graph.path {
            write!(line, " {}", x + 4 * z + 16 * w).unwrap()
        }
        println!("{line}");
    }
}
