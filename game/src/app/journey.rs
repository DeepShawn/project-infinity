//! A second, independent journey. Its immutable base is replaced in one
//! storage write, then ordinary per-document saves shadow that base. A new
//! import never reuses a previous overlay, including tombstones.
use super::{Host, Profile, explore, play, studio::SLOTS};
use crate::session::reel::{Reel, Source};
use crate::{
    courier::Letter,
    draft::Plan,
    explore::{folk::Era, path::Address},
    levels,
    sandbox::{World, book::Shelf, scenes::SCENES},
};
use inf_core::{
    Codec,
    save::{Kind, Save, tag},
};

mod view;
pub(super) use view::Passage;

// These names are private to the engine. No untrusted file chooses a storage key.
const FILES: [(&str, &[u8; 4]); 26] = [
    ("profile", b"PROF"),
    ("explore", b"EXPL"),
    ("annals", b"ANNA"),
    ("sandbox", b"LABS"),
    ("scripts", b"BOOK"),
    (crate::courier::KEY, b"POST"),
    (SLOTS[0], b"DRF1"),
    (SLOTS[1], b"DRF2"),
    (SLOTS[2], b"DRF3"),
    ("notebook", b"NOTE"),
    ("visit", b"RLY1"),
    (crate::harbor::Folio::SLOT, b"CHRT"),
    (levels::loom::paper::SLOT, b"WEAV"),
    (crate::tide::voyage::SLOT, b"COAS"),
    (crate::umbra::SLOT, b"PLAT"),
    (crate::facets::workshop::SLOT, b"ROCK"),
    (crate::axiom::book::SLOT, b"TEST"),
    (crate::braid::exposure::SLOT, b"SEAM"),
    (crate::ripple::SLOT, b"WAVE"),
    (crate::reef::SLOT, b"ISLE"),
    (crate::sling::SLOT, b"BOWS"),
    (crate::bezel::SLOT, b"RAYS"),
    (crate::sonar::SLOT, b"EARS"),
    (crate::undertow::SLOT, b"TAPE"),
    (crate::meridian::SLOT, b"STAR"),
    (crate::dark_star::SLOT, b"DARK"),
];
const PASS: &[u8; 4] = b"PASS";
const V1: u16 = 1;
const WITH_VISIT: u16 = 2;
const WITH_CHARTS: u16 = 3;
const WITH_LOOM: u16 = 4;
const WITH_COAST: u16 = 5;
const WITH_PLATE: u16 = 6;
const WITH_CASTS: u16 = 7;
const WITH_CLAIMS: u16 = 8;
const WITH_CUT: u16 = 9;
const WITH_WAVES: u16 = 10;
const WITH_REEFS: u16 = 11;
const WITH_BOWS: u16 = 12;
const WITH_RAYS: u16 = 13;
const WITH_EARS: u16 = 14;
const WITH_TAPE: u16 = 15;
const WITH_STAR: u16 = 16;
const WITH_DARK: u16 = 17;
const LIMIT: usize = 24 << 20;
const INDEX: &str = "transfer_index";
const BASE: &str = "transfer_base";

#[derive(Default)]
pub struct Cabin {
    generation: u64,
    base: Option<Pack>,
}

impl Cabin {
    pub fn away(&self) -> bool {
        self.base.is_some()
    }
    pub fn available(&self) -> bool {
        self.generation > 0
    }
}

#[derive(Debug)]
struct Pack {
    base: Save,
    info: Summary,
}

#[derive(Default, Debug)]
struct Summary {
    rooms: usize,
    marks: usize,
    hours: f64,
    drafts: usize,
    charts: usize,
    coast: usize,
    plate: bool,
    casts: Option<usize>,
    claims: Option<usize>,
    pins: Option<usize>,
    shores: Option<usize>,
    rocks: Option<u32>,
    bows: Option<usize>,
    rays: Option<usize>,
    ears: Option<usize>,
    tapes: Option<usize>,
    duets: usize,
    depth: Option<u8>,
    dark: Option<usize>,
    second: Option<u8>,
    scripts: usize,
    courier: usize,
    world: Option<(u64, usize)>,
    digest: u64,
    explore: bool,
    cities: usize,
    visit: Option<(String, u64)>,
    omitted: bool,
}

