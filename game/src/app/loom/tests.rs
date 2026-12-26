use super::*;
use crate::app::{Quiet, inbox};
use crate::levels::loom::{DEFAULT, FIRST, SEPARATE};

#[test]
fn modifying_or_opening_a_different_draft_never_claims_a_win() {
    let mut h = Quiet::default();
    let mut desk = Desk::author(&h);
    let card = desk.card().unwrap();
    desk.returned(&mut h, &Reply::Weft(card));
    desk.act(&mut h, Action::Copy);
    assert!(h.copied.is_empty());
    assert!(matches!(desk.act(&mut h, Action::Play), Go::Push(_)));
    desk.returned(&mut h, &Reply::Solved);
    assert!(desk.tested().is_none());
    desk.act(&mut h, Action::Play);
    desk.returned(&mut h, &Reply::Weft(card));
    assert_eq!(desk.tested(), Some(card));
    desk.act(&mut h, Action::Copy);
    assert_eq!(h.copied, vec![card.save().to_code()]);
    desk.act(&mut h, Action::Length(0, 5));
    assert_ne!(desk.card(), Some(card));
    assert!(desk.tested().is_none());
    desk.act(&mut h, Action::Undo);
    assert_eq!(desk.tested(), Some(card));
    desk.act(&mut h, Action::Play);
    desk.act(&mut h, Action::Next);
    desk.returned(&mut h, &Reply::Weft(card));
    assert!(desk.tested().is_none());
    assert_eq!(Desk::author(&h).card(), desk.card());
    desk.act(&mut h, Action::Port(0));
    desk.act(&mut h, Action::Port(1));
    assert!(desk.card().is_none());
    assert!(matches!(desk.act(&mut h, Action::Play), Go::Stay));
    desk.act(&mut h, Action::Next);
    assert!(desk.card().is_some());
}

#[test]
fn a_code_link_or_file_is_an_unwired_guest_and_keeps_local_drafts() {
    let mut h = Quiet::default();
    let mut author = Desk::author(&h);
    author.act(&mut h, Action::Length(1, 12));
    let local = h.kept.clone();
    let card = Catalog::new(DEFAULT).unwrap().card(FIRST).unwrap();
    let s = card.save();
    let b = s.encode();
    let code = s.to_code();
    assert!(inbox::is_preview(&b));
    for view in [
        inbox::letter(&code, 0),
        inbox::letter(&format!("https://example.org/room/#w={code}&full=1"), 1),
        inbox::preview(&b),
    ] {
        let v = view.unwrap();
        assert_eq!(v.name(), "loom");
        assert_eq!(v.checkpoint(), Some(INCOMING));
        assert!(!v.peek().contains("wire"));
        assert!(!v.peek().contains("solutions"));
    }
    let mut guest = Desk::guest(card);
    guest.act(&mut h, Action::Next);
    guest.act(&mut h, Action::Length(0, 11));
    guest.act(&mut h, Action::Copy);
    assert!(h.copied.is_empty());
    assert_eq!(guest.card(), Some(card));
    let Go::Push(attempt) = guest.act(&mut h, Action::Play) else {
        panic!()
    };
    assert_eq!(attempt.name(), "chamber");
    assert_eq!(attempt.checkpoint(), None);
    assert!(
        card.room()
            .portals
            .iter()
            .zip(SEPARATE)
            .all(|(p, k)| p.gate.link == Some(k.into()))
    );
    guest.returned(&mut h, &Reply::Weft(card));
    assert_eq!(guest.tested(), Some(card));
    assert_eq!(h.kept.get(SLOT), local.get(SLOT));
    assert_eq!(h.kept.get(INCOMING), Some(&b));
    let restored = Desk::resume(&h).unwrap();
    assert!(restored.tested().is_none());
    assert_eq!(restored.card(), Some(card));
    assert_eq!(author.card(), Desk::author(&h).card());
    assert!(!h.kept.contains_key("visit"));
}

#[test]
fn undo_is_bounded_and_can_recover_the_previous_route() {
    let mut w = Work::restore(None);
    for _ in 0..80 {
        let old = w.page;
        assert!(w.change(Action::Next));
        assert!(w.change(Action::Undo));
        assert_eq!(w.page, old);
        assert!(w.change(Action::Next));
    }
    assert_eq!(w.undo.len(), UNDO);
}
