//! The body of an animal: bones, skin and gait, all worked out from its form.
//!
//! Forward is x, up is y, right is z; the ground is at y = 0. A body is one skin drawn over a chain
//! of bones from tail to snout, with legs, wings, ears and horns added. How it moves is not
//! recorded anywhere either: stride and rhythm follow from speed, leg length and gravity, feet stay
//! where they were set down, and knees go where they must.

use crate::fauna::{Form, Role, Species};
use inf_core::{Quat, V3, clamp01, lerp, m, mesh::{Mesh, Paint}, smoothstep, v3};

/// Bones of the trunk come first, in this order.
pub const RUMP: usize = 0; pub const CHEST: usize = 1; pub const NECK: usize = 2; pub const NAPE: usize = 3; pub const HEAD: usize = 4; pub const TAIL: usize = 5; pub const TIP: usize = 6;
/// Most bones a body can have.
pub const BONES: usize = 35;
/// What a piece of skin is made of.
pub mod part { pub const HIDE: i8 = 0; pub const EYE: i8 = 1; pub const HORN: i8 = 2; pub const WING: i8 = 3; pub const EAR: i8 = 4; }
pub const LODS: usize = 4;

#[derive(Clone, Copy, Debug)]
pub struct Bone { pub parent: usize, /** Its joint, at rest. */ pub at: V3 }
#[derive(Clone, Copy, Debug)]
pub struct Leg { pub hip: V3, pub foot: V3, /** Lengths above and below the knee. */ pub a: f64, pub b: f64, /** Where the knee points. */ pub pole: V3, /** The bone it hangs on, and the first of its own three. */ pub root: usize, pub bone: usize, /** When it is set down, in parts of a stride: walking, trotting, running. */ pub beat: [f64; 3] }
#[derive(Clone, Copy, Debug)]
pub struct Wing { pub bone: usize, pub side: f64, pub joint: V3, pub elbow: V3, pub tip: V3 }
/// The skeleton at rest.
#[derive(Clone, Debug)]
pub struct Frame { pub form: Form, pub role: Role, pub bones: Vec<Bone>, pub legs: Vec<Leg>, pub wings: Vec<Wing>, spine: [Node; 13], /** Direction of the neck and of the head at rest. */ neck: f64, nose: f64 }
#[derive(Clone, Copy, Debug)]
struct Node { p: V3, /** Radii upwards and sideways. */ y: f64, z: f64 }

fn dir(a: f64) -> V3 { let (s, c) = m::sincos(a); v3(c, s, 0.0) }
/// Where the knee is if a leg of these lengths stretches from hip to foot; and the foot, if it was out of reach.
fn knee(hip: V3, foot: V3, a: f64, b: f64, pole: V3) -> (V3, V3) {
    let d = foot - hip;
    let u = if d.len2() > 1e-18 { d.norm() } else { V3::Y * -1.0 };
    let l = d.len().clamp((a - b).abs() * 1.02 + 1e-6, 0.999 * (a + b));
    let x = (a * a - b * b + l * l) / (2.0 * l);
    let y = (a * a - x * x).max(0.0).sqrt();
    let p = pole - u * pole.dot(u);
    let p = if p.len2() > 1e-12 { p.norm() } else { u.any_perp() };
    (hip + u * x + p * y, hip + u * l)
}
/// A frame along `u` whose second direction leans towards `p`.
fn frame(u: V3, p: V3) -> Quat { let w = u.cross(p); let w = if w.len2() > 1e-12 { w.norm() } else { u.any_perp() }; Quat::from_basis(u, w.cross(u), w) }

