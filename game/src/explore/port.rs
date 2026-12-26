//! Local meshes on the survey grid. X goes towards the pier, Y is up,
//! Z seawards. The arch is clear to the same height tested by the boat.
use crate::tide::{
    ARCH, BRIDGE, Coast, DRAUGHT, HEIGHT, LENS, PIER, Shore, chart::CACHE, voyage::Leg,
    watch::Watch,
};
use inf_core::{
    Quat, V3,
    mesh::{Mesh, Paint, Prop, f16},
    v3,
};
use inf_renderer::{
    Renderer,
    wild::{Set, WildView},
};

const BASE: u64 = CACHE << 8;
const CHALK: [f64; 3] = [0.79, 0.70, 0.53];
const SLATE: [f64; 3] = [0.06, 0.098, 0.14];
const RED: [f64; 3] = [0.61, 0.122, 0.052];
const GOLD: [f64; 3] = [0.98, 0.55, 0.13];

fn beam(m: &mut Mesh, a: V3, b: V3, r: f64, paint: Paint) {
    m.tube(a, b, r, r, 8, paint, paint);
}

fn tower() -> Mesh {
    let mut m = Mesh::default();
    let white = Paint::of(CHALK);
    let red = Paint::of(RED);
    let dark = Paint::of(SLATE);
    for (l, h, ra, rb, tint) in [
        (-18., 3., 11., 10., dark),
        (3., 4., 10., 10., white),
        (4., 8., 9., 7., dark),
        (8., 18., 7., 5.7, white),
        (18., 26., 5.7, 4.66, red),
        (26., 34., 4.66, 3.62, white),
        (34., 36., 4., 6., dark),
        (36., 37., 6., 6., white),
        (
            37.,
            42.,
            3.7,
            3.7,
            Paint {
                glow: 1.,
                ..Paint::of(GOLD)
            },
        ),
        (42., 43., 4.6, 4.6, dark),
        (43., 46., 4.6, 0.3, red),
        (46., 49., 0.25, 0.15, dark),
    ] {
        m.tube(V3::Y * l, V3::Y * h, ra, rb, 16, tint, tint);
    }
    for i in 0..8 {
        let q = Quat::axis_angle(V3::Y, f64::from(i) * inf_core::m::TAU / 8.).rot(V3::Z);
        beam(
            &mut m,
            q * 3.8 + V3::Y * 37.,
            q * 3.8 + V3::Y * 42.,
            0.24,
            dark,
        );
    }
    for i in 0..5 {
        let y = 9. + 5. * f64::from(i);
        m.block(v3(0., y, 8. - 0.132 * y), v3(0.9, 1.25, 0.4), true, dark);
    }
    m
}
fn bridge() -> Mesh {
    let mut m = Mesh::default();
    let white = Paint::of(CHALK);
    let stone = Paint::of(SLATE);
    let paint = Paint::of(RED);
    for side in [-1., 1.] {
        let z = side * 15.;
        m.block(v3(0., -5., z), v3(4.5, 15.0, 4.), true, stone);
        m.block(v3(0., 14., z), v3(3., 7., 3.), true, white);
        m.block(v3(0., 21., z), v3(3.8, 1.4, 3.8), true, paint);
        m.tube(v3(0., 22., z), v3(0., 25., z), 5., 0.4, 4, paint, paint);
        for x in [-2.3, 2.3] {
            beam(&mut m, v3(x, 20., z), v3(x, 10., 0.), 0.37, white);
            beam(&mut m, v3(x, 20., z), v3(x, 10., z * 1.9), 0.37, white);
        }
    }
    for z in [-15., 15.] {
        m.block(v3(0., BRIDGE + 1.2, z), v3(3., 1.2, 15.), true, white);
    }
    for x in [-2.7, 2.7] {
        m.block(v3(x, BRIDGE + 2.9, 0.), v3(0.28, 0.55, 30.), true, paint)
    }
    m
}
fn quay() -> Mesh {
    let mut m = Mesh::default();
    let paint = Paint::of(CHALK);
    for z in [-4., -16., -28., -40., -52.] {
        for x in [-5., 5.] {
            beam(&mut m, v3(x, -15., z), v3(x, 14., z), 1.1, paint);
        }
    }
    m.block(v3(0., 10., -28.), v3(5.5, 1., 28.), true, Paint::of(SLATE));
    for z in [-24., -42.] {
        m.block(v3(0., 15., z), v3(5.4, 4., 6.), true, paint);
        m.block(v3(0., 19., z), v3(6., 1., 7.), true, Paint::of(RED));
    }
    m
}
fn skiff() -> Mesh {
    let mut m = Mesh::default();
    let coral = Paint::of(RED);
    let white = Paint::of(CHALK);
    m.block(
        v3(0., (0.5 - DRAUGHT) * 0.5, 0.),
        v3(4., (DRAUGHT + 0.5) * 0.5, 1.5),
        true,
        coral,
    );
    m.block(v3(-1., 0.9, 0.), v3(1.6, 0.62, 1.3), true, white);
    m.block(v3(-1., HEIGHT - 0.15, 0.), v3(2., 0.15, 1.7), true, coral);
    m.tri(
        [v3(3.9, 0.5, 1.5), v3(6., 0.5, 0.), v3(3.9, 0.5, -1.5)],
        V3::Y,
        white,
    );
    m
}

