//! Continue in a normal editable world. The binary now responds to the
//! traveller; the restricted solver is no longer the law of motion.
use super::Desk;
use crate::sandbox::{World, realm::Turn, scenes};
use inf_core::{m, v4};
use inf_physics::{
    cosmos::{Body, BodyKind, Cmd, Collide, Input, Laws},
    jacobi::{Flight, MOON, MOON_RADIUS, MU, Probe, SUN, SUN_RADIUS},
};

fn matter(f: &Flight, t: f64) -> Input {
    // The binary is one AU wide, has one solar mass, period one year.
    // Inertial probe velocities are in separation per radian of the binary.
    let body = |kind: BodyKind, mass: f64, p: Probe, radius: f64, look: u32| {
        let a = p.inertial(t);
        let mut b = Body::new(kind, mass, 1.).at(
            v4(a.x, 0., -a.y, 0.),
            v4(a.u * m::TAU, 0., -a.v * m::TAU, 0.),
        );
        b.radius = radius;
        b.look = look;
        b
    };
    let star = |x| Probe {
        x,
        y: 0.,
        u: 0.,
        v: 0.,
    };
    let bodies = vec![
        body(BodyKind::Star, 1. - MU, star(SUN), SUN_RADIUS, 0xb117),
        body(BodyKind::Star, MU, star(MOON), MOON_RADIUS, 0xb118),
        body(BodyKind::Ice, 1e-12, f.at(t), 0.003, 0xb119),
    ];
    let laws = Laws {
        relativity: false,
        c: 1.,
        softening: 1e-9,
        collide: Collide::Merge,
        ..Laws::default()
    };
    Input {
        dt: 0.,
        cmds: vec![Cmd::Laws(laws), Cmd::Many(bodies)],
    }
}
impl Desk {
    /// Never fabricate a continuation of a reference that already ended.
    pub fn parallel(&self) -> bool {
        self.twin()
            .is_some_and(|q| q.burn != self.arc().burn && self.time() <= q.duration)
    }
    pub fn sandbox(&self, tier: usize) -> Option<World> {
        let mut w = World::new(scenes::Recipe::new(scenes::find("void")?, 0, 0), tier);
        w.lever = 0.;
        w.rate = 0.025;
        w.pure = false;
        if self.parallel() {
            let other = w.many.fork()?;
            w.twin = Some(other);
            w.many.lines[other].time.step(Turn {
                matter: matter(self.twin()?, self.time()),
                ..Turn::default()
            });
        }
        w.many.cur_mut().step(Turn {
            matter: matter(self.arc(), self.time()),
            ..Turn::default()
        });
        Some(w)
    }
}
