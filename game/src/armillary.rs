//! A celestial chart and a route puzzle on the same twenty-four stations.
//! The vertices live on S³. The Coxeter plane determines their addresses;
//! exact integer parallel transport determines the end of a voyage.
use inf_core::{V4, m, v4};
use inf_dimension::{Kind, Polytope, transport::Arc3};
use std::sync::OnceLock;

pub const PORTS: usize = 24;
pub const STEPS: usize = 12;
pub type Root = [i32; 4];

fn dot(a: Root, b: Root) -> i32 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}

fn unit(a: Root) -> V4 {
    let [x, y, z, w] = a.map(f64::from);
    v4(x, y, z, w).norm()
}

/// Orthographic projection onto the plane on which a Coxeter element
/// of F4 acts by 30°. Port zero is on the positive first axis.
pub fn project(v: V4) -> [f64; 2] {
    let a = m::sqrt((3. + m::sqrt(3.)) / 12.);
    let b = m::sqrt(1. - 2. * a * a);
    [a * (v.x + v.y) + b * v.z, a * (v.y - v.x) - b * v.w]
}

/// Expand the inner dodecagon on the display only. The ideal inner/outer
/// ratio for finger clearance is 1/sqrt(2). The interpolation also works
/// at the origin, where some projected geodesics pass through the centre.
pub fn diagram(v: V4) -> [f64; 2] {
    let [x, y] = project(v);
    let r = m::sqrt(x * x + y * y);
    let hi = m::sqrt((3. + m::sqrt(3.)) / 6.);
    let lo = m::sqrt(1. - hi * hi);
    let k = std::f64::consts::FRAC_1_SQRT_2;
    let scale = if r <= lo {
        k / lo
    } else {
        (k + (r - lo) * (1. - k) / (hi - lo)) / r
    };
    [x * scale, y * scale]
}

pub struct Sphere {
    vertices: [Root; PORTS],
    adjacent: [u32; PORTS],
    distance: [u8; PORTS],
}

pub fn chart() -> &'static Sphere {
    static CHART: OnceLock<Sphere> = OnceLock::new();
    CHART.get_or_init(Sphere::generate)
}

impl Sphere {
    fn generate() -> Self {
        let cell = Polytope::new(Kind::Cell24);
        let mut vertices = [[0; 4]; PORTS];
        let mut adjacent = [0; PORTS];
        let mut index = [0; PORTS];
        for (old, p) in cell.verts.iter().enumerate() {
            let [x, y] = project(*p);
            let inside = x * x + y * y < 0.5;
            let sector =
                (m::atan2(y, x) * 6. / m::PI - if inside { 0.5 } else { 0. }).round() as i32;
            let i = (if inside { 12 } else { 0 }) + sector.rem_euclid(12) as usize;
            assert_eq!(vertices[i], [0; 4]);
            vertices[i] = std::array::from_fn(|j| (p[j] * m::sqrt(2.)).round() as i32);
            index[old] = i;
        }
        for [a, b] in cell.edges {
            let (i, j) = (index[usize::from(a)], index[usize::from(b)]);
            adjacent[i] |= 1 << j;
            adjacent[j] |= 1 << i;
        }
        let mut distance = [u8::MAX; PORTS];
        distance[0] = 0;
        let mut frontier = 1_u32;
        for step in 1..=3 {
            let mut next = 0;
            for i in ports(frontier) {
                next |= adjacent[i];
            }
            frontier = 0;
            for i in ports(next) {
                if distance[i] == u8::MAX {
                    distance[i] = step;
                    frontier |= 1 << i;
                }
            }
        }
        assert!(distance.iter().all(|d| *d <= 3));
        Self {
            vertices,
            adjacent,
            distance,
        }
    }
    pub fn point(&self, index: usize) -> Option<V4> {
        self.vertices.get(index).copied().map(unit)
    }
    pub fn neighbours(&self, index: usize) -> u32 {
        self.adjacent.get(index).copied().unwrap_or(0)
    }
    pub fn linked(&self, a: usize, b: usize) -> bool {
        b < PORTS && self.neighbours(a) & (1 << b) != 0
    }
    pub fn distance_home(&self, i: usize) -> Option<u8> {
        self.distance.get(i).copied()
    }
}

