use super::*;

fn open(task: Task) -> Post {
    Post::new(task, (MISSIONS[2].sky, Dial::FIRST)).unwrap()
}
fn solved(task: Task) -> Post {
    let mut p = open(task);
    assert!(!p.reachable());
    match task {
        Task::Reverse => assert!(p.adjust(Axis::Speed, 16)),
        Task::Duet => assert!(p.adjust(Axis::Bearing, 18)),
        Task::Trio => {
            assert!(p.adjust(Axis::Bearing, 32));
            assert!(!p.reachable());
            assert!(p.adjust(Axis::Fourth, 5));
        }
        Task::Free => unreachable!(),
    }
    assert!(p.reachable());
    assert!(!p.solved);
    p
}

#[test]
fn reverse_duet_and_trio_are_caused_by_wavefronts() {
    for task in [Task::Reverse, Task::Duet, Task::Trio] {
        let mut p = solved(task);
        let f = p.focus;
        let before = p.images.clone();
        let plan: Vec<_> = p.letters.iter().map(|l| l.receive.t).collect();
        println!(
            "{task:?} {plan:?} focus={f:.7} images={:?}",
            p.images.iter().map(|h| h.first.t).collect::<Vec<_>>()
        );
        for letter in &p.letters {
            assert!(letter.receive.t > letter.send.t && letter.send.t >= p.start);
            let (center, r) = letter.section(letter.receive.t, p.dials.speed()).unwrap();
            assert!(((p.site - center).len() - r).abs() < 1e-11);
            assert!(letter.section(letter.send.t, p.dials.speed()).is_none());
        }
        for q in &before {
            let e = q.first;
            assert!(e.t < f && e.t >= p.start);
            assert!(((p.site - e.x).len() - (f - e.t) * p.dials.speed()).abs() < 1e-11)
        }
        p.look(1e5);
        assert!(!p.finished() && !p.solved);
        p.launch();
        assert!(!p.adjust(task.axes()[0], 7));
        for _ in 0..5000 {
            if !p.playing {
                break;
            }
            p.advance(0.17);
            for &i in &p.received {
                assert!(p.letters[i].receive.t <= p.now + 1e-9);
            }
            assert!(p.now < p.end);
        }
        assert!(p.solved);
        assert_eq!(p.images, before);
        let order = p.received.clone();
        if task == Task::Reverse {
            assert_eq!(order, [1, 0])
        }
        p.launch();
        p.advance(5000.);
        assert_eq!(p.received, order);
        assert!(p.solved);
        assert_eq!(p.images, before);
    }
}

#[test]
fn three_images_are_three_different_rewind_points_on_one_history() {
    let mut p = solved(Task::Trio);
    p.launch();
    p.advance(3000.);
    assert_eq!(p.images.len(), 3);
    let mut history = vec![];
    for i in 0..3 {
        p.selected = i;
        let event = p.selected_event().unwrap();
        let t = p.visit().unwrap();
        let s = p.flight.sample();
        assert_eq!(s.line, 1);
        assert_eq!(s.tick, u64::from(t) + 3);
        assert!((s.state.pos - event.x).len() < 0.02);
        assert!(s.state.pos.w.abs() > 0.005);
        history.push((t, p.flight.digest()));
    }
    assert!(
        history
            .windows(2)
            .all(|ab| ab[1].0 - ab[0].0 >= 45 && ab[0].1 != ab[1].1)
    );
    p.selected = 0;
    p.visit().unwrap();
    assert_eq!(p.flight.digest(), history[0].1);
    assert!(p.adjust(Axis::Fourth, 0));
    assert!(!p.reachable() && !p.solved && !p.finished());
    assert!(p.spread() > 12.);
}

#[test]
fn no_past_light_before_the_gate_and_no_award_for_custom_charts() {
    for c in MISSIONS {
        let f = c.flight().unwrap();
        let mut p = Post::new(Task::Free, (f.sky, f.dial)).unwrap();
        assert!(p.exposure(p.start - 1.).is_empty());
        assert!(p.exposure(p.end).is_empty());
        assert_eq!(p.path.len(), usize::from(LENGTH - f.dial.gate()) + 1);
        assert!(!p.adjust(Axis::Speed, 0));
        assert!(!p.adjust(Axis::Fourth, -13));
        p.look(f64::NAN);
        assert!(p.focus.is_finite());
        p.launch();
        p.advance(f64::INFINITY);
        assert!(p.playing);
        p.advance(5000.);
        assert!(p.finished());
        assert!(!p.solved)
    }
}

