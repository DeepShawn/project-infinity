//! The last few kilometres above a settlement, and the streets themselves.

use super::{Explorer, beasts, folk::Folk, wild::seen};
use inf_core::{
    Quat, V3, hash,
    mesh::{Prop, f16},
    smoothstep,
};
use inf_life::town::record::Record;
use inf_life::{
    folk::History,
    herd::{Herd, Posts},
    town::{
        self, House, Town,
        walkers::{self, Walker},
    },
};
use inf_renderer::{
    Renderer,
    wild::{Set, Streets},
};

/// The keys are reused when changing towns. A visit never adds another city's worth of
/// architectural meshes to the GPU cache.
const KINDS: usize = 2 * House::ALL.len();
fn key(i: usize) -> u64 {
    hash::seed(0x7374_7265_6574, i as u64)
}
pub(super) fn walker_key(detail: bool) -> u64 {
    key(KINDS + detail as usize)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Building(usize),
    Person(u64),
}

pub struct Visit {
    pub place: usize,
    pub centre: V3,
    pub frame: Quat,
    pub plan: Town,
    pub walkers: Vec<Walker>,
    pub clock: f64,
    pub record: Record,
    pub other: Option<Record>,
    key: (usize, u32),
    last: Option<V3>,
}

impl Visit {
    /// Only prepare a site in walking or low flying distance. No town on the far side
    /// of the planet can change the terrain being streamed here.
    pub fn nearby(x: &Explorer, folk: &Folk) -> Option<usize> {
        let l = x.here.land.as_ref()?;
        let f = x.feet?;
        if l.seed != folk.world() || x.lg > 4.1 {
            return None;
        }
        let d = x.here.path.spot.filter(|_| x.landing).unwrap_or(f.dir);
        let i = folk.near(d)?;
        let at = folk.tale.as_ref()?.places[i].dir;
        ((at - d).len() * l.radius < 4500.0).then_some(i)
    }

    /// Returns whether the ground workers need to see the new foundations.
    pub fn begin(x: &mut Explorer, folk: &Folk, place: usize, r: &mut Renderer) -> (Self, bool) {
        let t = folk.tale.as_ref().unwrap();
        let p = &t.places[place];
        let l = x.here.land.as_mut().unwrap();
        let regrade = l.sites.first().is_none_or(|s| s.dir != p.dir);
        if regrade {
            l.sites.clear();
            l.level(p.dir, town::SITE);
            r.land.regrade(l.seed, p.dir, l.radius, 3.0 * town::SITE);
        }
        let centre = p.dir * (l.radius + l.sites[0].height);
        let frame = town::orientation(p.dir, p.seed);
        for detail in [false, true] {
            for h in House::ALL {
                r.land.wild.add(&r.gpu, key(2 * h as usize + detail as usize), &h.mesh(p.seed, detail));
            }
            if !r.land.wild.has(walker_key(detail)) {
                r.land.wild.add(&r.gpu, walker_key(detail), &walkers::mesh(detail))
            }
        }
        let plan = Town::at(t, place, folk.year()).unwrap();
        let key = (History::step(folk.year()), folk.edition());
        let record = Record::new(t, place).unwrap();
        let other = folk.before.as_ref().and_then(|b| Record::new(b, place));
        (Self { place, centre, frame, plan, record, other, clock: 0.0, last: None, key, walkers: vec![] }, regrade)
    }

    pub fn refresh(&mut self, folk: &Folk) -> bool {
        let key = (History::step(folk.year()), folk.edition());
        if key == self.key {
            return false;
        }
        if key.1 != self.key.1
            && let Some(t) = &folk.tale
        {
            self.record = Record::new(t, self.place).unwrap();
            self.other = folk.before.as_ref().and_then(|b| Record::new(b, self.place));
        }
        self.key = key;
        let Some(plan) = folk.tale.as_ref().and_then(|h| Town::at(h, self.place, folk.year())) else { return false };
        if plan == self.plan {
            return false;
        }
        self.plan = plan;
        true
    }

    pub fn local(&self, at: V3) -> V3 {
        self.frame.conj().rot(at - self.centre)
    }
    pub fn cleared(&self, at: V3) -> bool {
        let r = self.plan.radius;
        r > 0.0 && (at - self.centre).len2() < (r + 2.0) * (r + 2.0)
    }
    pub fn world(&self, at: V3) -> V3 {
        self.centre + self.frame.rot(at)
    }
    pub fn distance(&self, x: &Explorer) -> f64 {
        x.feet.map_or(f64::INFINITY, |f| (f.dir - self.centre.norm()).len() * self.centre.len())
    }
    pub fn nearby_eye(&self, x: &Explorer) -> bool {
        x.lg < 2.8 && x.lg > -0.35 && !x.landing && self.distance(x) <= self.plan.radius.max(24.0) + 12.0
    }
    pub fn streets(&self) -> Option<Streets> {
        (self.plan.radius > 0.0).then(|| Streets {
            centre: self.centre,
            x: self.frame.rot(V3::X),
            z: self.frame.rot(V3::Z),
            first: town::FIRST,
            pitch: town::PITCH,
            radius: self.plan.radius,
            age: self.plan.age,
        })
    }

