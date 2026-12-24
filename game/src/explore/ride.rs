//! Being one of the animals: the player's wishes become its wishes, and the camera goes after it.
//! For everything around it stays what it is. Its kin run with it, and hunters hunt it.

use super::{Explorer, Steer, beasts::Beasts, level};
use inf_core::{Quat, V3, damp, lerp, m, smoothstep};
use inf_life::{fauna::Role, herd::{Beast, Habit, Mood, Rein}};

/// Somebody lives as one of them for a while.
pub struct Ride {
    pub id: u32, pub kind: usize, pub role: Role, /** Seconds in this body. */ pub since: f64, /** Distance of the camera, as a factor. */ pub far: f64,
    /** The last that was seen of it. */ pub last: Beast, pub habit: Habit, /** Seconds without it. */ pub gone: f64,
    from: (V3, Quat), idle: f64, roll: f64, wide: f64, blocked: f64,
}
/// What the hands want besides the direction.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wish { pub rise: f64, pub act: bool, pub run: bool }

impl Ride {
    pub fn dead(&self) -> bool { self.last.mood == Mood::Dead || self.gone > 0.5 }
}
impl Beasts {
    pub fn mount(&mut self, x: &Explorer, id: u32) -> bool {
        let Some(h) = &self.herd else { return false };
        let Some(b) = h.beasts.iter().find(|b| b.id == id && b.mood != Mood::Dead).copied() else { return false };
        let a = x.land_axes();
        let habit = h.habits[b.kind as usize];
        self.ride = Some(Ride { id, kind: b.kind as usize, role: habit.role, since: 0.0, far: 1.0, last: b, habit, gone: 0.0, from: (x.land_eye(), Quat::from_basis(a[0], a[1], a[2])), idle: 9.0, roll: 0.0, wide: 0.0, blocked: 0.0 });
        true
    }
    /// Gives it back to itself. The traveller stands, or hovers, where the camera was.
    pub fn dismount(&mut self, x: &mut Explorer) {
        self.ride = None;
        if let Some(h) = &mut self.herd { h.rein = None }
        x.mount = None;
    }
    /// Turns what the hands do into what the animal wants.
    pub fn steer(&mut self, x: &mut Explorer, s: &Steer, w: Wish, dt: f64) {
        let (Some(r), Some(h), Some(f)) = (&mut self.ride, &mut self.herd, &mut x.feet) else { return };
        r.since += dt;
        r.idle = if s.look != [0.0; 2] || s.twist != 0.0 { 0.0 } else { r.idle + dt };
        f.turn(-s.look[0] - s.twist);
        f.pitch = (f.pitch + s.look[1]).clamp(-1.25, 1.1);
        r.far = (r.far * m::pow(10.0, -s.zoom)).clamp(0.45, 6.0);
        let go = s.walk[0].hypot(s.walk[1]);
        // Never so tilted that ahead cannot be told from the side.
        let side = f.fwd.cross(f.dir);
        let v = f.fwd * s.walk[1] + side * s.walk[0];
        let to = if go > 0.02 { m::atan2(v.dot(h.north), v.dot(h.east)) } else { r.last.face };
        let aloft = r.last.air > 0.5;
        // Whoever flies goes where it looks. The usual view from behind and above means level.
        let rise = if w.rise != 0.0 { w.rise } else if aloft { let p = f.pitch + LEVEL; if p.abs() < 0.04 { 0.0 } else { (1.5 * p).clamp(-1.0, 1.0) } } else { 0.0 };
        h.rein = Some(Rein { id: r.id, to, go: if go < 0.02 { 0.0 } else if w.run { 1.0 } else { go.min(1.0) }, rise, act: w.act });
    }
    /// Puts the camera behind it.
    pub fn follow(&mut self, x: &mut Explorer, dt: f64) {
        let (Some(r), Some(h), Some(l), Some(feet)) = (&mut self.ride, &self.herd, &x.here.land, &mut x.feet) else { return };
        match h.beasts.iter().find(|b| b.id == r.id) { Some(b) => { r.last = *b; r.gone = 0.0 } None => r.gone += dt }
        let b = &r.last;
        r.habit = h.habits[b.kind as usize];
        let k = r.habit.form;
        let grown = b.grown;
        let up = h.place(b.at);
        let [face, _, _] = h.axes(b);
        let alive = b.mood != Mood::Dead;
        // ---- the view turns after it, unless one looks round ----
        let swift = smoothstep(0.1, 0.7, b.speed / r.habit.run.max(0.1));
        if r.idle > 0.9 && alive && b.speed > 0.05 {
            let d = m::atan2(feet.fwd.cross(face).dot(up), feet.fwd.dot(face));
            // Whoever runs towards the camera wants to see where it came from.
            if d.abs() < 2.2 { feet.turn(d * damp(lerp(0.25, 1.5, swift) * smoothstep(0.9, 2.0, r.idle), dt)) }
            feet.pitch += (-LEVEL - feet.pitch) * damp(if b.air < 0.5 { 0.25 * swift } else { 0.30 }, dt);
        }
        // At first one sees it from a little above, as one sees all of them.
        if r.since < 1.3 && r.idle > 0.2 { feet.pitch += (-LEVEL - feet.pitch) * damp(4.0, dt) }
        // ---- how far behind ----
        let own = k.shoulder() * grown;
        let long = (k.trunk + k.neck + k.head) * grown;
        let want = (1.75 * long + 1.0 * own + 0.25 * k.tail * grown + 0.9 * k.wing * grown * b.air) * r.far * (1.0 + 0.25 * swift) + 0.35;
        r.wide = if r.wide == 0.0 { want } else { r.wide + (want - r.wide) * damp(2.5, dt) };
        let foot = l.radius + h.floor(b) + b.high;
        let aim = up * (foot + lerp(0.95, 0.35, b.fall) * own + 0.35 * k.neck * grown * (1.0 - 0.5 * b.bow.max(0.0))) + face * (0.25 * long);
        let (s, c) = m::sincos(feet.pitch);
        let look = feet.fwd * c + up * s;
        // A trunk between the two brings the camera nearer.
        let mut free = 1.0f64;
        self.posts.between(h.map(aim.norm()), h.map((aim - look * r.wide).norm()), |t, high| if high > 0.8 * own { free = free.min((t - 0.35 / r.wide).max(0.25)) });
        r.blocked += ((1.0 - free) - r.blocked) * damp(if 1.0 - free > r.blocked { 14.0 } else { 2.0 }, dt);
        let mut eye = aim - look * (r.wide * (1.0 - r.blocked));
        let dir = eye.norm();
        let g = level(l, dir, 0.4);
        let low = l.radius + g + (0.30 + 0.25 * own).min(1.0);
        if eye.len() < low { eye = dir * low }
        // ---- which way it is up ----
        let back = (eye - aim).norm();
        let bank = -0.55 * m::atan2(b.turn * b.speed, 9.81 * r.habit.g) * b.air - 0.10 * b.turn.clamp(-1.0, 1.0) * swift * (1.0 - b.air);
        r.roll += (bank - r.roll) * damp(3.0, dt);
        let right = up.cross(back).norm();
        let over = back.cross(right);
        let (s, c) = m::sincos(r.roll);
        let mut a = [right * c + over * s, over * c - right * s, back];
        // From where one stood, into its place.
        let t = smoothstep(0.0, 1.3, r.since);
        if t < 1.0 { eye = r.from.0.lerp(eye, t); let q = r.from.1.slerp(Quat::from_basis(a[0], a[1], a[2]), t); a = [q.rot(V3::X), q.rot(V3::Y), q.rot(V3::Z)] }
        let dir = eye.norm();
        let f = feet.fwd - dir * feet.fwd.dot(dir);
        (feet.dir, feet.fwd, feet.ground) = (dir, f.norm(), level(l, dir, 1.0));
        x.lg = m::log10((eye.len() - l.radius - feet.ground).max(1.7));
        x.mount = Some((eye, a));
    }
    /// Those who are after the one that somebody is, nearest first: where they are, seen from the eye.
    pub fn after_me(&self, x: &Explorer) -> Vec<(V3, f64)> {
        let (Some(r), Some(h), Some(l)) = (&self.ride, &self.herd, &x.here.land) else { return vec![] };
        let me = &r.last;
        let mut v: Vec<(V3, f64)> = h.beasts.iter().filter(|b| b.foe == r.id && b.id != r.id && matches!(b.mood, Mood::Stalk | Mood::Chase) && h.habits[b.kind as usize].role == Role::Hunter).map(|b| (h.place(b.at) * (l.radius + h.floor(b) + 0.5) - x.land_eye(), (b.at[0] - me.at[0]).hypot(b.at[1] - me.at[1]))).collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v
    }
    /// What it has in mind to eat: where, how far, and whether it lies there already.
    pub fn before_me(&self, x: &Explorer) -> Option<(V3, f64, f64, bool)> {
        let (r, h, l) = (self.ride.as_ref()?, self.herd.as_ref()?, x.here.land.as_ref()?);
        let b = h.beasts.iter().find(|b| b.id == r.last.foe && r.role == Role::Hunter)?;
        let k = &h.habits[b.kind as usize].form;
        Some((h.place(b.at) * (l.radius + h.floor(b) + 0.55 * k.shoulder() * b.grown) - x.land_eye(), (b.at[0] - r.last.at[0]).hypot(b.at[1] - r.last.at[1]), 0.6 * (k.shoulder() + k.trunk) * b.grown, b.mood == Mood::Dead))
    }
    /// A sound from its own throat. Its kin come.
    pub fn speak(&mut self) { if let (Some(r), Some(h)) = (&self.ride, &mut self.herd) { h.summon(r.id) } }
}
/// How far below the horizon one looks at it from behind, when it walks or flies level.
const LEVEL: f64 = 0.17;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::explore::{cradle, path::*};
    use inf_life::{fauna::Fauna, herd::{Herd, Posts, Scene}};
    use inf_universe::rules::Rules;
    /// Stands on a living world among animals that have lived for a while.
    fn stand(seed: u64) -> (Explorer, Beasts) {
        let home = cradle(seed, &Rules::home());
        let spot = home.spot.unwrap();
        let x = Explorer::at(&Address { seed, rules: None, path: home, outer: vec![], lg: 0.25, rot: Quat::ID, years: 0.0, age: 0.0, fwd: spot.any_perp(), pitch: 0.0 });
        let l = x.here.land.as_ref().unwrap();
        let f = Fauna::of(l, 1.0, &[6.0, 2.0, 0.5, 0.3]);
        let mut h = Herd::new(l, &f, spot);
        let posts = Posts::default();
        let s = Scene { land: l, fauna: &f, posts: &posts, sun: 0.6, guest: None };
        for _ in 0..40 { h.tend(&s, spot, x.feet.unwrap().fwd) }
        for _ in 0..60 { h.step(&s, 0.05) }
        let mut b = Beasts::default();
        (b.fauna, b.herd) = (Some(Box::new(f)), Some(h));
        (x, b)
    }
    fn live(x: &mut Explorer, b: &mut Beasts, s: &Steer, w: Wish, seconds: f64) {
        for _ in 0..(seconds * 20.0) as usize {
            b.steer(x, s, w, 0.05);
            x.step(0.05, s);
            let (l, f, sun) = (x.here.land.as_ref().unwrap(), b.fauna.as_ref().unwrap(), 0.6);
            b.herd.as_mut().unwrap().step(&Scene { land: l, fauna: f, posts: &b.posts, sun, guest: None }, 0.05);
            b.follow(x, 0.05);
        }
    }
    #[test] fn one_can_be_an_animal_die_and_take_it_back() {
        let (mut x, mut b) = stand(5);
        let h = b.herd.as_ref().unwrap();
        let id = h.beasts.iter().find(|q| h.habits[q.kind as usize].role == Role::Herd && q.grown > 0.9).unwrap().id;
        assert!(b.mount(&x, id));
        let from = b.ride.as_ref().unwrap().last.at;
        let run = Steer { walk: [0.0, 1.0], ..Steer::default() };
        live(&mut x, &mut b, &run, Wish::default(), 5.0);
        let r = b.ride.as_ref().unwrap();
        let far = (r.last.at[0] - from[0]).hypot(r.last.at[1] - from[1]);
        assert!(far > 1.5 * r.habit.run && !r.dead(), "{far} m");
        // The camera stands behind it, upright, above the ground, and looks at it.
        let (eye, a) = x.mount.unwrap();
        let l = x.here.land.as_ref().unwrap();
        let h = b.herd.as_ref().unwrap();
        let v = h.place(r.last.at) * (l.radius + h.floor(&r.last) + 0.8 * r.habit.form.shoulder()) - eye;
        assert!(v.len() > 1.0 && v.len() < 30.0 && v.norm().dot(a[2]) < -0.9, "{} m, {}", v.len(), v.norm().dot(a[2]));
        assert!(eye.len() - l.radius > level(l, eye.norm(), 0.4) + 0.2 && a[1].dot(eye.norm()) > 0.6);
        assert!((a[0].dot(a[1])).abs() < 1e-9 && (a[0].cross(a[1]) - a[2]).len() < 1e-9);
        // It dies. Two seconds earlier it was alive.
        let i = h.beasts.iter().position(|q| q.id == id).unwrap();
        let h = b.herd.as_mut().unwrap();
        (h.beasts[i].mood, h.beasts[i].since) = (Mood::Dead, 0.0);
        live(&mut x, &mut b, &run, Wish::default(), 1.0);
        assert!(b.ride.as_ref().unwrap().dead());
        b.herd.as_mut().unwrap().rewind(2.0);
        b.follow(&mut x, 0.05);
        assert!(!b.ride.as_ref().unwrap().dead());
        live(&mut x, &mut b, &run, Wish::default(), 1.0);
        assert!(!b.ride.as_ref().unwrap().dead() && b.ride.as_ref().unwrap().last.speed > 0.0);
        // Back in one's own body: the eye stays where the camera was.
        let (eye, a) = x.mount.unwrap();
        b.dismount(&mut x);
        assert!((x.land_eye() - eye).len() < 1.0, "{}", (x.land_eye() - eye).len());
        assert!(x.land_axes()[2].dot(a[2]) > 0.95);
    }
    #[test] fn wings_carry() {
        let Some((mut x, mut b, id)) = (3..12).find_map(|s| { let (x, b) = stand(s); let h = b.herd.as_ref().unwrap(); let id = h.beasts.iter().find(|q| h.habits[q.kind as usize].role == Role::Flyer)?.id; Some((x, b, id)) }) else { panic!("nobody flies") };
        assert!(b.mount(&x, id));
        let s = Steer { walk: [0.0, 0.8], ..Steer::default() };
        live(&mut x, &mut b, &s, Wish { rise: 1.0, ..Wish::default() }, 8.0);
        let high = b.ride.as_ref().unwrap().last.high;
        assert!(high > 12.0, "{high} m");
        // Level when one looks level, down when one looks down.
        live(&mut x, &mut b, &s, Wish::default(), 6.0);
        let level = b.ride.as_ref().unwrap().last.high;
        assert!((level - high).abs() < 10.0, "{high} m, then {level} m");
        x.feet.as_mut().unwrap().pitch = -0.8;
        live(&mut x, &mut b, &s, Wish::default(), 1.5);
        assert!(b.ride.as_ref().unwrap().last.high < level - 2.0);
    }
}
