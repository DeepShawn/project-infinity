use super::*;
use crate::bot::Bot;
use inf_core::save::tag;

fn supplied(id: &str) -> (Session, Source) {
    let i = levels::STAGES.iter().position(|s| s.id == id).unwrap();
    let src = Source::stage(i, None).unwrap();
    let mut b = Bot::new(src.level().unwrap());
    (levels::STAGES[i].solve)(&mut b).unwrap();
    assert!(b.s.now().done);
    (b.s, src)
}

fn project(data: &[u8], batch: usize) -> Projection {
    let mut p = Reel::read(data).unwrap().start().unwrap();
    let mut limit = 0;
    assert!(!p.advance(0).unwrap());
    while !p.advance(batch).unwrap() {
        limit += 1;
        assert!(limit < 37_000);
    }
    assert!(p.verified() && p.advance(1).unwrap());
    p
}

#[test]
fn solutions_replay_after_export_even_with_echoes_parallel_histories_and_fourth_axis() {
    for stage in levels::STAGES {
        let (s, source) = supplied(stage.id);
        let r = Reel::capture(&s, source.clone()).unwrap();
        let b = r
            .encode()
            .unwrap_or_else(|| panic!("cannot export {}", stage.id));
        let p = project(&b, 17);
        assert_eq!(p.session().now().hash(), s.now().hash(), "{}", stage.id);
        assert_eq!(p.session().now().lives.len(), s.now().lives.len());
        assert!(p.session().now().done);
        assert_eq!(p.elapsed(), r.ticks());
        if stage.id == "echo" {
            assert!(p.reel().turns() > 0)
        }
        if stage.id == "lines" {
            assert!(p.reel().forks() > 0)
        }
        let restored =
            Session::restore(&s.store()).unwrap_or_else(|e| panic!("{} {e:?}", stage.id));
        assert_eq!(
            Reel::capture(&restored, source).unwrap().encode().unwrap(),
            b
        );
    }
}

#[test]
fn take_over_before_a_jump_and_make_a_different_future() {
    let (s, src) = supplied("echo");
    let data = Reel::capture(&s, src.clone()).unwrap().encode().unwrap();
    let mut clip = Reel::read(&data).unwrap().start().unwrap();
    assert!(!clip.advance(60).unwrap());
    let mut other = clip.take();
    for _ in 0..40 {
        other.step(Input {
            walk: [127, 0],
            ..Input::default()
        });
    }
    assert_eq!(other.tl.tick, 100);
    assert_ne!(other.now().hash(), s.now().hash());
    let second = Reel::capture(&other, src).unwrap().encode().unwrap();
    for batch in [1, 19, 500] {
        let again = project(&second, batch);
        assert_eq!(again.session().now().hash(), other.now().hash());
    }
    assert_eq!(project(&data, 70).session().now().hash(), s.now().hash());
}

#[test]
fn maze_and_drawing_generate_their_own_rooms() {
    for source in [
        Source::Maze {
            seed: 12345,
            run: 0,
        },
        Source::Drawing(Box::new(Plan::example(1))),
    ] {
        let mut s = Session::new(source.level().unwrap());
        for _ in 0..126 {
            s.step(Input::default())
        }
        let b = Reel::capture(&s, source).unwrap().encode().unwrap();
        let p = project(&b, 5);
        assert_eq!(p.session().now().hash(), s.now().hash());
        assert_eq!(p.session().tl.tick, 126);
    }
}

#[test]
fn reject_unknown_sources_unbounded_work_false_endings_and_engine_state() {
    let source = Source::stage(0, None).unwrap();
    let mut s = Session::new(source.level().unwrap());
    assert!(Reel::capture(&s, source.clone()).is_none());
    s.step(Input::default());
    assert!(Reel::capture(&s, Source::stage(1, None).unwrap()).is_none());
    let b = Reel::capture(&s, source).unwrap().encode().unwrap();
    assert!(Reel::read(&s.store().encode()).is_none());
    let mut file = Save::decode(&b, &[]).unwrap();
    file.put(b"REEL", &2u16);
    assert!(Reel::read(&file.encode()).is_none());
    file.put(b"REEL", &1u16);
    file.put(b"ROOM", &("absent".to_string(), None::<u8>));
    assert!(Reel::read(&file.encode()).is_none());
    let mut file = Save::decode(&b, &[]).unwrap();
    file.put(b"NOW_", &1u32);
    assert!(Reel::read(&file.encode()).is_none());
    let mut file = Save::decode(&b, &[]).unwrap();
    file.put(b"STOP", &(1u64, s.now().hash(), true));
    let mut film = Reel::read(&file.encode()).unwrap().start().unwrap();
    assert!(film.advance(10).is_err());
    assert!(!film.verified());
    file.put(b"STOP", &(1u64, 0u64, false));
    let mut film = Reel::read(&file.encode()).unwrap().start().unwrap();
    assert!(film.advance(10).is_err());
    let mut file = Save::decode(&b, &[]).unwrap();
    let mut w = Writer::new();
    w.uint(1);
    w.bool(false);
    w.uint(0);
    w.uint(u64::MAX);
    w.uint(1);
    w.uint(0);
    Input::default().enc(&mut w);
    file.chunks
        .iter_mut()
        .find(|(t, _)| *t == tag(b"TAKE"))
        .unwrap()
        .1 = w.buf;
    assert!(Reel::read(&file.encode()).is_none());
}

