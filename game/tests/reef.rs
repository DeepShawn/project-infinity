//! Brute-force grid and pair enumeration from benchmarks/reef.py.
use inf_core::save::Save;
use inf_game::reef::{Chart, Desk, Pair, choose, mail::Letter, resolve};
use inf_physics::membrane::PERIOD;

#[test]
fn reef_selection_and_replies_match_direct_forcing() {
    let reference = include_str!("../../tests/reef.csv");
    assert_eq!(reference.lines().count(), 6);
    for row in reference.lines().skip(1) {
        let [name, tiles, dark, bright, degrees, gap, lo, hi] =
            <[_; 8]>::try_from(row.split(',').collect::<Vec<_>>()).unwrap();
        let mut chart = Chart::default();
        if tiles != "-" {
            for tile in tiles.split_whitespace() {
                assert!(chart.set(tile.parse().unwrap(), true));
            }
        }
        let mut artist = Desk::author(chart);
        for _ in 0..24 {
            artist.step()
        }
        let sea = artist.water().unwrap();
        assert!(sea.ready());
        if dark == "-" {
            assert_eq!(choose(sea), None, "{name}");
            assert!(artist.challenge().is_none());
            continue;
        }
        let sites = [dark, bright].map(|s| s.parse().unwrap());
        let phase = degrees.parse::<usize>().unwrap() * PERIOD / 360;
        let pair = Pair {
            sites,
            phase,
            gap: gap.parse().unwrap(),
        };
        assert_eq!(choose(sea), Some(pair), "{name}");
        assert_eq!(resolve(sea, sites), Some(pair), "{name}");
        let note = artist.challenge().unwrap();
        assert_eq!(
            note,
            Letter {
                chart,
                sites,
                reply: None
            }
        );
        let data = Save::bounded(&note.save().encode(), &[], 64).unwrap();
        let mut guest = Letter::read(&data).unwrap().open().unwrap();
        let readings = [lo, hi].map(|values| {
            let row = values
                .split_whitespace()
                .map(|s| s.parse::<u16>().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(row.len(), PERIOD);
            row
        });
        for t in 0..PERIOD {
            guest.set_phase(t);
            assert_eq!(
                guest.lights(),
                readings.each_ref().map(|r| Some(r[t])),
                "{name} at {t}"
            );
            let powers = guest.traces().unwrap().map(|samples| {
                assert!(samples.iter().sum::<f32>().abs() < 0.0001);
                let energy = samples.iter().map(|x| x * x).sum::<f32>();
                Some((100. * energy / samples.len() as f32).round() as u16)
            });
            assert_eq!(powers, guest.lights(), "waveform for {name} at {t}");
            assert_eq!(guest.solved(), t == phase, "{name} at {t}");
            assert_eq!(guest.answered().is_some(), t == phase);
        }
        guest.set_phase(phase);
        let reply = guest.answered().unwrap();
        assert!(reply.open().unwrap().solved());
        println!(
            "{name}: {:?} gap {} code {}",
            sites,
            pair.gap,
            note.save().to_code()
        );
    }
}
