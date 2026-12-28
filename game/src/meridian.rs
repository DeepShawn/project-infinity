//! The seventh star. Bearings from completed expeditions become baselines
//! for a distance measurement. Save the independent observations so an
//! island the player later redraws won't erase the sighting.
use crate::{bezel, reef, ripple, sling, sonar, undertow};
pub mod dither;
pub mod sky;
use dither::{Camera, Proof};
#[cfg(test)]
std::thread_local! {
    static RECOVERIES: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}
use sky::{POSTS, Plate, Sky, TIMES};

pub const SLOT: &str = "parallax";
pub const SLOTS: [&str; POSTS] = [
    ripple::SLOT,
    reef::SLOT,
    sling::SLOT,
    bezel::SLOT,
    sonar::SLOT,
    undertow::SLOT,
];
const LENGTH: [usize; POSTS] = [4, 20, 7, 16, 5, 7];

/// Each station has four observing positions. Recover the selected
/// exposure from a successful measurement, never from the saved score.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Reading {
    station: usize,
    time: usize,
    count: usize,
    bytes: Vec<u8>,
}
impl Reading {
    pub fn read(station: usize, bytes: &[u8]) -> Option<Self> {
        // Standalone exposures contain only seed-independent single-light
        // records. The photo does not make a claim about any double light.
        Self::recover(station, bytes, None)
    }
    fn recover(station: usize, bytes: &[u8], profile_seed: Option<u64>) -> Option<Self> {
        let size = *LENGTH.get(station)?;
        if bytes.len() != size && !(profile_seed.is_some() && station == 5 && bytes.len() == 19) {
            return None;
        }
        #[cfg(test)]
        RECOVERIES.with(|q| q.set(q.get() + 1));
        let (time, count) = match station {
            0 => {
                let b = ripple::Plates::read(bytes)?;
                let q = (0..3).rev().find_map(|j| b.setting(j))?;
                (q.phase, b.count())
            }
            1 => {
                let chart = reef::Chart::read(bytes)?;
                let n = chart.count() as usize;
                if n == 0 {
                    return None;
                }
                let mut sea = chart.sea();
                sea.advance(inf_physics::membrane::END);
                (reef::choose(&sea)?.phase, n)
            }
            2 => {
                let sky = sling::Histories::build()?;
                let b = sling::Book::read(bytes, &sky)?;
                let [x, y] = (0..3).rev().find_map(|j| b.mark_at(j))?.at();
                ((x + y) as usize, b.count())
            }
            3 => {
                let b = bezel::Book::read(bytes)?;
                let [blue, _, delay] = (0..3).rev().find_map(|j| b.record(j))?.raw();
                (usize::from(blue + delay), b.count())
            }
            4 => {
                let b = sonar::Book::read(bytes)?;
                let array = (0..3).rev().find_map(|j| b.record(j))?;
                (
                    array.selected.trailing_zeros() as usize + usize::from(array.turn),
                    b.count(),
                )
            }
            5 => {
                // Validate the whole live book with the original player seed,
                // even when the telescope points at a different sky.
                let b = undertow::Book::read(bytes, profile_seed.unwrap_or(0))?;
                let (t, site) = (0..3).rev().find_map(|j| b.record(j))?;
                (site + (t.shift + 8) as usize, b.count())
            }
            _ => return None,
        };
        Some(Self {
            station,
            time: time % TIMES,
            count,
            bytes: {
                let mut raw = bytes[..size].to_vec();
                if station == 5 {
                    raw[0] = 1;
                }
                raw
            },
        })
    }
    pub fn count(&self) -> usize {
        self.count
    }
    pub fn eye(&self) -> usize {
        1 + self.station * TIMES + self.time
    }
}

