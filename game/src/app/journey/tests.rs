use super::*;
use crate::{
    app::{Quiet, profile::Mark},
    courier::{self, Spark},
    sandbox::{
        Eye,
        book::Own,
        scenes::{Recipe, find},
    },
};

fn sample() -> (Quiet, Profile) {
    let mut h = Quiet::default();
    let mut p = Profile {
        seed: 19,
        played: 8100.,
        quality: 3,
        gyro: true,
        sound: 0.2,
        ..Default::default()
    };
    p.solve("wake", 71, 1);
    let (x, era) = courier::square();
    let address = x.address();
    p.marks.push(Mark {
        name: "旧街".into(),
        code: explore::code(&address, Some(&era)),
    });
    h.save("explore", Some(&address.to_bytes()));
    let mut annals = Save::new(Kind::Profile);
    annals.put(b"FOLK", &vec![era.clone()]);
    annals.put(b"FORK", &vec![era]);
    h.save("annals", Some(&annals.encode()));
    let letter = Letter::collect(Spark {
        bodies: [1, 2],
        joules: 3.507171e31,
    });
    h.save(courier::KEY, Some(&letter.pack()));
    for (i, slot) in SLOTS.iter().enumerate() {
        let mut s = Plan::example(i).save(false);
        s.put(b"PAGE", &(i as u8));
        s.put(b"DONE", &(i == 0));
        h.save(slot, Some(&s.encode()));
    }
    let recipe = Recipe::new(find("eight").unwrap(), 7, 0);
    let scripts = Shelf {
        list: vec![Own {
            scene: recipe.scene,
            seed: 7,
            text: "1 + 2".into(),
        }],
    };
    h.save("scripts", Some(&scripts.store()));
    let mut w = World::new(recipe, 0);
    for _ in 0..10 {
        w.live(1. / 30.);
    }
    let eye = Eye::new(&recipe, w.now());
    h.save("sandbox", Some(&w.save(&eye)));
    h.save("notebook", Some(&[1]));
    h.save("visit", Some(b"room in progress"));
    h.save("parcel", Some(b"foreign sandbox"));
    h.save("received", Some(b"a friend's drawing"));
    (h, p)
}

fn source() -> Pack {
    let (h, p) = sample();
    let data = Pack::collect(&h, &p)
        .expect("make a complete copy")
        .encode()
        .unwrap();
    Pack::read(&data).expect("open exported file")
}

#[test]
fn only_portable_documents_and_progress_travel() {
    let (h, mut p) = sample();
    let trip = source();
    assert_eq!(trip.info.rooms, 1);
    assert_eq!(trip.info.marks, 1);
    assert_eq!(trip.info.cities, 1);
    assert_eq!(trip.info.hours, 2.25);
    assert_eq!(trip.info.drafts, 3);
    assert_eq!(trip.info.scripts, 1);
    assert!(trip.info.explore);
    assert_eq!(trip.info.courier, 1);
    let (tick, bodies) = trip.info.world.unwrap();
    assert!(tick > 0 && bodies == 3);
    preferences(&mut p, &Profile::default());
    assert_eq!(
        Profile::load(trip.base.raw(b"PROF").unwrap()),
        Some(p.clone())
    );
    // Freeze the v1 allow-list independently of newer optional documents.
    let v1 = [
        PASS, b"PROF", b"EXPL", b"ANNA", b"LABS", b"BOOK", b"POST", b"DRF1", b"DRF2", b"DRF3",
        b"NOTE",
    ];
    for tag in v1 {
        assert!(trip.base.raw(tag).is_some(), "missing {tag:?}");
    }
    for (key, tag, _) in &FILES[1..] {
        if !v1.contains(tag) {
            assert!(trip.base.raw(tag).is_none());
            continue;
        }
        if *key == SLOTS[0] {
            let draft = Save::decode(trip.base.raw(tag).unwrap(), &[]).unwrap();
            assert!(draft.raw(b"DONE").is_none());
            assert_eq!(draft.get::<bool>(b"VIST"), Ok(Some(true)));
            assert_eq!(Plan::read(&draft), Some(Plan::example(0)));
            continue;
        }
        assert_eq!(trip.base.raw(tag), h.load(key).as_deref());
    }
    // The protocol header travels alongside exactly these v1 documents.
    assert_eq!(trip.base.chunks.len(), v1.len());
    assert_eq!(trip.info.coast, 0);
    assert_eq!(trip.base.get::<u16>(PASS), Ok(Some(V1)));
    assert!(Pack::collect(&h, &p).unwrap().info.omitted);
}

#[test]
fn switch_resume_export_and_replace_never_write_primary_progress() {
    let mut h = Quiet::default();
    let mut me = Profile {
        seed: 55,
        calm: true,
        sound: 0.,
        quality: 0,
        ..Default::default()
    };
    let local = me.clone();
    h.save("sandbox", Some(b"my own sandbox"));
    h.save("visit", Some(b"here"));
    assert!(!switch(&mut h, &mut me, None));
    assert!(switch(&mut h, &mut me, Some(source())));
    assert_eq!(me.seed, 19);
    assert!(!me.gyro && me.calm && me.sound == 0. && me.quality == 0);
    assert_eq!(h.load("visit"), None);
    me.solve("fold", 11, 3);
    h.save(SLOTS[0], None);
    h.save("notebook", Some(&[2]));
    h.save("visit", Some(b"there"));
    assert!(switch(&mut h, &mut me, None));
    assert_eq!(me, local);
    assert_eq!(h.load("sandbox").unwrap(), b"my own sandbox");
    assert_eq!(h.load("visit").unwrap(), b"here");
    mount(&mut h);
    assert!(!h.cabin().away() && h.cabin().available());
    assert!(switch(&mut h, &mut me, None));
    mount(&mut h);
    assert!(h.cabin().away());
    assert!(me.has("fold").is_some());
    assert!(h.load(SLOTS[0]).is_none());
    assert_eq!(h.load("notebook").unwrap(), [2]);
    assert_eq!(h.load("visit").unwrap(), b"there");
    let copy = Pack::collect(&h, &me).unwrap();
    assert_eq!(copy.info.drafts, 2);
    assert_eq!(copy.info.rooms, 2);
    assert!(switch(&mut h, &mut me, Some(source())));
    mount(&mut h);
    assert!(me.has("fold").is_none());
    assert!(h.load(SLOTS[0]).is_some());
    assert_eq!(h.load("notebook").unwrap(), [1]);
    assert_eq!(h.load("visit"), None);
    assert!(switch(&mut h, &mut me, None));
    assert_eq!(local, me);
    assert_eq!(h.kept["sandbox"], b"my own sandbox");
}