#[test]
fn old_local_checkpoints_still_open_without_forging_an_input_record() {
    let (s, src) = supplied("lines");
    let mut file = s.store();
    file.chunks.retain(|(t, _)| *t != tag(b"TAKE"));
    let previous = Session::restore(&file).unwrap();
    assert_eq!(previous.now().hash(), s.now().hash());
    assert!(Reel::capture(&previous, src).is_none());
    let mut w = Writer::new();
    w.uint(1);
    w.uint(u64::MAX);
    w.buf.extend_from_slice(&file.raw(b"LIVE").unwrap()[2..]);
    file.chunks
        .iter_mut()
        .find(|(t, _)| *t == tag(b"LIVE"))
        .unwrap()
        .1 = w.buf;
    assert!(Session::restore(&file).is_err());
}

#[test]
fn a_return_across_the_birth_of_a_sheet_has_a_camera_and_a_floor() {
    let i = levels::STAGES.iter().position(|s| s.id == "lines").unwrap();
    let src = Source::stage(i, None).unwrap();
    let mut s = Session::new(src.level().unwrap());
    for _ in 0..70 {
        s.step(Input::default());
    }
    assert!(s.leave(true));
    s.watch(45);
    assert!(s.arrive());
    assert_eq!(crate::view::eye(&s, 1.0).0, 0);
    s.step(Input {
        act: Act::Hop,
        ..Default::default()
    });
    assert_eq!(s.me().unwrap().space, 1);
    for _ in 0..40 {
        s.step(Input::default());
    }
    assert!(s.leave(false));
    s.watch(9);
    assert!(s.arrive());
    assert!(s.me().is_none());
    assert_eq!(crate::view::eye(&s, 1.0).0, 0);
    let r = Reel::capture(&s, src.clone()).unwrap();
    assert_eq!(r.cuts().collect::<Vec<_>>(), [(70, true), (111, false)]);
    assert!(r.marks().iter().any(|(_, _, a)| *a));
    let edge = project(&r.encode().unwrap(), 1);
    assert_eq!(edge.session().tl.tick, 9);
    assert_eq!(crate::view::eye(edge.session(), 1.0).0, 0);
    for _ in 0..100 {
        s.step(Input::default());
        let a = s.me().unwrap();
        assert!(s.now().sheet_of(a.space) < s.now().sheets.len());
        assert!(s.now().sheet_of(a.safe.space) < s.now().sheets.len());
    }
    let r = Reel::capture(&s, src).unwrap();
    assert_eq!(
        project(&r.encode().unwrap(), 11).session().now().hash(),
        s.now().hash()
    );
}

#[test]
fn checkpoint_while_reading_keeps_departure_and_preview_separate() {
    for id in ["echo", "loan", "lines"] {
        let mut b = Bot::new(levels::build(levels::stage(id).unwrap()));
        if id == "loan" {
            b.walk(1.8, 3.6).unwrap();
            b.take(0).unwrap();
        }
        b.wait(181);
        let session = &mut b.s;
        let saved = session.store().encode();
        let tick = session.tl.tick;
        assert!(session.leave(id == "lines"));
        for t in [140, 0, 101, 24, tick] {
            session.watch(t);
            let preview = session.now().hash();
            let file = session.bookmark();
            assert_eq!(file.encode(), saved, "{id} saved the wrong time at {t}");
            assert_eq!(Session::restore(&file).unwrap().tl.tick, tick);
            assert_eq!(session.tl.tick, t);
            assert_eq!(session.now().hash(), preview);
            let o = session.outside.as_ref().unwrap();
            assert_eq!(o.from, tick);
            assert_eq!(o.cargo.is_some(), id == "loan");
            assert_eq!(o.branch.is_some(), id == "lines");
        }
        session.watch(37);
        assert!(session.arrive());
        session.step(Input::default());
        assert_eq!(session.now().lives.len(), 2);
        assert_eq!(session.now().sheets.len(), if id == "lines" { 2 } else { 1 });
        let first = session.bookmark().encode();
        assert_eq!(first, session.store().encode());
        if session.leave(false) {
            session.watch(0);
            assert_eq!(session.bookmark().encode(), first, "earlier than second birth");
        }
    }
}