#[derive(Clone)]
pub struct Survey {
    pub sky: Sky,
    pub origin: Plate,
    pub seed: u64,
    plates: [Option<Plate>; POSTS],
    // Sample once on arrival, never scan 55 * 85 light rays per camera per frame.
    bands: [u128; POSTS + 1],
    readings: [Option<Reading>; POSTS],
    // The live wave record can include seed-bound bookmarks which have
    // deliberately been left out of a portable photograph.
    validated_tape: Option<(u64, [u8; 19])>,
}
impl Survey {
    pub fn new(seed: u64) -> Self {
        let sky = Sky::build(seed);
        let origin = sky.expose(0);
        let mut bands = [0; POSTS + 1];
        bands[0] = origin.mask();
        Self {
            seed,
            sky,
            origin,
            bands,
            plates: std::array::from_fn(|_| None),
            readings: std::array::from_fn(|_| None),
            validated_tape: None,
        }
    }
    pub fn retune(&mut self, seed: u64) {
        let reads = std::mem::take(&mut self.readings);
        let tape = self.validated_tape;
        *self = Self::new(seed);
        for read in reads.into_iter().flatten() {
            self.add(read);
        }
        self.validated_tape = tape;
    }
    pub fn add(&mut self, r: Reading) {
        let j = r.station;
        if j == 5 {
            self.validated_tape = None;
        }
        let photo = self.sky.expose(r.eye());
        self.bands[j + 1] = photo.mask();
        self.plates[j] = Some(photo);
        self.readings[j] = Some(r);
    }
    /// A previous valid measurement belongs to this station and to these
    /// exact bytes. Recheck a replacement before admitting it. A missing or
    /// rejected book withdraws its telescope, including its candidate bits.
    pub(crate) fn update(&mut self, i: usize, raw: Option<&[u8]>, profile_seed: u64) {
        let Some(old) = self.readings.get(i) else {
            return;
        };
        let tape = match (i, raw) {
            (5, Some(bytes)) if bytes.len() == 19 => {
                <[u8; 19]>::try_from(bytes).ok().map(|b| (profile_seed, b))
            }
            _ => None,
        };
        if i == 5 && self.validated_tape.is_some() {
            if self.validated_tape == tape {
                return;
            }
            self.validated_tape = None;
        }
        if old.as_ref().map(|r| r.bytes.as_slice()) == raw {
            return;
        }
        if let Some(read) = raw.and_then(|b| Reading::recover(i, b, Some(profile_seed))) {
            self.add(read);
            if i == 5 {
                self.validated_tape = tape;
            }
        } else {
            self.readings[i] = None;
            self.plates[i] = None;
            self.bands[i + 1] = 0;
        }
    }
    pub fn plate(&self, j: usize) -> Option<&Plate> {
        self.plates.get(j)?.as_ref()
    }
    pub fn reading(&self, j: usize) -> Option<&Reading> {
        self.readings.get(j)?.as_ref()
    }
    pub fn count(&self) -> usize {
        self.plates.iter().flatten().count()
    }
    pub fn sees(&self, i: usize, k: u8) -> bool {
        k <= sky::LAST && self.bands.get(i).is_some_and(|m| m & (1 << k) != 0)
    }
    pub fn matches(&self, k: u8) -> usize {
        (0..=POSTS).filter(|&i| self.sees(i, k)).count()
    }
    pub fn common(&self) -> u128 {
        self.bands[1..]
            .iter()
            .enumerate()
            .filter(|(j, _)| self.plates[*j].is_some())
            .fold(self.bands[0], |m, (_, v)| m & v)
    }
    pub fn sight(&self, k: u8) -> Option<Sighting> {
        if k > sky::LAST || self.matches(k) != self.count() + 1 {
            return None;
        }
        let mut rows = self.readings.iter().flatten();
        let [a, b] = [rows.next()?, rows.next()?];
        Some(Sighting {
            seed: self.seed,
            focus: k,
            sites: [a.clone(), b.clone()],
            supplement: None,
        })
    }
}