impl Frame {
    pub fn new(f: &Form, role: Role) -> Frame {
        let (t, r, h) = (f.trunk, f.girth, f.head);
        let mid = f.leg + 0.3 * r;
        // On two legs the trunk leans back until the tail can hold the balance.
        let two = f.pairs == 1;
        let lean = if two { lerp(1.02, 0.30, smoothstep(0.1, 1.1, f.tail / t)) } else { m::asin(f.slope.clamp(-0.9, 0.9)) };
        let along = dir(lean);
        let hips = v3(0.0, mid, 0.0);
        let (rump, chest) = if two { (hips - along * (0.30 * t), hips + along * (0.55 * t)) } else { (hips - v3(0.5 * t - 0.45 * r, 0.0, 0.0), hips - v3(0.5 * t - 0.45 * r, 0.0, 0.0) + along * (t - 0.9 * r).max(0.3 * t)) };
        let body = |k: f64| rump + (chest - rump) * k;
        let carry = f.carry.min(1.3);
        let base = chest + along * (0.30 * r) + dir(lean + 0.5 * m::PI) * (0.30 * r);
        let nm = base + dir(carry - 0.22) * (0.5 * f.neck);
        let nt = nm + dir(carry + 0.12) * (0.5 * f.neck);
        let nose = -0.22;
        let look = dir(nose);
        let hc = nt + (look + dir(carry) * 0.5) * (0.55 * h);
        let drop = lerp(-0.95, -0.15, smoothstep(0.2, 1.2, f.tail / t)) + 0.4 * lean;
        let back = |a: f64| { let d = dir(a); v3(-d.x, d.y, 0.0) };
        let tb = rump - along * (0.62 * r);
        let (tm, te) = (tb + back(drop) * (0.5 * f.tail), tb + back(drop) * (0.5 * f.tail) + back(drop * 0.55) * (0.5 * f.tail));
        let n = |p: V3, y: f64, z: f64| Node { p, y, z };
        let nk = lerp(0.40 * r, 0.62 * h, 0.55);
        let spine = [
            n(te, 0.05 * r, 0.05 * r), n(tm, 0.13 * r, 0.12 * r), n(tb, 0.36 * r, 0.32 * r), n(rump, 0.84 * r, 0.78 * r), n(body(0.5) - V3::Y * (0.05 * r), 0.98 * r, 0.90 * r), n(chest, 1.0 * r, 0.82 * r),
            n(base, 0.60 * r, 0.50 * r), n(nm, nk, 0.88 * nk), n(nt, 0.66 * h, 0.60 * h), n(hc, h, 0.88 * h), n(hc + look * (0.35 * h + 0.45 * f.snout), 0.62 * h, 0.55 * h), n(hc + look * (0.35 * h + f.snout), 0.38 * h, 0.36 * h), n(hc + look * (0.45 * h + 1.04 * f.snout), 0.06 * h, 0.06 * h),
        ];
        let b = |parent: usize, at: V3| Bone { parent, at };
        let mut bones = vec![b(usize::MAX, if two { hips } else { rump }), b(RUMP, body(0.5)), b(CHEST, base), b(NECK, nm), b(NAPE, nt), b(RUMP, tb), b(TAIL, tm)];
        let mut legs = vec![];
        for k in 0..f.pairs {
            // From hind to fore.
            let u = if f.pairs > 1 { k as f64 / (f.pairs - 1) as f64 } else { 0.0 };
            let c = if two { hips } else { body(lerp(0.02, 0.98, u)) };
            for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
                let hip = c + v3(0.0, -0.30 * r, side * 0.56 * r);
                let foot = v3(hip.x + if two { 0.12 * f.trunk } else { 0.0 }, 0.0, hip.z + side * 0.85 * f.sprawl * f.leg);
                let l = (foot - hip).len();
                // Small beasts crouch, large ones stand straight.
                let bent = lerp(1.13, 1.035, smoothstep(-1.0, 7.0, m::ln(f.mass))) + 0.08 * f.sprawl;
                let fore = if two || u < 0.5 { 1.0 } else if u > 0.5 { -1.0 } else { 0.2 * side };
                let pole = v3(fore * (1.0 - 0.8 * f.sprawl), 1.1 * f.sprawl, side * (0.10 + 0.6 * f.sprawl)).norm();
                let bone = bones.len();
                let (a, bb) = (0.53 * l * bent, 0.47 * l * bent);
                let root = if two || u < 0.5 { RUMP } else { CHEST };
                let kn = knee(hip, foot, a, bb, pole).0;
                bones.extend([b(root, hip), b(bone, kn), b(bone + 1, foot)]);
                // Beasts on four legs change their gait with their speed, those on more keep to threes.
                let s = i as f64;
                let beat = match f.pairs {
                    1 => [0.5 * s, 0.5 * s, 0.5 * s],
                    2 => if k == 0 { [0.5 * s, 0.5 * s, 0.13 * s] } else { [0.25 + 0.5 * s, 0.5 + 0.5 * s, 0.52 + 0.13 * s] },
                    _ => { let v = 0.5 * ((k + i) % 2) as f64 + 0.05 * k as f64; [v; 3] }
                };
                legs.push(Leg { hip, foot, a, b: bb, pole, root, bone, beat });
            }
        }
        let mut wings = vec![];
        if f.wing > 0.0 {
            for side in [-1.0, 1.0] {
                let joint = chest + v3(-0.10 * t, 0.62 * r, side * 0.42 * r);
                let elbow = joint + v3(0.10 * f.chord, 0.04 * f.wing, side * 0.42 * f.wing);
                let tip = elbow + v3(-0.42 * f.chord, 0.0, side * 0.58 * f.wing);
                let bone = bones.len();
                bones.extend([b(CHEST, joint), b(bone, elbow)]);
                wings.push(Wing { bone, side, joint, elbow, tip });
            }
        }
        Frame { form: *f, role, bones, legs, wings, spine, neck: carry, nose }
    }
    /// Height of its back, and how far it reaches in any direction from the point it stands on.
    pub fn size(&self) -> (f64, f64) { let s = &self.spine; (s.iter().map(|n| n.p.y + n.y).fold(0.0, f64::max), s.iter().map(|n| n.p.len() + n.y).fold(self.form.wing, f64::max)) }
    pub fn eyes(&self) -> V3 { self.spine[9].p }
}

/// How a body moves at a speed: length of a stride, the part of it a foot stays down, and which gait, 0 to 2.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait { pub stride: f64, pub duty: f64, pub kind: f64 }
/// Bodies move alike when their speeds squared, over leg length and gravity, are alike.
pub fn gait(f: &Form, speed: f64, g: f64) -> Gait {
    let froude = speed * speed / (9.81 * g * f.leg).max(1e-9);
    let stride = f.leg * (2.3 * m::pow(froude, 0.30)).clamp(0.35, 9.0);
    let duty = lerp(0.68, 0.26, smoothstep(0.1, 7.0, froude));
    Gait { stride, duty: duty.min(1.15 * f.leg / stride), kind: smoothstep(0.35, 0.8, froude) + smoothstep(2.4, 4.0, froude) }
}

