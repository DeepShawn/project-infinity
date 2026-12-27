//! Follow which procedural body supplied each part. Replaying their competition and
//! recording just one role is cheaper than keeping the pedigree of every world visited.
//! An individual is a (generation,slot) pair. Equal values are not identity.

use super::*;
use inf_core::hash;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Origin {
    world: World,
    seed: u64,
    pairs: u8,
    kind: u8,
}

impl Origin {
    pub fn at(land_seed: u64, fauna: &Fauna, kind: usize) -> Option<Self> {
        let role = ROLES.get(kind)?;
        let first = fauna.kinds.first()?;
        if fauna.kinds.get(kind)?.role != *role || first.role != Role::Herd {
            return None;
        }
        Some(Self {
            seed: hash::seed(land_seed, 0xfa11a),
            world: fauna.world,
            pairs: first.form.pairs as u8,
            kind: kind as u8,
        })
    }

    /// Reconstruct exactly the same competition (including the other roles).
    pub fn follow(&self) -> Family {
        let mut journal = Journal {
            kind: self.kind as usize,
            rows: Vec::with_capacity(AGES),
            links: [Link::default(); FOLK],
        };
        let first = Genome::random(&mut Rng::new(self.seed));
        select(
            self.seed,
            &self.world,
            &first,
            self.pairs as usize,
            AGES,
            Some(&mut journal),
        );
        Family::weave(*self, journal.rows)
    }

    pub fn kind(self) -> usize {
        self.kind as usize
    }

    pub fn role(self) -> Role {
        ROLES[self.kind()]
    }

    pub fn legs(self) -> usize {
        if self.role() == Role::Flyer {
            self.pairs.min(2) as usize
        } else {
            self.pairs as usize
        }
    }
}

// The mask remembers the actual choices, before small changes to the child.
// A copied champion has identical parents. Unused draws have no second strand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Link {
    a: u8,
    b: u8,
    second: u32,
}