#[test]
fn an_evicted_index_cannot_resurrect_an_orphaned_overlay() {
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let bytes = source().encode().unwrap();
    assert!(switch(&mut h, &mut p, Pack::read(&bytes)));
    h.save("notebook", Some(&[2]));
    h.save("visit", Some(b"stale"));
    h.save("sandbox", None);
    h.write_disk(INDEX, None);
    mount(&mut h);
    assert!(!h.cabin().available());
    p = Profile::load(&h.load("profile").unwrap()).unwrap();
    assert!(switch(&mut h, &mut p, Pack::read(&bytes)));
    mount(&mut h);
    assert_eq!(h.load("notebook").unwrap(), [1]);
    assert!(h.load("sandbox").is_some());
    assert!(h.load("visit").is_none());
    assert!(h.read_disk(&overlay("visit")).is_none());
}

#[test]
fn damaged_or_torn_copy_can_never_shadow_the_original() {
    let mut h = Quiet::default();
    let mut p = Profile::default();
    h.save("notebook", Some(&[2]));
    assert!(switch(&mut h, &mut p, Some(source())));
    let retained = h.kept[BASE].clone();
    for n in [0, 7, 8, retained.len() - 1] {
        h.write_disk(BASE, Some(&retained[..n]));
        mount(&mut h);
        assert!(!h.cabin().away());
        assert_eq!(h.load("notebook").unwrap(), [2]);
        assert!(!switch(&mut h, &mut p, None));
    }
    let mut wrong = retained;
    wrong[0] ^= 1;
    h.write_disk(BASE, Some(&wrong));
    mount(&mut h);
    assert!(!h.cabin().away());
    assert_eq!(h.load("notebook").unwrap(), [2]);
}

#[test]
fn refuse_future_versions_unowned_keys_and_invalid_inner_documents() {
    let bytes = source().encode().unwrap();
    for chunk in [
        PASS, b"PROF", b"FOOL", b"EXPL", b"ANNA", b"POST", b"NOTE", b"DRF1", b"BOOK", b"LABS",
    ] {
        let mut s = Save::decode(&bytes, &[]).unwrap();
        s.put(chunk, &999u16);
        assert!(Pack::read(&s.encode()).is_none(), "{chunk:?}");
    }
    let mut s = Save::decode(&bytes, &[]).unwrap();
    s.put(b"NOTE", &3u8);
    assert!(Pack::read(&s.encode()).is_none());
    let (mut h, mut p) = sample();
    p.solve("not-a-room", 0, 1);
    assert!(Pack::collect(&h, &p).is_none());
    p.solved.pop();
    p.solved.extend(p.solved.clone());
    assert!(Pack::collect(&h, &p).is_none());
    p.solved.pop();
    h.save("explore", Some(b""));
    assert!(Pack::collect(&h, &p).is_none());
}

#[test]
fn a_portable_interruption_only_brings_the_recipe() {
    use crate::chamber::Input;
    use inf_spacetime::World as _;
    let (mut h, mut p) = sample();
    let mut play = play::Play::stage(0);
    for _ in 0..145 {
        play.s.step(Input {
            walk: [45, 0],
            ..Default::default()
        });
    }
    let mut raw = play.s.store();
    raw.put(b"FROM", &(0u8, 0u64, String::new()));
    h.save("visit", Some(&raw.encode()));
    let send = Pack::collect(&h, &p).unwrap();
    assert_eq!(send.base.get::<u16>(PASS), Ok(Some(WITH_VISIT)));
    assert!(!send.info.omitted);
    assert_eq!(send.info.visit, Some((play.s.level().name.clone(), 145)));
    let pack = Pack::read(&send.encode().unwrap()).unwrap();
    let data = pack.base.raw(b"RLY1").unwrap().to_vec();
    let recipe = Save::decode(&data, &[]).unwrap();
    for tag in [b"LEVL", b"NOW_", b"LIVE", b"FROM"] {
        assert!(recipe.raw(tag).is_none());
    }
    assert!(play::resume(&data).is_none());
    assert_eq!(play::interrupted(&data).unwrap().name(), "relay");
    let mut f = Reel::read(&data).unwrap().start().unwrap();
    assert!(f.advance(200).unwrap());
    assert_eq!(f.session().now().hash(), play.s.now().hash());
    assert!(switch(&mut h, &mut p, Some(pack)));
    assert_eq!(h.load("visit").as_ref(), Some(&data));
    assert_eq!(
        Pack::collect(&h, &p).unwrap().base.raw(b"RLY1"),
        Some(data.as_slice())
    );
    h.save("visit", None);
    assert!(h.load("visit").is_none());
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load("visit").unwrap(), raw.encode());
    for raw_data in [
        raw.encode(),
        vec![],
        recipe.raw(b"TAKE").unwrap().to_owned(),
    ] {
        let mut broken = send.base.clone();
        broken
            .chunks
            .iter_mut()
            .find(|(t, _)| *t == tag(b"RLY1"))
            .unwrap()
            .1 = raw_data;
        assert!(Pack::read(&broken.encode()).is_none());
    }
    let mut downgrade = send.base.clone();
    downgrade.put(PASS, &V1);
    assert!(Pack::read(&downgrade.encode()).is_none());
    downgrade.put(PASS, &WITH_VISIT);
    downgrade.chunks.retain(|(t, _)| *t != tag(b"RLY1"));
    assert!(Pack::read(&downgrade.encode()).is_none());
}