/// What a body is doing just now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Act {
    /// Metres per second, and radians per second to the right.
    pub speed: f64, pub turn: f64,
    /// How many strides it has made; its fraction says where each foot is.
    pub phase: f64,
    /// 1: the mouth is at the ground, -1: stretched up as far as it goes.
    pub bow: f64,
    /// Where it looks: to the right and up, radians.
    pub gaze: [f64; 2],
    /// 1: lying down.
    pub rest: f64,
    /// 1: fallen on its side.
    pub fall: f64,
    /// 1: in the air. How many wing beats it has made, and how strong they are; leaning into a bend to the right, and rising.
    pub air: f64, pub flap: f64, pub beat: f64, pub bank: f64, pub climb: f64,
    /// How the ground rises to the front and to the right.
    pub tilt: [f64; 2],
    /// Seconds, for breath and tail.
    pub time: f64,
}
/// Two vectors for every bone: a rotation, then how far it moves what is attached to it, and a scale.
pub type Pose = Vec<[f32; 4]>;

impl Frame {
    /// Works out where every bone is.
    pub fn pose(&self, a: &Act, g: f64, out: &mut Pose) {
        let f = &self.form;
        let go = gait(f, a.speed, g);
        let moving = smoothstep(0.02, 0.25, a.speed / (9.81 * g * f.leg).sqrt()) * (1.0 - a.air);
        let phase = a.phase.rem_euclid(1.0);
        let (sy, cy) = m::sincos(m::TAU * phase);
        let y = |t: f64| Quat::axis_angle(V3::Y, -t);
        let z = |t: f64| Quat::axis_angle(V3::Z, t);
        let x = |t: f64| Quat::axis_angle(V3::X, t);
        // ---- trunk ----
        let bound = clamp01(go.kind - 1.0) * moving;
        let bob = moving * go.stride * (0.012 + 0.020 * bound) * m::cos(2.0 * m::TAU * phase * if bound > 0.5 { 0.5 } else { 1.0 });
        let breath = 0.012 * m::sin(a.time * 2.2 * m::pow(f.mass.max(0.01), -0.22) + f.mass);
        let lie = smoothstep(0.0, 1.0, a.rest);
        let fall = smoothstep(0.0, 1.0, a.fall);
        let sink = lie * (f.leg - 0.15 * f.girth).max(0.0) * (1.0 - fall) + fall * (self.bones[RUMP].at.y - 0.80 * f.girth);
        let level = 1.0 - a.air;
        let mut q = [Quat::ID; BONES];
        let mut p = [V3::ZERO; BONES];
        let mut scale = [1.0; BONES];
        let n = self.bones.len();
        let up = m::atan2(a.tilt[0], 1.0) * 0.8 * level + 0.07 * bound * sy + if f.pairs == 1 { a.air * -0.75 * self.lean() } else { 0.0 };
        // Whose neck is too short to graze bends its forelegs, or on two legs leans forward.
        let face = 0.95 * (0.35 * f.head + f.snout);
        let high = self.spine[6].p.y;
        let gap = (high - 0.95 * f.neck - face).max(0.0) * a.bow.max(0.0);
        let kneel = if gap > 0.0 { m::asin((gap / (if f.pairs == 1 { 0.75 } else { 0.9 } * f.trunk)).min(if f.pairs == 1 { 0.95 } else { 0.55 })) } else { 0.0 };
        q[RUMP] = z(up - kneel + a.climb) * x(-m::atan2(a.tilt[1], 1.0) * 0.55 * level + a.bank + 1.42 * fall);
        p[RUMP] = self.bones[RUMP].at + V3::Y * (bob - sink);
        let bend = clamp(a.turn, 1.5);
        let hang = |q: &mut [Quat; BONES], p: &mut [V3; BONES], i: usize, r: Quat| { let k = self.bones[i].parent; q[i] = (q[k] * r).norm(); p[i] = p[k] + q[k].rot(self.bones[i].at - self.bones[k].at) };
        hang(&mut q, &mut p, CHEST, z(-0.10 * bound * cy) * y(0.16 * bend));
        // ---- neck and head ----
        // Down to the ground, or up into the leaves.
        // How far a curved neck has to turn until the mouth is down.
        let deep = if a.bow > 0.0 {
            let (mut lo, mut hi) = (-2.7, 0.0);
            for _ in 0..12 { let t = 0.5 * (lo + hi); if 0.5 * f.neck * (m::sin(self.neck + 0.62 * t) + m::sin(self.neck + t)) > face - high + gap { hi = t } else { lo = t } }
            self.neck + hi
        } else { self.neck };
        let to = if a.bow >= 0.0 { lerp(self.neck, deep.min(self.neck), a.bow) } else { lerp(self.neck, 1.38, -a.bow) };
        let d = to - self.neck - up * 0.6 + kneel;
        let sway = 0.03 * moving * sy;
        hang(&mut q, &mut p, NECK, z(0.62 * d + sway) * y(0.22 * bend + 0.30 * a.gaze[0]));
        hang(&mut q, &mut p, NAPE, z(0.38 * d - sway) * y(0.16 * bend + 0.30 * a.gaze[0]));
        // The head keeps level, unless it looks up or feeds.
        let nod = if a.bow > 0.0 { -1.05 * a.bow } else { 0.35 * -a.bow } + a.gaze[1];
        hang(&mut q, &mut p, HEAD, z(-(to - self.neck) + nod - 0.35 * up) * y(0.40 * a.gaze[0]));
        // ---- tail ----
        let wag = 0.16 * m::sin(a.time * 1.7 + 2.0 * f.mass) + 0.10 * moving * sy;
        let high = 0.45 * bound + 0.25 * a.air - 0.25 * lie;
        hang(&mut q, &mut p, TAIL, z(0.45 * kneel - high) * y(wag - 0.30 * bend));
        hang(&mut q, &mut p, TIP, z(0.45 * kneel - 0.4 * high) * y(1.4 * m::sin(a.time * 1.7 + 2.0 * f.mass - 0.9) * 0.16 - 0.30 * bend));
        // ---- legs ----
        for l in &self.legs {
            let hip = p[l.root] + q[l.root].rot(l.hip - self.bones[l.root].at);
            let kind = go.kind;
            let beat = if kind < 1.0 { lerp(l.beat[0], l.beat[1], kind) } else { lerp(l.beat[1], l.beat[2], kind - 1.0) };
            let t = (phase + beat).rem_euclid(1.0);
            let reach = go.stride * go.duty;
            // Down: the ground carries it back exactly as fast as the body goes forward. Up: it swings ahead.
            let (ahead, lift) = if t < go.duty { (0.5 - t / go.duty, 0.0) } else { let s = (t - go.duty) / (1.0 - go.duty); (smoothstep(0.0, 1.0, s) - 0.5, m::sin(m::PI * s)) };
            let mut foot = l.foot + v3(ahead * reach * moving, lift * moving * f.leg * (0.10 + 0.16 * clamp01(go.kind)), 0.0);
            foot.y += (foot.x * a.tilt[0] + foot.z * a.tilt[1]) * level;
            // Lying, feet are tucked in beside the body; in the air they trail behind it.
            foot = foot.lerp(v3(l.foot.x + 0.35 * f.leg.min(f.trunk) * if l.pole.x > 0.0 { 1.0 } else { -0.6 }, foot.y.max(0.0), l.foot.z * 1.12), lie);
            if a.air > 0.0 { foot = foot.lerp(hip + q[RUMP].rot(v3(-0.62 * (l.a + l.b), -0.34 * (l.a + l.b), 0.10 * l.foot.z.signum() * f.girth)), a.air) }
            if fall > 0.0 { foot = foot.lerp(hip + q[l.root].rot((l.foot - l.hip) * 0.96), fall) }
            let pole = q[l.root].rot(l.pole);
            let (kn, end) = knee(hip, foot, l.a, l.b, pole);
            let rest = knee(l.hip, l.foot, l.a, l.b, l.pole).0;
            let turned = |from: V3, to: V3, pole: V3| frame(to.norm(), pole) * frame(from.norm(), l.pole).conj();
            q[l.bone] = turned(rest - l.hip, kn - hip, pole);
            p[l.bone] = hip;
            q[l.bone + 1] = turned(l.foot - rest, end - kn, pole);
            p[l.bone + 1] = kn;
            // Feet lie flat while they stand and hang while they swing.
            q[l.bone + 2] = z(lerp(m::atan2(a.tilt[0], 1.0) * level, -0.9, clamp01(lift * moving * 0.9 + a.air) * 0.8) + 0.0);
            p[l.bone + 2] = end;
        }
        // ---- wings ----
        for w in &self.wings {
            let s = w.side;
            let (sb, cb) = m::sincos(m::TAU * a.flap);
            let (near, far) = (0.10 + a.beat * 0.62 * sb, a.beat * 0.55 * (0.8 * sb - 0.6 * cb));
            let open = smoothstep(0.0, 1.0, a.air);
            hang(&mut q, &mut p, w.bone, x(-s * near) * y(s * 0.10 * a.beat * cb));
            hang(&mut q, &mut p, w.bone + 1, x(-s * far));
            if open < 1.0 {
                // Folded, quills slide over one another: the wing becomes small and lies along the flank.
                let k = self.bones[CHEST].at;
                let to = p[CHEST] + q[CHEST].rot(self.wings[0].joint.lerp(self.wings[1].joint, 0.5 + 0.5 * s) - k + v3(0.10 * f.trunk, 0.10 * f.girth, s * 0.46 * f.girth));
                let c = q[CHEST] * x(-s * 1.12) * y(s * 1.40);
                (q[w.bone], q[w.bone + 1]) = (c.slerp(q[w.bone], open).norm(), c.slerp(q[w.bone + 1], open).norm());
                (p[w.bone], p[w.bone + 1]) = (to.lerp(p[w.bone], open), to.lerp(p[w.bone + 1], open));
                let whole = (1.15 * f.trunk / (0.58 * f.wing)).min(0.75 * 1.9 * f.girth / f.chord).min(1.0);
                (scale[w.bone], scale[w.bone + 1]) = (lerp(0.12 * whole, 1.0, open), lerp(whole, 1.0, open));
            }
        }
        for i in 0..n {
            let t = p[i] - q[i].rot(self.bones[i].at) * scale[i] + if i < NECK { V3::Y * (breath * f.girth * 0.5) } else { V3::ZERO };
            out.push([q[i].x as f32, q[i].y as f32, q[i].z as f32, q[i].w as f32]);
            out.push([t.x as f32, t.y as f32, t.z as f32, scale[i] as f32]);
        }
    }
    fn lean(&self) -> f64 { let d = self.spine[5].p - self.spine[3].p; m::atan2(d.y, d.x) }
}
fn clamp(v: f64, k: f64) -> f64 { v.clamp(-k, k) }