fn tag_for(key: &str) -> Option<&'static [u8; 4]> {
    FILES.iter().find_map(|(k, t)| (*k == key).then_some(*t))
}

fn overlay(key: &str) -> String {
    // Received drawings and guest sandboxes remain isolated on this device.
    format!("transfer_data_{key}")
}

pub(super) fn load<H: Host + ?Sized>(h: &H, key: &str) -> Option<Vec<u8>> {
    let c = h.cabin();
    let Some(b) = &c.base else {
        return h.read_disk(key);
    };
    if let Some(mut v) = h.read_disk(&overlay(key))
        && v.starts_with(&c.generation.to_le_bytes())
    {
        // Empty means deleted here. Do not resurrect the copy in the base.
        return (v.len() > 8).then(|| v.split_off(8));
    }
    Some(b.base.raw(tag_for(key)?)?.to_owned())
}

pub(super) fn save<H: Host + ?Sized>(h: &mut H, key: &str, data: Option<&[u8]>) {
    let c = h.cabin();
    if !c.away() {
        h.write_disk(key, data);
        return;
    }
    let mut record = Vec::with_capacity(8 + data.map_or(0, <[u8]>::len));
    record.extend_from_slice(&c.generation.to_le_bytes());
    if let Some(bytes) = data {
        record.extend_from_slice(bytes)
    }
    h.write_disk(&overlay(key), Some(&record));
}

fn index(h: &mut dyn Host) {
    let mut value = h.cabin().generation.to_le_bytes().to_vec();
    value.push(u8::from(h.cabin().away()));
    h.write_disk(INDEX, Some(&value));
}

fn base(h: &dyn Host) -> Option<Pack> {
    let bytes = h.read_disk(BASE)?;
    if !h.cabin().available() || bytes.get(..8)? != h.cabin().generation.to_le_bytes() {
        return None;
    }
    Pack::read(&bytes[8..])
}

/// Only the selected journey is hydrated. A missing, corrupt or partly
/// committed transfer falls back to the untouched local journey.
pub(super) fn mount(h: &mut dyn Host) {
    *h.cabin_mut() = Cabin::default();
    let Some(index) = h.read_disk(INDEX) else {
        return;
    };
    if index.len() != 9 || index[8] > 1 {
        return;
    }
    let generation = u64::from_le_bytes(index[..8].try_into().unwrap());
    if generation == 0 {
        return;
    }
    h.cabin_mut().generation = generation;
    if index[8] == 1 {
        h.cabin_mut().base = base(h)
    }
}

fn preferences(p: &mut Profile, device: &Profile) {
    p.quality = device.quality;
    p.gyro = device.gyro;
    p.flip = device.flip;
    p.calm = device.calm;
    p.buzz = device.buzz;
    p.sound = device.sound;
    p.music = device.music;
    p.sense = device.sense;
}

fn portable(p: &Profile) -> Vec<u8> {
    let mut data = p.clone();
    preferences(&mut data, &Profile::default());
    data.store()
}

fn sane(p: &Profile) -> bool {
    p.played.is_finite()
        && (0.0..=3.2e10).contains(&p.played)
        && p.loops < 10_000_000
        && p.mazes < 10_000_000
        && p.solved.len() <= levels::STAGES.len()
        && p.solved.iter().enumerate().all(|(i, s)| {
            levels::stage(&s.id).is_some()
                && s.ticks <= 100_000_000
                && !p.solved[..i].iter().any(|r| r.id == s.id)
        })
        && p.marks.len() <= 200
        && p.marks.iter().all(|m| {
            m.name.len() <= 512
                && !m.name.chars().any(char::is_control)
                && m.code.len() <= (64 << 10)
                && explore::read(&m.code).is_some_and(|(_, a, b)| {
                    a.as_ref().is_none_or(Era::sane) && b.as_ref().is_none_or(Era::sane)
                })
        })
}