/// A print contains the sky seed, focus and two independent exposures.
/// An observing time alone would not prove a trip into either world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sighting {
    pub seed: u64,
    pub focus: u8,
    sites: [Reading; 2],
    supplement: Option<Proof>,
}
impl Sighting {
    pub fn eyes(&self) -> [usize; 2] {
        self.sites.each_ref().map(Reading::eye)
    }
    pub fn camera(&self) -> Option<Camera> {
        Camera::new(self.seed, self.eyes())
    }
    pub fn supplement(&self) -> Option<Proof> {
        self.supplement
    }
    /// Persist the exposure choices and distance only after reproducing
    /// them from the two original stations. Scores are never serialized.
    pub fn record(&mut self, proof: Proof) -> bool {
        if !self.camera().is_some_and(|c| c.check(proof)) {
            return false;
        }
        self.supplement = Some(proof);
        true
    }
    pub fn write(&self) -> Vec<u8> {
        let mut data = vec![1, self.focus];
        data.extend_from_slice(&self.seed.to_le_bytes());
        for s in &self.sites {
            data.push(s.station as u8);
            data.extend_from_slice(&s.bytes);
        }
        if let Some(proof) = self.supplement {
            data[0] = 2;
            data.extend_from_slice(&proof.taps.to_le_bytes());
            data.push(proof.focus);
        }
        data
    }
    pub fn read(data: &[u8]) -> Option<Self> {
        let mut review = Review::parse(data)?;
        loop {
            if let std::ops::ControlFlow::Break(outcome) = review.advance(None) {
                return outcome;
            }
        }
    }
}