/// Weights: two bones and how much the second of them says.
#[derive(Clone, Copy)]
struct Skin(usize, usize, f64);
/// Which bones a point of the spine follows, by its place between tail (0) and snout (12).
fn follow(u: f64) -> Skin {
    const AT: [(f64, usize, usize); 6] = [(1.0, TIP, TAIL), (2.35, TAIL, RUMP), (4.0, RUMP, CHEST), (5.75, CHEST, NECK), (7.0, NECK, NAPE), (8.1, NAPE, HEAD)];
    for (k, (at, a, b)) in AT.iter().enumerate() {
        let next = AT.get(k + 1).map_or(99.0, |n| 0.5 * (at + n.0));
        if u <= next { return Skin(*a, *b, smoothstep(at - 0.55, at + 0.55, u)) }
    }
    Skin(HEAD, HEAD, 0.0)
}
fn paint(s: Skin, kind: i8, mark: f64, belly: f64, dark: f64, open: f64) -> Paint { Paint { col: [mark, belly, dark], sway: 0.0, glow: 0.0, open, mark: [s.0 as i8, s.1 as i8, (s.2 * 127.0).round() as i8, kind] } }

impl Species {
    pub fn frame(&self) -> Frame { Frame::new(&self.form, self.role) }
}
impl Frame {
    /// The skin from near (0) to far (3). Colours are not colours yet: red is how much of the
    /// pattern shows, green how much of the belly, blue how dark an end it is.
    pub fn mesh(&self, lod: usize) -> Mesh {
        let f = &self.form;
        let mut o = Mesh::default();
        // ---- one skin from tail to snout ----
        const CUTS: [[usize; 12]; LODS] = [[2, 2, 2, 3, 3, 2, 2, 2, 2, 3, 2, 1], [1, 1, 2, 2, 2, 1, 1, 1, 1, 2, 1, 1], [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1], [0, 1, 1, 0, 1, 1, 0, 1, 1, 0, 0, 1]];
        let sides = [14, 9, 6, 4][lod];
        let s = &self.spine;
        let mut rings: Vec<(f64, V3, V3, f64, f64)> = vec![];
        let slope = |i: usize| { let (a, b) = (s[i.max(1) - 1], s[(i + 1).min(12)]); let (d, e) = ((s[i].p - a.p).len(), (b.p - s[i].p).len()); let k = 1.0 / (d + e).max(1e-9);
            // Radii never swing beyond those at the nodes.
            let flat = |p: f64, c: f64, n: f64| if (c - p) * (n - c) <= 0.0 { 0.0 } else { (n - p) * k };
            ((b.p - a.p) * k, flat(a.y, s[i].y, b.y), flat(a.z, s[i].z, b.z)) };
        for i in 0..12 {
            let l = (s[i + 1].p - s[i].p).len();
            let (a, b) = (slope(i), slope(i + 1));
            for k in 0..CUTS[lod][i] {
                let t = k as f64 / CUTS[lod][i] as f64;
                let (t2, t3) = (t * t, t * t * t);
                let h = [2.0 * t3 - 3.0 * t2 + 1.0, t3 - 2.0 * t2 + t, 3.0 * t2 - 2.0 * t3, t3 - t2];
                let d = [6.0 * t2 - 6.0 * t, 3.0 * t2 - 4.0 * t + 1.0, 6.0 * t - 6.0 * t2, 3.0 * t2 - 2.0 * t];
                let p = s[i].p * h[0] + a.0 * (l * h[1]) + s[i + 1].p * h[2] + b.0 * (l * h[3]);
                let v = s[i].p * d[0] + a.0 * (l * d[1]) + s[i + 1].p * d[2] + b.0 * (l * d[3]);
                let r = |x0: f64, m0: f64, x1: f64, m1: f64| (x0 * h[0] + l * m0 * h[1] + x1 * h[2] + l * m1 * h[3]).max(0.004 * f.girth);
                rings.push((i as f64 + t, p, v.norm(), r(s[i].y, a.1, s[i + 1].y, b.1), r(s[i].z, a.2, s[i + 1].z, b.2)));
            }
        }
        rings.push((12.0, s[12].p, (s[12].p - s[11].p).norm(), s[12].y, s[12].z));
        let first = o.verts.len();
        for (i, (u, c, t, ry, rz)) in rings.iter().enumerate() {
            let up = v3(-t.y, t.x, 0.0);
            let trunk = smoothstep(2.4, 3.2, *u) * (1.0 - smoothstep(5.4, 6.2, *u));
            // Plates of a shell overlap.
            let plate = 1.0 + 0.07 * f.shell * trunk * if i % 2 == 0 { 1.0 } else { -1.0 };
            for k in 0..sides {
                let (sn, cs) = m::sincos(m::TAU * k as f64 / sides as f64);
                let mut q = *c + up * (ry * cs * plate) + V3::Z * (rz * sn * plate);
                // Muscles where legs begin.
                if trunk > 0.0 { for l in &self.legs { if l.hip.z * sn > 0.0 { let d = (q.x - l.hip.x) / (0.62 * f.girth); let e = (cs + 0.25) / 0.75; q.z += l.hip.z.signum() * 0.20 * f.girth * trunk * m::exp(-d * d - e * e) } } }
                let belly = smoothstep(0.05, -0.75, cs) * smoothstep(1.5, 3.0, *u) * (1.0 - 0.6 * smoothstep(8.4, 9.0, *u)) + 0.6 * smoothstep(0.2, -0.6, cs) * smoothstep(8.4, 9.0, *u);
                let dark = 0.75 * smoothstep(0.7, 0.0, *u) + 0.85 * smoothstep(10.8, 11.7, *u) + 0.22 * f.shell * trunk * (i % 2) as f64;
                let mark = smoothstep(-0.55, 0.05, cs) * (1.0 - 0.55 * smoothstep(9.0, 10.5, *u));
                o.push(q, V3::ZERO, paint(follow(*u), part::HIDE, mark, belly.min(1.0), dark.min(1.0), 0.62 + 0.38 * smoothstep(-0.9, 0.5, cs)));
            }
        }
        let n = rings.len();
        let at = |i: usize, k: usize| (first + i * sides + k % sides) as u16;
        for i in 0..n - 1 { for k in 0..sides { let (a, b, c, d) = (at(i, k), at(i, k + 1), at(i + 1, k), at(i + 1, k + 1)); o.index.extend([a, b, c, b, d, c]) } }
        for k in 1..sides - 1 { o.index.extend([at(0, 0), at(0, k + 1), at(0, k), at(n - 1, 0), at(n - 1, k), at(n - 1, k + 1)]) }
        smooth(&mut o, first);
        // ---- legs ----
        let (round, cuts): (usize, &[(f64, f64)]) = match lod { 0 => (9, &[(-0.20, 0.55), (-0.13, 1.35), (0.02, 1.78), (0.28, 1.52), (0.62, 1.08), (0.90, 0.92), (1.10, 0.86), (1.38, 0.84), (1.75, 0.60), (2.0, 0.55)]), 1 => (6, &[(-0.17, 0.8), (0.0, 1.75), (0.45, 1.28), (0.95, 0.92), (1.4, 0.82), (2.0, 0.55)]), 2 => (4, &[(-0.14, 1.1), (0.2, 1.6), (1.0, 0.95), (2.0, 0.6)]), _ => (3, &[(-0.1, 1.5), (2.0, 0.7)]) };
        for l in &self.legs {
            let kn = knee(l.hip, l.foot, l.a, l.b, l.pole).0;
            let from = o.verts.len();
            let side = l.hip.z.signum();
            for (t, r) in cuts {
                let c = if *t <= 1.0 { l.hip.lerp(kn, *t) } else { kn.lerp(l.foot, t - 1.0) };
                // Round the knee off.
                let e = (1.0 - (t - 1.0).abs() / 0.35).max(0.0);
                let c = c + (l.hip.lerp(l.foot, 0.5) - kn) * (0.10 * e);
                let u = if *t < 0.9 { kn - l.hip } else if *t > 1.1 { l.foot - kn } else { l.foot - l.hip }.norm();
                let fw = { let v = V3::X - u * u.x; if v.len2() > 0.05 { v.norm() } else { u.any_perp() } };
                let rt = u.cross(fw);
                let skin = if *t < 0.85 { Skin(l.bone, l.bone + 1, 0.0) } else if *t <= 1.0 { Skin(l.bone, l.bone + 1, 0.42) } else if *t < 1.2 { Skin(l.bone, l.bone + 1, 0.72) } else { Skin(l.bone + 1, l.bone + 2, if *t >= 2.0 { 0.5 } else { 0.0 }) };
                let r = r * f.shank;
                for k in 0..round {
                    let (sn, cs) = m::sincos(m::TAU * k as f64 / round as f64);
                    // Thighs are deeper than they are wide.
                    let q = c + fw * (r * cs * lerp(1.42, 1.0, (t * 1.2).clamp(0.0, 1.0))) + rt * (r * sn * 0.92);
                    o.push(q, V3::ZERO, paint(skin, part::HIDE, 1.0 - smoothstep(0.4, 1.5, *t), 0.4 * smoothstep(0.0, 1.0, -side * (q.z - c.z) / r), 0.62 * smoothstep(1.2, 1.9, *t), lerp(0.55, 0.95, smoothstep(0.0, 1.2, *t))));
                }
            }
            let at = |i: usize, k: usize| (from + i * round + k % round) as u16;
            for i in 0..cuts.len() - 1 { for k in 0..round { let (a, b, c, d) = (at(i, k), at(i, k + 1), at(i + 1, k), at(i + 1, k + 1)); o.index.extend([a, b, c, b, d, c]) } }
            for k in 1..round - 1 { o.index.extend([at(0, 0), at(0, k + 1), at(0, k)]) }
            smooth(&mut o, from);
            if lod < 3 {
                // A foot, longer the lighter one treads.
                let w = f.shank * lerp(0.80, 1.0, smoothstep(2.0, 8.0, m::ln(f.mass.max(1.0))));
                let long = w * if self.role == Role::Tall || f.mass > 900.0 { 1.0 } else { 1.9 };
                let sk = Skin(l.bone + 2, l.bone + 2, 0.0);
                let pn = |v: f64| paint(sk, part::HORN, 0.0, 0.0, v, 0.6);
                let (h, base) = (0.62 * w, l.foot);
                let ring = |x: f64, y: f64, z: f64| [v3(x, y, -z), v3(x, y, z)].map(|v| base + v);
                let (a, b, c, d) = (ring(-0.62 * w, 0.0, 0.62 * w), ring(-0.45 * w, h, 0.45 * w), ring(long, 0.0, 0.52 * w), ring(0.35 * w, h, 0.45 * w));
                let mut face = |p: [V3; 4], v: f64| { let nn = (p[1] - p[0]).cross(p[2] - p[0]).norm(); o.quad(p, nn, pn(v)) };
                face([d[0], d[1], c[1], c[0]], 0.75);
                face([b[0], b[1], d[1], d[0]], 0.6);
                face([a[1], b[1], b[0], a[0]], 0.7);
                face([b[1], a[1], c[1], d[1]], 0.75);
                face([a[0], b[0], d[0], c[0]], 0.75);
            }
        }
        // ---- head ----
        let hc = self.spine[9].p;
        let h = f.head;
        let on = Skin(HEAD, HEAD, 0.0);
        let look = dir(self.nose);
        let crown = v3(-look.y, look.x, 0.0);
        if lod < 3 {
            for side in [-1.0, 1.0] {
                let e = hc + look * (0.42 * h) + crown * (0.30 * h) + V3::Z * (side * 0.72 * h);
                let r = f.eye * h * if lod == 2 { 1.15 } else { 1.0 };
                o.ball(if lod == 0 { 2 } else if lod == 1 { 1 } else { 0 }, |d| (e + d * r, paint(on, part::EYE, 0.0, 0.0, 0.0, 1.0)));
                if f.ear > 0.12 * h {
                    let foot = hc - look * (0.28 * h) + crown * (0.70 * h) + V3::Z * (side * 0.42 * h);
                    let d = (crown * 0.75 + V3::Z * (side * 0.80) - look * 0.30).norm();
                    let w = look * (0.34 * f.ear + 0.10 * h);
                    let nn = d.cross(w).norm() * -side;
                    let pn = |v: f64| paint(on, part::EAR, 0.5, 0.25, v, 0.9);
                    let mid = foot + d * (0.50 * f.ear);
                    o.tri([foot - w * 0.45, mid + w, mid - w], nn, pn(0.1));
                    o.tri([foot - w * 0.45, foot + w * 0.45, mid + w], nn, pn(0.1));
                    o.tri([mid - w, mid + w, foot + d * f.ear], nn, pn(0.55));
                }
                if f.horn > 0.15 * h {
                    let a = hc + look * (0.02 * h) + crown * (0.80 * h) + V3::Z * (side * 0.34 * h);
                    let d1 = (crown * 0.9 + V3::Z * (side * 0.62) - look * 0.15).norm();
                    let d2 = (crown * 1.0 + V3::Z * (side * 0.08) + look * 0.42).norm();
                    let (b, r) = (a + d1 * (0.55 * f.horn), 0.17 * h + 0.03 * f.horn);
                    let k = if lod == 0 { 7 } else { 4 };
                    o.tube(a - d1 * (0.2 * h), b, r, 0.66 * r, k, paint(on, part::HORN, 0.0, 0.0, 0.25, 0.9), paint(on, part::HORN, 0.0, 0.0, 0.45, 1.0));
                    o.tube(b, b + d2 * (0.50 * f.horn), 0.66 * r, 0.06 * r, k, paint(on, part::HORN, 0.0, 0.0, 0.45, 1.0), paint(on, part::HORN, 0.0, 0.0, 0.85, 1.0));
                }
            }
        }
        // ---- wings: a sheet, first along the arm, then along the hand ----
        for w in &self.wings {
            let (many, deep) = ([10, 6, 4, 2][lod], [3, 2, 1, 1][lod]);
            let from = o.verts.len();
            for i in 0..=many {
                let t = i as f64 / many as f64;
                let k = t / 0.42;
                let edge = if k <= 1.0 { w.joint.lerp(w.elbow, k) } else { w.elbow.lerp(w.tip, (t - 0.42) / 0.58) };
                let wide = f.chord * lerp(1.0, 0.86, t) * m::sqrt((1.0 - m::pow(t, 5.0)).max(0.02)) * lerp(0.72, 1.0, smoothstep(0.0, 0.2, t));
                let skin = if t < 0.05 { Skin(CHEST, w.bone, 0.6) } else { Skin(w.bone, w.bone + 1, smoothstep(0.34, 0.50, t)) };
                for j in 0..=deep {
                    let c = j as f64 / deep as f64;
                    let q = edge + v3(0.12 * wide - wide * c, 0.09 * wide * m::sin(m::PI * (0.15 + 0.85 * c)), 0.0);
                    o.push(q, V3::Y, paint(skin, part::WING, t, c, 0.0, 0.95));
                }
            }
            let at = |i: usize, j: usize| (from + i * (deep + 1) + j) as u16;
            for i in 0..many { for j in 0..deep { let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)); if w.side > 0.0 { o.index.extend([a, c, b, b, c, d]) } else { o.index.extend([a, b, c, b, d, c]) } } }
            smooth(&mut o, from);
        }
        o
    }
}
/// Works out the normals of all corners from `from` on, by the triangles that meet there.
fn smooth(o: &mut Mesh, from: usize) {
    let mut nrm = vec![V3::ZERO; o.verts.len() - from];
    for t in o.index.chunks(3) {
        if (t[0] as usize) < from || (t[1] as usize) < from || (t[2] as usize) < from { continue }
        let p = [0, 1, 2].map(|k| o.verts[t[k] as usize].at());
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        for i in t { nrm[*i as usize - from] += n }
    }
    for (v, n) in o.verts[from..].iter_mut().zip(&nrm) { let n = n.norm(); for (k, x) in n.arr().iter().enumerate() { v.nrm[k] = (x * 127.0).round() as i8 } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fauna::{Genome, ROLES};
    use inf_core::Rng;
    fn some() -> Vec<Frame> { let mut r = Rng::new(5); (0..60).map(|i| { let role = ROLES[i % 5]; let pairs = if role == Role::Flyer { 1 + i % 2 } else { 1 + (i / 5) % 4 }; Frame::new(&Genome::random(&mut r).form(role, pairs), role) }).collect() }
    /// Where a posed bone takes a point of the body.
    fn moved(p: &Pose, bone: usize, x: V3) -> V3 { let (q, t) = (p[2 * bone], p[2 * bone + 1]); Quat { x: q[0] as f64, y: q[1] as f64, z: q[2] as f64, w: q[3] as f64 }.rot(x) * t[3] as f64 + v3(t[0] as f64, t[1] as f64, t[2] as f64) }

    #[test] fn a_body_at_rest_is_where_it_was_built() {
        for f in some() {
            assert!(f.bones.len() <= BONES);
            let mut p = vec![];
            f.pose(&Act::default(), 1.0, &mut p);
            assert_eq!(p.len(), 2 * f.bones.len());
            for l in &f.legs { let e = (moved(&p, l.bone + 2, l.foot) - l.foot).len() / f.form.leg; assert!(e < 0.03, "a foot is off by {e} legs") }
            let e = (moved(&p, HEAD, f.eyes()) - f.eyes()).len() / f.form.trunk;
            assert!(e < 0.05, "the head is off by {e}");
        }
    }
    #[test] fn feet_do_not_slide() {
        // While a foot is down, it must stay in one place although the body moves on.
        for f in some().iter().filter(|f| f.role != Role::Flyer) {
            for speed in [0.4, 1.0, 2.2] {
                let v = speed * (9.81 * f.form.leg).sqrt();
                let go = gait(&f.form, v, 1.0);
                let (mut last, mut worst, mut down) = (vec![None; f.legs.len()], 0.0f64, 0);
                for i in 0..200 {
                    let x = i as f64 / 100.0 * go.stride;
                    let mut p = vec![];
                    f.pose(&Act { speed: v, phase: x / go.stride, ..Act::default() }, 1.0, &mut p);
                    for (k, l) in f.legs.iter().enumerate() {
                        let q = moved(&p, l.bone + 2, l.foot) + V3::X * x;
                        let on = q.y < 1e-3 * f.form.leg;
                        if on { down += 1; if let Some(o) = last[k] { worst = worst.max((q - o as V3).len()) } }
                        last[k] = on.then_some(q);
                    }
                }
                assert!(down > 20, "feet touch the ground");
                assert!(worst < 0.05 * f.form.leg, "a foot slid {:.3} legs at {speed}", worst / f.form.leg);
            }
        }
    }
    #[test] fn light_worlds_make_long_slow_strides() {
        let f = some()[0].form;
        let (moon, earth) = (gait(&f, 3.0, 0.16), gait(&f, 3.0, 1.0));
        assert!(moon.stride > 1.5 * earth.stride);
    }
    #[test] fn grazers_reach_the_ground_and_others_the_leaves() {
        let mut n = 0;
        for f in some() {
            if f.form.reach().0 > 0.0 || f.role == Role::Flyer { continue }
            n += 1;
            let snout = f.spine[11].p;
            let at = |bow: f64| { let mut p = vec![]; f.pose(&Act { bow, ..Act::default() }, 1.0, &mut p); moved(&p, HEAD, snout).y };
            let (down, rest, up) = (at(1.0), at(0.0), at(-1.0));
            assert!(down < rest && down < 0.16 * f.form.shoulder() + 0.6 * f.form.head, "{down} of {}", f.form.shoulder());
            assert!(up >= rest - 0.2 * f.form.head);
        }
        assert!(n > 8);
    }
    #[test] fn skins_are_sound_and_far_ones_cheap() {
        for f in some() {
            let n: Vec<usize> = (0..LODS).map(|l| {
                let q = f.mesh(l);
                assert!(q.sound());
                assert!(q.verts.iter().all(|v| (v.mark[0] as usize) < f.bones.len() && (v.mark[1] as usize) < f.bones.len() && v.mark[2] >= 0));
                assert!(q.verts.iter().all(|v| v.normal().len() > 0.9), "every corner has a normal");
                q.tris()
            }).collect();
            assert!(n[0] < 4200 && n[1] < 1700 && n[2] < 620 && n[3] < 160, "{n:?}");
            // The trunk faces outwards.
            let q = f.mesh(0);
            let c = f.spine[4].p;
            let v = q.verts.iter().filter(|v| (v.at() - c).len() < 1.05 * f.form.girth && v.mark[0] < 2).map(|v| v.normal().dot((v.at() - c).norm())).fold((0.0, 0), |a, b| (a.0 + b, a.1 + 1));
            assert!(v.1 == 0 || v.0 / v.1 as f64 > 0.3, "{v:?}");
        }
    }
}
