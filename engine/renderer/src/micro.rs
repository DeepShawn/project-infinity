//! Scales below the hand: crystal, atoms, electron clouds, nuclei.

use crate::{deep::{Cam, Camera}, gpu::*};
use bytemuck::{Pod, Zeroable};
use inf_core::V3;
use inf_universe::atom::Orbital;
use wgpu::*;

#[derive(Clone, Copy, Debug)]
pub struct Tone { /** Two colours and the direction of the light. */ pub x: [f32; 3], pub y: [f32; 3], pub light: V3 }
/// The crystal, in units where its nearest corner is the origin and its first edge is 2 long.
#[derive(Clone, Copy, Debug)]
pub struct CrystalView { pub cam: Camera, pub fade: f32, /** Turn per level about the diagonal. */ pub turn: f32, pub glow: f32, pub tone: Tone, /** 0: it hangs in front of what was drawn before; 1: it is all there is. */ pub solid: f32 }
#[derive(Clone, Copy, Debug)]
pub struct Bead { pub pos: V3, pub radius: f64, /** Colour, and light of its own. */ pub color: [f32; 4] }
#[derive(Clone, Copy, Debug)]
pub struct BeadView<'a> { pub cam: Camera, pub fade: f32, pub beads: &'a [Bead], pub fog: f32, pub back: bool, pub tone: Tone, pub near: f64 }
/// One electron, in one state or in two at once.
#[derive(Clone, Copy, Debug)]
pub struct CloudView { pub cam: Camera, pub fade: f32, pub a: Orbital, pub b: Option<Orbital>, /** Share of the second state, and the phase it is ahead by. */ pub mix: f64, pub phase: f64, pub charge: f64, pub tone: Tone, pub back: bool }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U { c: Cam, a: [f32; 4], b: [f32; 4], n: [f32; 4], k: [f32; 4], x: [f32; 4], y: [f32; 4], z: [f32; 4] }
static BEAD: [VertexAttribute; 2] = vertex_attr_array![0 => Float32x4, 1 => Float32x4];
struct Pipes { crystal: RenderPipeline, bead: RenderPipeline, cloud: RenderPipeline, back: RenderPipeline, clear: RenderPipeline, samples: u32 }
pub struct Micro { module: Option<ShaderModule>, pipes: Option<Pipes> }
pub enum Ready { Crystal(u32), Beads(u32, u32, u32, bool), Cloud(u32, bool) }