#[test]
fn only_completed_charts_upgrade_the_pack_and_are_isolated() {
    use crate::harbor::{Folio, MISSIONS};
    let mut sender = Quiet::default();
    let p = Profile::default();
    let mut f = Folio::default();
    for card in MISSIONS {
        f.retain(card.objective().unwrap());
    }
    f.retain(MISSIONS[0].objective().unwrap());
    assert_eq!(f.0.len(), 3);
    sender.save(Folio::SLOT, Some(&f.store()));
    let trip = Pack::collect(&sender, &p).unwrap();
    assert_eq!(trip.info.charts, 3);
    assert_eq!(trip.base.get::<u16>(PASS), Ok(Some(WITH_CHARTS)));
    let mut other = Quiet::default();
    let mut profile = Profile::default();
    let mut altered = trip.base.clone();
    altered.put(PASS, &WITH_VISIT);
    assert!(Pack::inspect(altered).is_none());
    let mut malformed = trip.base.clone();
    malformed.put(b"CHRT", &false);
    assert!(Pack::inspect(malformed).is_none());
    assert!(switch(&mut other, &mut profile, Some(trip)));
    let list = Folio::read(&other.load(Folio::SLOT).unwrap()).unwrap();
    assert_eq!(list, f);
    assert_eq!(
        list.0[0].objective().unwrap().digest,
        MISSIONS[0].objective().unwrap().digest
    );
    assert!(switch(&mut other, &mut profile, None));
    assert!(other.load(Folio::SLOT).is_none());
    assert_eq!(
        Pack::collect(&other, &profile)
            .unwrap()
            .base
            .get::<u16>(PASS),
        Ok(Some(V1))
    );
}

#[test]
fn a_private_workshop_travels_as_an_unproven_copy() {
    use levels::loom::{
        Catalog, DEFAULT, FIRST,
        paper::{Drawing, SLOT},
    };
    let mut sender = Quiet::default();
    let mut profile = Profile::default();
    let mut page = Drawing::default();
    page.tested = Catalog::new(DEFAULT).unwrap().card(FIRST);
    assert!(page.tested.is_some());
    sender.save(SLOT, Some(&page.encode()));
    let pack = Pack::collect(&sender, &profile).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_LOOM)));
    assert_eq!(pack.info.drafts, 1);
    assert_eq!(
        pack.base.raw(b"WEAV"),
        Some(Drawing::default().encode().as_slice())
    );
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_CHARTS);
    assert!(Pack::inspect(old).is_none());
    let mut invalid = pack.base.clone();
    invalid.put(b"WEAV", &false);
    assert!(Pack::inspect(invalid).is_none());
    assert!(switch(&mut sender, &mut profile, Some(pack)));
    assert_eq!(sender.load(SLOT), Some(Drawing::default().encode()));
    sender.save(SLOT, None);
    assert!(switch(&mut sender, &mut profile, None));
    assert_eq!(sender.load(SLOT), Some(page.encode()));
}

#[test]
fn signed_crossings_are_remeasured_and_isolated_in_transit() {
    use crate::tide::{
        Coast,
        voyage::{Log, SLOT},
    };
    let c = Coast::new().unwrap();
    let mut sender = Quiet::default();
    let p = Profile::default();
    let log = Log::restore(&c, [420, 687, 0]).unwrap();
    sender.save(SLOT, Some(&log.pack()));
    let trip = Pack::collect(&sender, &p).unwrap();
    assert_eq!(trip.info.coast, 2);
    assert_eq!(trip.base.get::<u16>(PASS), Ok(Some(WITH_COAST)));
    let mut altered = trip.base.clone();
    altered.put(PASS, &WITH_LOOM);
    assert!(Pack::inspect(altered).is_none());
    let mut forged = trip.base.clone();
    let mut other_log = Save::new(Kind::Profile);
    other_log.put(b"TIDE", &[1u16, 420, 705, 746]);
    forged
        .chunks
        .iter_mut()
        .find(|(k, _)| *k == tag(b"COAS"))
        .unwrap()
        .1 = other_log.encode();
    assert!(Pack::inspect(forged).is_none());
    let mut other = Quiet::default();
    let mut player = Profile::default();
    let home = Log::restore(&c, [300, 0, 0]).unwrap();
    other.save(SLOT, Some(&home.pack()));
    assert!(switch(&mut other, &mut player, Some(trip)));
    assert_eq!(Log::unpack(&c, &other.load(SLOT).unwrap()), Some(log));
    let lamp = Log::restore(&c, [420, 687, 746]).unwrap();
    other.save(SLOT, Some(&lamp.pack()));
    assert_eq!(Pack::collect(&other, &player).unwrap().info.coast, 3);
    assert!(switch(&mut other, &mut player, None));
    assert_eq!(Log::unpack(&c, &other.load(SLOT).unwrap()), Some(home));
    assert_eq!(Log::unpack(&c, &sender.load(SLOT).unwrap()), Some(log));
}

#[test]
fn an_eclipse_plate_can_request_a_replay_but_cannot_claim_a_stamp() {
    use crate::umbra::{Plate, SLOT};
    let mut visitor = Quiet::default();
    let p = Profile::default();
    let original = Plate {
        second: 439,
        mask: 4,
    };
    visitor.save(SLOT, Some(&original.pack()));
    let pack = Pack::collect(&visitor, &p).unwrap();
    assert!(pack.info.plate);
    assert_eq!(pack.info.rooms, 0);
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_PLATE)));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_COAST);
    assert!(Pack::inspect(old).is_none());
    let mut h = Quiet::default();
    let mut player = Profile::default();
    let own = Plate {
        mask: 6,
        ..original
    };
    h.save(SLOT, Some(&own.pack()));
    assert!(switch(&mut h, &mut player, Some(pack)));
    assert_eq!(Plate::read(&h.load(SLOT).unwrap()), Some(original));
    h.save(
        SLOT,
        Some(
            &Plate {
                mask: 8,
                ..original
            }
            .pack(),
        ),
    );
    assert!(Pack::collect(&h, &player).is_none());
    assert!(switch(&mut h, &mut player, None));
    assert_eq!(Plate::read(&h.load(SLOT).unwrap()), Some(own));
}

