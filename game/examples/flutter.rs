//! Export both observed futures, without reading the graph or its pixels.
use inf_game::sandbox::{
    World,
    flutter::{Forecast, STEPS, Stop, Trio},
    scenes::{Recipe, find},
};

fn main() {
    let w = World::new(Recipe::new(find("eight").unwrap(), 1, 0), 0);
    let trio = Trio::new(&w, None).unwrap();
    if std::env::args().any(|s| s == "--scan") {
        for power in -1000..=1000 {
            let mut trial = Forecast::start(&w, trio, power).unwrap();
            trial.run(STEPS);
            let peak = trial.samples.iter().map(|s| s.apart).fold(0., f64::max);
            println!(
                "{power} {} {peak:.9} {:?}",
                trial.first.unwrap_or_default(),
                trial.stop.unwrap()
            );
        }
        return;
    }
    for power in [-295, -294, 0, 100, 263, 264, 300] {
        let mut trial = Forecast::start(&w, trio, power).unwrap();
        trial.run(STEPS);
        assert_eq!(trial.stop, Some(Stop::Horizon));
        for (k, s) in trial.samples.iter().enumerate() {
            let [a, b] = s.positions.map(|p| p[0]);
            println!(
                "{power} {k} {} {} {} {} {} {}",
                s.elapsed, a.x, a.z, b.x, b.z, s.apart
            );
        }
    }
}