pub fn ports(mut mask: u32) -> impl Iterator<Item = usize> {
    mask &= (1 << PORTS) - 1;
    std::iter::from_fn(move || {
        if mask == 0 {
            return None;
        }
        let k = mask.trailing_zeros() as usize;
        mask &= mask - 1;
        Some(k)
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Needle {
    port: usize,
    arrow: Root,
    scale: i32,
}

impl Needle {
    pub const NORTH: Self = Self {
        port: 0,
        arrow: [-1, 1, 0, 0],
        scale: 1,
    };
    pub fn port(self) -> usize {
        self.port
    }
    pub fn raw(self) -> Root {
        self.arrow
    }
    pub fn scale(self) -> i32 {
        self.scale
    }
    pub fn vector(self) -> V4 {
        unit(self.arrow)
    }
    pub fn step(self, to: usize) -> Option<Self> {
        let s = chart();
        if self.scale >= 3_i32.pow(STEPS as u32) || !s.linked(self.port, to) {
            return None;
        }
        let p = s.vertices[self.port];
        let q = s.vertices[to];
        // For roots of length sqrt(2) on an edge, p.q = 1. The exact
        // denominator of u' = u - (p+q)(u.q)/3 divides 3^n. Even with
        // twelve hops, every component is bounded by sqrt(2)*531441.
        let k = dot(self.arrow, q);
        Some(Self {
            port: to,
            arrow: std::array::from_fn(|i| 3 * self.arrow[i] - (p[i] + q[i]) * k),
            scale: self.scale * 3,
        })
    }
    pub fn transit(self, to: usize, t: f64) -> Option<(V4, V4)> {
        let s = chart();
        if !s.linked(self.port, to) {
            return None;
        }
        Arc3::between(s.point(self.port)?, s.point(to)?)?.sample(self.vector(), t)
    }
    pub fn bearing(self) -> [f64; 3] {
        compass(unit(chart().vertices[self.port]), self.vector())
    }
}

/// A smooth tangent frame on the 3-sphere, including both poles. Here
/// the four coordinates are (real,i,j,k), and the frame is p*i,p*j,p*k.
pub fn compass(p: V4, tangent: V4) -> [f64; 3] {
    let (r, i, j, k) = (p.x, p.y, p.z, p.w);
    [v4(-i, r, k, -j), v4(-j, -k, r, i), v4(-k, j, -i, r)].map(|v| tangent.dot(v))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    Triangle,
    Turn,
    Order,
    South,
    Free,
}
impl Test {
    pub const ALL: [Self; 5] = [
        Self::Triangle,
        Self::Turn,
        Self::Order,
        Self::South,
        Self::Free,
    ];
    pub fn limit(self) -> usize {
        match self {
            Self::Triangle => 3,
            Self::Turn => 4,
            Self::Order | Self::South => 6,
            Self::Free => STEPS,
        }
    }
    /// Specify the bearing. Any physical route meeting it is accepted.
    pub fn goal(self) -> Option<Root> {
        match self {
            Self::Triangle => Some([-23, 23, 20, 0]),
            Self::Turn => Some([-17, 17, 0, 112]),
            Self::Order => Some([-521, 521, -400, -600]),
            Self::South => Some([729, -729, 0, 0]),
            Self::Free => None,
        }
    }
    pub fn target(self) -> Option<[f64; 3]> {
        Some(compass(chart().point(0)?, unit(self.goal()?)))
    }
    pub fn split(self, step: usize) -> bool {
        self == Self::Order && step == 3
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Route {
    hops: [u8; STEPS],
    count: u8,
    here: Needle,
}
impl Default for Route {
    fn default() -> Self {
        Self {
            hops: [0; STEPS],
            count: 0,
            here: Needle::NORTH,
        }
    }
}

impl Route {
    pub fn hops(&self) -> &[u8] {
        &self.hops[..usize::from(self.count)]
    }
    pub fn count(&self) -> usize {
        usize::from(self.count)
    }
    pub fn here(&self) -> Needle {
        self.here
    }
    pub fn read(test: Test, steps: &[u8]) -> Option<Self> {
        if steps.len() > test.limit() {
            return None;
        }
        let mut r = Self::default();
        for &b in steps {
            r = r.follow(test, usize::from(b))?;
        }
        Some(r)
    }
    pub fn follow(mut self, test: Test, to: usize) -> Option<Self> {
        let i = self.count();
        if i >= test.limit() || test.split(i + 1) && to != 0 {
            return None;
        }
        self.here = self.here.step(to)?;
        self.hops[i] = to as u8;
        self.count += 1;
        Some(self)
    }
    pub fn undo(&self, test: Test) -> Option<Self> {
        Self::read(test, self.hops().split_last()?.1)
    }
    pub fn meets(self, test: Test) -> bool {
        self.count() == test.limit()
            && self.here.port() == 0
            && test.goal() == Some(self.here.raw())
            && (test != Test::Order || self.hops[2] == 0)
    }
    pub fn angle(self) -> f64 {
        angle(self.here.bearing(), [1., 0., 0.])
    }
    /// In flight the comparison is in the local tangent frame. Only
    /// reaching home allows the two physical directions to be compared.
    pub fn error(self, test: Test) -> Option<f64> {
        let (a, b) = (self.here.bearing(), test.target()?);
        Some(angle(a, b))
    }

    /// Look up only paths that extend exactly what the player has flown.
    pub fn guidance(self, test: Test) -> Guide {
        let mut g = Guide::default();
        if test == Test::Free || self.count() >= test.limit() {
            return g;
        }
        for path in solutions(test) {
            if path.hops().starts_with(self.hops()) {
                g.count += 1;
                g.next |= 1 << path.hops()[self.count()];
            }
        }
        g
    }
}

/// A search from each end. At most 512 prefixes and 512 suffixes for
/// a six-arc voyage. Only the small set of full routes is kept for hints.
/// This table is never used to certify a user's result.
pub fn solutions(test: Test) -> &'static [Route] {
    static ROUTES: [OnceLock<Vec<Route>>; 4] = [const { OnceLock::new() }; 4];
    let Some(entry) = ROUTES.get(test as usize) else {
        return &[];
    };
    entry.get_or_init(|| find(test))
}
fn find(test: Test) -> Vec<Route> {
    use std::collections::BTreeMap;
    // Payloads at the meeting point are rescaled into the same exact
    // integer basis. The return bearing has already been multiplied by
    // 3^limit. Walking another k steps adds a factor 3^k. Their meeting
    // scale on the way out is 3^(limit-k), leaving a ratio of 9^k.
    let Some(target) = test.goal() else {
        return vec![];
    };
    let height = test.limit() / 2;
    let ratio = 9_i32.pow(height as u32);
    let backwards = Route {
        here: Needle {
            port: 0,
            arrow: target,
            scale: 3_i32.pow(test.limit() as u32),
        },
        ..Route::default()
    };
    let mut ends: BTreeMap<(usize, Root), Vec<Route>> = BTreeMap::new();
    visit(test, backwards, height, &mut |path| {
        let goal = path.here.raw();
        if goal.iter().all(|x| *x % ratio == 0) {
            ends.entry((path.here.port(), goal.map(|x| x / ratio)))
                .or_default()
                .push(path)
        }
    });
    let mut routes = vec![];
    visit(test, Route::default(), test.limit() - height, &mut |left| {
        if let Some(options) = ends.get(&(left.here.port(), left.here.raw())) {
            for right in options {
                let mut route = left;
                for &to in right.hops().iter().rev().skip(1).chain(std::iter::once(&0)) {
                    route = route.follow(test, usize::from(to)).expect("reverse edge");
                }
                assert!(route.meets(test));
                routes.push(route);
            }
        }
    });
    routes.sort_by_key(|r| r.hops);
    routes
}
fn visit(test: Test, root: Route, steps: usize, f: &mut impl FnMut(Route)) {
    if steps == 0 {
        f(root);
        return;
    }
    for next in ports(chart().neighbours(root.here.port())) {
        if let Some(path) = root.follow(test, next) {
            visit(test, path, steps - 1, f)
        }
    }
}

fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let len = |sign: f64| {
        m::sqrt(
            a.into_iter()
                .zip(b)
                .map(|(x, y)| {
                    let k = x + sign * y;
                    k * k
                })
                .sum(),
        )
    };
    360. * m::atan2(len(-1.), len(1.)) / m::PI
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Guide {
    pub next: u32,
    pub count: u32,
}

mod log;
pub use log::{Log, SLOT};

#[cfg(test)]
mod tests;
