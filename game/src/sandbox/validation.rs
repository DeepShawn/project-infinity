//! Resource limits at the boundary where a saved universe becomes a running
//! one. Simulations created inside the engine are free to use other budgets.
use super::*;
use inf_physics::force::Force;

pub(super) fn camera(e: &Eye) -> bool {
    (e.rot.dot(e.rot) - 1.0).abs() < 1e-4
        && (-16.0..=16.0).contains(&e.lg)
        && e.at.is_finite()
        && e.w.is_finite()
        && e.slide.is_finite()
        && e.to.is_none_or(|z| z.is_finite())
}
pub(super) fn scale(u: Unit, rate: f64) -> bool {
    [u.au, u.sun, u.year, rate].into_iter().all(|x| (1e-30..=1e30).contains(&x))
}

fn body(b: &Body) -> bool {
    b.pos.is_finite()
        && b.vel.is_finite()
        && (1e-60..1e60).contains(&b.mass)
        && (1e-60..1e60).contains(&b.radius)
        && b.temp.is_finite()
        && b.spin.is_finite()
        && b.halo.is_none_or(|h| h.v2.is_finite() && h.rc2.is_finite() && h.rt.is_finite())
}

fn laws(l: &Laws) -> bool {
    let force = match &l.force {
        Force::Power(p) => p.abs() <= 64.0,
        Force::Custom { text, .. } => text.len() <= 256 * 1024,
    };
    force
        && (2..=4).contains(&l.dim)
        && l.pull.is_finite()
        && [l.g, l.c, l.drag, l.expansion, l.softening].into_iter().all(|x| x.is_finite())
}

pub(super) fn state(s: &Realm) -> bool {
    let c = &s.cosmos;
    let d = &c.dust;
    if s.age > (1 << 52)
        || c.next_id > u32::MAX - 1_000_000
        || !laws(&c.laws)
        || c.scale <= 0.0
        || !(4..=256).contains(&c.max_sub)
        || c.max_bodies > 4096
        || c.bodies.len() > 4096
        || c.most_dust > 500_000
        || c.spray > 500_000
        || d.len() > 500_000
        || !c.bodies.iter().all(body)
    {
        return false;
    }
    if let Some(m) = &s.mind
        && (m.ticks > (1 << 52) || m.since > (1 << 52) || !m.lean.is_finite() || m.show.marks.len() > 8192)
    {
        return false;
    }
    let mut ids: Vec<_> = c.bodies.iter().map(|b| b.id).collect();
    ids.sort_unstable();
    ids.last().is_none_or(|last| *last < c.next_id)
        && ids.windows(2).all(|k| k[0] != k[1])
        && [&d.x, &d.y, &d.z, &d.w, &d.u, &d.v, &d.s, &d.q].into_iter().all(|a| a.iter().all(|x| x.is_finite()))
}

fn cmd(c: &Cmd) -> bool {
    match c {
        Cmd::Add(b) => body(b),
        Cmd::Launch { vel, .. } => vel.is_finite(),
        Cmd::Move { pos, .. } => pos.is_finite(),
        Cmd::Laws(v) => laws(v),
        Cmd::Many(bs) => bs.len() <= 4096 && bs.iter().all(body),
        Cmd::Cloud { pos, vel, spin, count, .. } => pos.is_finite() && vel.is_finite() && spin.is_finite() && *count <= 500_000,
        Cmd::Ring { count, .. } => *count <= 500_000,
        Cmd::Galaxy { pos, vel, axis, count, .. } => pos.is_finite() && vel.is_finite() && axis.is_finite() && *count <= 500_000,
        Cmd::Stretch { about, by } => about.is_finite() && *by > 0.0,
        _ => true,
    }
}

pub(super) fn history(log: &Log<Turn>) -> bool {
    log.range().end <= 1 << 52
        && log.iter().all(|(_, t)| {
            t.matter.dt.is_finite()
                && t.matter.cmds.len() <= 1024
                && t.matter.cmds.iter().all(cmd)
                && t.fingers.len() <= 4096
                && t.fingers.iter().all(|f| f.at.is_finite() && f.from.is_finite())
                && t.lean.is_none_or(|v| v.is_finite())
                && t.law.as_ref().is_none_or(|q| q.text.len() <= 256 * 1024)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (World, Eye) {
        let r = Recipe::new(scenes::find("eight").unwrap(), 7, 10);
        let w = World::new(r, 0);
        let e = Eye::new(&r, w.now());
        (w, e)
    }
    #[test]
    fn ordinary_files_survive_and_corrupt_parameters_do_not_enter_the_simulation() {
        let (mut w, mut e) = setup();
        assert!(World::load(&w.save(&e), 0).is_ok());
        let mut broken = e;
        broken.rot.w = f64::NAN;
        assert!(World::load(&w.save(&broken), 0).is_err());
        e.lg = 2.0;
        w.live(0.1);
        w.many.cur_mut().now.cosmos.max_sub = 0;
        assert!(World::load(&w.save(&e), 0).is_err());
    }
    #[test]
    fn invalid_turns_do_not_run_on_a_friends_device() {
        let (w, eye) = setup();
        let mut t = Log::new(0);
        t.push(Turn::of(Cmd::Move { id: 1, pos: V4::W * f64::INFINITY }));
        let mut s = Save::new(Kind::World);
        s.put(b"TALE", &Tale { recipe: w.recipe, rate: 1.0, log: t, eye });
        assert!(World::from_save(&s, 0).is_none());
    }
    #[test]
    fn every_preset_world_can_travel_as_a_file() {
        for i in 0..scenes::SCENES.len() {
            let r = Recipe::new(i, 21, 600);
            let w = World::new(r, 1);
            let e = Eye::new(&r, w.now());
            assert!(World::load(&w.save(&e), 0).is_ok(), "{}", r.scene().id)
        }
    }
}
