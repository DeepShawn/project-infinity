//! Check a direct re-export of a portable journey. The live play clock
//! advances while the player uses the menu. No other byte may change.
use inf_core::save::{Kind, Save, tag};
use inf_game::app::Profile;
use std::{env, fs::File, io::Read, path::Path};

const LIMIT: usize = 24 << 20;

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take((LIMIT + 1) as u64).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err("journey exceeds the import budget".into());
    }
    Ok(bytes)
}

fn envelope(bytes: &[u8]) -> Option<(Save, Profile, u16)> {
    if bytes.len() > LIMIT {
        return None;
    }
    let doc = Save::bounded(bytes, &[], LIMIT).ok()?;
    let version = doc.get::<u16>(b"PASS").ok()??;
    let original = doc.raw(b"PROF")?;
    let profile = Profile::load(original)?;
    // Do not normalise unknown fields, lose chunks or overlook a changed CRC.
    (doc.kind == Kind::Profile
        && version != 0
        && (0.0..=3.2e10).contains(&profile.played)
        && profile.store() == original
        && doc.encode() == bytes)
        .then_some((doc, profile, version))
}

fn compare(before: &[u8], after: &[u8]) -> Option<(u16, usize, f64, f64)> {
    let (mut doc, mut profile, version) = envelope(before)?;
    let (_, next, _) = envelope(after)?;
    let start = profile.played;
    if next.played < start {
        return None;
    }
    profile.played = next.played;
    doc.chunks.iter_mut().find(|p| p.0 == tag(b"PROF"))?.1 = profile.store();
    (doc.encode() == after).then_some((version, doc.chunks.len(), start, next.played))
}

fn main() -> Result<(), String> {
    let paths: Vec<_> = env::args_os().skip(1).collect();
    if paths.len() != 2 {
        return Err("usage: journey_check original.infinity reexport.infinity".into());
    }
    let (version, count, start, end) =
        compare(&read(paths[0].as_ref())?, &read(paths[1].as_ref())?)
            .ok_or("invalid journey or change outside the play clock")?;
    println!("{{\"pass\":{version},\"chunks\":{count},\"played\":[{start:?},{end:?}]}}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn journey(seconds: f64, seed: u64, extra: u8) -> Vec<u8> {
        let profile = Profile {
            seed,
            played: seconds,
            ..Profile::default()
        };
        let mut save = Save::new(Kind::Profile);
        save.put(b"PASS", &1u16);
        save.chunks.push((tag(b"PROF"), profile.store()));
        save.put(b"TEST", &extra);
        save.encode()
    }
    #[test]
    fn only_the_advancing_clock_and_derived_checksums_can_change() {
        let base = journey(3.125, 7, 0);
        assert!(compare(&base, &base).is_some());
        assert_eq!(
            compare(&base, &journey(3.25, 7, 0)),
            Some((1, 3, 3.125, 3.25))
        );
        for not_the_same in [
            journey(3.25, 8, 0),
            journey(3.25, 7, 1),
            journey(3.0, 7, 0),
            journey(f64::NAN, 7, 0),
            journey(f64::INFINITY, 7, 0),
            base[1..].to_vec(),
        ] {
            assert!(compare(&base, &not_the_same).is_none());
        }
        for k in 0..base.len() {
            let mut changed = base.clone();
            changed[k] ^= 1;
            assert!(compare(&base, &changed).is_none());
        }
    }
}
