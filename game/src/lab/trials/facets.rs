//! Rotate one 4-cube a whole degree at a time. Test each section
//! against the same impression, including the sign-ambiguous centre.
use super::{Notes, Report};
use crate::facets::{
    self, Cast, TOLERANCE,
    card::Card,
    workshop::{Album, Board},
};
use inf_core::{Rot4, Sim4, m, save::Save};
use inf_dimension::Section;

fn measure(n: &mut Notes) -> Option<()> {
    let mut album = Album::default();
    let first = album.resume();
    let reference = first.mould.as_ref()?;
    let plane = facets::planes(&first.body);
    let mut data = [Vec::new(), Vec::new(), Vec::new()];
    let mut central = vec![];
    let mut all = vec![];
    for deg in -45..=45 {
        let t = Sim4 {
            r: Rot4::plane(0, 3, f64::from(deg) * m::TAU / 360.).mat(),
            ..Sim4::ID
        };
        let shape = Cast(plane.map(|h| {
            let mut s = Section::default();
            first.body.section(&h, &t, &mut s);
            s
        }));
        let fit = shape.fit(reference)?;
        for (line, q) in data.iter_mut().zip(fit) {
            line.push([deg as f64, q.distance]);
            n.h.u64((q.distance * 1e6).round() as u64);
        }
        if fit[1].distance <= TOLERANCE {
            central.push(deg);
        }
        if fit.iter().all(|v| v.distance <= TOLERANCE) {
            all.push(deg);
        }
    }
    let mirrored = first.gaps?.map(|q| q.distance);
    // The hypercube side is one. Intersect both pairs of slanted boundaries
    // with each chosen outer W. Mirror symmetry changes x to -x.
    let side = |w: f64| {
        let (s, c) = (0.5, 0.5 * m::sqrt(3.));
        ((0.5 - w * s) / c + (w * c - 0.5) / s).abs()
    };
    for i in [0, 2] {
        let predicted = side(plane[i].origin.w.abs());
        n.must(predicted > TOLERANCE && (mirrored[i] - predicted).abs() < 1e-10);
    }
    n.must(central == [-30, 30] && all == [30])
        .must(mirrored[1] < 1e-10)
        .fact("中层容许", format!("{central:?} 度"))
        .fact("三层都容许", format!("{all:?} 度"))
        .fact(
            "另一个方向",
            format!("近层越界 {:.4} · 远层越界 {:.4}", mirrored[0], mirrored[2]),
        );
    let [near, centre, far] = data;
    n.plot(
        "XW 角度（度）",
        "越界量（外接球半径）",
        false,
        vec![
            ("近层", near, false),
            ("中层", centre, false),
            ("远层", far, false),
        ],
    );

    // Follow only the readings in the card, using the same control as the player.
    let mut lengths = Vec::new();
    let mut size = 0;
    for i in 0..facets::STONES.len() {
        let b = album.exercise(i)?;
        let original = b.mould.as_ref()?;
        let card = Card::capture(&b.body, original)?;
        let bytes = card.save().encode();
        size = bytes.len();
        let decoded = Save::decode(&bytes, &[]).ok()?;
        let (body, goal) = Card::read(&decoded)?;
        n.must(goal.matches(original) && body.kind == b.body.kind);
        let mut guest = Board::guest(body, goal);
        let mut steps = 0;
        while !guest.exact() && steps < 9 {
            let (axis, delta) = guest.hint()?;
            guest.change(axis, guest.pose[axis] + delta);
            steps += 1;
        }
        lengths.push(steps);
        n.h.u64(steps);
        n.must(guest.exact() && guest.piece.matches(original));
    }
    n.fact("每封来信", format!("{size} 字节 · 含 78 个轮廓采样"))
        .fact("四种晶体", format!("从零开始解出各需 {lengths:?} 步"));
    Some(())
}
pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if measure(&mut n).is_none() {
        n.must(false).fact("未完成", "有截面未能复原");
    }
    n.done()
}
#[test]
fn a_central_section_accepts_both_signs() {
    let r = trial();
    eprintln!("facets {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let lines = r.plot.unwrap().lines;
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|l| l.1.len() == 91));
}
