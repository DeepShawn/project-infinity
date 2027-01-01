//! A hold on a real navigation control consults a chapter in place.
//! Decide before the screen handles clicks. Confirm the hit again afterwards
//! so a disappearing control cannot summon the reader over a different page.
use super::{
    pen::{BRASS, INK, IVORY, Pen, of},
    touch::{Key, Touch, id},
};
use inf_renderer::Align;
use std::f32::consts::{FRAC_PI_2, TAU};

const HOLD: f32 = 0.60;
const START: f32 = 0.12;

// Navigation roles only. In particular, previous page, previous tick, the
// minus dials and the reader's own back button sometimes draw the same arrow.
const BUTTONS: &[u64] = &[
    id("back"),
    id("pause"),
    id("flutter-back"),
    id("day-back"),
    id("sun-walk"),
    id("close-view"),
    id("stamp-back"),
    id("orbit-back"),
    id("star-back"),
    id("plate-back"),
    id("twin-back"),
    id("keel-back"),
    id("rift-back"),
    id("burn-back"),
    id("seam-back"),
    id("proof-back"),
    id("loom-back"),
    id("reef-back"),
    id("shot-back"),
    id("ferry-back"),
    id("post-back"),
    id("kin-back"),
    id("ruler-back"),
    id("knock-back"),
    id("beat-exit"),
    id("ear-back"),
    id("wave-back"),
    id("return-back"),
    id("lens-back"),
    id("dark-back"),
    id("echo-back"),
    id("echo-close"),
];

const PAGES: &[(&str, &str)] = &[
    ("atlas", "room-index"),
    ("fix", "fix"),
    ("infall", "infall"),
    ("seal", "seal"),
    ("windpost", "windpost"),
    ("inkwalk", "inkwalk"),
    ("inkshadow", "inkshadow"),
    ("shadowpost", "duet"),
    ("studio", "paper"),
    ("settings", "phone"),
    ("rates", "rates"),
    ("offline", "offline"),
    ("letter", "letter"),
    ("meridian", "seventh"),
    ("narrows", "burn"),
    ("dark-star", "dark"),
    ("caustic", "camera"),
    ("twins", "twins"),
    ("righting", "righting"),
    ("returning", "rift"),
    ("imprint", "cast"),
    ("kin", "kin"),
    ("umbra", "eclipse"),
    ("harbor", "harbor"),
    ("postlight", "post"),
    ("sling", "sling"),
    ("beacon", "tide"),
    ("axiom", "axiom"),
    ("loom", "loom"),
    ("sonar", "sonar"),
    ("bezel", "ring"),
    ("braid", "braid"),
    ("undertow", "undertow"),
    ("ripple", "coast"),
    ("reef", "reef"),
];

pub(super) fn article(screen: &str) -> String {
    PAGES
        .iter()
        .find(|p| p.0 == screen)
        .map_or("", |p| p.1)
        .into()
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) enum Request {
    #[default]
    None,
    Keyboard,
    Pointer {
        owner: u64,
        at: [f32; 2],
    },
}

impl Request {
    pub(super) fn listen(t: &mut Touch) -> Self {
        if t.list.is_empty() && t.struck(Key::Help) {
            return Self::Keyboard;
        }
        let mut request = Self::None;
        for p in &mut t.list {
            if p.lost || !BUTTONS.contains(&p.owner) {
                continue;
            }
            if p.joined || p.moved || p.button != 0 {
                p.lost = true;
            } else if p.up && p.age >= HOLD {
                request = Self::Pointer {
                    owner: p.owner,
                    at: p.pos,
                };
                // Suppress the ordinary navigation even if a modal opens.
                p.lost = true;
            }
        }
        request
    }

    pub(super) fn accepted(self, t: &Touch) -> bool {
        match self {
            Self::None => false,
            Self::Keyboard => true,
            Self::Pointer { owner, at } => t.current(at) == Some(owner),
        }
    }
}