const BUILD: [fn() -> Mesh; 4] = [tower, bridge, quay, skiff];

#[derive(Default)]
pub(crate) struct Port {
    items: Vec<Prop>,
    sets: Vec<Set>,
}
/// One scene in a planet-fixed frame. Both the overhead chart and the
/// surface camera use these meshes and subtract the eye in double precision.
struct Builder<'a> {
    r: &'a mut Renderer,
    eye: V3,
    site: Shore,
    items: &'a mut Vec<Prop>,
    sets: &'a mut Vec<Set>,
}
impl Builder<'_> {
    fn frame(&self) -> Quat {
        Quat::from_basis(self.site.along, self.site.up, -self.site.inland)
    }
    fn place(&mut self, i: usize, n: V3, level: f64, rot: Quat, power: f64) {
        let mesh = BASE + i as u64;
        if !self.r.land.wild.has(mesh) {
            self.r.land.wild.add(&self.r.gpu, mesh, &BUILD[i]());
        }
        let mut prop = Prop::new(
            n * (self.site.radius + level) - self.eye,
            rot,
            v3(1., 1., 1.),
            [128, 128, 128, 255],
        );
        prop.size[3] = f16(power);
        self.sets.push(Set {
            mesh,
            from: self.items.len() as u32,
            many: 1,
        });
        self.items.push(prop);
    }
    fn harbor(&mut self, base: f64, lit: bool) {
        let frame = self.frame();
        self.place(
            0,
            self.site.station(0),
            base,
            frame,
            if lit { 12. } else { 0. },
        );
        self.place(1, self.site.station(ARCH), 0., frame, 0.);
        self.place(2, self.site.station(PIER), 0., frame, 0.);
    }
}

/// Keep the surface observer outside a conservative cylindrical envelope
/// around the masonry. Directions always stay on the planet's unit sphere.
pub(super) fn keep_out(f: &mut super::ground::Feet, land: &inf_universe::planet::Land, h: f64) {
    if h > 90. {
        return;
    }
    let site = Shore::new(land.radius);
    let center = site.station(0);
    let radial = f.dir - center * f.dir.dot(center);
    if f.dir.dot(center) < 0. || radial.len() * land.radius > 11.8 {
        return;
    }
    if f.ground + h > land.height(center, 1.) + 50. {
        return;
    }
    let away = if radial.len2() > 1e-21 {
        radial.norm()
    } else {
        -site.inland
    };
    f.dir = (center + away * (11.81 / site.radius)).norm();
    f.fwd = (f.fwd - f.dir * f.fwd.dot(f.dir)).norm();
}

