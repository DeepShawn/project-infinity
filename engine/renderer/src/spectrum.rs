//! A progressively sampled image of launch-velocity space. A visible
//! texel is a pair of actual GPU trajectories. It is never a proof: the
//! double-precision solver alone checks a shot and accepts stored inputs.
use crate::{Gpu, Quality};
use inf_core::m;
use inf_physics::sling::{EDGE, LAUNCH, LIMIT, PORTS, SOFT, Sky, Xz};
use wgpu::*;

pub struct Problem<'a> {
    pub skies: [&'a [Sky]; 2],
    pub gm: [f64; 2],
    pub dt: f64,
    pub gates: [u8; 2],
    pub low: Xz,
    pub high: Xz,
}
const MAX: usize = 181;
const WORDS: usize = 5 + 3 * MAX;
const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

fn support(g: &Gpu) -> bool {
    if !g.caps.compute || g.caps.gl {
        return false;
    }
    let l = g.device.limits();
    l.max_compute_workgroup_size_x >= 8
        && l.max_compute_workgroup_size_y >= 8
        && l.max_compute_invocations_per_workgroup >= 64
        && l.max_compute_workgroups_per_dimension >= 41
        && l.max_storage_textures_per_shader_stage >= 1
        && l.max_uniform_buffer_binding_size >= 8768
        && g.caps.max_texture >= 321
}
fn dimensions(q: Quality) -> Option<u32> {
    if q.scale < 0.77 || q.detail < 0.68 {
        return None;
    }
    Some(if q.detail >= 1.45 {
        321
    } else if q.detail >= 0.95 {
        161
    } else {
        81
    })
}
impl Problem<'_> {
    fn write(&self, data: &mut Vec<[f32; 4]>) -> bool {
        let [a, b] = self.skies;
        if a.len() != b.len()
            || !(2..=MAX).contains(&a.len())
            || self.gates.iter().any(|&q| q >= PORTS)
        {
            return false;
        }
        let angles = self.gates.map(|i| m::TAU * f64::from(i) / f64::from(PORTS));
        let [x, y] = self.low;
        let [u, v] = self.high;
        let [c, d] = angles;
        data.clear();
        data.extend(
            [
                [self.gm[0], self.gm[1], self.dt, EDGE * EDGE],
                [LAUNCH[0], LAUNCH[1], LIMIT * LIMIT, SOFT * SOFT],
                [m::sin(c), m::cos(c), m::sin(d), m::cos(d)],
                [x, y, u - x, v - y],
                [
                    0.,
                    (a.len() - 1) as f64,
                    m::cos(m::PI / f64::from(PORTS)),
                    0.,
                ],
            ]
            .map(|v| v.map(|x| x as f32)),
        );
        for (left, right) in a.iter().flatten().zip(b.iter().flatten()) {
            data.push([left[0], left[1], right[0], right[1]].map(|x| x as f32));
        }
        data.resize(WORDS, [0.; 4]);
        data.iter().flatten().all(|x| x.is_finite())
    }
}
struct Chart {
    view: TextureView,
    size: u32,
    rows: u32,
    buffer: Buffer,
    samples: Vec<[f32; 4]>,
    set: BindGroup,
}
impl Chart {
    fn new(g: &Gpu, pipe: &ComputePipeline, size: u32, samples: &[[f32; 4]]) -> Self {
        let image = g.texture(
            "spectrum",
            (size, size, 1),
            TextureDimension::D2,
            FORMAT,
            TextureUsages::STORAGE_BINDING
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
        );
        let view = image.create_view(&Default::default());
        let buffer = g.buffer(
            "two ephemerides",
            bytemuck::cast_slice(samples),
            BufferUsages::UNIFORM,
        );
        let set = g.device.create_bind_group(&BindGroupDescriptor {
            label: Some("spectrum"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&view),
                },
            ],
        });
        Self {
            view,
            size,
            rows: 0,
            buffer,
            samples: samples.to_vec(),
            set,
        }
    }
}
#[derive(Default)]
pub struct Spectrum {
    pipe: Option<ComputePipeline>,
    current: Option<Chart>,
    data: Vec<[f32; 4]>,
    revision: u32,
    active: bool,
}
impl Spectrum {
    /// Reuse the texture only for identical f32 inputs and quality.
    /// New worlds get cleared storage, including not-yet-computed rows.
    pub fn request(&mut self, g: &Gpu, q: Quality, problem: Problem<'_>) -> Option<(u32, u32)> {
        let size = dimensions(q)?;
        if !support(g) || !problem.write(&mut self.data) {
            return None;
        }
        let pipe = self.pipe.get_or_insert_with(|| {
            let shader = g.device.create_shader_module(ShaderModuleDescriptor {
                label: Some("spectrum"),
                source: ShaderSource::Wgsl(include_str!("../../../shaders/spectrum.wgsl").into()),
            });
            g.device
                .create_compute_pipeline(&ComputePipelineDescriptor {
                    label: Some("two flights per texel"),
                    layout: None,
                    module: &shader,
                    entry_point: Some("sweep"),
                    compilation_options: Default::default(),
                    cache: None,
                })
        });
        if !self
            .current
            .as_ref()
            .is_some_and(|v| v.size == size && v.samples == self.data)
        {
            self.current = Some(Chart::new(g, pipe, size, &self.data));
            self.revision = self.revision.wrapping_add(1);
        }
        self.active = true;
        self.current.as_ref().map(|v| (v.rows, v.size))
    }
    pub(crate) fn clear(&mut self) {
        self.active = false;
        if self.current.take().is_some() {
            self.revision = self.revision.wrapping_add(1);
        }
    }
    pub(crate) fn texture(&self) -> (u32, Option<&TextureView>) {
        (self.revision, self.current.as_ref().map(|c| &c.view))
    }
    pub(crate) fn encode(&mut self, g: &Gpu, encoder: &mut CommandEncoder) {
        if !std::mem::take(&mut self.active) {
            self.clear();
            return;
        }
        let (Some(f), Some(pipe)) = (&mut self.current, &self.pipe) else {
            return;
        };
        if f.rows >= f.size {
            return;
        }
        g.queue
            .write_buffer(&f.buffer, 64, bytemuck::bytes_of(&(f.rows as f32)));
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("velocity spectrum"),
            ..Default::default()
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &f.set, &[]);
        // At most 2,568 cells per frame. Return to the screen between
        // strips, even on the highest preset.
        pass.dispatch_workgroups(f.size.div_ceil(8), 1, 1);
        f.rows = (f.rows + 8).min(f.size);
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl crate::Renderer {
    /// Blocking diagnostic for native lab runs. The game never waits
    /// for a texture readback or uses its contents to resolve a shot.
    pub fn read_spectrum(&self) -> Option<Vec<u8>> {
        let chart = self.spectrum.current.as_ref()?;
        Some(self.gpu.read(chart.view.texture()))
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) fn compare(r: &mut crate::Renderer) {
    use crate::{Frame, Look};
    use inf_physics::sling::{End, shoot};
    const N: usize = 81;
    let dt = 1. / 240.;
    let sky: [Vec<Sky>; 2] = std::array::from_fn(|k| {
        (0..MAX)
            .map(|i| {
                std::array::from_fn(|j| {
                    let a = m::TAU * (j as f64 / 3. + (i + k * 38) as f64 * dt);
                    [0.90 * m::sin(a), 0.58 * m::cos(a)]
                })
            })
            .collect()
    });
    let gm = [m::TAU * m::TAU, m::TAU * m::TAU * 0.88];
    let gates = [11, 1];
    let problem = || Problem {
        skies: [&sky[0], &sky[1]],
        gm,
        dt,
        gates,
        low: [-11., 1.],
        high: [11., 18.],
    };
    r.set_quality(Quality::LOW);
    assert!(r.velocity_spectrum(problem()).is_none());
    r.set_quality(Quality::NORMAL);
    if r.gpu.caps.gl {
        assert!(r.velocity_spectrum(problem()).is_none());
        println!("spectrum: GL retains the full input survey on the CPU");
        return;
    }
    let canvas = r.gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let frame = Frame {
        layers: &[],
        look: Look::default(),
        mirror: false,
    };
    let paint = |r: &mut crate::Renderer| {
        r.ui.begin(canvas.width() as f32, canvas.height() as f32, 1.);
        r.ui.spectrum(0., 0., canvas.width() as f32, canvas.height() as f32, 41);
        r.render_to(&frame, &out);
    };
    let pixels = |r: &crate::Renderer| r.read_spectrum().unwrap();
    for strip in (0..N).step_by(8) {
        assert_eq!(
            r.velocity_spectrum(problem()),
            Some((strip as u32, N as u32))
        );
        paint(r);
        if strip == 0 {
            let img = pixels(r);
            // Only the first eight rows may be visible, including on reuse.
            assert!(img[..8 * N * 4].chunks_exact(4).all(|p| p[3] == 255));
            assert!(img[8 * N * 4..].iter().all(|&b| b == 0));
        }
    }
    assert_eq!(r.velocity_spectrum(problem()), Some((81, 81)));
    paint(r);
    let img = pixels(r);
    let display = r.gpu.read(&canvas);
    let mut hits = [0usize; 2];
    let mut differing = 0usize;
    for y in 0..N {
        for x in 0..N {
            let p = &img[4 * (x + y * N)..][..4];
            let velocity = [
                -11. + 22. * x as f64 / (N - 1) as f64,
                1. + 17. * y as f64 / (N - 1) as f64,
            ];
            assert_eq!(p[3], 255);
            assert_eq!(p[2] == 255, p[0] == 255 && p[1] == 255);
            for j in 0..2 {
                let end = shoot(&sky[j], dt, gm[j], velocity, |_| {}).end;
                hits[j] += usize::from(p[j] == 255);
                differing += usize::from((end == End::Gate(gates[j])) != (p[j] == 255));
            }
        }
    }
    // f32 exit angles close to a gate boundary can disagree with f64.
    // This diagnostic has no authority over player progress.
    println!(
        "spectrum {} probes, bright {hits:?}, differing {differing}",
        2 * N * N
    );
    assert!(hits.iter().all(|&n| n > 250 && n < 900));
    assert!(differing * 1000 <= 2 * N * N);
    // A new question, same dimensions: no strip from the previous image
    // may survive and the UI must immediately sample the new binding.
    let mut changed = problem();
    changed.gates = [3, 7];
    assert_eq!(r.velocity_spectrum(changed), Some((0, 81)));
    paint(r);
    assert!(pixels(r)[8 * N * 4..].iter().all(|&b| b == 0));
    let reset = r.gpu.read(&canvas);
    let altered = display
        .chunks_exact(4)
        .zip(reset.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count();
    println!("spectrum UI pixels changed {altered}");
    assert!(altered > 2000);
    r.ui.clear();
    r.render_to(&frame, &out);
    assert!(r.spectrum.current.is_none());
    r.set_quality(Quality::LOW);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quality_and_bounds() {
        assert_eq!(dimensions(Quality::LOW), None);
        assert_eq!(dimensions(Quality::NORMAL), Some(81));
        assert_eq!(dimensions(Quality::ULTRA), Some(161));
        assert_eq!(dimensions(Quality::EXTREME), Some(321));
        assert_eq!(
            dimensions(Quality {
                scale: 0.6,
                ..Quality::EXTREME
            }),
            None
        );
        let stars = [[[0., 0.]; 3]; MAX + 1];
        let mut data = vec![];
        let mut v = Problem {
            skies: [&stars; 2],
            gm: [1., 1.],
            gates: [0, 1],
            dt: 0.1,
            low: [-1., -1.],
            high: [1., 1.],
        };
        assert!(!v.write(&mut data));
        v.skies = [&stars[..MAX]; 2];
        assert!(v.write(&mut data));
        assert_eq!(data.len() * 16, 8768);
        v.gates[1] = PORTS;
        assert!(!v.write(&mut data));
        v.gates[1] = 1;
        v.gm[0] = f64::INFINITY;
        assert!(!v.write(&mut data));
    }
}