impl Pack {
    /// All limits apply on both import and export. An incomplete backup is
    /// never silently written if an entry is too large or unreadable.
    fn collect(h: &dyn Host, player: &Profile) -> Option<Self> {
        let mut s = Save::new(Kind::Profile);
        let mut omitted = false;
        s.put(PASS, &V1);
        let mut size: usize = 64;
        for (key, t) in FILES {
            let data = if key == "profile" {
                portable(player)
            } else {
                let Some(d) = h.load(key) else { continue };
                if key == "visit" {
                    let Some(replay) = play::portable_visit(&d) else {
                        omitted = true;
                        continue;
                    };
                    s.put(PASS, &WITH_VISIT);
                    replay
                } else {
                    d
                }
            };
            size = size.checked_add(data.len() + 16)?;
            if size > LIMIT {
                return None;
            }
            s.chunks.push((tag(t), data));
        }
        if s.raw(b"CHRT").is_some() {
            s.put(PASS, &WITH_CHARTS);
        }
        if s.raw(b"WEAV").is_some() {
            s.put(PASS, &WITH_LOOM);
        }
        if s.raw(b"COAS").is_some() {
            s.put(PASS, &WITH_COAST);
        }
        if s.raw(b"PLAT").is_some() {
            s.put(PASS, &WITH_PLATE);
        }
        if s.raw(b"ROCK").is_some() {
            s.put(PASS, &WITH_CASTS);
        }
        if s.raw(b"TEST").is_some() {
            s.put(PASS, &WITH_CLAIMS);
        }
        if s.raw(b"SEAM").is_some() {
            s.put(PASS, &WITH_CUT);
        }
        if s.raw(b"WAVE").is_some() {
            s.put(PASS, &WITH_WAVES);
        }
        if s.raw(b"ISLE").is_some() {
            s.put(PASS, &WITH_REEFS);
        }
        if s.raw(b"BOWS").is_some() {
            s.put(PASS, &WITH_BOWS);
        }
        if s.raw(b"RAYS").is_some() {
            s.put(PASS, &WITH_RAYS);
        }
        if s.raw(b"EARS").is_some() {
            s.put(PASS, &WITH_EARS);
        }
        if s.raw(b"TAPE").is_some() {
            s.put(PASS, &WITH_TAPE);
        }
        if s.raw(b"STAR").is_some() {
            s.put(PASS, &WITH_STAR);
        }
        if s.raw(b"DARK").is_some() {
            s.put(PASS, &WITH_DARK);
        }
        let mut pack = Self::inspect(s)?;
        pack.info.omitted = omitted;
        Some(pack)
    }

    fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > LIMIT {
            return None;
        }
        Self::inspect(Save::bounded(bytes, &[], LIMIT).ok()?)
    }

    fn inspect(mut s: Save) -> Option<Self> {
        if s.kind != Kind::Profile
            || s.get::<u16>(PASS).ok()??
                != if s.raw(b"DARK").is_some() {
                    WITH_DARK
                } else if s.raw(b"STAR").is_some() {
                    WITH_STAR
                } else if s.raw(b"TAPE").is_some() {
                    WITH_TAPE
                } else if s.raw(b"EARS").is_some() {
                    WITH_EARS
                } else if s.raw(b"RAYS").is_some() {
                    WITH_RAYS
                } else if s.raw(b"BOWS").is_some() {
                    WITH_BOWS
                } else if s.raw(b"ISLE").is_some() {
                    WITH_REEFS
                } else if s.raw(b"WAVE").is_some() {
                    WITH_WAVES
                } else if s.raw(b"SEAM").is_some() {
                    WITH_CUT
                } else if s.raw(b"TEST").is_some() {
                    WITH_CLAIMS
                } else if s.raw(b"ROCK").is_some() {
                    WITH_CASTS
                } else if s.raw(b"PLAT").is_some() {
                    WITH_PLATE
                } else if s.raw(b"COAS").is_some() {
                    WITH_COAST
                } else if s.raw(b"WEAV").is_some() {
                    WITH_LOOM
                } else if s.raw(b"CHRT").is_some() {
                    WITH_CHARTS
                } else if s.raw(b"RLY1").is_some() {
                    WITH_VISIT
                } else {
                    V1
                }
            || s.chunks
                .iter()
                .any(|(t, _)| *t != tag(PASS) && !FILES.iter().any(|(_, k)| tag(k) == *t))
        {
            return None;
        }
        let raw = s.raw(b"PROF")?;
        if raw.len() > (2 << 20) {
            return None;
        }
        let saved = Save::bounded(raw, &[], 2 << 20).ok()?;
        if saved.kind != Kind::Profile {
            return None;
        }
        let p = saved.get::<Profile>(b"PROF").ok()??;
        if !sane(&p) {
            return None;
        }
        // Neither the sending device's limits nor its sensor switches travel.
        s.chunks.iter_mut().find(|(t, _)| *t == tag(b"PROF"))?.1 = portable(&p);
        let mut info = Summary {
            rooms: p.solved.len(),
            marks: p.marks.len(),
            hours: p.played / 3600.,
            ..Default::default()
        };
        if let Some(d) = s.raw(b"RLY1") {
            // Never call Session::restore here. The end state is a claim until
            // a player chooses to resume and all inputs have been replayed.
            let r = Reel::read(d)?;
            if r.claimed_win() || matches!(r.source(), Source::Drawing(_)) {
                return None;
            }
            info.visit = Some((r.source().level()?.name, r.moment()));
        }
        if let Some(d) = s.raw(b"EXPL") {
            if d.len() > (64 << 10) || !Address::from_bytes(d).ok()?.sane() {
                return None;
            }
            info.explore = true;
        }
        if let Some(d) = s.raw(b"ANNA") {
            let a = Save::bounded(d, &[], 2 << 20).ok()?;
            if a.kind != Kind::Profile || a.raw(b"FOLK").is_none() {
                return None;
            }
            for t in [b"FOLK", b"FORK"] {
                let eras = a.get::<Vec<Era>>(t).ok()?.unwrap_or_default();
                if eras.len() > 60 || !eras.iter().all(Era::sane) {
                    return None;
                }
                if t == b"FOLK" {
                    info.cities = eras.len()
                }
            }
        }
        if let Some(d) = s.raw(b"DARK") {
            info.dark = Some(crate::dark_star::Log::read(d)?.count());
        }
        if let Some(d) = s.raw(b"STAR") {
            let record = crate::meridian::Sighting::read(d)?;
            info.depth = Some(record.focus);
            info.second = record.supplement().map(|q| q.focus);
        }
        if let Some(d) = s.raw(b"TAPE") {
            let tape = crate::undertow::Book::read(d, p.seed)?;
            info.tapes = Some(tape.count());
            info.duets = tape.bookmarks();
        }
        if let Some(d) = s.raw(b"EARS") {
            info.ears = Some(crate::sonar::Book::read(d)?.count());
        }
        if let Some(d) = s.raw(b"RAYS") {
            info.rays = Some(crate::bezel::Book::read(d)?.count());
        }
        if let Some(d) = s.raw(b"BOWS") {
            if d.len()!=7 { return None; }
            let histories = crate::sling::Histories::build()?;
            info.bows = Some(crate::sling::Book::read(d, &histories)?.count());
        }
        if let Some(d) = s.raw(b"ISLE") {
            info.rocks = Some(crate::reef::Chart::read(d)?.count());
        }
        if let Some(d) = s.raw(b"WAVE") {
            info.shores = Some(crate::ripple::Plates::read(d)?.count());
        }
        if let Some(d) = s.raw(b"SEAM") {
            info.pins = Some(crate::braid::exposure::Exposure::read(d)?.pins());
        }
        if let Some(d) = s.raw(b"TEST") {
            info.claims = Some(crate::axiom::book::Book::read(d)?.completed());
        }
        if let Some(d) = s.raw(b"ROCK") {
            info.casts = Some(crate::facets::workshop::Album::read(d)?.count());
        }
        if let Some(d) = s.raw(b"PLAT") {
            // Transports an observation request. A stamp requires rerunning
            // the two civilisations and the celestial mechanics in the room.
            crate::umbra::Plate::read(d)?;
            info.plate = true;
        }
        if let Some(d) = s.raw(b"COAS") {
            if d.len() > 64 {
                return None;
            }
            info.coast = crate::tide::voyage::Log::unpack(&crate::tide::Coast::new()?, d)?.count();
        }
        if let Some(d) = s.raw(b"CHRT") {
            info.charts = crate::harbor::Folio::read(d)?.0.len();
        }
        if let Some(d) = s.raw(b"POST") {
            info.courier = Letter::unpack(d)?.step();
        }
        if let Some(d) = s.raw(b"NOTE")
            && (d.len() != 1 || d[0] > 2)
        {
            return None;
        }
        if let Some((_, d)) = s.chunks.iter_mut().find(|(t, _)| *t == tag(b"WEAV")) {
            *d = levels::loom::paper::Drawing::portable(d)?;
            info.drafts += 1;
        }
        for k in SLOTS {
            if let Some(d) = s.raw(tag_for(k)?) {
                if d.len() > 2048 {
                    return None;
                }
                let drawing = Save::bounded(d, &[], 2048).ok()?;
                let plan = Plan::read(&drawing)?;
                let completed = drawing.get::<bool>(b"DONE").ok()?.unwrap_or_default();
                let carried = drawing.get::<bool>(b"VIST").ok()?.unwrap_or_default();
                let page = drawing.get::<u8>(b"PAGE").ok()?;
                if page.is_some_and(|v| v >= 3) {
                    return None;
                }
                // Preserve a traveller's record, but not as a win proven
                // by this device's simulator. A replay here can earn DONE.
                if completed || carried {
                    let mut local = plan.save(false);
                    if let Some(p) = page {
                        local.put(b"PAGE", &p)
                    }
                    local.put(b"VIST", &true);
                    let target = tag(tag_for(k)?);
                    s.chunks.iter_mut().find(|(t, _)| *t == target)?.1 = local.encode();
                }
                info.drafts += 1;
            }
        }
        if let Some(d) = s.raw(b"BOOK") {
            let book = Save::bounded(d, &[], 2 << 20).ok()?;
            if book.kind != Kind::Script {
                return None;
            }
            let shelf = Shelf::load(d)?;
            if shelf.list.len() > 24
                || shelf
                    .list
                    .iter()
                    .any(|o| o.scene as usize >= SCENES.len() || o.text.len() > 65536)
            {
                return None;
            }
            info.scripts = shelf.list.len();
        }
        if let Some(d) = s.raw(b"LABS") {
            let save = Save::bounded(d, &[], LIMIT).ok()?;
            let (w, _) = World::restore(&save, 0).ok()?;
            info.world = Some((w.tick(), w.now().bodies.len()));
            info.digest = inf_spacetime::World::hash(w.now());
        }
        Some(Self { base: s, info })
    }

    fn encode(&self) -> Option<Vec<u8>> {
        let d = self.base.encode();
        (d.len() <= LIMIT).then_some(d)
    }
}