impl Link {
    fn parent(self, part: usize) -> u8 {
        if (1 << part) & self.second == 0 {
            self.a
        } else {
            self.b
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    bodies: [Genome; FOLK],
    links: [Link; FOLK],
    best: u8,
}

pub(super) struct Journal {
    pub(super) kind: usize,
    rows: Vec<Row>,
    links: [Link; FOLK],
}

impl Journal {
    pub(super) fn row(&mut self, all: &[Genome], best: usize) {
        self.rows.push(Row {
            bodies: std::array::from_fn(|slot| all[slot]),
            best: best as u8,
            links: self.links,
        });
    }

    pub(super) fn link(&mut self, slot: usize, a: usize, b: usize, second: u32) {
        self.links[slot] = Link {
            a: a as u8,
            b: b as u8,
            second,
        };
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    origin: Origin,
    rows: Vec<Row>,
    // One slot per trait, per generation. Derived, never taken from a file.
    trail: [[u8; GENES]; AGES],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub slot: u8,
    pub body: Genome,
    pub winner: bool,
    /// The part changed between selection and birth. Generation zero has no known parent.
    pub changed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Junction {
    /// Counting forward from zero. Both traits came from this one individual.
    pub together: usize,
    /// The last generation they are apart before reaching the tip.
    pub apart: usize,
}

impl Family {
    fn weave(origin: Origin, rows: Vec<Row>) -> Self {
        let mut trail = [[0; GENES]; AGES];
        trail[AGES - 1].fill(rows[AGES - 1].best);
        for age in (1..AGES).rev() {
            for part in 0..GENES {
                let link = rows[age].links[trail[age][part] as usize];
                trail[age - 1][part] = link.parent(part);
            }
        }
        Self {
            origin,
            rows,
            trail,
        }
    }

    pub fn origin(&self) -> Origin {
        self.origin
    }

    pub fn at(&self, age: usize, part: usize) -> Option<Step> {
        let slot = *self.trail.get(age)?.get(part)?;
        let row = &self.rows[age];
        let body = row.bodies[slot as usize];
        let changed = age > 0 && {
            let parent = self.trail[age - 1][part] as usize;
            self.rows[age - 1].bodies[parent].0[part] != body.0[part]
        };
        Some(Step {
            slot,
            body,
            winner: slot == row.best,
            changed,
        })
    }

    /// Going back from the present, first leave the common stem, then take
    /// the first actual reunion. The starting population may predate it.
    pub fn junction(&self, a: usize, b: usize) -> Option<Junction> {
        if a >= GENES || b >= GENES || a == b {
            return None;
        }
        let apart = self.trail.iter().rposition(|v| v[a] != v[b])?;
        let together = self.trail[..apart].iter().rposition(|v| v[a] == v[b])?;
        Some(Junction { together, apart })
    }

    pub fn confirms(&self, land: u64, f: &Fauna) -> bool {
        if Origin::at(land, f, self.origin.kind()) != Some(self.origin) {
            return false;
        }
        let species = &f.kinds[self.origin.kind()];
        species.line.line.len() == AGES
            && species.gene == self.rows[AGES - 1].bodies[self.rows[AGES - 1].best as usize]
            && self
                .rows
                .iter()
                .zip(&species.line.line)
                .all(|(r, k)| r.bodies[r.best as usize] == *k)
    }
}

impl Codec for Origin {
    fn enc(&self, w: &mut Writer) {
        self.seed.enc(w);
        w.u8(self.pairs);
        w.u8(self.kind);
        let e = self.world;
        [
            e.g, e.temp, e.air, e.wet, e.grass, e.leaves, e.shrub, e.crown.0, e.crown.1,
        ]
        .enc(w);
    }

    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        let seed = u64::dec(r)?;
        let pairs = r.u8()?;
        let kind = r.u8()?;
        let mut numbers = [0.; 9];
        for n in &mut numbers {
            *n = r.finite()?;
        }
        let [g, temp, air, wet, grass, leaves, shrub, lo, hi] = numbers;
        if !(1..=4).contains(&pairs)
            || kind as usize >= ROLES.len()
            || g <= 0.
            || temp <= 0.
            || numbers.iter().any(|v| *v < 0. || *v > 1e6)
        {
            return Err(DecodeError::BadValue("family origin"));
        }
        Ok(Self {
            seed,
            pairs,
            kind,
            world: World {
                g,
                temp,
                air,
                wet,
                grass,
                leaves,
                shrub,
                crown: (lo, hi),
            },
        })
    }
}

// Worker protocol only. Count and layout are fixed by this engine, preventing
// an oversized length from forcing allocation. The public save carries no rows.
impl Codec for Family {
    fn enc(&self, w: &mut Writer) {
        self.origin.enc(w);
        for row in &self.rows {
            w.u8(row.best);
            for (body, link) in row.bodies.iter().zip(&row.links) {
                body.enc(w);
                w.u8(link.a);
                w.u8(link.b);
                link.second.enc(w);
            }
        }
    }

    fn dec(r: &mut Reader) -> Result<Self, DecodeError> {
        let origin = Origin::dec(r)?;
        let mut rows = Vec::with_capacity(AGES);
        for age in 0..AGES {
            let best = r.u8()?;
            if best as usize >= FOLK {
                return Err(DecodeError::BadValue("family winner"));
            }
            let mut bodies = [Genome([0.; GENES]); FOLK];
            let mut links = [Link::default(); FOLK];
            for (body, link) in bodies.iter_mut().zip(&mut links) {
                *body = Genome::dec(r)?;
                *link = Link {
                    a: r.u8()?,
                    b: r.u8()?,
                    second: u32::dec(r)?,
                };
                if link.a as usize >= FOLK
                    || link.b as usize >= FOLK
                    || link.second >= 1 << GENES
                    || (age == 0 && *link != Link::default())
                {
                    return Err(DecodeError::BadValue("family link"));
                }
            }
            rows.push(Row {
                best,
                bodies,
                links,
            });
        }
        Ok(Self::weave(origin, rows))
    }
}

#[cfg(test)]
mod tests;