#[test]
fn the_four_casts_travel_with_their_poses_but_letters_stay_here() {
    use crate::facets::workshop::{Album, SLOT};
    let mut host = Quiet::default();
    let mut player = Profile::default();
    let mut album = Album::default();
    let mut start = album.resume();
    assert!(start.change(0, 2));
    assert!(album.stamp(&start));
    host.save(SLOT, Some(&album.to_bytes()));
    host.save(crate::app::imprint::INCOMING, Some(&[0, 1]));
    let pack = Pack::collect(&host, &player).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_CASTS)));
    assert_eq!(pack.info.casts, Some(1));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_PLATE);
    assert!(Pack::inspect(old).is_none());
    let mut forged = pack.base.clone();
    forged.put(b"ROCK", &[1u8, 2, 3]);
    assert!(Pack::inspect(forged).is_none());
    host.save(SLOT, None);
    assert!(switch(&mut host, &mut player, Some(pack)));
    assert_eq!(Album::read(&host.load(SLOT).unwrap()), Some(album));
    assert_eq!(host.load(crate::app::imprint::INCOMING), None);
    assert!(switch(&mut host, &mut player, None));
    assert!(host.load(SLOT).is_none());
    assert_eq!(host.load(crate::app::imprint::INCOMING), Some(vec![0, 1]));
}

#[test]
fn proof_notebooks_travel_only_when_their_witnesses_replay() {
    use crate::axiom::{
        Point, TICKS,
        book::{Book, INCOMING, SLOT},
    };
    let mut host = Quiet::default();
    let mut player = Profile::default();
    let mut book = Book::default();
    let mut q = book.desk();
    q.select(Point::new(42).unwrap());
    q.step(TICKS);
    assert!(book.record(&q));
    host.save(SLOT, Some(&book.to_bytes()));
    host.save(INCOMING, Some(&[1, 2]));
    let pack = Pack::collect(&host, &player).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_CLAIMS)));
    assert_eq!(pack.info.claims, Some(1));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_CASTS);
    assert!(Pack::inspect(old).is_none());
    let mut forged = pack.base.clone();
    forged.put(b"TEST", &[1u8, 2, 3]);
    assert!(Pack::inspect(forged).is_none());
    host.save(SLOT, None);
    assert!(switch(&mut host, &mut player, Some(pack)));
    assert_eq!(Book::read(&host.load(SLOT).unwrap()), Some(book));
    assert_eq!(host.load(INCOMING), None);
    assert!(switch(&mut host, &mut player, None));
    assert!(host.load(SLOT).is_none());
    assert_eq!(host.load(INCOMING), Some(vec![1, 2]));
}

#[test]
fn a_pinned_plane_in_transit_has_to_touch_the_actual_stars() {
    use crate::{
        axiom::Point,
        braid::{
            Record,
            exposure::{Exposure, SLOT},
        },
    };
    let mut host = Quiet::default();
    let mut player = Profile::default();
    let tracks = Record::make(Point::new(21).unwrap(), [2, 0, 0]).unwrap();
    let mut exposure = Exposure::start(&tracks);
    for _ in 0..2 {
        while !exposure.pin(&tracks) {
            let direction = exposure.nudge(&tracks);
            assert_ne!(direction, 0);
            assert!(exposure.move_to(exposure.mark() + direction));
        }
    }
    host.save(SLOT, Some(&exposure.to_bytes()));
    let pack = Pack::collect(&host, &player).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_CUT)));
    assert_eq!(pack.info.pins, Some(2));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_CLAIMS);
    assert!(Pack::inspect(old).is_none());
    let mut forged = pack.base.clone();
    forged.put(b"SEAM", &[1u8, 2, 3]);
    assert!(Pack::inspect(forged).is_none());
    host.save(SLOT, None);
    assert!(switch(&mut host, &mut player, Some(pack)));
    assert_eq!(Exposure::read(&host.load(SLOT).unwrap()), Some(exposure));
    assert!(switch(&mut host, &mut player, None));
    assert!(host.load(SLOT).is_none());
}

#[test]
fn the_wave_page_carries_four_bytes_and_checks_each_shore() {
    use crate::ripple::SLOT;
    let mut host = Quiet::default();
    let mut player = Profile::default();
    let d = [1, 12, 6, 92];
    host.save(SLOT, Some(&d));
    let pack = Pack::collect(&host, &player).unwrap();
    assert_eq!(pack.info.shores, Some(3));
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_WAVES)));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_CUT);
    assert!(Pack::inspect(old).is_none());
    let mut forged = pack.base.clone();
    forged.put(b"WAVE", &[1u8, 12, 6, 20]);
    assert!(Pack::inspect(forged).is_none());
    host.save(SLOT, None);
    assert!(switch(&mut host, &mut player, Some(pack)));
    assert_eq!(host.load(SLOT).unwrap(), d);
    assert!(switch(&mut host, &mut player, None));
    assert!(host.load(SLOT).is_none());
}

#[test]
fn a_chart_saves_only_the_coast_not_the_other_players_answer() {
    use crate::reef::{Chart, INCOMING, SLOT};
    let mut host = Quiet::default();
    let mut player = Profile::default();
    let mut chart = Chart::default();
    chart.line(23, 71, true);
    let bytes = chart.write();
    host.save(SLOT, Some(&bytes));
    host.save(INCOMING, Some(b"guest"));
    let pack = Pack::collect(&host, &player).unwrap();
    assert_eq!(pack.info.rocks, Some(4));
    assert_eq!(pack.base.raw(b"ISLE"), Some(bytes.as_slice()));
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_REEFS)));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_WAVES);
    assert!(Pack::inspect(old).is_none());
    let mut forged = pack.base.clone();
    forged.put(b"ISLE", &[1u8, 12, 6, 20]);
    assert!(Pack::inspect(forged).is_none());
    host.save(SLOT, None);
    assert!(switch(&mut host, &mut player, Some(pack)));
    assert_eq!(host.load(SLOT).unwrap(), bytes);
    assert!(switch(&mut host, &mut player, None));
    assert!(host.load(SLOT).is_none());
}