/// Largest density of a state, estimated along a few rays; sets the brightness of its cloud.
fn peak(o: Orbital, z: f64) -> f64 {
    let e = o.extent(z);
    let mut m = 1e-12f64;
    for i in 0..220 { let a = i as f64 * 2.399_963; let y = 1.0 - 2.0 * (i as f64 + 0.5) / 220.0; let s = (1.0 - y * y).sqrt(); for k in 1..40 { let r = e * k as f64 / 40.0; m = m.max(o.psi(z, inf_core::v3(s * inf_core::m::cos(a), y, s * inf_core::m::sin(a)) * r).powi(2) * r * r) } }
    m / (e * e * 0.1)
}
impl Micro {
    pub fn new() -> Micro { Micro { module: None, pipes: None } }
    fn pipes(&mut self, g: &Gpu, s: &Shared, samples: u32) {
        if self.pipes.as_ref().is_some_and(|p| p.samples == samples) { return }
        let m = self.module.get_or_insert_with(|| g.module("micro", include_str!("../../../shaders/micro.wgsl")));
        let b = [vertex(&BEAD, 32, true)];
        let any = CompareFunction::Always;
        let on = |name, vs, fs, buffers, blend, depth, strip| Pipe { buffers, format: Some(g.caps.hdr), samples, blend, depth: Some(depth), strip, ..Pipe::new(name, m, vs, fs) }.build(g, s);
        self.pipes = Some(Pipes {
            crystal: on("crystal", "vs_full", "fs_crystal", &[], Blend::Over, (false, any), false), bead: on("beads", "vs_ball", "fs_ball", &b, Blend::Add, (true, CompareFunction::Less), true),
            cloud: on("cloud", "vs_full", "fs_orbital", &[], Blend::Add, (false, any), false), back: on("back", "vs_full", "fs_back", &[], Blend::Add, (false, any), false), clear: on("clear", "vs_full", "fs_clear", &[], Blend::Hidden, (true, any), false), samples,
        });
    }
    fn base(cam: &Camera, fade: f32, t: &Tone, size: (u32, u32), near: f64) -> U {
        let l = t.light.norm();
        U { c: cam.gpu(size, fade, near, 1e3), a: [0.0; 4], b: [0.0; 4], n: [0.0; 4], k: [0.0; 4], x: [t.x[0], t.x[1], t.x[2], 0.0], y: [t.y[0], t.y[1], t.y[2], 0.0], z: [l.x as f32, l.y as f32, l.z as f32, 0.0] }
    }
    pub fn crystal(&mut self, g: &Gpu, s: &mut Shared, v: &CrystalView, size: (u32, u32), samples: u32, detail: f32) -> Ready {
        self.pipes(g, s, samples);
        let mut u = Self::base(&v.cam, v.fade, &v.tone, size, 1e-4);
        u.a = [v.turn, 11.0, v.glow, (110.0 * detail).clamp(48.0, 160.0)];
        u.b[0] = v.solid;
        Ready::Crystal(s.uniform(&u))
    }
    pub fn beads(&mut self, g: &Gpu, s: &mut Shared, v: &BeadView, size: (u32, u32), samples: u32) -> Ready {
        self.pipes(g, s, samples);
        let mut u = Self::base(&v.cam, v.fade, &v.tone, size, v.near);
        u.a[0] = v.fog;
        let mut near: Vec<(f64, [f32; 8])> = v.beads.iter().map(|b| { let q = b.pos - v.cam.eye; let p = q.f32(); (q.len2(), [p[0], p[1], p[2], b.radius as f32, b.color[0], b.color[1], b.color[2], b.color[3]]) }).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let data: Vec<[f32; 8]> = near.into_iter().map(|b| b.1).collect();
        Ready::Beads(s.uniform(&u), s.stream.push(&data), data.len() as u32, v.back)
    }
    pub fn cloud(&mut self, g: &Gpu, s: &mut Shared, v: &CloudView, size: (u32, u32), samples: u32, detail: f32) -> Ready {
        self.pipes(g, s, samples);
        let mut u = Self::base(&v.cam, v.fade, &v.tone, size, 1e-3);
        let q = |o: &Orbital| [o.n as f32, o.l as f32, o.m.unsigned_abs() as f32, if o.m >= 0 { 1.0 } else { -1.0 }];
        let (r, a) = v.a.norms(v.charge);
        u.a = q(&v.a);
        u.n = [r as f32, a as f32, 0.0, 0.0];
        let mut ext = v.a.extent(v.charge);
        let mut top = peak(v.a, v.charge);
        let part = v.mix.clamp(0.0, 1.0);
        if let Some(b) = &v.b { let (r, a) = b.norms(v.charge); u.b = q(b); u.n[2] = r as f32; u.n[3] = a as f32; ext = inf_core::lerp(ext, b.extent(v.charge), part.sqrt()); top = inf_core::lerp(top, peak(*b, v.charge), part) }
        u.k = [(1.0 - part).sqrt() as f32, if v.b.is_some() { part.sqrt() as f32 } else { 0.0 }, v.phase.rem_euclid(inf_core::m::TAU) as f32, v.charge as f32];
        u.x[3] = (64.0 * detail).clamp(24.0, 96.0);
        u.y[3] = (9.0 / (top * ext)) as f32;
        u.z[3] = ext as f32;
        Ready::Cloud(s.uniform(&u), v.back)
    }
    pub fn draw(&self, s: &Shared, p: &mut RenderPass, r: &Ready) {
        let Some(pp) = &self.pipes else { return };
        let full = |p: &mut RenderPass, pipe: &RenderPipeline| { p.set_pipeline(pipe); p.draw(0..3, 0..1) };
        match r {
            Ready::Crystal(o) => { p.set_bind_group(0, &s.main, &[*o]); full(p, &pp.crystal) }
            Ready::Beads(o, at, n, back) => {
                p.set_bind_group(0, &s.main, &[*o]);
                full(p, &pp.clear);
                if *back { full(p, &pp.back) }
                if *n > 0 { p.set_pipeline(&pp.bead); p.set_vertex_buffer(0, s.stream.at(*at)); p.draw(0..4, 0..*n) }
            }
            Ready::Cloud(o, back) => { p.set_bind_group(0, &s.main, &[*o]); if *back { full(p, &pp.back) } full(p, &pp.cloud) }
        }
    }
}
impl Default for Micro { fn default() -> Self { Micro::new() } }
