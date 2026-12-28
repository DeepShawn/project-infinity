use super::{Notes, Report};
use crate::ripple::{Bench, Plates, ROOMS, Setting};
use inf_physics::membrane::{END, PERIOD};

fn measure(n: &mut Notes) -> Option<()> {
    let mut plate = Plates::default();
    let mut wins = [0; ROOMS];
    let mut dark = vec![];
    let mut bright = vec![];
    for (room, count) in wins.iter_mut().enumerate() {
        for port in 0..4 {
            let Some(mut b) = Bench::new(room, Setting { phase: 0, port }) else {
                continue;
            };
            b.sea.advance(END);
            for phase in 0..PERIOD {
                let pulse = b.lights();
                let [a, c] = pulse.map(|q| q.unwrap_or(u16::MAX));
                n.h.u64((u64::from(a) << 16) | u64::from(c));
                if room == 2 && port == 3 {
                    let x = phase as f64 * 15.;
                    dark.push([x, f64::from(a)]);
                    bright.push([x, f64::from(c)]);
                    if phase == 20 {
                        n.must([a, c] == [7, 189]);
                    }
                }
                if room == 2 && port == 0 {
                    n.must(pulse == [None, None]);
                }
                if b.solved() {
                    *count += 1;
                    if plate.setting(room).is_none() {
                        n.must(plate.collect(&b));
                    }
                }
                b.turn(1);
            }
        }
    }
    n.must(wins == [7, 4, 3]);
    n.must(Plates::read(&plate.write())? == plate);
    n.fact("介质", "49 × 33 格 · 192 步 · 24 个相位");
    n.fact(
        "通过的组合",
        format!(
            "第一岸 {} 组 · 第二岸 {} 组 · 第三岸 {} 组",
            wins[0], wins[1], wins[2]
        ),
    );
    n.fact("墙的另一面", "关闭两道门后，两个测点均无信号");
    n.fact(
        "第三种接法",
        "相位 300° 时，两座灯塔分别测得平均强度的 7% 和 189%",
    );
    n.plot(
        "相位 °",
        "相对强度 %",
        false,
        vec![("静塔", dark, false), ("明塔", bright, false)],
    );
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let result = measure(&mut n);
    n.must(result.is_some());
    n.done()
}
#[test]
fn a_phase_can_light_one_tower_and_silence_the_other() {
    let r = trial();
    eprintln!("ripple {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    assert!(r.plot.unwrap().lines.iter().all(|line| line.1.len() == 24));
}