#[test]
fn a_launch_journey_reshoots_both_paths_before_accepting_marks() {
    use crate::sling::SLOT;
    let mut host = Quiet::default();
    let mut player = Profile::default();
    let bytes = [1u8, 29, 20, 14, 20, 21, 35];
    host.save(SLOT, Some(&bytes));
    let pack = Pack::collect(&host, &player).unwrap();
    assert_eq!(pack.info.bows, Some(3));
    assert_eq!(pack.base.raw(b"BOWS"), Some(bytes.as_slice()));
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_BOWS)));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_REEFS);
    assert!(Pack::inspect(old).is_none());
    let mut forged = pack.base.clone();
    // The adjacent aim still reaches both gates. It fails the cross.
    forged.put(b"BOWS", &[1u8, 29, 20, 14, 20, 21, 34]);
    assert!(Pack::inspect(forged).is_none());
    host.save(SLOT, None);
    assert!(switch(&mut host, &mut player, Some(pack)));
    assert_eq!(host.load(SLOT).unwrap(), bytes);
    assert!(switch(&mut host, &mut player, None));
    assert!(host.load(SLOT).is_none());
}

#[test]
fn an_echo_journey_checks_arrivals_and_the_station_clock() {
    use crate::bezel::{Book, Course, Dials, SLOT};
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let mut book = Book::default();
    let course = Course::new(2, Dials::new([292, 35, 116]).unwrap()).unwrap();
    assert!(book.mark(&course));
    let bytes = book.write();
    h.save(SLOT, Some(&bytes));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.info.rays, Some(1));
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_RAYS)));
    let mut wrong = pack.base.clone();
    wrong.put(PASS, &WITH_BOWS);
    assert!(Pack::inspect(wrong).is_none());
    let mut bad = pack.base.clone();
    let mut delay = bytes;
    delay[15] += 1;
    bad.put(b"RAYS", &delay);
    assert!(Pack::inspect(bad).is_none());
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut p, Some(pack)));
    assert_eq!(h.load(SLOT).unwrap(), bytes);
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load(SLOT), None);
}

#[test]
fn listening_array_is_rebuilt_from_the_chosen_microphones() {
    use crate::sonar::{Array, Book, Field, SLOT};
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let mut book = Book::default();
    let room = Field::new(2, true).unwrap();
    assert!(book.mark(
        &room,
        Array {
            selected: 192,
            turn: true
        }
    ));
    let bytes = book.write();
    h.save(SLOT, Some(&bytes));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.info.ears, Some(1));
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_EARS)));
    let mut wrong = pack.base.clone();
    wrong.put(PASS, &WITH_RAYS);
    assert!(Pack::inspect(wrong).is_none());
    let mut bad = pack.base.clone();
    let mut flat = bytes;
    flat[4] = 0;
    bad.put(b"EARS", &flat);
    assert!(Pack::inspect(bad).is_none());
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut p, Some(pack)));
    assert_eq!(h.load(SLOT).unwrap(), bytes);
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load(SLOT), None);
}

#[test]
fn reverse_wave_locations_are_replayed_at_import() {
    use crate::undertow::{Book, SLOT, Tuning};
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let mut book = Book::default();
    assert!(book.mark(
        2,
        Tuning {
            stereo: true,
            shift: -5,
            port: 3
        },
        11
    ));
    let bytes = book.write();
    h.save(SLOT, Some(&bytes));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.info.tapes, Some(1));
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_TAPE)));
    let mut wrong = pack.base.clone();
    wrong.put(PASS, &WITH_EARS);
    assert!(Pack::inspect(wrong).is_none());
    let mut late = pack.base.clone();
    let mut altered = bytes.clone();
    altered[5] += 1;
    late.put(b"TAPE", &altered);
    assert!(Pack::inspect(late).is_none());
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut p, Some(pack)));
    assert_eq!(h.load(SLOT).unwrap(), bytes);
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load(SLOT), None);
}

#[test]
fn a_return_wave_bookmark_needs_the_original_profile_and_two_sources() {
    use crate::undertow::{Book, Receiver, SLOT, Tuning, duet};
    use inf_physics::membrane::mirror::SAMPLES;
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let tune = Tuning {
        stereo: true,
        port: 0,
        shift: 0,
    };
    let mut book = Book::default();
    assert!(book.mark(0, tune, 7));
    let sound = duet::distress(0, p.seed, 0).unwrap();
    let mut rx = Receiver::listen_both(0, tune, &sound).unwrap();
    rx.advance(SAMPLES);
    assert!(rx.suppress(33));
    rx.advance(SAMPLES);
    assert!(book.log_call(0, &rx, 8));
    let bytes = book.write();
    assert_eq!(bytes.len(), 19);
    h.save(SLOT, Some(&bytes));
    let incoming = Pack::collect(&h, &p).unwrap();
    assert_eq!(incoming.info.duets, 1);
    assert_eq!(incoming.base.get::<u16>(PASS), Ok(Some(WITH_TAPE)));
    let mut wrong = incoming.base.clone();
    let mut altered = bytes.clone();
    altered[9] = 9;
    wrong.put(b"TAPE", &altered);
    assert!(Pack::inspect(wrong).is_none());
    p.seed += 1;
    assert!(Pack::collect(&h, &p).is_none());
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut p, Some(incoming)));
    assert_eq!(p.seed, 7);
    let recovered = Book::read(&h.load(SLOT).unwrap(), p.seed).unwrap();
    assert_eq!(recovered, book);
    assert_eq!(recovered.next_call(0), 1);
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(p.seed, 8);
    assert_eq!(h.load(SLOT), None);
}

