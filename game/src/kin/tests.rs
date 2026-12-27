use super::*;
use crate::app::work::{self, Done, Task};
use inf_core::Codec;
use inf_life::fauna::{Fauna, ROLES, family::Origin};
use inf_universe::{rules::Rules, system::System};

fn sample() -> (u64, Fauna) {
    let land = (0..5000)
        .find_map(|k| {
            let sys = System::new(k, &Rules::home());
            let i = sys.garden()?;
            Some(sys.planets[i].land.clone())
        })
        .unwrap();
    (land.seed, Fauna::of(&land, 1., &[]))
}

#[test]
fn the_worker_and_the_generator_choose_the_same_ancestors() {
    let (seed, f) = sample();
    for i in 0..ROLES.len() {
        let origin = Origin::at(seed, &f, i).unwrap();
        let request = Task::Kin(origin).to_bytes();
        let response = work::run_bytes(&request);
        let Done::Kin(family) = Done::from_bytes(&response).unwrap() else {
            panic!("no answer")
        };
        assert!(family.confirms(seed, &f));
        let game = Search::new(family);
        assert!(game.count() > 0);
        let p = game.pair().unwrap();
        let age = p.join.together;
        let touch = game.family().at(age, p.source(0).part).unwrap();
        let (form, worth) = f.return_shape(i, touch.body).unwrap();
        assert_eq!(form.pairs, f.kinds[i].form.pairs);
        assert!(worth.speed.is_finite());
        println!(
            "{i} {} {} count={} start={} end={} slot={} winner={} mass={} speed={}",
            p.source(0).label,
            p.source(1).label,
            game.count(),
            age,
            p.join.apart,
            touch.slot,
            touch.winner,
            form.mass,
            worth.speed
        );
    }
}

#[test]
fn only_the_first_reunion_can_be_borrowed() {
    let (seed, f) = sample();
    let mut game = Search::new(Box::new(Origin::at(seed, &f, 0).unwrap().follow()));
    let first = game.pair().unwrap();
    for _ in 0..game.count() {
        assert_eq!(game.inspect(), Some(Reading::Present));
        assert_eq!(game.mark(), Some(Reading::Present));
        assert!(game.ancestor().is_none());
        let mut had_split = false;
        let mut reunion = None;
        for t in (0..AGES).rev() {
            game.seek(t);
            let [a, b] = game.view();
            if a.slot != b.slot {
                had_split = true
            } else if had_split && reunion.is_none() {
                reunion = Some(t)
            }
            let status = game.mark();
            assert_eq!(reunion == Some(t), status == Some(Reading::Found));
            assert_eq!(reunion.is_some(), game.ancestor().is_some());
        }
        assert_eq!(reunion, game.pair().map(|p| p.join.together));
        game.seek(usize::MAX);
        assert_eq!(game.age(), AGES - 1);
        // Reviewing another generation cannot change the recorded body.
        let p = game.pair().unwrap();
        let old = game.ancestor().unwrap();
        assert_eq!(old, p.see(game.family(), p.join.together).unwrap()[0]);
        game.select(1);
    }
    assert_eq!(game.pair(), Some(first));
    game.select(-1);
    assert_eq!(game.number() + 1, game.count());
    assert!(!game.recorded());
}