#[test]
fn independent_arrival_plot_and_retarded_solver_close_on_the_same_orbit() {
    for task in Task::ALL {
        let mut p = open(task);
        assert_eq!(p.source(p.start - 0.01), None);
        assert_eq!(p.source(f64::NAN), None);
        assert_eq!(p.source(f64::from(LENGTH)), Some(p.flight.last().state.pos));
        assert_eq!(p.source(f64::from(LENGTH) + 1e-9), None);
        for axis in p.axes() {
            let (a, b) = axis.bounds();
            for n in a..=b {
                p.adjust(*axis, n);
                for (i, q) in p.path.iter().enumerate().step_by(11) {
                    let t = p.curve[i];
                    let images = p.exposure(t);
                    assert!(
                        images
                            .iter()
                            .any(|h| q.t >= h.first.t - 1e-7 && q.t <= h.last.t + 1e-7),
                        "lost a light ray: {task:?} {axis:?} {n} t={} arrival={t} {images:?}",
                        q.t
                    );
                    for h in images {
                        let event = h.first;
                        let actual = p.source(event.t).unwrap();
                        assert!((actual - event.x).len() < 1e-10);
                        assert!(
                            (event.t + (actual - p.site).len() / p.dials.speed() - t).abs() < 1e-8
                        );
                    }
                }
                for l in &p.letters {
                    let k = (l.send.t - p.start) as usize;
                    assert!((l.receive.t - p.curve[k]).abs() < 1e-8)
                }
            }
        }
    }
}

#[test]
fn no_future_awards_after_skipping_time_or_cancelling_transmission() {
    for task in Task::ALL {
        let mut p = open(task);
        p.launch();
        p.advance(0.);
        p.advance(-1.);
        p.advance(f64::NAN);
        assert_eq!(p.now, p.start);
        assert!(!p.solved && p.received.is_empty());
        let first = p
            .letters
            .iter()
            .map(|v| v.receive.t)
            .fold(f64::INFINITY, f64::min);
        p.advance(first - p.start - 1e-6);
        assert!(p.received.is_empty());
        p.advance(2e-6);
        assert!(!p.received.is_empty());
        assert!(!p.solved);
        p.stop();
        p.advance(9999.);
        assert!(!p.playing && !p.solved && p.received.is_empty());
        assert_eq!(p.focus, p.mean());
        p.launch();
        p.advance(9999.);
        assert!(p.finished() && !p.solved);
        p.stop();
        for _ in 0..2 {
            if let Some((axis, n)) = p.hint() {
                p.adjust(axis, n);
            }
        }
        assert_eq!(p.reachable(), task != Task::Free);
        assert!(!p.solved);
    }
    for card in MISSIONS {
        let mut p = Post::new(Task::Free, (card.sky, card.flight().unwrap().dial)).unwrap();
        assert_eq!(p.adjust(Axis::Fourth, 3), card.sky.course == 2);
    }
}

/// Compare the interpolated path with a new integration from the instant of
/// transfer. The cone calculation is exact on the segments, not on the
/// underlying curved orbit. These error limits are for the three missions.
#[test]
fn repeat_the_b_world_at_eight_times_the_sampling_rate() {
    use inf_physics::cosmos::BodyKind;
    const MULT: u16 = 8;
    for task in [Task::Reverse, Task::Duet, Task::Trio] {
        let mut p = solved(task);
        let start = p.flight.dial.gate();
        p.flight.seek(start);
        let mut world = p.flight.world.now().clone();
        let mut dense = vec![];
        let mut pos = 0_f64;
        let mut receipt = 0_f64;
        for k in 0..=(LENGTH - start) * MULT {
            let t = f64::from(start) + f64::from(k) / f64::from(MULT);
            let x = world
                .bodies
                .iter()
                .find(|b| b.kind == BodyKind::Ice)
                .unwrap()
                .pos;
            let s = p.source(t).unwrap();
            pos = pos.max((s - x).len());
            receipt =
                receipt.max(((p.site - x).len() - (p.site - s).len()).abs() / p.dials.speed());
            dense.push(Event::new(t, x));
            world.advance(STEP / f64::from(MULT), None);
        }
        let cone = Cone::new(
            Event::new(p.focus, p.site),
            p.dials.speed(),
            Direction::Past,
        )
        .unwrap();
        let contacts = cone.contacts(&dense).unwrap();
        assert_eq!(contacts.len(), p.images.len());
        let gap = contacts
            .iter()
            .zip(&p.images)
            .map(|(a, b)| (a.first.t - b.first.t).abs())
            .fold(0., f64::max);
        println!("dense {task:?} position_AU={pos:e} arrival={receipt:e} images={gap:e}");
        assert!(pos < 0.001 && receipt < 0.1 && gap < 0.1);
    }
}

#[test]
fn any_delivered_pulse_can_seek_its_own_send_record_on_varied_charts() {
    use inf_core::hash;
    let mut counts = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let sky = Sky {
            course: 2,
            seed: hash::seed(seed, 0xfeed),
        };
        let dial = Dial {
            index: 15,
            thrust: 0,
            turn: 1,
        };
        let mut p = Post::new(Task::Free, (sky, dial)).unwrap();
        counts.insert(p.images.len());
        assert!(p.on_letter(1).is_none());
        p.launch();
        p.advance(9999.);
        assert!(p.on_letter(3).is_none());
        let order = p.received.clone();
        for index in [2, 1, 0] {
            let l = p.letters[index];
            p.on_letter(index).unwrap();
            assert_eq!(p.focus, l.receive.t);
            assert_eq!(p.selected_event(), Some(l.send));
            assert_eq!(p.visit(), Some(l.send.t as u16));
            assert_eq!(p.flight.sample().tick, l.send.t as u64 + 3);
            assert_eq!(p.received, order);
            assert!(!p.solved);
        }
    }
    assert!(
        counts.len() > 1,
        "different charts should be able to give different image counts"
    );
    println!("Image counts seen on the 40 routes: {counts:?}");
}