#[test]
fn carry_both_observations_after_the_original_island_changes() {
    use crate::meridian::{Reading, SLOT, Survey};
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let mut sky = Survey::new(7);
    let mut island = crate::reef::Chart::default();
    island.line(23, 71, true);
    sky.add(Reading::read(1, &island.write()).unwrap());
    sky.add(Reading::read(4, &[1, 5, 0, 0, 0]).unwrap());
    let mut data = sky.sight(48).unwrap().write();
    h.save(SLOT, Some(&data));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_STAR)));
    assert_eq!(pack.info.depth, Some(48));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_TAPE);
    assert!(Pack::inspect(old).is_none());
    let mut bad = pack.base.clone();
    data[11..31].fill(0);
    bad.put(b"STAR", &data);
    assert!(Pack::inspect(bad).is_none());
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut p, Some(pack)));
    assert_eq!(h.load(SLOT), Some(sky.sight(48).unwrap().write()));
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load(SLOT), None);
}

#[test]
fn dark_receipts_are_recomputed_before_switching_journeys() {
    use crate::dark_star::{Balance, Log, SLOT, Stage};
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let mut balance = Balance::open(Log::new(0));
    while let Some((step, _)) = balance.hint() {
        assert!(balance.step(step));
    }
    balance.visit(Stage::Fourth);
    balance.aim(2);
    let bytes = balance.log().write();
    h.save(SLOT, Some(&bytes));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(WITH_DARK)));
    assert_eq!(pack.info.dark, Some(1));
    let mut wrong = pack.base.clone();
    wrong.put(PASS, &WITH_STAR);
    assert!(Pack::inspect(wrong).is_none());
    let mut forged = bytes.clone();
    forged[27] += 1;
    let mut corrupt = pack.base.clone();
    let (_, data) = corrupt
        .chunks
        .iter_mut()
        .find(|(k, _)| *k == tag(b"DARK"))
        .unwrap();
    *data = forged;
    assert!(Pack::read(&corrupt.encode()).is_none());
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut p, Some(pack)));
    assert_eq!(h.load(SLOT), Some(bytes));
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load(SLOT), None);
}

#[test]
fn a_lens_album_replays_each_exposure_and_does_not_upgrade_an_older_bag() {
    use crate::caustic::{Desk, Ledger, SLOT, Task};
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let old = Pack::collect(&h, &p).unwrap();
    let mut d = Desk::open(Ledger::default());
    d.select(Task::Boat);
    d.shift(Task::Boat.example().unwrap());
    d.seek(d.plate().solution(Task::Boat).unwrap());
    assert!(d.record());
    let b = d.page().write();
    h.save(SLOT, Some(&b));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(23)));
    assert_eq!(pack.info.lenses, Some(1));
    let mut downgrade = pack.base.clone();
    downgrade.put(PASS, &WITH_RIFT);
    assert!(Pack::inspect(downgrade).is_none());
    let mut forged = pack.base.clone();
    let (_, film) = forged
        .chunks
        .iter_mut()
        .find(|(k, _)| *k == tag(b"LENS"))
        .unwrap();
    assert_eq!(film, &b);
    film[11] = 6;
    film[12] = 7;
    assert!(Pack::inspect(forged).is_none());
    assert!(switch(&mut h, &mut p, Some(old)));
    assert_eq!(h.load(SLOT), None);
    assert_ne!(required(&Pack::collect(&h, &p).unwrap().base), 23);
    assert!(switch(&mut h, &mut p, Some(pack)));
    let imported = Desk::open(Ledger::read(&h.load(SLOT).unwrap()).unwrap());
    assert_eq!(imported.time(), d.time());
    assert_eq!(imported.plate(), d.plate());
    assert!(imported.ready());
}

#[test]
fn street_album_is_optional_and_each_exposure_replays_on_import() {
    use crate::umbra::dayfall::{Album, SLOT, tests::samples};
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let old = Pack::collect(&h, &p).unwrap();
    let (n, shots) = samples();
    let mut a = Album::default();
    for (i, shot) in shots.into_iter().enumerate() {
        assert!(a.keep(&n, i, shot));
    }
    h.save(SLOT, Some(&a.write()));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(24)));
    assert_eq!(pack.info.half, Some(3));
    let mut older = pack.base.clone();
    older.put(PASS, &WITH_LENS);
    assert!(Pack::inspect(older).is_none());
    let mut spliced = pack.base.clone();
    let (_, frame) = spliced.chunks.iter_mut().find(|(key, _)| *key == tag(b"HALF")).unwrap();
    *frame = Album::default().write();
    assert!(Pack::inspect(spliced).is_none());
    assert!(switch(&mut h, &mut p, Some(old)));
    assert!(h.load(SLOT).is_none());
    assert!(required(&Pack::collect(&h, &p).unwrap().base) < 24);
    assert!(switch(&mut h, &mut p, Some(pack)));
    assert_eq!(Album::read(&h.load(SLOT).unwrap()), Some(a));
}

#[test]
fn minimum_reader_ignores_document_order() {
    use std::collections::BTreeSet;
    let mut tags = BTreeSet::from([PASS]);
    let mut keys = BTreeSet::new();
    for (key, code, v) in FILES {
        assert!(tags.insert(code));
        assert!(keys.insert(key));
        let mut s = Save::new(Kind::Profile);
        s.put(code, &7_u8);
        assert_eq!(required(&s), v);
    }
    let mut s = Save::new(Kind::Profile);
    for (_, code, _) in FILES.into_iter().rev() {
        s.put(code, &0_u16);
        assert_eq!(required(&s), WITH_DAY);
    }
}