/// The label sits inward from the finger and moves above low controls.
pub(super) fn draw(p: &mut Pen) {
    let [finger] = p.touch.list.as_slice() else {
        return;
    };
    if finger.up
        || finger.lost
        || finger.age < START
        || !BUTTONS.contains(&finger.owner)
        || p.touch.current(finger.pos) != Some(finger.owner)
    {
        return;
    }
    let Some([l, t, w, h]) = p.touch.find(finger.owner) else {
        return;
    };
    let (u, x, y) = (p.u, l + w * 0.5, t + h * 0.5);
    let q = (finger.age / HOLD).min(1.);
    let a = ((finger.age - START) * 9.).clamp(0., 1.);
    let col = if q >= 1. { BRASS } else { IVORY };
    let radius = w.min(h) * 0.5 + 3. * u;
    let [sl, st, sr, sb] = p.safe;
    let width = (122. * u).min(p.w - sl - sr);
    let left = (x - 0.27 * width)
        .min(p.w - sr - width - 4. * u)
        .max(sl + 4. * u);
    let y0 = (if y < p.h * 0.5 {
        y + 60. * u
    } else {
        y - 60. * u
    })
    .min(p.h - sb - 16. * u)
    .max(st + 16. * u);
    let label = if q >= 1. {
        "松开查 Wiki"
    } else {
        "长按查 Wiki"
    };
    let alpha = p.ui.alpha;
    p.ui.alpha = a;
    p.ui.arc(
        x,
        y,
        radius,
        2.6 * u,
        -FRAC_PI_2,
        TAU * q - FRAC_PI_2,
        of(col, 1.),
    );
    p.ui.rect(left, y0 - 15. * u, width, 30. * u, 15. * u, of(INK, 0.96));
    p.text(
        left + width * 0.5,
        y0 + 4.6 * u,
        13.8 * u,
        label,
        Align::Center,
        of(col, 1.),
    );
    p.ui.alpha = alpha;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::touch::Event;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn reading_preserves_the_native_clock_and_elapsed_play_time() {
        use crate::app::{App, Caps, Quiet, armillary};
        let host = Quiet {
            caps: Caps { wiki: true, ..Caps::default() },
            ..Quiet::default()
        };
        let font = include_bytes!("../../../assets/fonts/infinity.otf");
        let mut app = App::paper(390, 720, font, Box::new(host)).unwrap();
        app.stack.push(Box::<armillary::Chart>::default());
        for _ in 0..12 {
            app.live(0.05);
        }
        app.frame(0.04);
        let old = (app.time(), app.profile.played);
        assert!(old.0 > 0. && old.1 > 0.);
        app.event(Event::Key { key: Key::Help, down: true });
        app.react();
        assert_eq!(app.screen(), "guide");
        app.event(Event::Key { key: Key::Help, down: false });
        for _ in 0..40 {
            app.live(0.1);
        }
        app.frame(0.08);
        assert!(app.spot("wiki-exit").is_some());
        assert_eq!((app.time(), app.profile.played), old);
        assert!((app.interface_time() - old.0 - 4.08).abs() < 1e-6);
        app.event(Event::Back);
        app.react();
        assert_eq!(app.screen(), "armillary");
        app.frame(0.03);
        assert!((app.time() - old.0 - 0.03).abs() < 1e-6);
        assert!((app.profile.played - old.1 - 0.03).abs() < 1e-6);
    }

    fn finger(t: &mut Touch, n: i64, x: f32) {
        t.event(&Event::Down {
            id: n,
            x,
            y: 20.,
            mouse: false,
            button: 0,
        })
    }
    fn lift(t: &mut Touch, n: i64, x: f32) {
        t.event(&Event::Up { id: n, x, y: 20. })
    }

    fn held(name: &str) -> Touch {
        let mut t = Touch::default();
        t.area(id(name), 0., 0., 46., 42.);
        t.end();
        t.now = 3.;
        finger(&mut t, 1, 20.);
        t
    }

    #[test]
    fn requests_use_event_time_even_without_a_rendered_frame() {
        let anchor = id("back");
        for (age, long) in [(0.01, false), (0.599, false), (0.600, true), (1.2, true)] {
            let mut t = held("back");
            t.now += age;
            lift(&mut t, 1, 20.);
            t.begin(0.02);
            let r = Request::listen(&mut t);
            assert_eq!(t.clicked(anchor), !long);
            assert!(!r.accepted(&t), "a vanished arrow");
            t.area(anchor, 0., 0., 46., 42.);
            assert_eq!(r.accepted(&t), long);
            t.area(id("sheet"), 0., 0., 100., 100.);
            assert!(!r.accepted(&t), "a covered arrow");
        }
    }
    #[test]
    fn slides_second_fingers_and_lost_contacts_never_navigate() {
        for why in 0..6 {
            let mut t = held("back");
            match why {
                0 => t.event(&Event::Move {
                    id: 1,
                    x: 81.,
                    y: 20.,
                }),
                1 => {
                    finger(&mut t, 2, 80.);
                    lift(&mut t, 2, 80.);
                    t.end()
                }
                2 => t.event(&Event::Cancel { id: 1 }),
                3 => t.event(&Event::Hide),
                4 => t.viewport_changed(),
                _ => {
                    t.event(&Event::Move {
                        id: 1,
                        x: 35.,
                        y: 20.,
                    });
                    t.now = 3.2;
                    lift(&mut t, 1, 21.);
                }
            }
            if why != 5 {
                t.now = 5.;
                lift(&mut t, 1, 20.);
            }
            t.area(id("back"), 0., 0., 46., 42.);
            assert_eq!(Request::listen(&mut t), Request::None);
            assert!(!t.clicked(id("back")));
        }
    }
    #[test]
    fn neighboring_arrows_are_ordinary_buttons() {
        for n in ["wiki-back", "step-back", "prev", "words-back", "star-next"] {
            let mut t = held(n);
            t.now = 5.;
            lift(&mut t, 1, 20.);
            assert_eq!(Request::listen(&mut t), Request::None);
            assert!(t.clicked(id(n)));
        }
        let mut t = Touch::default();
        t.event(&Event::Key {
            key: Key::named("F1").unwrap(),
            down: true,
        });
        assert_eq!(Request::listen(&mut t), Request::Keyboard);
        t.end();
        assert_eq!(Request::listen(&mut t), Request::None);
    }
    #[test]
    fn every_destination_exists_in_the_published_manual() {
        let book = include_str!("guide/book.txt");
        for name in PAGES.iter().map(|p| p.1).chain([
            "map", "triangle", "spin", "mail", "relay", "practice", "city", "land", "parallax",
            "library", "maze", "sandbox", "ruler", "sonar", "bell", "carry", "stamp",
        ]) {
            assert!(
                book.lines().any(|s| s.starts_with(&format!("A\t{name}\t"))),
                "{name}"
            );
        }
        assert_eq!(article("guide"), "");
    }
}