    /// A finger first touches the nearest visible wall or person. The same coordinates
    /// are used to keep the eye on the street, even if a century passed since the last step.
    pub fn pick(&self, eye: V3, dir: V3, slack: f64) -> Option<(Subject, f64)> {
        let (eye, dir) = (self.local(eye), self.frame.conj().rot(dir));
        let plots = self.plan.plots.iter().enumerate().filter_map(|(i, p)| {
            let d = p.hit(eye, dir)?;
            (d < 220.0).then_some((Subject::Building(i), d))
        });
        let people = self.walkers.iter().filter_map(|w| {
            let c = w.at + V3::Y * (0.98 * w.height) - eye;
            let d = c.dot(dir);
            let q = c - dir * d;
            let high = (q.y.abs() - 0.60 * w.height).max(0.0);
            let width = (slack * d).clamp(0.30, 0.78);
            (d > 0.0 && d < 55.0 && q.x * q.x + q.z * q.z + high * high <= width * width).then_some((Subject::Person(w.seed), d))
        });
        plots.chain(people).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub fn settle(&mut self, x: &mut Explorer) {
        let height = x.d().max(1.62);
        if x.landing || height > 64.0 || x.stoop() > 0.0 || x.mount.is_some() || self.distance(x) > town::SITE + 5.0 {
            self.last = None;
            self.walkers.clear();
            return;
        }
        let p = self.local(x.land_eye());
        let to = if let Some(last) = self.last
            && (last - p).len() < 24.0
        {
            self.plan.walk(last, p)
        } else {
            self.plan.clear(p, 0.31)
        };
        self.last = Some(to);
        if (to - p).len2() > 1e-12
            && let Some(f) = &mut x.feet
        {
            f.dir = self.world(to).norm();
            f.fwd = (f.fwd - f.dir * f.dir.dot(f.fwd)).norm();
        }
        // The crystal can always be reached, even on a narrow street.
        if let Some(s) = &mut x.seed {
            let p = self.local(s.at);
            let mut to = self.plan.clear(p, 0.95);
            if self.plan.radius > 0.0 && to.x.hypot(to.z) < self.plan.radius {
                to.y = 0.24
            }
            if (p - to).len2() > 1e-12 {
                s.at = self.world(to)
            }
        }
        let night = beasts::sun_of(x).dot(self.centre.norm()) < -0.04;
        self.walkers = self.plan.walkers(self.clock, night);
    }

    /// Animal paths must account for walls, just as they account for trunks.
    pub fn posts(&self, herd: &Herd, posts: &mut Posts) {
        for p in &self.plan.plots {
            let c = self.world(p.at).norm();
            if (c - herd.dir).len() * herd.radius > inf_life::herd::NEAR {
                continue;
            }
            let h = p.bounds();
            posts.put(herd.map(c), h.x.max(h.z), 0.0);
        }
    }

    /// Cull, choose detail and append to the same instance stream as plants and rocks.
    /// For a shadow, 'origin' is the centre of the shadow map instead of the camera.
    pub fn draw(
        &self,
        items: &mut Vec<Prop>,
        sets: &mut Vec<Set>,
        origin: V3,
        reach: f64,
        detail: f64,
        view: Option<([V3; 3], [f64; 2])>,
    ) {
        if self.plan.radius <= 0.0 || (self.centre - origin).len() > reach + town::SITE + 60.0 {
            return;
        }
        let mut buckets: [Vec<Prop>; KINDS] = Default::default();
        for p in &self.plan.plots {
            let q = self.world(p.at) - origin;
            let h = p.bounds();
            let mid = q + self.frame.rot(V3::Y) * (h.y * 0.5);
            let radius = 0.5 * h.y + h.x + 1.4;
            let distance = mid.len();
            if distance > reach + radius {
                continue;
            }
            if let Some((a, t)) = view
                && !seen(mid, radius, &a, &t)
            {
                continue;
            }
            let fine = distance < detail * (45.0 + 2.8 * h.y);
            let fade = if view.is_some() { 1.0 - smoothstep(0.83, 1.0, distance / reach) } else { 1.0 };
            if fade < 0.01 {
                continue;
            }
            let [r, g, b] = p.tint;
            let mut item = Prop::new(q, self.frame * p.turn, p.scale, [r, g, b, (255.0 * fade) as u8]);
            item.size[3] = f16(p.light);
            buckets[2 * p.house as usize + fine as usize].push(item);
        }
        for (i, v) in buckets.into_iter().enumerate().filter(|(_, v)| !v.is_empty()) {
            sets.push(Set { mesh: key(i), from: items.len() as u32, many: v.len() as u32 });
            items.extend(v);
        }
    }
}
