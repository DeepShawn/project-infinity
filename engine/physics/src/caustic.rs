//! Weak-field, single-plane binary microlens. Screen coordinates and
//! source positions are in Einstein radii for the total lens mass.
//! Each shutter is evaluated from the retarded point images, never from
//! the GPU's finite source or its raster resolution.
use crate::jacobi::MU;
use inf_core::m;
mod complex;
mod curve;
use complex::{C, product, roots};
pub use curve::Fold;

/// Four projected separations for the same pair of masses.
pub const SPACING: [f64; 4] = [0.62, 1., 1.60, 2.28];
pub const SCALE: f64 = 32.;
pub const X_MAX: i8 = 32;
pub const Y_MAX: i8 = 24;
const MAIN: f64 = 1. - MU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    span: u8,
    x: i8,
    y: i8,
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Image {
    pub point: [f64; 2],
    /// Signed amplification of a point. Negative images reverse handedness.
    pub gain: f64,
    /// Relative to the first ray, in units 4 GM (1+z_L) / c³.
    pub delay: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Exposure {
    pub source: Source,
    images: [Image; 5],
    len: usize,
}
impl Source {
    pub fn new(span: u8, x: i8, y: i8) -> Option<Self> {
        ((span as usize) < SPACING.len()
            && (-X_MAX..=X_MAX).contains(&x)
            && (-Y_MAX..=Y_MAX).contains(&y))
        .then_some(Self { span, x, y })
    }
    pub fn span(self) -> u8 {
        self.span
    }
    pub fn x(self) -> i8 {
        self.x
    }
    pub fn y(self) -> i8 {
        self.y
    }
    pub fn point(self) -> [f64; 2] {
        [f64::from(self.x) / SCALE, f64::from(self.y) / SCALE]
    }
    pub fn lenses(self) -> [f64; 2] {
        let d = SPACING[self.span as usize];
        [-MU * d, MAIN * d]
    }
    /// Forward from sky to source. Light at either point mass is undefined.
    pub fn trace(self, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
        let [a, b] = self.lenses();
        let u = C(x - a, y);
        let v = C(x - b, y);
        if !x.is_finite() || !y.is_finite() || u.norm2() < 1e-18 || v.norm2() < 1e-18 {
            return None;
        }
        let s = C(x, y) - u * (MAIN / u.norm2()) - v * (MU / v.norm2());
        Some([s.0, s.1])
    }
    /// A touch in the image plane chooses the nearest reachable light
    /// source. Refuse rays outside the field rather than snapping at its rim.
    pub fn aim(self, ray: [f64; 2]) -> Option<Self> {
        let [x, y] = self.trace(ray)?;
        Self::new(
            self.span,
            (x * SCALE).round() as i8,
            (y * SCALE).round() as i8,
        )
    }
    fn map(self, z: C) -> (C, C, f64) {
        let [a, b] = self.lenses();
        let u = C::ONE / (z - C(a, 0.));
        let v = C::ONE / (z - C(b, 0.));
        let [x, y] = self.point();
        let offset = z - C(x, y);
        let residual = offset - (u * MAIN + v * MU).conj();
        // d s = d z + conjugate(shear * d z).
        let shear = u * u * MAIN + v * v * MU;
        let potential = 0.5 * (offset.norm2() + MAIN * m::ln(u.norm2()) + MU * m::ln(v.norm2()));
        (residual, shear, potential)
    }
    /// For a source on the mass axis the quintic may drop in degree.
    /// There is one monotone solution in each open interval. For y!=0
    /// the deflection coefficients sum to one, fixing both radii.
    fn axial(self, out: &mut Exposure) -> Option<()> {
        let [a, b] = self.lenses();
        let s = self.point()[0];
        for (mut lo, mut hi) in [(-5., a), (a, b), (b, 5.)] {
            for _ in 0..62 {
                let x = (lo + hi) * 0.5;
                if x - MAIN / (x - a) - MU / (x - b) < s {
                    lo = x
                } else {
                    hi = x
                }
            }
            out.record(C((lo + hi) * 0.5, 0.))?;
        }
        let d = b - a;
        let q = (s - a) / d;
        if 0. < q && q < 1. {
            let ra = MAIN / (1. - q);
            let rb = MU / q;
            let x = (ra - rb + d * d) / (2. * d);
            let v = ra - x * x;
            if v > 0. {
                out.record(C(a + x, v.sqrt()))?;
                out.record(C(a + x, -v.sqrt()))?;
            }
        }
        Some(())
    }
    fn oblique(self, out: &mut Exposure) -> Option<()> {
        let [a, b] = self.lenses();
        let s = C(self.point()[0], self.point()[1]);
        let p = [C(a * b, 0.), C(-a - b, 0.), C::ONE];
        let q = [C(-MAIN * b - MU * a, 0.), C::ONE, C::ZERO];
        let r = |k| std::array::from_fn::<_, 3, _>(|i| p[i] * (s.conj() - C(k, 0.)) + q[i]);
        let (u, v) = (r(a), r(b));
        let mut poly = [C::ZERO; 6];
        product(&mut poly, &u, &v, -s);
        product(&mut poly[1..], &u, &v, C::ONE);
        product(&mut poly, &p, &v, C(-MAIN, 0.));
        product(&mut poly, &p, &u, C(-MU, 0.));
        for z in roots::<5>(&poly)? {
            // Elimination forgets the conjugation constraint. A pair of
            // extra roots may exist. Check BEFORE Newton refinement.
            let residual = self.map(z).0.norm2();
            if residual < 1e-14 {
                out.record(z)?
            } else if !residual.is_finite() || residual < 1e-12 {
                return None;
            }
        }
        Some(())
    }
    /// No partial solutions are exposed to the player or the save codec.
    pub fn expose(self) -> Option<Exposure> {
        let mut out = Exposure {
            source: self,
            images: [Image::default(); 5],
            len: 0,
        };
        if self.y == 0 {
            self.axial(&mut out)?
        } else {
            self.oblique(&mut out)?;
        }
        let images = &mut out.images[..out.len];
        if !matches!(images.len(), 3 | 5)
            || (images.len() == 5 && (images.iter().map(|i| i.gain).sum::<f64>() - 1.).abs() > 1e-7)
            || images.iter().filter(|i| i.gain < 0.).count() * 2 != images.len() + 1
        {
            return None;
        }
        images.sort_by(|a, b| {
            a.delay
                .total_cmp(&b.delay)
                .then_with(|| a.point[1].total_cmp(&b.point[1]))
                .then_with(|| a.point[0].total_cmp(&b.point[0]))
        });
        let t = images[0].delay;
        for im in images {
            im.delay -= t
        }
        Some(out)
    }
}

impl Exposure {
    fn record(&mut self, mut z: C) -> Option<()> {
        let mut state = self.source.map(z);
        for _ in 0..3 {
            let (r, g, _) = state;
            if r.norm2() < 1e-31 {
                break;
            }
            let det = 1. - g.norm2();
            z = z - (r - (g * r).conj()) * (1. / det);
            state = self.source.map(z);
        }
        let (r, g, t) = state;
        let gain = 1. / (1. - g.norm2());
        if !(r.norm2() < 1e-22 && gain.is_finite() && t.is_finite())
            || self
                .images()
                .iter()
                .any(|other| (z - C(other.point[0], other.point[1])).norm2() < 1e-14)
        {
            return None;
        }
        self.images[self.len] = Image {
            point: [z.0, z.1],
            gain,
            delay: t,
        };
        self.len += 1;
        Some(())
    }
    pub fn images(&self) -> &[Image] {
        &self.images[..self.len]
    }
    pub fn last(&self) -> f64 {
        self.images[self.len - 1].delay
    }
    pub fn through(&self, t: f64) -> usize {
        self.images().iter().take_while(|i| i.delay <= t).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_aim_has_checked_images() {
        let mut counts = [0; 4];
        let mut close = f64::INFINITY;
        let mut signed: f64 = 0.;
        let mut peak: f64 = 0.;
        for span in 0..4 {
            for x in -X_MAX..=X_MAX {
                for y in -Y_MAX..=Y_MAX {
                    let s = Source::new(span, x, y).unwrap();
                    let photo = s.expose().unwrap_or_else(|| panic!("incomplete {s:?}"));
                    let a = photo.images();
                    assert_eq!(a[0].delay, 0.);
                    assert!(a[0].gain > 0.);
                    assert_eq!(photo.through(photo.last()), a.len());
                    for (i, image) in a.iter().enumerate() {
                        assert_eq!(s.aim(image.point), Some(s));
                        let [rx, ry] = s.trace(image.point).unwrap();
                        assert!((rx - s.point()[0]).abs().max((ry - s.point()[1]).abs()) < 1e-11);
                        peak = peak.max(image.gain.abs());
                        for other in &a[..i] {
                            let [x, y] = image.point;
                            let [u, v] = other.point;
                            close = close.min(((x - u) * (x - u) + (y - v) * (y - v)).sqrt())
                        }
                    }
                    if a.len() == 5 {
                        counts[span as usize] += 1;
                        signed = signed.max((a.iter().map(|i| i.gain).sum::<f64>() - 1.).abs());
                    }
                }
            }
        }
        eprintln!("five images {counts:?}, closest {close}, peak {peak}, signed residual {signed}");
        assert!(close > 1e-5 && signed < 1e-6 && counts.iter().all(|&n| n > 0));
    }
}