/// Called exclusively by an explicit confirmation in the preview. Only
/// replace the secondary journey. New saves get a fresh generation prefix.
fn switch(h: &mut dyn Host, player: &mut Profile, incoming: Option<Pack>) -> bool {
    let replacing = incoming.is_some();
    let destination = if let Some(new) = incoming {
        let Some(next) = h.cabin().generation.checked_add(1) else {
            return false;
        };
        let Some(bytes) = new.encode() else {
            return false;
        };
        let mut blob = next.to_le_bytes().to_vec();
        blob.extend_from_slice(&bytes);
        h.write_disk(BASE, Some(&blob));
        Some((next, new))
    } else if h.cabin().away() {
        None
    } else {
        let Some(guest) = base(h) else { return false };
        Some((h.cabin().generation, guest))
    };
    if !replacing || !h.cabin().away() {
        h.save("profile", Some(&player.store()));
    }
    if replacing {
        // Reclaim inactive documents too. In particular, a lost index may
        // restart numbering at one while stale overlay files still exist.
        for key in FILES
            .iter()
            .map(|(key, _)| *key)
            .chain(["received", "parcel", super::loom::INCOMING, super::imprint::INCOMING, crate::axiom::book::INCOMING])
        {
            h.write_disk(&overlay(key), None);
        }
    }
    if let Some((generation, pack)) = destination {
        *h.cabin_mut() = Cabin {
            generation,
            base: Some(pack),
        };
    } else {
        h.cabin_mut().base = None;
    }
    let mut q = h
        .load("profile")
        .as_deref()
        .and_then(Profile::load)
        .unwrap_or_default();
    preferences(&mut q, player);
    *player = q;
    h.save("profile", Some(&player.store()));
    index(h);
    true
}

#[cfg(test)]
mod tests;