/// Drawn only in a close visit to the survey planet. The moored boat
/// continues to follow the same changing ocean as the observer's feet.
pub(super) fn visit(
    r: &mut Renderer,
    x: &super::Explorer,
    items: &mut Vec<Prop>,
    sets: &mut Vec<Set>,
    field: inf_universe::tide::Field,
    lit: bool,
) {
    let Some(l) = &x.here.land else { return };
    let site = Shore::new(l.radius);
    let eye = x.land_eye();
    if (eye - site.up * site.radius).len() > 2600. {
        return;
    }
    let mut builder = Builder {
        r,
        eye,
        site,
        items,
        sets,
    };
    let base = site.station(0);
    builder.harbor(l.height(base, 1.), lit);
    // Tie up just outside the tower's foundation.
    let n = site.dir(-180., -19.);
    let y = field.height(n).max(l.height(n, 1.) + DRAUGHT);
    builder.place(
        3,
        n,
        y,
        builder.frame() * Quat::axis_angle(V3::Y, inf_core::m::PI),
        0.,
    );
}

impl Port {
    pub fn arrange(&mut self, r: &mut Renderer, eye: V3, c: &Coast, w: Watch) {
        self.items.clear();
        self.sets.clear();
        let mut builder = Builder {
            r,
            eye,
            site: c.shore,
            items: &mut self.items,
            sets: &mut self.sets,
        };
        builder.harbor(c.heights[0], w.finished());
        let frame = builder.frame();
        let trip = w.trip();
        let (n, pt) = if trip.leg == Leg::Walk {
            (c.normals[LENS], c.sample(w.now(), LENS))
        } else {
            (trip.leg.normal(c, w.step()), w.position(c).point)
        };
        let heading = if trip.leg == Leg::Return {
            frame * Quat::axis_angle(V3::Y, inf_core::m::PI)
        } else {
            frame
        };
        builder.place(3, n, pt.water.max(pt.bed + DRAUGHT), heading, 0.);
    }
    pub fn view(&self) -> WildView<'_> {
        WildView {
            items: &self.items,
            sets: &self.sets,
            casts: [None; 2],
            side: 0,
            turf: &[],
            blade: [0; 2],
            far: 0.,
            lush: 0.,
            wind: V3::X,
            storm: 0.,
            herd: None,
            open: None,
            streets: None,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sound_meshes_and_roof_at_clearance_height() {
        for make in BUILD {
            let m = make();
            assert!(m.sound() && m.tris() > 12);
        }
        let b = bridge();
        let under = b
            .verts
            .iter()
            .map(|v| v.at())
            .filter(|v| v.z.abs() < 10.)
            .map(|p| p.y)
            .fold(f64::INFINITY, f64::min);
        assert!((under - BRIDGE).abs() < 0.002);
        let boat = skiff();
        let roof = boat
            .verts
            .iter()
            .map(|v| v.at().y)
            .fold(f64::NEG_INFINITY, f64::max);
        let keel = boat
            .verts
            .iter()
            .map(|v| v.at().y)
            .fold(f64::INFINITY, f64::min);
        assert!((roof - HEIGHT).abs() < 0.002);
        assert!((keel + DRAUGHT).abs() < 0.002);
    }
}

#[cfg(test)]
mod visits {
    use super::*;
    use crate::{explore::Explorer, tide::years};
    #[test]
    fn arrival_sees_the_tower_and_tracks_the_chart_on_both_sides_of_dusk() {
        let c = Coast::new().unwrap();
        let mut heights = Vec::new();
        for tick in [3104, 4 * 570, 3104] {
            let a = c.shore.approach(years(tick));
            assert!(a.sane());
            let e = Explorer::at(&a);
            let mut f = e.feet.unwrap();
            let wave = c.at(tick).tide.height(f.dir);
            assert!((wave - f.ground).abs() < 1e-6);
            heights.push(wave);
            let axes = e.land_axes();
            for h in [4., 49.] {
                let ray = c.normals[0] * (c.land.radius + c.heights[0] + h) - e.land_eye();
                assert!(ray.dot(axes[2]) < 0.);
                assert!(ray.dot(axes[0]).abs() < -ray.dot(axes[2]) * 0.08);
                assert!(ray.dot(axes[1]).abs() < -ray.dot(axes[2]) * 0.53);
            }
            f.dir = c.normals[0];
            keep_out(&mut f, &c.land, 1.7);
            assert!((f.dir - c.normals[0]).len() * c.land.radius > 11.8);
            assert!(f.fwd.dot(f.dir).abs() < 1e-9)
        }
        assert_eq!(heights[0], heights[2]);
        assert!(heights[0] - heights[1] > 4.);
    }
}