#[test]
fn a_voyage_carries_paths_and_independent_certificates() {
    use crate::armillary::{Log, SLOT, Test};
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let mut l = Log::default();
    l.select(Test::Order);
    for i in [1, 2, 0, 12, 14, 0] {
        assert!(l.sail(i));
    }
    assert!(l.exchange()); // A wrong attempt plus the successful witness.
    h.save(SLOT, Some(&l.write()));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(18)));
    assert_eq!(pack.info.rings, Some(1));
    let mut corrupt = pack.base.clone();
    corrupt.put(PASS, &WITH_DARK);
    assert!(Pack::inspect(corrupt).is_none());
    let mut corrupt = pack.base.clone();
    let (_, d) = corrupt
        .chunks
        .iter_mut()
        .find(|(k, _)| *k == tag(b"RING"))
        .unwrap();
    let tail = d.len() - 7;
    d[tail..tail + 6].copy_from_slice(l.route().hops());
    assert!(Pack::read(&corrupt.encode()).is_none());
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut p, Some(pack)));
    assert_eq!(h.load(SLOT), Some(l.write()));
    assert!(l.recall() && l.route().meets(Test::Order));
    h.save(SLOT, Some(&l.write()));
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load(SLOT), None);
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load(SLOT), Some(l.write()));
}

#[test]
fn an_interference_experiment_has_separate_arms_and_certificates() {
    use crate::armillary::spin::{Plate, SLOT, Task};
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let mut plate = Plate::default();
    let negative = [1, 15, 6, 8, 10, 0];
    let positive = [1, 2, 4, 16, 21, 0];
    plate.book.select(Task::Bench);
    for i in positive {
        assert!(plate.book.sail(i));
    }
    assert!(plate.replace());
    plate.book.select(Task::Twin);
    for i in negative {
        assert!(plate.book.sail(i));
    }
    plate.book.reset();
    for i in positive {
        assert!(plate.book.sail(i));
    }
    assert!(!Task::Twin.solved(plate.book.route()));
    let bytes = plate.write();
    h.save(SLOT, Some(&bytes));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(19)));
    assert_eq!((pack.info.spins, pack.info.rings), (Some(1), None));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_RING);
    assert!(Pack::inspect(old).is_none());

    let mut altered = pack.base.clone();
    let (_, d) = altered
        .chunks
        .iter_mut()
        .find(|(k, _)| *k == tag(b"SPIN"))
        .unwrap();
    let tail = d.len() - 7;
    assert_eq!(d[tail..tail + 6], negative.map(|i| i as u8));
    d[tail..tail + 6].copy_from_slice(&positive.map(|i| i as u8));
    assert!(Pack::read(&altered.encode()).is_none());
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut p, Some(pack)));
    assert_eq!(Plate::read(&h.load(SLOT).unwrap()), Some(plate));
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load(SLOT), None);
    assert!(switch(&mut h, &mut p, None));
    assert_eq!(h.load(SLOT), Some(bytes));
}

#[test]
fn an_authors_letter_travels_but_a_visitors_work_stays_on_the_device() {
    use crate::armillary::detour::{Desk, SLOT, VISIT};
    let mut h = Quiet::default();
    let mut profile = Profile::default();
    let mut desk = Desk::default();
    for i in [1, 3, 4, 16, 21, 0] {
        assert!(desk.tap(i));
        h.save(SLOT, Some(&desk.write()));
        let pack = Pack::collect(&h, &profile).unwrap();
        assert_eq!(pack.info.letter, Some(u8::from(i == 0)));
    }
    assert!(desk.fail_at(3));
    let guest = Desk::open(desk.seal().unwrap().card()).write();
    h.save(VISIT, Some(&guest));
    h.save(SLOT, None);
    let blank = Pack::collect(&h, &profile).unwrap();
    assert_eq!(blank.base.get::<u16>(PASS), Ok(Some(V1)));
    assert_eq!(blank.info.letter, None);
    assert!(desk.test());
    for i in [21, 9, 8, 22, 1, 0] {
        assert!(desk.tap(i))
    }
    assert!(desk.solved());
    desk.reset();
    assert!(desk.tap(1));
    let bytes = desk.write();
    h.save(SLOT, Some(&bytes));
    let pack = Pack::collect(&h, &profile).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(20)));
    assert_eq!(pack.info.letter, Some(2));
    let mut old = pack.base.clone();
    old.put(PASS, &WITH_SPIN);
    assert!(Pack::inspect(old).is_none());

    // Right compass, opposite spin. Recompute the outer checksums.
    let mut fake = bytes.clone();
    let end = fake.len() - 1;
    assert_eq!(&fake[end - 6..end], &[21, 9, 8, 22, 1, 0]);
    fake[end - 6..end].copy_from_slice(&[1, 22, 8, 9, 21, 0]);
    for bad in [guest.clone(), fake, bytes[1..].to_owned()] {
        let mut forged = pack.base.clone();
        let (_, data) = forged
            .chunks
            .iter_mut()
            .find(|(k, _)| *k == tag(b"MAIL"))
            .unwrap();
        *data = bad;
        assert!(Pack::read(&forged.encode()).is_none());
    }
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut profile, Some(pack)));
    let mut restored = Desk::read(&h.load(SLOT).unwrap(), false).unwrap();
    assert_eq!(restored, desk);
    assert!(restored.recall() && restored.solved());
    assert!(switch(&mut h, &mut profile, None));
    assert_eq!(h.load(SLOT), None);
    assert_eq!(h.load(VISIT), Some(guest));
}

#[test]
fn reading_a_dispatch_requires_replaying_the_stamped_burn() {
    use crate::narrows::{Desk, Ledger, Mission, SLOT};
    use inf_physics::jacobi::Burn;
    let mut h = Quiet::default();
    let p = Profile::default();
    let mut d = Desk::open(Ledger::default());
    d.select(Mission::Return);
    d.pin();
    d.set(Burn::new(86, 1).unwrap());
    assert!(d.seek(2.5));
    d.flip();
    d.seek(0.125);
    let bytes = d.page().write();
    h.save(SLOT, Some(&bytes));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(21)));
    assert_eq!(pack.info.flights, Some(1));
    let mut older = pack.base.clone();
    older.put(PASS, &WITH_DESK);
    assert!(Pack::inspect(older).is_none());
    let mut bad = pack.base;
    let (_, data) = bad
        .chunks
        .iter_mut()
        .find(|(k, _)| *k == tag(b"BURN"))
        .unwrap();
    assert_eq!(data, &bytes);
    data[9] = 2; // +5 degrees: now hits the secondary instead of coming back
    assert!(Pack::inspect(bad).is_none());
}

