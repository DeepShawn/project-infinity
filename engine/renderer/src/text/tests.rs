use super::supplemental;
use fontdue::{Font, FontSettings};

const SOURCE: &[u8] = include_bytes!("../../../../assets/fonts/infinity.otf");
const FIRST: &[u8] = include_bytes!("../../../../assets/fonts/opening.otf");
const MORE: &[u8] = include_bytes!("../../../../assets/fonts/letters.otf");
const DOTS: &[u8] = include_bytes!("../../../../assets/fonts/pixel.bin");

fn face(bytes: &[u8]) -> Font {
    Font::from_bytes(bytes, FontSettings { scale: 40., ..Default::default() }).unwrap()
}

#[test]
fn all_outlines_advances_and_fallbacks_survive_splitting() {
    let full = face(SOURCE);
    let start = face(FIRST);
    let rest = supplemental(&start, MORE).unwrap();
    assert!(start.chars().len() < full.chars().len() / 2);
    assert_eq!(full.chars().len(), start.chars().len() + rest.chars().len());
    let base = 95 * 16;
    let count = u16::from_le_bytes([DOTS[base], DOTS[base + 1]]) as usize;
    let dir = base + 2;
    let code = |p| u16::from_le_bytes([DOTS[dir + 2 * p], DOTS[dir + 2 * p + 1]]);
    let fallback: Vec<_> = (0..count).map(code).collect();
    for &c in full.chars().keys() {
        assert_ne!(start.has_glyph(c), rest.has_glyph(c), "{c}");
        let piece = if start.has_glyph(c) {
            &start
        } else {
            let k = fallback.binary_search(&(c as u16)).expect("missing dot glyph");
            let at = dir + 2 * count + 32 * k;
            assert!(DOTS[at..at + 32].iter().any(|&b| b != 0), "empty fallback for {c}");
            &rest
        };
        for px in [13., 24.] {
            assert_eq!(piece.rasterize(c, px), full.rasterize(c, px), "{c} at {px}");
        }
    }
}

#[test]
fn wrong_truncated_and_oversized_faces_are_not_accepted() {
    let opening = face(FIRST);
    for invalid in [FIRST, &MORE[..10], b"<!doctype html>", &vec![0; 1024 * 1024 + 1]] {
        assert!(supplemental(&opening, invalid).is_err());
    }
}
