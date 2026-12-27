//! Three-dimensional impressions left by one four-dimensional solid.
use inf_core::{Rot4, Sim4, m};
use inf_dimension::{
    Hyperplane, Kind, Polytope, Section,
    fit::{Contact, contact},
};

pub mod card;
pub mod workshop;

pub const STONES: [Kind; 4] = [Kind::Cell8, Kind::Cell16, Kind::Cell5, Kind::Cell24];
pub const LIMIT: i8 = 3;
pub const TURN: i32 = 15;
pub const TOLERANCE: f64 = 0.0001;
pub type Pose = [i8; 3];
pub const FLAT: Pose = [0; 3];

/// Rotations sharing W do not commute. Match the order printed on the dials.
pub fn orient(q: Pose) -> Sim4 {
    let spin = |axis: usize| {
        Rot4::plane(
            axis,
            3,
            f64::from(q[axis]) * m::TAU * f64::from(TURN) / 360.,
        )
    };
    Sim4 {
        r: (spin(2) * spin(1) * spin(0)).mat(),
        ..Sim4::ID
    }
}

pub fn planes(body: &Polytope) -> [Hyperplane; 3] {
    [-0.804, 0., 0.911].map(|w| Hyperplane::at_w(w * body.inradius))
}

#[derive(Clone, Debug)]
pub struct Cast(pub [Section; 3]);
impl Cast {
    pub fn cut(body: &Polytope, q: Pose) -> Self {
        let t = orient(q);
        Self(planes(body).map(|h| {
            let mut out = Section::default();
            body.section(&h, &t, &mut out);
            out
        }))
    }
    pub fn fit(&self, mould: &Self) -> Option<[Contact; 3]> {
        let test = |i: usize| contact(&self.0[i], &mould.0[i]);
        Some([test(0)?, test(1)?, test(2)?])
    }
    pub fn matches(&self, mould: &Self) -> bool {
        self.fit(mould)
            .is_some_and(|contacts| contacts.iter().all(|p| p.distance <= TOLERANCE))
    }
}

pub fn poses() -> impl Iterator<Item = Pose> {
    let range = -LIMIT..=LIMIT;
    range.clone().flat_map(move |z| {
        let range = range.clone();
        range
            .clone()
            .flat_map(move |y| range.clone().map(move |x| [x, y, z]))
    })
}

#[cfg(test)]
mod tests;