#[test]
fn the_passage_replays_each_gate_before_swapping_a_travelers_book() {
    use crate::returning::{Desk, Ledger, Mark, SLOT, Task};
    use inf_physics::returning::Setting;
    let mut h = Quiet::default();
    let mut p = Profile::default();
    let mut d = Desk::open(Ledger::default());
    d.select(Task::Chord);
    assert!(d.shift(Setting::new(19, 48).unwrap()));
    d.seek(d.horizon());
    for i in 0..3 {
        d.choose(i);
        assert_eq!(d.record(), if i == 2 { Mark::Seal } else { Mark::Hit });
    }
    d.select(Task::Free);
    d.choose(1);
    d.seek(d.selected().final_run.stop);
    let b = d.page().write();
    h.save(SLOT, Some(&b));
    let pack = Pack::collect(&h, &p).unwrap();
    assert_eq!(pack.base.get::<u16>(PASS), Ok(Some(22)));
    assert_eq!(pack.info.rifts, Some(1));
    let mut older = pack.base.clone();
    older.put(PASS, &WITH_BURN);
    assert!(Pack::inspect(older).is_none());
    let mut forged = pack.base.clone();
    let (_, raw) = forged
        .chunks
        .iter_mut()
        .find(|(k, _)| *k == tag(b"RIFT"))
        .unwrap();
    assert_eq!(raw, &b);
    raw[9] = 18; // Loses one of the three required arrivals.
    assert!(Pack::inspect(forged).is_none());
    h.save(SLOT, None);
    assert!(switch(&mut h, &mut p, Some(pack)));
    let loaded = Desk::open(Ledger::read(&h.load(SLOT).unwrap()).unwrap());
    assert_eq!(loaded.time(), d.time());
    assert_eq!(
        loaded.selected().at(loaded.time()),
        d.selected().at(d.time())
    );
    assert!(switch(&mut h, &mut p, None));
    assert!(h.load(SLOT).is_none());
}

#[test]
fn the_first_portable_journey_reproduces_the_published_star_map() {
    let p = Pack::collect(&Quiet::default(), &Profile::default()).unwrap();
    let mut mark = stamp::Mark::open(&p, None, false, false);
    assert_eq!(mark.code, 0x9734_af06_5527_79c5);
    assert_eq!(mark.pages(), 1);
    mark.inspect = Some(0);
    assert_eq!(mark.visible(), Some(0x310d_81c1_8ede_4a83));
}

#[test]
fn stars_follow_content_across_travel_and_version_negotiation() {
    use stamp::Mark as Stamp;
    let (h, mut p) = sample();
    let file = source();
    let original = file.encode().unwrap();
    let first = Stamp::open(&file, None, false, false);
    assert!(first.pages() >= 3);
    assert_eq!(first.visible(), Some(first.code));
    assert!(Stamp::summary(Some(&first)).contains(r#""omitted":false"#));
    p.played += 3927.5;
    p.quality = 0;
    p.sound = 0.97;
    p.gyro = false;
    let mut local = Pack::collect(&h, &p).unwrap();
    local.base.chunks.reverse();
    assert_ne!(local.encode().unwrap(), original);
    let same = Stamp::open(&file, Some(&local), true, true);
    assert_eq!(same.changes, 0);
    assert_eq!(first.code, same.code);
    assert_eq!(first.code, same.peer.unwrap());
    // An unexportable visiting room is reported, never silently included.
    assert!(Stamp::summary(Some(&same)).contains(r#""omitted":true"#));
    assert_eq!(file.encode().unwrap(), original);
    p.loops += 1;
    let changed = Pack::collect(&h, &p).unwrap();
    let mut mark = Stamp::open(&file, Some(&changed), true, true);
    assert_ne!(Some(mark.code), mark.peer);
    assert_eq!(mark.changes, 1);
    mark.inspect = Some(0);
    assert!(Stamp::summary(Some(&mark)).contains(r#""tag":"PROF""#));
    let old = mark.visible().unwrap();
    mark.flip = true;
    assert_ne!(mark.visible(), Some(old));
    assert_eq!(Stamp::summary(None), "null");
}

#[test]
fn changed_documents_come_first_and_only_one_side_can_have_a_letter() {
    use stamp::Mark as Stamp;
    let (mut h, p) = sample();
    let complete = Pack::collect(&h, &p).unwrap();
    h.save("notebook", Some(&[2]));
    h.save(courier::KEY, None);
    let partial = Pack::collect(&h, &p).unwrap();
    let mut turn = Stamp::open(&complete, Some(&partial), true, false);
    assert_eq!(turn.changes, 2);
    turn.inspect = Some(0);
    assert!(Stamp::summary(Some(&turn)).contains(r#""tag":"NOTE""#));
    let page = turn.visible().unwrap();
    turn.flip = true;
    assert_ne!(page, turn.visible().unwrap());
    turn.inspect = Some(1);
    assert!(Stamp::summary(Some(&turn)).contains(r#""tag":"POST""#));
    assert_eq!(turn.visible(), None);
    turn.flip = false;
    let letter = turn.visible().unwrap();
    let mut reversed = Stamp::open(&partial, Some(&complete), true, false);
    assert_eq!(reversed.changes, 2);
    assert_eq!(Some(reversed.code), turn.peer);
    assert_eq!(reversed.peer, Some(turn.code));
    reversed.inspect = Some(1);
    assert_eq!(reversed.visible(), None);
    reversed.flip = true;
    assert_eq!(reversed.visible(), Some(letter));
}