/// A structurally sound print is still untrusted. Revalidate its stations
/// one at a time, optionally reusing measurements from this same session.
pub(crate) struct Review {
    seed: u64,
    focus: u8,
    rows: [(usize, Vec<u8>); 2],
    first: Option<Reading>,
    supplement: Option<Proof>,
}
impl Review {
    pub(crate) fn parse(data: &[u8]) -> Option<Self> {
        let [edition, focus, rest @ ..] = data else {
            return None;
        };
        let (seed, raw) = rest.split_at_checked(8)?;
        let (mut tail, supplement) = match (*edition, raw) {
            (1, _) => (raw, None),
            (2, [head @ .., a, b, focus]) => (
                head,
                Some(Proof {
                    taps: u16::from_le_bytes([*a, *b]),
                    focus: *focus,
                }),
            ),
            _ => return None,
        };
        let seed = u64::from_le_bytes(seed.try_into().ok()?);
        if *focus > sky::LAST || tail.len() > 38 {
            return None;
        }
        let mut rows = [(0, Vec::new()), (0, Vec::new())];
        for row in &mut rows {
            let (&s, part) = tail.split_first()?;
            let i = usize::from(s);
            let (raw, end) = part.split_at_checked(*LENGTH.get(i)?)?;
            *row = (i, raw.to_vec());
            tail = end;
        }
        if !tail.is_empty() || rows[0].0 >= rows[1].0 {
            return None;
        }
        Some(Self {
            seed,
            focus: *focus,
            rows,
            first: None,
            supplement,
        })
    }
    pub(crate) fn advance(
        &mut self,
        live: Option<&Survey>,
    ) -> std::ops::ControlFlow<Option<Sighting>> {
        use std::ops::ControlFlow::{Break, Continue};
        let (i, raw) = &self.rows[usize::from(self.first.is_some())];
        let existing = live.and_then(|s| s.reading(*i)).filter(|r| r.bytes == *raw);
        let Some(read) = existing.cloned().or_else(|| Reading::read(*i, raw)) else {
            return Break(None);
        };
        let Some(first) = self.first.take() else {
            self.first = Some(read);
            return Continue(());
        };
        let mut scope = Survey::new(self.seed);
        scope.add(first);
        scope.add(read);
        let Some(mut sighting) = scope.sight(self.focus) else {
            return Break(None);
        };
        if let Some(proof) = self.supplement
            && !sighting.record(proof)
        {
            return Break(None);
        }
        Break(Some(sighting))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_sky_is_certified_by_offsets_and_an_independent_depth() {
        let mut survey = Survey::new(7);
        survey.add(Reading::read(0, &[1, 12, 255, 255]).unwrap());
        survey.add(Reading::read(4, &[1, 5, 0, 0, 0]).unwrap());
        let mut sight = survey.sight(48).unwrap();
        let plain = sight.write();
        assert_eq!(plain[0], 1);
        assert_eq!(Sighting::read(&plain), Some(sight.clone()));
        let taps = 0x4812;
        let camera = sight.camera().unwrap();
        let frame = camera.stack(taps).unwrap();
        let focus = frame.shared().trailing_zeros() as u8;
        assert_ne!(focus, sight.focus);
        assert!(sight.record(Proof { taps, focus }));
        let encoded = sight.write();
        assert_eq!(encoded.len(), plain.len() + 3);
        assert_eq!(encoded[0], 2);
        assert_eq!(Sighting::read(&encoded), Some(sight.clone()));
        assert!(!sight.record(Proof { taps: 15, focus }));
        assert_eq!(sight.write(), encoded);
        for n in 0..encoded.len() {
            assert_eq!(Sighting::read(&encoded[..n]), None);
        }
        for i in [0, 1, 2, plain.len(), plain.len() + 1, plain.len() + 2] {
            let mut bad = encoded.clone();
            bad[i] ^= 1;
            assert!(Sighting::read(&bad).is_none());
        }
        for version in [0, 1, 3, 255] {
            let mut bad = encoded.clone();
            bad[0] = version;
            assert!(Sighting::read(&bad).is_none());
        }
        let mut longer = encoded;
        longer.push(0);
        assert!(Sighting::read(&longer).is_none());
    }

    #[test]
    fn retuning_the_camera_never_retunes_a_double_rescue() {
        use crate::undertow::{Book, Receiver, Tuning, duet};
        use inf_physics::membrane::mirror::SAMPLES;
        let seed = crate::app::Profile::default().seed;
        let tune = Tuning {
            stereo: true,
            port: 0,
            shift: 0,
        };
        let mut book = Book::default();
        assert!(book.mark(0, tune, 7));
        let plain = book.write();
        let sound = duet::distress(0, seed, 0).unwrap();
        let mut rx = Receiver::listen_both(0, tune, &sound).unwrap();
        rx.advance(SAMPLES);
        assert!(rx.suppress(33));
        rx.advance(SAMPLES);
        assert!(book.log_call(0, &rx, 8));
        let double = book.write();
        let mut map = Survey::new(seed);
        map.retune(seed.wrapping_add(5));
        map.update(5, Some(&double), seed);
        assert_eq!(map.reading(5), Reading::read(5, &plain).as_ref());
        assert!(map.reading(5).is_some());
        assert!(Reading::read(5, &double).is_none());
        let verified = map.validated_tape;
        assert!(verified.is_some());
        map.retune(seed.wrapping_add(10));
        assert_eq!(map.validated_tape, verified);
        RECOVERIES.with(|q| q.set(0));
        map.update(5, Some(&double), seed);
        RECOVERIES.with(|q| assert_eq!(q.get(), 0));
        let mut corrupted = double.clone();
        corrupted[9] = 9;
        map.update(5, Some(&corrupted), seed);
        RECOVERIES.with(|q| assert_eq!(q.get(), 1));
        assert!(map.reading(5).is_none() && map.validated_tape.is_none());
        map.update(5, Some(&double), seed);
        map.update(5, Some(&plain), seed);
        assert!(map.reading(5).is_some() && map.validated_tape.is_none());
        map.update(5, Some(&double), seed);
        map.update(5, None, seed);
        assert!(map.reading(5).is_none() && map.validated_tape.is_none());
        map.update(5, Some(&double), seed);

        map.add(Reading::read(4, &[1, 5, 0, 0, 0]).unwrap());
        let photo = map.sight(map.common().trailing_zeros() as u8).unwrap();
        assert_eq!(Sighting::read(&photo.write()), Some(photo));
        map.update(5, Some(&double), seed.wrapping_add(1));
        assert!(map.reading(5).is_none());
    }

    #[test]
    fn every_pair_of_expeditions_finds_the_same_depth() {
        let mut chart = reef::Chart::default();
        chart.line(23, 71, true);
        let mut clock = [0; 16];
        clock[..4].copy_from_slice(&[1, 99, 0, 1]);
        let witnesses: [&[u8]; POSTS] = [
            &[1, 12, 255, 255],
            &chart.write(),
            &[1, 29, 20, 14, 20, 21, 35],
            &clock,
            &[1, 5, 85, 192, 4],
            &[1, 8, 8, 12, 24, 54, 12],
        ];
        let readings: [Reading; POSTS] =
            std::array::from_fn(|i| Reading::read(i, witnesses[i]).unwrap());
        for i in 0..POSTS {
            for j in 0..i {
                let mut map = Survey::new(7);
                assert_eq!(map.common().count_ones(), 7);
                map.add(readings[i].clone());
                let two = map.common();
                assert_eq!(two.count_ones(), 2);
                assert!(map.sight(two.trailing_zeros() as u8).is_none());
                map.add(readings[j].clone());
                assert_eq!(map.common(), 1 << 48);
                let result = map.sight(48).unwrap();
                assert!(map.sight(47).is_none());
                assert_eq!(Sighting::read(&result.write()), Some(result));
            }
        }
    }
    #[test]
    fn revisiting_six_stations_replays_only_changed_observations() {
        let mut chart = reef::Chart::default();
        chart.line(23, 71, true);
        let mut clock = [0; 16];
        clock[..4].copy_from_slice(&[1, 99, 0, 1]);
        let witnesses: [&[u8]; POSTS] = [
            &[1, 12, 255, 255],
            &chart.write(),
            &[1, 29, 20, 14, 20, 21, 35],
            &clock,
            &[1, 5, 85, 192, 4],
            &[1, 8, 8, 12, 24, 54, 12],
        ];
        let mut saved = Survey::new(7);
        for j in [2, 5] {
            saved.add(Reading::read(j, witnesses[j]).unwrap());
        }
        let record = saved.sight(48).unwrap();
        let mut live = Survey::new(7);
        for (iteration, expected) in [(0, 6), (1, 0), (2, 0), (3, 1)] {
            RECOVERIES.with(|q| q.set(0));
            for (j, &b) in witnesses.iter().enumerate() {
                let bytes = (iteration != 2 || j != 2).then_some(b);
                live.update(j, bytes, 7);
            }
            if iteration == 0 {
                let mut check = Review::parse(&record.write()).unwrap();
                assert!(check.advance(Some(&live)).is_continue());
                assert_eq!(
                    check.advance(Some(&live)),
                    std::ops::ControlFlow::Break(Some(record.clone()))
                );
            }
            let n = RECOVERIES.with(|q| q.get());
            println!(
                "pass {iteration} restored {} stations, replayed {n}",
                live.count()
            );
            assert_eq!(
                (live.count(), n),
                (if iteration == 2 { 5 } else { 6 }, expected)
            );
        }
    }
    #[test]
    fn records_check_the_observations_not_only_the_code() {
        let mut map = Survey::new(7);
        map.add(Reading::read(0, &[1, 12, 255, 255]).unwrap());
        map.add(Reading::read(4, &[1, 5, 0, 0, 0]).unwrap());
        let mut bytes = map.sight(48).unwrap().write();
        assert_eq!(bytes.len(), 21);
        for len in 0..bytes.len() {
            assert!(Sighting::read(&bytes[..len]).is_none())
        }
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(Review::parse(&extra).is_none());
        let mut twin = bytes[..15].to_vec();
        twin.extend_from_slice(&bytes[10..15]);
        assert!(Review::parse(&twin).is_none());
        bytes[1] = 42; // both can be legal readings in isolation
        assert!(Sighting::read(&bytes).is_none());
        bytes[1] = 48;
        bytes[12] = 0;
        assert!(Sighting::read(&bytes).is_none());
        bytes[12] = 12;
        bytes[17] = 0;
        assert!(Sighting::read(&bytes).is_none());
        assert!(Reading::read(1, &[0; 20]).is_none());
        assert!(Reading::read(6, &[]).is_none());
    }
}
