//! Listen to a chamber after each of the player's two actual splices.
use super::{Notes, Report};
use crate::{
    chamber::{Cmd, Input},
    levels,
    session::Session,
};
use inf_physics::rigid::acoustics::{Paths, Point, listen};

fn knock(s: &Session) -> Option<Paths> {
    let c = s.now();
    let station = c.built.stations.first()?;
    let eye = Point {
        space: station.space,
        pos: station.origin,
    };
    Some(listen(&c.ar, eye, eye))
}
/// Use the actual stereo mixer and the same solo operation as the ear
/// instrument. The hash includes integer onset samples, not sample values.
fn received(paths: &Paths, forward: inf_core::V4, n: &mut Notes) -> Option<()> {
    let index = paths
        .arrivals()
        .iter()
        .position(|a| a.hops == 1 && a.direction.dot(forward) > 0.999999)?;
    let mut pairs = [[usize::MAX; 2]; 2];
    for (pair, right) in pairs.iter_mut().zip([-forward, forward]) {
        let mut mixer = inf_audio::Synth::new(48000.);
        mixer.apply(crate::app::play::sound::knock(
            paths,
            right,
            1.,
            1.,
            Some(index),
        )?);
        for block in 0..10 {
            let mut data = [0.; 256];
            mixer.render(&mut data);
            for (i, lr) in data.chunks_exact(2).enumerate() {
                for ch in 0..2 {
                    if !lr[ch].is_finite() {
                        return None;
                    }
                    if lr[ch] != 0. {
                        pair[ch] = pair[ch].min(128 * block + i);
                    }
                }
            }
        }
        if pair.contains(&usize::MAX) {
            return None;
        }
        n.h.u64(pair[0] as u64).u64(pair[1] as u64);
    }
    n.must(pairs == [[1120, 1145], [1145, 1120]]);
    n.fact("双耳",format!("单听前方，向右和向左转头各九十度，左右声道互换。48 kHz 下首个采样点为 {}、{} 和 {}、{}。",pairs[0][0],pairs[0][1],pairs[1][0],pairs[1][1]));
    Some(())
}

fn read(n: &mut Notes) -> Option<()> {
    let mut room = Session::new(levels::build(levels::stage("spindle")?));
    let mut graph = vec![];
    for (name, cmd, expected) in [
        ("短廊", None, vec![0., 8., 8., 16., 16.]),
        ("拆开", Some(Cmd::Sew(0, 3)), vec![0.]),
        ("缝合", Some(Cmd::Sew(2, 1)), vec![0., 22., 22., 44., 44.]),
    ] {
        let first = cmd.is_none();
        if let Some(command) = cmd {
            room.step(Input {
                cmds: vec![command],
                ..Input::default()
            });
        }
        let paths = knock(&room)?;
        if first {
            received(&paths, room.now().built.stations.first()?.direction, n)?;
        }
        let actual = paths.arrivals();
        let lengths = actual.iter().map(|a| a.length).collect::<Vec<_>>();
        #[cfg(test)]
        println!("{name} {lengths:?}");
        n.must(
            expected.len() == actual.len()
                && lengths
                    .iter()
                    .zip(expected)
                    .all(|(x, y)| (x - y).abs() < 1e-6),
        );
        let mut points = Vec::new();
        for a in actual {
            n.h.u64((a.length * 1e6).round() as u64)
                .u64((a.apparent * 1e6).round() as u64)
                .u64(a.hops as u64);
            points.push([a.apparent, a.seconds() * 1000.]);
        }
        if actual.len() > 1 {
            let a = actual.get(1)?;
            let b = actual.get(2)?;
            n.must(
                (a.seconds() - b.seconds()).abs() < 1e-6 && (a.apparent - b.apparent).abs() > 1.,
            );
            n.fact(
                name,
                format!(
                    "迎面与身后的第一声同在 {:.3} 毫秒，尺长分别 {:.2}、{:.2} 米",
                    a.seconds() * 1000.,
                    a.apparent,
                    b.apparent
                ),
            );
            points.sort_by(|x, y| x[0].total_cmp(&y[0]));
            graph.push((name, points, false));
        } else {
            n.fact(name, "只有敲击声，声路没有闭合");
        }
    }
    n.plot("按发射处折算 · 米", "实际传播用时 · 毫秒", false, graph);
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    let valid = read(&mut n).is_some();
    n.must(valid);
    n.done()
}
#[test]
fn short_open_and_joined_corridors() {
    let report = trial();
    println!("aural {:016x} {:?}", report.hash, report.facts);
    assert!(report.ok);
}

#[test]
fn every_mark_keeps_the_route_measured_by_the_ruler() {
    let mut session = Session::new(levels::build(levels::stage("spindle").unwrap()));
    let mut count = 0;
    for change in [None, Some(Cmd::Sew(0, 3)), Some(Cmd::Sew(2, 1))] {
        if let Some(cmd) = change {
            session.step(Input {
                cmds: vec![cmd],
                ..Default::default()
            });
        }
        let room = session.now();
        let station = room.built.stations.first().unwrap();
        let listener = Point {
            space: station.space,
            pos: station.origin,
        };
        let line = station.read(room, 0).unwrap();
        let mut worst = 0.0f64;
        for mark in 0..=16 {
            let d = line.distance() * f64::from(mark) / 16.;
            let (space, pos) = line.point(d).unwrap();
            let paths = listen(&room.ar, listener, Point { space, pos });
            let mut gates = vec![];
            let mut length = 0.;
            for leg in &line.legs {
                if d <= leg.total {
                    length += (pos - leg.a).len();
                    break;
                }
                length += leg.length;
                gates.push(leg.exit.unwrap());
            }
            let heard = paths
                .arrivals()
                .iter()
                .find(|a| a.gates[..a.hops as usize] == gates[..]);
            let a=heard.unwrap_or_else(|| panic!("lost mark {mark} of {} m along {gates:?}, local {length} m, observed {paths:?}",line.distance()));
            let miss = (a.apparent - d).abs().max((a.length - length).abs());
            assert!(
                miss < 1e-6,
                "mark {mark}, {gates:?}, distance error {miss} m"
            );
            worst = worst.max(miss);
            count += 1;
        }
        println!(
            "{} m on the ruler, {} legs, 17 positions, worst difference {worst:e} m",
            line.distance(),
            line.legs.len()
        );
    }
    assert_eq!(count, 51);
}
