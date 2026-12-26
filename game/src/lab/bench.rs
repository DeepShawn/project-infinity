//! How fast things go here. Each measurement does a piece of work and says how much it was; the
//! clock belongs to whoever asks.

use super::trials::cluster;
use crate::{chamber::DT, sandbox::{World as Table, book::BOOK, scenes::{Recipe, find}}};
use inf_core::*;
use inf_dimension::{Hyperplane, Section, maze::Maze};
use inf_physics::cosmos::{Cmd, Cosmos};
use inf_spacetime::{Timeline, World};
use inf_universe::planet::{Air, Climate, Land, TileId};

pub struct Bench { pub id: &'static str, pub name: &'static str, pub unit: &'static str, /** Divide by this for showing. */ pub scale: f64, pub make: fn() -> Box<dyn FnMut() -> f64> }
pub const BENCHES: &[Bench] = &[
    Bench { id: "pairs", name: "逐对引力（128 颗）", unit: "百万对/秒", scale: 1e6, make: || { let mut c = cluster(128, 1); Box::new(move || { c.pulls(); 128.0 * 127.0 / 2.0 }) } },
    Bench { id: "tree", name: "树形引力（3000 颗）", unit: "千颗/秒", scale: 1e3, make: || { let mut c = cluster(3000, 2); Box::new(move || { c.pulls(); 3000.0 }) } },
    Bench { id: "dust", name: "尘埃（一万粒绕星）", unit: "百万粒步/秒", scale: 1e6, make: || {
        let mut c = Cosmos::new(3);
        c.laws.relativity = false;
        c.obey(&Cmd::Galaxy { pos: V4::ZERO, vel: V4::ZERO, mass: 20.0, radius: 30.0, axis: V4::Y, count: 10_000, tint: 0x01FF_FFFF, seed: 5 });
        Box::new(move || { c.advance(0.02, None); c.dust.len() as f64 * c.substeps.max(1) as f64 })
    } },
    Bench { id: "slices", name: "四维切片（转动的超立方体）", unit: "千片/秒", scale: 1e3, make: || {
        let (mut s, mut a) = (Section::default(), 0.0);
        Box::new(move || { for _ in 0..200 { a += 0.013; s.clear(); s.add_box(&Hyperplane { origin: V4::W * 0.2, frame: Rot4::exp(Biv4 { xw: a, yz: a * 0.7, zw: 0.4, ..Biv4::ZERO }).mat() }, V4::ZERO, V4::splat(1.0), &M4::ID); } 200.0 })
    } },
    Bench { id: "mazes", name: "生成四维迷宫", unit: "座/秒", scale: 1.0, make: || { let mut k = 0; Box::new(move || { k += 1; Maze::generate(k, [5, 5, 3], 0.03, true); 1.0 }) } },
    Bench { id: "tiles", name: "生成地块（1225 个顶点）", unit: "块/秒", scale: 1.0, make: || {
        let mut r = Rng::new(3);
        let l = Land::new(3, "地".into(), Climate::Garden, 6.4e6, 288.0, 0.6, Air::new(Climate::Garden, 1.0, 288.0, &mut r));
        let mut k = 0;
        Box::new(move || { k += 1; l.tile(TileId { face: 2, level: 12, x: 1000 + k % 64, y: 2000 }); 1.0 })
    } },
    Bench { id: "script", name: "律文虚拟机", unit: "百万步/秒", scale: 1e6, make: || {
        let l = BOOK.iter().find(|l| l.id == "life").unwrap();
        let mut w = Table::new(Recipe::new(find(l.scene).unwrap(), 1, 0), 1);
        w.live(DT);
        w.teach(l.text, false).unwrap();
        Box::new(move || { w.live(DT); w.mind().map_or(0.0, |m| (inf_script::RATION - m.machine.gas) as f64) })
    } },
    Bench { id: "rewind", name: "倒流（三体，一步一退）", unit: "步/秒", scale: 1.0, make: || {
        let mut t = Timeline::new(Recipe::new(find("eight").unwrap(), 3, 300).build(), 45, 24 << 20);
        for _ in 0..900 { t.step(inf_physics::cosmos::Input { dt: 0.004, cmds: vec![] }) }
        Box::new(move || { if t.tick < 20 { t.seek(900) } let k = t.tick - 1; t.seek(k); std::hint::black_box(t.now.weight()) as f64 * 0.0 + 1.0 })
    } },
    Bench { id: "streets", name: "城镇重建与行人步态", unit: "年代/秒", scale: 1.0, make: || {
        use inf_life::{folk::{History,STEP,STEPS,places},town::Town};
        let (l,g) = super::trials::township();
        let h = History::of(&l,places(&l,None),&g,&[]);
        let mut s = 0;
        Box::new(move || {
            s = (s + 37) % STEPS;
            let t = Town::at(&h,h.cradle as usize,s as f64*STEP).unwrap();
            for w in t.walkers(s as f64 / 30.0,false) { std::hint::black_box(w.pose()); }
            std::hint::black_box(t);
            1.0
        })
    } },
];
