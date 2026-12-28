use super::*;
use std::collections::VecDeque;
fn rig(port: bool) -> Shore {
    let (w, h) = (17, 13);
    let wet = (0..w * h).map(|i| i % w != 8).collect::<Vec<_>>();
    let links = if port {
        (3..=5)
            .map(|j| (j * w + 7, (12 - j) * w + 9))
            .collect::<Vec<_>>()
    } else {
        vec![]
    };
    Shore::new(w, h, &wet, &links).unwrap()
}

#[test]
fn rejects_invalid_or_overfull_edges_before_simulation() {
    let wet = [true; 16];
    for e in [
        vec![(4, 4)],
        vec![(8, 9)],
        vec![(0, 999)],
        vec![(3, 12), (12, 3)],
        vec![(5, 15)],
    ] {
        assert!(Shore::new(4, 4, &wet, &e).is_none());
    }
    assert!(Shore::new(usize::MAX, 3, &wet, &[]).is_none());
    assert!(Shore::new(2, 2, &wet, &[]).is_none());
    assert!(Sea::new(rig(false), [3, 3]).is_none());
    assert!(Sea::new(rig(false), [8, 3]).is_none());
    assert!(Sea::new(rig(false), [0, usize::MAX]).is_none());
}

#[test]
fn propagation_cannot_beat_graph_distance_and_a_closure_is_silent() {
    for port in [false, true] {
        let source = [4 * 17 + 3, 7 * 17 + 4];
        let mut sea = Sea::new(rig(port), source).unwrap();
        let mut dist = vec![usize::MAX; 17 * 13];
        let mut todo = VecDeque::from([source[0]]);
        dist[source[0]] = 0;
        while let Some(i) = todo.pop_front() {
            for &other in &sea.shore.edges[i] {
                let k = usize::from(other);
                assert!(sea.shore.edges[k].contains(&(i as u16)));
                if dist[k] == usize::MAX {
                    dist[k] = dist[i] + 1;
                    todo.push_back(k)
                }
            }
        }
        assert!(sea.reading(3).is_none());
        for _ in 0..22 {
            sea.advance(9)
        }
        assert!(sea.ready());
        assert!(sea.slice(END + 1).is_none());
        for (i, &first) in dist.iter().enumerate() {
            let arrived = (0..=END).find(|&t| sea.slice(t).unwrap()[i][0] != 0.);
            assert_eq!(arrived, first.checked_add(1));
        }
        let receiver = 8 * 17 + 11;
        assert_eq!(
            sea.reading(receiver)
                .unwrap()
                .percent(Phase::new(0))
                .is_some(),
            port
        );
        assert!(sea.reading(8).is_none());
        if port {
            assert_eq!(dist[receiver], 7);
        }
    }
}

#[test]
fn linear_response_equals_direct_integration_at_every_phase() {
    let mut worst = 0f64;
    for port in [false, true] {
        let source = [4 * 17 + 3, 8 * 17 + 14];
        let mut sea = Sea::new(rig(port), source).unwrap();
        sea.advance(usize::MAX);
        let size = 17 * 13;
        for k in 0..PERIOD {
            let phase = Phase::new(k);
            // Independent scalar loop. Use a velocity state and standard
            // trigonometry; the application has neither in its hot loop.
            let mut u = vec![0f64; size];
            let mut v = vec![0f64; size];
            let mut trace = vec![];
            let angle = std::f64::consts::TAU / PERIOD as f64;
            for step in 1..=END {
                for i in 0..size {
                    let lap = sea.shore.edges[i]
                        .iter()
                        .map(|&j| u[j as usize] - u[i])
                        .sum::<f64>();
                    v[i] = v[i] * 0.96 + lap * 0.36;
                }
                v[source[0]] += 0.2 * ((step - 1) as f64 * angle).cos();
                v[source[1]] += 0.2 * ((step - 1 + k) as f64 * angle).cos();
                for (j, n) in u.iter_mut().enumerate() {
                    *n += v[j];
                }
                if step % 16 == 0 {
                    for (&refv, &x) in sea.slice(step).unwrap().iter().zip(&u) {
                        let sample = phase.value(refv) as f64;
                        assert!(sample.is_finite() && sample.abs() < 5.);
                        worst = worst.max((sample - x).abs());
                    }
                }
                if step > END - WINDOW {
                    trace.push(u[6 * 17 + 3]);
                }
            }
            let mean = trace.iter().sum::<f64>() / WINDOW as f64;
            let power = trace.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / WINDOW as f64;
            let meter = sea.reading(6 * 17 + 3).unwrap();
            assert!((meter.strength(phase) - power).abs() < 1e-7);
        }
    }
    println!("max displacement error {worst:.3e}");
    assert!(worst < 1e-6);
}

#[test]
fn reciprocity_and_cancellation() {
    let mut sea = Sea::new(rig(true), [4 * 17 + 3, 8 * 17 + 14]).unwrap();
    sea.advance(END);
    for tick in 0..=END {
        let u = sea.slice(tick).unwrap();
        let [a, b] = sea.source();
        assert!((u[a][1] - u[b][0]).abs() < 1e-7);
    }
    let map = Shore::new(49, 33, &[true; 49 * 33], &[]).unwrap();
    let mut sea = Sea::new(map, [7 * 49 + 6, 25 * 49 + 6]).unwrap();
    sea.advance(END);
    for i in 16 * 49..17 * 49 {
        let g = sea.reading(i).unwrap();
        assert_eq!(g.percent(Phase::new(12)), Some(0));
        assert!(g.percent(Phase::new(0)).unwrap() > 180);
        let average = (0..PERIOD).map(|p| g.strength(Phase::new(p))).sum::<f64>() / PERIOD as f64;
        assert!((average - g.average()).abs() < 1e-12);
    }
    println!("tape bytes {}", sea.bytes());
}
