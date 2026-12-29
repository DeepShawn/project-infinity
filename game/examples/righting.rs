//! Emit the actual knots, moving slider coordinates, and one record per
//! distinct reachable (stage, stroke count, position, bearing).
use inf_game::righting::{Dock, Flight, LEVELS};
use inf_physics::righting::{Hull, POINTS, Shape};
use std::{
    collections::BTreeSet,
    io::{self, Write},
};

fn walk(
    w: &mut impl Write,
    f: &mut Flight,
    seen: &mut BTreeSet<(usize, u8, i32)>,
) -> io::Result<()> {
    let t = f.track();
    let h = t.hull();
    let q = h.shape();
    if !seen.insert((t.count(), q.id(), h.ticks())) {
        return Ok(());
    }
    let next: Vec<_> = q.neighbours().filter(|p| f.next(*p).is_some()).collect();
    let mask = next.iter().fold(0u32, |m, p| m | (1 << p.id()));
    writeln!(
        w,
        "V {} {} {} {} {} {} {} {} {}",
        f.dock().stage().unwrap(),
        t.count(),
        q.id(),
        h.ticks(),
        t.area(),
        u8::from(f.solved()),
        f.remaining().map_or(-1, |k| k as i32),
        f.suggestion().map_or(-1, |p| i32::from(p.id())),
        mask
    )?;
    for p in next {
        assert!(f.step(p));
        walk(w, f, seen)?;
        assert!(f.undo());
        assert_eq!(t, f.track());
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let mut w = io::BufWriter::new(io::stdout().lock());
    for i in 0..POINTS {
        let q = Shape::at(i).unwrap();
        let mut h = Hull::default();
        for j in 1..=q.x() {
            h = h.move_to(Shape::at(j).unwrap()).unwrap();
        }
        for k in 1..=q.y() {
            h = h.move_to(Shape::at(q.x() + 5 * k).unwrap()).unwrap();
        }
        for p in q.neighbours() {
            for sample in 0..=32 {
                let t = f64::from(sample) / 32.;
                let pose = h.sample(p, t).unwrap();
                let [x, y] = pose.weight();
                let [a, b] = pose.angular_momentum();
                writeln!(
                    w,
                    "P {i} {} {sample} {} {x} {y} {a} {b} {}",
                    p.id(),
                    pose.hull,
                    pose.kinetic()
                )?;
            }
        }
    }
    for i in 0..LEVELS {
        let dock = Dock::level(i).unwrap();
        writeln!(
            w,
            "Q {i} {} {} {}",
            dock.target().unwrap(),
            dock.limit(),
            dock.broken()
        )?;
        walk(&mut w, &mut Flight::new(dock), &mut BTreeSet::new())?;
    }
    w.flush()
}
