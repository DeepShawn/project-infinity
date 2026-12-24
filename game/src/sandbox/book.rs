//! Programs that come with the game. Each is a small game or a small universe of its own, written
//! in nothing but 律文, and each can be opened on the desk and changed.

use inf_core::{codec_struct, save::{Kind, Save}};

pub struct Leaf { pub id: &'static str, /** The beginning it plays in. */ pub scene: &'static str, pub text: &'static str }
macro_rules! book { ($($id:literal $scene:literal),+ $(,)?) => { pub const BOOK: &[Leaf] = &[$(Leaf { id: $id, scene: $scene, text: include_str!(concat!("../../../assets/scripts/", $id, ".txt")) }),+]; } }
book! { "golf" "void", "bricks" "void", "chimes" "void", "spring" "void", "prophet" "void", "fourth" "void", "guard" "void", "mercury" "void", "snake" "void", "life" "void" }

/// A program of one's own, and the beginning in which it was written.
#[derive(Clone, Debug, PartialEq)]
pub struct Own { pub scene: u8, pub seed: u64, pub text: String }
codec_struct!(Own { scene, seed, text });
/// Everything one has written, the newest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelf { pub list: Vec<Own> }
impl Shelf {
    pub fn load(b: &[u8]) -> Option<Shelf> { Some(Shelf { list: Save::decode(b, &[]).ok()?.get(b"BOOK").ok()?? }) }
    pub fn store(&self) -> Vec<u8> { let mut s = Save::new(Kind::Script); s.put(b"BOOK", &self.list); s.encode() }
    /// Keeps a program. One with the same name is replaced; what came with the game is not kept.
    pub fn keep(&mut self, o: Own) -> bool {
        if o.text.trim().is_empty() || BOOK.iter().any(|l| inf_script::tidy(l.text).trim() == o.text.trim()) || self.list.first() == Some(&o) { return false }
        let name = super::realm::title(&o.text).0.to_string();
        self.list.retain(|p| p.text != o.text && (name.is_empty() || super::realm::title(&p.text).0 != name));
        self.list.insert(0, o);
        self.list.truncate(24);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{super::{*, realm::*, scenes::*}, *};
    use inf_core::{V4, math::v4};
    use inf_script::Value;

    fn play(id: &str) -> World {
        let l = BOOK.iter().find(|l| l.id == id).unwrap();
        let mut w = World::new(Recipe::new(find(l.scene).unwrap(), 11, 300), 0);
        go(&mut w, 1);
        if let Err(f) = w.teach(l.text, false) { panic!("{id} 第 {} 行：{}", f.line, f.text) }
        sane(&w, id);
        w
    }
    fn go(w: &mut World, n: usize) { for _ in 0..n { w.live(1.0 / 60.0) } }
    fn sane(w: &World, id: &str) { if let Some(f) = w.mind().and_then(|m| m.machine.broken.clone()) { panic!("{id} 第 {} 行：{}", f.line, f.text) } }
    fn get(w: &World, n: &str) -> Value { let m = w.mind().unwrap(); m.machine.globals[m.law.program.globals.iter().position(|g| g == n).unwrap()].clone() }
    fn num(w: &World, n: &str) -> f64 { if let Value::Num(v) = get(w, n) { v } else { panic!("{n}") } }
    fn over(w: &World) -> Option<bool> { w.mind().unwrap().show.over.as_ref().map(|o| o.0) }
    /// A finger at a place, in the lengths of the program.
    fn finger(w: &mut World, what: u8, at: V4, from: V4, on: u32) { let s = w.many.cur().now.step; w.touch(Finger { what, at: round(at * s, s), from: round(from * s, s), on }); }
    fn body(w: &World, n: &str) -> Body { let Value::Thing(i) = get(w, n) else { panic!("{n}") }; w.now().get(i).cloned().unwrap_or_else(|| panic!("{n} 不在了")) }
    fn at(w: &World, n: &str) -> V4 { body(w, n).pos * (1.0 / w.many.cur().now.step) }

    #[test] fn every_program_has_a_name_and_runs_for_a_minute() {
        for l in BOOK {
            let (a, b) = title(l.text);
            assert!(!a.is_empty() && !b.is_empty(), "{}", l.id);
            assert!(inf_script::tidy(l.text) == l.text.trim_start(), "{} 不整齐", l.id);
            let mut w = play(l.id);
            let mut most = 0;
            for _ in 0..12 { go(&mut w, 100); most = most.max(inf_script::RATION - w.mind().unwrap().machine.gas); sane(&w, l.id) }
            assert!(most < inf_script::RATION * 7 / 10, "{} 每刻要 {most} 步", l.id);
            println!("{:8} {most:6} 步 {:4} 个天体", l.id, w.now().bodies.len());
        }
    }
    /// Every direction and strength that a finger can give, each on a copy of the universe: those that end in the hole.
    fn ways(w: &World, hole: usize) -> Vec<Finger> {
        let from = V4::Z * 12.0;
        let mut won = vec![];
        for i in -30..=30 { for r in [3.0, 4.5, 6.0, 7.5, 9.0] {
            let a = i as f64 * 0.035;
            let mut q = w.many.cur().now.clone();
            let s = q.step;
            let f = Finger { what: 2, at: round((from + v4(m::sin(a) * r, 0.0, m::cos(a) * r, 0.0)) * s, s), from: round(from * s, s), on: 0 };
            let mut t = Turn { matter: Input { dt: q.rate / 60.0, cmds: vec![] }, fingers: vec![f], ..Turn::default() };
            let at = |q: &Realm, n: &str| { let m = q.mind.as_ref().unwrap(); m.machine.globals[m.law.program.globals.iter().position(|g| g == n).unwrap()].clone() };
            for k in 0..480 {
                inf_spacetime::World::tick(&mut q, &t);
                t.fingers.clear();
                if q.mind.as_ref().unwrap().show.over.is_some() || at(&q, "关") == Value::Num(hole as f64 + 1.0) { won.push(f); break }
                if k > 3 && at(&q, "飞") == Value::Bool(false) { break }
            }
        } }
        won
    }
    #[test] fn golf_can_be_won() {
        let mut w = play("golf");
        for hole in 0..3 {
            assert_eq!(num(&w, "关"), hole as f64);
            let won = ways(&w, hole);
            println!("第 {} 洞：305 种打法里有 {} 种进洞", hole + 1, won.len());
            assert!((8..90).contains(&won.len()), "第 {} 洞有 {} 种打法", hole + 1, won.len());
            w.touch(won[won.len() / 2]);
            for _ in 0..460 { go(&mut w, 1); if over(&w).is_some() || num(&w, "关") > hole as f64 { break } }
            go(&mut w, 2);
        }
        sane(&w, "golf");
        assert_eq!((over(&w), num(&w, "杆")), (Some(true), 3.0));
    }
    #[test] fn bricks_can_be_cleared() {
        let mut w = play("bricks");
        for k in 0..9000 {
            // A hand that follows the ball, never quite in its middle.
            let x = w.now().bodies.iter().find(|b| Value::Thing(b.id) == get(&w, "球")).map_or(0.0, |b| b.pos.x / w.many.cur().now.step);
            finger(&mut w, 1, v4(x + (k / 40 % 5) as f64 * 0.4 - 0.8, 0.0, 9.0, 0.0), V4::ZERO, 0);
            go(&mut w, 1);
            if over(&w).is_some() { println!("{} 秒，还有 {} 条命", k / 60, num(&w, "命")); break }
        }
        sane(&w, "bricks");
        assert_eq!(over(&w), Some(true), "分 {}", num(&w, "分"));
    }
    #[test] fn the_music_box_plays_and_the_spring_line_stays_straight() {
        let mut w = play("chimes");
        let mut notes = 0;
        for k in 0..900 { if k == 100 { finger(&mut w, 0, v4(3.0, 0.0, 6.0, 0.0), V4::ZERO, 0) } go(&mut w, 1); notes += w.mind().unwrap().show.notes.len() }
        assert!(notes > 6 && w.now().bodies.len() == 6, "{notes} {}", w.now().bodies.len());
        // How far the bodies stray from one line through the sun.
        let bent = |w: &World| { let b = &w.now().bodies; let d = |k: usize| (b[k].pos - b[0].pos).xyz(); let far = d(b.len() - 1).norm(); (1..b.len()).map(|k| d(k).norm().cross(far).len()).fold(0.0, f64::max) };
        let mut w = play("spring");
        go(&mut w, 600);
        assert!(bent(&w) < 0.05, "{}", bent(&w));
        // The change that its first line suggests winds the line up, from its very beginning.
        let text = w.text().replace("返回 r / 30", "返回 30 / r ^ 2");
        w.revise(&text).unwrap();
        while w.goal.is_some() { w.live(0.0) }
        sane(&w, "spring");
        assert!(bent(&w) > 0.5, "{}", bent(&w));
    }
    #[test] fn who_turns_back_time_is_a_prophet() {
        let mut w = play("prophet");
        go(&mut w, 30);
        let all: Vec<(u32, V4)> = w.now().bodies.iter().map(|b| (b.id, b.pos * (1.0 / w.many.cur().now.step))).collect();
        let truth = num(&w, "藏") as usize;
        let before = w.tick();
        let wrong = (truth + 4) % 9;
        finger(&mut w, 0, all[wrong].1, all[wrong].1, all[wrong].0);
        go(&mut w, 5);
        assert_eq!(over(&w), Some(false));
        // The star has shown itself. Back to a time when nobody could know.
        let seen = w.now().bodies.iter().find(|b| b.kind == BodyKind::Star).unwrap().id;
        w.look_at(before);
        while w.goal.is_some() { w.live(0.0) }
        assert!(over(&w).is_none() && !w.now().bodies.iter().any(|b| b.kind == BodyKind::Star));
        let p = all.iter().find(|a| a.0 == seen).unwrap();
        finger(&mut w, 0, p.1, p.1, p.0);
        go(&mut w, 5);
        assert_eq!((over(&w), w.many.lines.len()), (Some(true), 2));
    }
    #[test] fn only_the_fourth_direction_leads_inside() {
        let mut w = play("fourth");
        for k in 0..12 { let a = k as f64 * 0.52; finger(&mut w, 0, v4(m::sin(a) * 9.0, 0.0, m::cos(a) * 9.0, 0.0), V4::ZERO, 0); go(&mut w, 120); finger(&mut w, 0, V4::ZERO, V4::ZERO, 0); go(&mut w, 200); assert_eq!(over(&w), None) }
        assert!(num(&w, "撞") > 6.0);
        let mut w = play("fourth");
        finger(&mut w, 0, v4(0.0, 0.0, 6.0, 5.0), V4::ZERO, 0);
        go(&mut w, 120);
        finger(&mut w, 0, v4(0.0, 0.0, 0.0, 5.0), V4::ZERO, 0);
        go(&mut w, 120);
        finger(&mut w, 0, V4::ZERO, V4::ZERO, 0);
        go(&mut w, 200);
        sane(&w, "fourth");
        assert_eq!((over(&w), num(&w, "撞")), (Some(true), 0.0), "{:?}", at(&w, "探"));
    }
    #[test] fn the_snake_can_be_steered_and_life_goes_on() {
        let mut w = play("snake");
        let vec = |v: Value| if let Value::Vec(v) = v { v } else { panic!("{v:?}") };
        for _ in 0..3000 {
            let Value::List(l) = get(&w, "身") else { panic!() };
            let head = vec(w.mind().unwrap().machine.heap.get(l).items[0].clone());
            let (to, now) = (vec(get(&w, "果")), vec(get(&w, "向")));
            // Along the row first, then along the column; a turn needs a free side.
            let (dx, dy) = (to.x - head.x, to.y - head.y);
            let p = if now.x == 0.0 { v4(if dx < 0.0 { 20.0 } else { 108.0 }, 64.0, 0.0, 0.0) } else { v4(64.0, if dy < 0.0 { 20.0 } else { 108.0 }, 0.0, 0.0) };
            if (now.x == 0.0 && dy == 0.0) || (now.y == 0.0 && dx == 0.0) { w.touch(Finger { what: 4, at: p, from: p, on: 0 }); }
            go(&mut w, 1);
            if over(&w).is_some() { break }
        }
        sane(&w, "snake");
        let Value::List(l) = get(&w, "身") else { panic!() };
        let long = w.mind().unwrap().machine.heap.get(l).items.len();
        println!("蛇长到 {long} 节");
        assert!(long > 6, "{long}");
        assert!(w.mind().unwrap().machine.screen.iter().filter(|c| **c == 10).count() > 20 * long);
        let mut w = play("life");
        go(&mut w, 200);
        assert!(num(&w, "代") > 15.0 && num(&w, "代") < 30.0);
        // A glider on an empty field moves one cell a side in four generations.
        w.teach(&w.text().replace("格[取整(随机(1024))] = 1", "格[k] = 0"), false).unwrap();
        w.touch(Finger { what: 4, at: v4(40.0, 40.0, 0.0, 0.0), from: V4::ZERO, on: 0 });
        let cells = |w: &World| { let Value::List(l) = get(w, "格") else { panic!() }; w.mind().unwrap().machine.heap.get(l).items.iter().enumerate().filter(|c| *c.1 == Value::Num(1.0)).map(|c| c.0).collect::<Vec<_>>() };
        go(&mut w, 2);
        let a = cells(&w);
        while num(&w, "代") < 4.0 { go(&mut w, 1) }
        assert_eq!((a.len(), cells(&w)), (5, a.iter().map(|k| k + 33).collect::<Vec<_>>()));
    }
    #[test] fn a_night_watch_needs_a_watchman() {
        let mut w = play("guard");
        go(&mut w, 3600);
        assert_eq!(over(&w), Some(false));
        // A hole right on the way of whichever stone will arrive first and has none yet.
        let mut w = play("guard");
        let mut met: Vec<u32> = vec![];
        // Close to a black hole time has to go in smaller steps, so this takes longer than a minute.
        for _ in 0..7000 {
            let s = w.many.cur().now.step;
            let next = w.now().bodies.iter().filter(|b| b.kind == BodyKind::Fragment && !met.contains(&b.id)).min_by(|a, b| (a.pos.len() / a.vel.len()).total_cmp(&(b.pos.len() / b.vel.len()))).map(|b| (b.id, b.pos * (1.0 / s)));
            if let Some((id, p)) = next && p.len() < 8.5 { met.push(id); finger(&mut w, 0, p * 0.68, V4::ZERO, 0) }
            go(&mut w, 1);
            if over(&w).is_some() { break }
        }
        sane(&w, "guard");
        println!("守了 {:.0} 秒，挡开 {}，挨了 {}", w.mind().unwrap().time, num(&w, "挡"), num(&w, "伤"));
        assert_eq!(over(&w), Some(true));
    }
    #[test] fn mercury_rolls_where_the_device_leans() {
        let mut w = play("mercury");
        for k in 0..6000 {
            // A hand that leans towards the nearest ring and away from holes in between.
            let s = w.many.cur().now.step;
            let b = body(&w, "球");
            let (p, v) = (b.pos * (1.0 / s), b.vel * (w.many.cur().now.rate / s));
            let Value::List(l) = get(&w, "环") else { panic!() };
            let to = w.mind().unwrap().machine.heap.get(l).items.iter().filter_map(|v| if let Value::Vec(v) = v { Some(*v) } else { None }).min_by(|a, b| (*a - p).len().total_cmp(&(*b - p).len()));
            let Some(to) = to else { break };
            let mut want = (to - p) * 0.9 - v * 0.55;
            for h in w.now().bodies.iter().filter(|b| b.kind == BodyKind::Hole) { let d = p - h.pos * (1.0 / s); let side = v4(-d.z, 0.0, d.x, 0.0); let r = d.len(); if r < 4.5 { want += (d * (1.0 / r) + side * (0.7 / r) * side.dot(to - p).signum()) * (30.0 / (r * r)) } }
            let l = want.len().max(1.0);
            w.held(inf_core::v3(want.x / l, -0.2, want.z / l));
            go(&mut w, 1);
            if over(&w).is_some() { println!("{} 秒收完，掉进去 {} 次", k / 60, num(&w, "丢")); break }
        }
        sane(&w, "mercury");
        assert_eq!(over(&w), Some(true));
    }
    #[test] fn a_shelf_keeps_what_one_writes() {
        let mut s = Shelf::default();
        let o = |t: &str| Own { scene: 0, seed: 1, text: t.into() };
        assert!(s.keep(o("// 甲：一\n题(1)")) && s.keep(o("// 乙：二\n题(2)")) && s.keep(o("// 甲：一\n题(3)")));
        assert!(!s.keep(o("// 甲：一\n题(3)")) && !s.keep(o("  ")) && !s.keep(o(&inf_script::tidy(BOOK[0].text))));
        assert_eq!(s.list.iter().map(|o| o.text.lines().last().unwrap()).collect::<Vec<_>>(), ["题(3)", "题(2)"]);
        assert_eq!(Shelf::load(&s.store()), Some(s));
    }
}
