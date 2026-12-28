//! Linear waves on a bounded graph of water cells. Missing neighbours
//! are rigid shores. A paired shore replaces a missing neighbour, with
//! the reverse edge mandatory. No dependence on any rendering clock.
pub mod mirror;
pub const PERIOD: usize = 24;
pub const END: usize = 192;
pub const WINDOW: usize = 2 * PERIOD;
const LIMIT: usize = 4096;
const ROOT3: f64 = 0.8660254037844386;
const ROOT2: f64 = std::f64::consts::FRAC_1_SQRT_2;
const QUARTER: [f64; 7] = [
    1.,
    0.9659258262890683,
    ROOT3,
    ROOT2,
    0.5,
    0.25881904510252074,
    0.,
];

/// Exact antisymmetry at a separation of half a cycle.
fn cos(t: usize) -> f64 {
    let a = t % PERIOD;
    if a > 12 {
        return cos(24 - a);
    }
    if a > 6 { -QUARTER[12 - a] } else { QUARTER[a] }
}

#[derive(Clone, Copy, Debug)]
pub struct Phase {
    c: f64,
    s: f64,
}
impl Phase {
    pub fn new(t: usize) -> Self {
        let p = t % PERIOD;
        Self {
            c: cos(p),
            s: cos((p + 18) % 24),
        }
    }
    #[inline]
    pub fn value(self, v: [f32; 3]) -> f32 {
        v[0] + v[1] * self.c as f32 + v[2] * self.s as f32
    }
}

#[derive(Clone, Debug)]
pub struct Shore {
    w: usize,
    h: usize,
    edges: Vec<[u16; 4]>,
    wet: Vec<bool>,
}
impl Shore {
    /// A link can cross a wall but cannot double an existing edge or add
    /// a fifth neighbour. Untrusted layout sizes are checked first.
    pub fn new(w: usize, h: usize, wet: &[bool], links: &[(usize, usize)]) -> Option<Self> {
        let len = w.checked_mul(h)?;
        if w < 2 || h < 2 || len > LIMIT || wet.len() != len || links.len() > len {
            return None;
        }
        let mut s = Self {
            w,
            h,
            edges: (0..len).map(|i| [i as u16; 4]).collect(),
            wet: wet.to_vec(),
        };
        for i in 0..len {
            if !wet[i] {
                continue;
            }
            if i % w + 1 < w && wet[i + 1] {
                s.link(i, i + 1)?
            }
            if i + w < len && wet[i + w] {
                s.link(i, i + w)?
            }
        }
        for &(a, b) in links {
            if a == b || a >= len || b >= len || !wet[a] || !wet[b] {
                return None;
            }
            s.link(a, b)?;
        }
        Some(s)
    }
    fn link(&mut self, a: usize, b: usize) -> Option<()> {
        for (i, j) in [(a, b), (b, a)] {
            let row = &mut self.edges[i];
            if row.contains(&(j as u16)) {
                return None;
            }
            *row.iter_mut().find(|n| **n == i as u16)? = j as u16;
        }
        Some(())
    }
    pub fn size(&self) -> [usize; 2] {
        [self.w, self.h]
    }
    pub fn water(&self, i: usize) -> bool {
        self.wet.get(i).copied().unwrap_or(false)
    }
}

/// Three responses: source A, then the real and quadrature drives at B.
/// A compact recording suffices for scrubbing. Only two working surfaces
/// need full precision.
pub struct Sea {
    pub shore: Shore,
    source: [usize; 2],
    now: Vec<[f64; 3]>,
    previous: Vec<[f64; 3]>,
    tape: Vec<[f32; 3]>,
    tick: usize,
}

impl Sea {
    pub fn new(shore: Shore, source: [usize; 2]) -> Option<Self> {
        if source[0] == source[1] || !source.iter().all(|&i| shore.water(i)) {
            return None;
        }
        let n = shore.edges.len();
        let mut tape = Vec::with_capacity(n * (END + 1));
        tape.resize(n, [0.; 3]);
        Some(Self {
            shore,
            source,
            now: vec![[0.; 3]; n],
            previous: vec![[0.; 3]; n],
            tape,
            tick: 0,
        })
    }
    pub fn source(&self) -> [usize; 2] {
        self.source
    }
    pub fn tick(&self) -> usize {
        self.tick
    }
    pub fn ready(&self) -> bool {
        self.tick == END
    }
    pub fn bytes(&self) -> usize {
        self.tape.capacity() * size_of::<[f32; 3]>()
    }
    pub fn advance(&mut self, count: usize) {
        let n = self.now.len();
        for step in self.tick..self.tick.saturating_add(count).min(END) {
            let [a, b] = self.source;
            let (u, q) = (&self.now, &mut self.previous);
            for (i, &[l, r, t, d]) in self.shore.edges.iter().enumerate() {
                let v = u[i];
                let next = &mut q[i];
                let (l, r, t, d) = (u[l as usize], u[r as usize], u[t as usize], u[d as usize]);
                for k in 0..3 {
                    let lap = (l[k] + r[k]) + (t[k] + d[k]) - 4. * v[k];
                    next[k] = v[k] + 0.96 * (v[k] - next[k]) + 0.36 * lap;
                }
            }
            q[a][0] += 0.2 * cos(step);
            q[b][1] += 0.2 * cos(step);
            q[b][2] += 0.2 * cos(step + 6);
            self.tape.extend(q.iter().map(|row| row.map(|x| x as f32)));
            std::mem::swap(&mut self.now, &mut self.previous);
            self.tick += 1;
            debug_assert_eq!(self.tape.len(), (self.tick + 1) * n);
        }
    }
    pub fn slice(&self, tick: usize) -> Option<&[[f32; 3]]> {
        if tick > self.tick {
            return None;
        }
        let n = self.now.len();
        Some(&self.tape[n * tick..n * (tick + 1)])
    }
    /// Covariance entries of the displacement over the final two cycles.
    /// The intensity of any source phase is a quadratic form in (1,c,s).
    pub fn reading(&self, index: usize) -> Option<Gauge> {
        if !self.ready() || !self.shore.water(index) {
            return None;
        }
        let samples = || {
            (END + 1 - WINDOW..=END).map(|i| self.tape[i * self.now.len() + index].map(f64::from))
        };
        let mut mean = [0.; 3];
        for row in samples() {
            for i in 0..3 {
                mean[i] += row[i] / WINDOW as f64;
            }
        }
        let mut cov = [0.; 6];
        for row in samples() {
            let [x, y, z] = std::array::from_fn(|i| row[i] - mean[i]);
            for (v, product) in
                cov.iter_mut()
                    .zip([x * x, y * y, z * z, 2. * x * y, 2. * x * z, 2. * y * z])
            {
                *v += product / WINDOW as f64;
            }
        }
        Some(Gauge { cov })
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Gauge {
    cov: [f64; 6],
}
impl Gauge {
    pub fn average(self) -> f64 {
        self.cov[0] + (self.cov[1] + self.cov[2]) * 0.5
    }
    pub fn strength(self, phase: Phase) -> f64 {
        let Phase { c, s } = phase;
        let [a, b, d, e, f, g] = self.cov;
        (a + b * c * c + d * s * s + e * c + f * s + g * c * s).max(0.)
    }
    /// Percent of the average over all relative phases. A disconnected
    /// gauge cannot count as a successful destructive interference.
    pub fn percent(self, phase: Phase) -> Option<u16> {
        let reference = self.average();
        if reference < 1e-6 {
            return None;
        }
        Some((100. * self.strength(phase) / reference).round() as u16)
    }
}

#[cfg(test)]
mod tests;
