//! A native field guide. No network access, HTML renderer or second window.
//! Navigation and search are private to this screen. A card uses precisely
//! the same decoder and guest modes as a letter received from another player.
use super::{Cx, Event, Go, Reply, Screen, inbox, pen::Pen, touch::Key};
use book::{Book, Ink};
use inf_renderer::Look;
use layout::{Anchor, Layout};

mod book;
mod draw;
mod layout;

#[derive(Clone, Copy, Default)]
struct Position {
    number: usize,
    anchor: Anchor,
    focus: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Idle,
    Back,
    Exit,
    Top,
    First,
    Practice,
    Search,
    Bookmark,
    Turn(bool),
    Select(usize),
}

pub(super) struct Reader {
    book: Book,
    position: Position,
    trail: Vec<Position>,
    layout: Layout,
    waiting: bool,
    turning: f32,
    wheel: f32,
    sheet: usize,
    failure: bool,
    bookmark: Option<usize>,
    reference: bool,
}

impl Reader {
    pub fn new() -> Self {
        Self {
            book: Book::new(),
            position: Position::default(),
            trail: vec![],
            layout: Layout::default(),
            waiting: false,
            turning: 0.,
            wheel: 0.,
            sheet: 0,
            failure: false,
            bookmark: None,
            reference: false,
        }
    }

    pub fn open(host: &dyn super::Host, key: &str) -> Self {
        let mut r = Self::new();
        // Back from a directly requested article returns to the paused game.
        // A search or a link from here still has the normal history.
        if !key.is_empty() {
            r.position.number = r.book.find(key);
            r.reference = true;
            // Keep the owner alive without stacking another game, another
            // guide, and so on. Cards still launch from the home reader.
            for item in r.book.pages.iter_mut().flat_map(|p| &mut p.items) {
                if matches!(item.ink, Ink::Card(_)) {
                    item.ink = Ink::Text;
                    item.label = "回到首页的 Wiki 可打开这张练习卡。";
                }
            }
        }
        r.reload_pin(host);
        r
    }

    fn reload_pin(&mut self, host: &dyn super::Host) {
        self.bookmark = host.read_disk("wiki").and_then(|bytes| self.book.bookmark(&bytes));
    }

    fn visit(&mut self, number: usize) {
        if number != self.position.number {
            // A loop of cross-references cannot accumulate unbounded history.
            if self.trail.len() == 32 {
                self.trail.remove(1);
            }
            self.trail.push(self.position);
        }
        self.position = Position {
            number,
            ..Position::default()
        };
        self.failure = false;
        self.sheet = 0;
    }

    fn answer(&mut self, value: Option<&str>) {
        if !std::mem::take(&mut self.waiting) {
            return;
        }
        let Some(query) = value.map(str::trim).filter(|s| !s.is_empty()) else {
            return;
        };
        // Limit work even when a system paste supplies a very long string.
        self.book
            .search(&query.chars().take(64).collect::<String>());
        self.layout = Layout::default();
        // Never leave obsolete pointers into a previous result set.
        if let Some(i) = self
            .trail
            .iter()
            .position(|p| p.number == self.book.results)
        {
            self.trail.truncate(i);
            self.position = self.trail.pop().unwrap_or_default();
        }
        self.visit(self.book.results);
    }

    fn key(&mut self, p: &Pen) -> Action {
        let pressed = |k| p.touch.struck(k);
        if p.touch.back || pressed(Key::Escape) || pressed(Key::Backspace) {
            return Action::Back;
        }
        if pressed(Key::F) {
            return Action::Search;
        }
        if pressed(Key::G) {
            return Action::Bookmark;
        }
        if pressed(Key::H) {
            return Action::Top;
        }
        if pressed(Key::Right) || pressed(Key::Space) {
            return Action::Turn(true);
        }
        if pressed(Key::Left) {
            return Action::Turn(false);
        }
        if !self.layout.sheets.is_empty() {
            let active: Vec<_> = self.layout.sheets[self.sheet]
                .iter()
                .filter(|b| b.clickable())
                .map(|b| b.origin.0)
                .collect();
            let cursor = active.iter().position(|i| Some(*i) == self.position.focus);
            if pressed(Key::Enter) {
                return if let Some(i) = self
                    .position
                    .focus
                    .filter(|i| active.contains(i))
                    .or_else(|| active.first().copied())
                {
                    Action::Select(i)
                } else {
                    Action::Turn(true)
                };
            }
            if pressed(Key::Down) || pressed(Key::Up) || pressed(Key::Tab) {
                let next = !pressed(Key::Up) && !(pressed(Key::Tab) && p.touch.key(Key::Shift));
                let neighbor = if next {
                    cursor.map_or(Some(0), |i| i.checked_add(1))
                } else {
                    cursor.unwrap_or(active.len()).checked_sub(1)
                };
                if let Some(i) = neighbor.and_then(|i| active.get(i)) {
                    self.position.focus = Some(*i)
                } else {
                    return Action::Turn(next);
                }
            }
        }
        Action::Idle
    }

    fn apply(&mut self, cx: &mut Cx, a: Action) -> Go {
        match a {
            Action::Idle => {}
            Action::Exit => return Go::Pop(Reply::Left),
            Action::Back => {
                let Some(old) = self.trail.pop() else {
                    return Go::Pop(Reply::Left);
                };
                self.position = old;
                self.failure = false;
            }
            Action::Top => {
                self.trail.clear();
                self.position = Position::default();
                self.failure = false;
            }
            Action::Bookmark => {
                let current = self.position.number;
                let page = &self.book.pages[current];
                if page.article() {
                    self.bookmark = if self.bookmark == Some(current) {
                        None
                    } else {
                        Some(current)
                    };
                    // A local reading preference is never transferred with a journey.
                    cx.host.write_disk(
                        "wiki",
                        self.bookmark.map(|i| self.book.pages[i].key.as_bytes()),
                    );
                } else if let Some(i) = self.bookmark {
                    self.visit(i);
                }
            }
            Action::Search => {
                if !self.waiting {
                    self.waiting = true;
                    cx.host.ask("查攻略 · 关键词或站号", "", false)
                }
            }
            Action::First => self.visit(self.book.find("triangle")),
            Action::Practice => self.visit(self.book.find("twins")),
            Action::Turn(next) => {
                let i = if next {
                    self.sheet + 1
                } else {
                    self.sheet.saturating_sub(1)
                };
                if let Some(first) = self.layout.sheets.get(i).and_then(|s| s.first()) {
                    self.position.anchor = first.origin;
                    self.position.focus = None;
                    self.sheet = i;
                }
            }
            Action::Select(i) => {
                let item = self.book.pages[self.position.number].items[i];
                self.position.focus = Some(i);
                match item.ink {
                    Ink::Link(n) | Ink::Hint(n) | Ink::Answer(n) => self.visit(n),
                    Ink::Card(code) => {
                        if let Some(game) = inbox::letter(code, cx.gov.tier) {
                            self.failure = false;
                            return Go::Push(game);
                        }
                        self.failure = true;
                    }
                    Ink::Text | Ink::Path => {}
                }
            }
        }
        Go::Stay
    }
}

impl Screen for Reader {
    fn name(&self) -> &'static str {
        "guide"
    }
    fn back(&mut self, cx: &mut Cx, _reply: &Reply) {
        // A card can open an in-place reference and change the shared pin.
        self.reload_pin(cx.host);
    }
    fn reference(&self) -> bool {
        self.reference
    }
    fn checkpoint(&self) -> Option<&'static str> {
        None
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.turning = (self.turning - cx.dt).max(0.);
        let mut pen = cx.pen();
        let touch = self.draw(&mut pen);
        let action = if matches!(touch, Action::Idle) {
            self.key(&pen)
        } else {
            touch
        };
        let go = self.apply(cx, action);
        cx.show(&[], Look::default(), false);
        go
    }
    fn event(&mut self, _cx: &mut Cx, e: &Event) {
        if let Event::Text(t) = e {
            self.answer(t.as_deref())
        }
    }
    fn peek(&self) -> String {
        // No query text, card body, answer contents or user data in diagnostics.
        let page = &self.book.pages[self.position.number];
        format!(
            r#"{{"page":"{}","sheet":{},"pages":{},"items":{},"depth":{},"marked":{},"failed":{}}}"#,
            page.key,
            self.sheet + 1,
            self.layout.sheets.len(),
            page.items.len(),
            self.trail.len(),
            self.bookmark == Some(self.position.number),
            self.failure
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_cannot_fork_a_second_card_and_updates_its_parent_pin() {
        use crate::app::{Host, Quiet};
        let mut host = Quiet::default();
        let mut parent = Reader::open(&host, "");
        let note = Reader::open(&host, "twins");
        assert!(note.reference() && !parent.reference());
        assert_eq!(note.book.pages[note.position.number].key, "twins");
        assert!(!note.book.pages.iter().flat_map(|p| &p.items).any(|q| matches!(q.ink, Ink::Card(_))));
        host.write_disk("wiki", Some(b"twins"));
        parent.reload_pin(&host);
        assert_eq!(parent.bookmark, Some(note.position.number));
        host.write_disk("wiki", None);
        parent.reload_pin(&host);
        assert_eq!(parent.bookmark, None);
    }

    #[test]
    fn only_the_folded_duet_answer_contains_the_other_players_route() {
        use crate::windpost::walk::shadow::duet::Duet;
        use inf_core::save::Save;

        let book=Book::new();
        let page=&book.pages[book.find("duet")];
        let answer=page.items.iter().find_map(|item| match item.ink {
            Ink::Answer(i) => Some(&book.pages[i]), _ => None
        }).unwrap();
        assert_eq!(answer.key,"answer");
        let cards=|n:&book::Page| n.items.iter().filter_map(|entry| match entry.ink {
            Ink::Card(code)=>Some(Duet::read(&Save::from_code(code,&[]).unwrap()).unwrap()),
            _=>None
        }).collect::<Vec<_>>();
        let (intro,solution)=(cards(page),cards(answer));
        assert_eq!((intro.len(),solution.len()),(1,1));
        assert!(!intro[0].answered && solution[0].answered);
        assert_eq!(intro[0].game.echo().feet(),solution[0].game.echo().feet());
        assert_eq!(intro[0].map.picture,solution[0].map.picture);
        assert_eq!(intro[0].game.live(),[0]);
        assert_eq!(solution[0].game.live(),[0,4,8,9,9,25,26,27,31,31,31]);
    }

    #[test]
    fn every_card_decodes_to_the_screen_for_its_article() {
        let b = Book::new();
        let mut routes = vec![];
        for page in &b.pages {
            for entry in &page.items {
                if let Ink::Card(s) = entry.ink {
                    let screen = inbox::letter(s, 0).expect(page.key);
                    routes.push((page.key, screen.name()));
                }
            }
        }
        assert_eq!(
            routes,
            [
                ("twins", "twins"),
                ("righting", "righting"),
                ("mail", "armillary"),
                ("land", "explore"),
                ("parallax", "explore"),
                ("library", "explore"),
                ("fix", "fix"),
                // The receiver reconstructs the city before it can open the painted letter.
                ("inkwalk", "fix"),
                ("duet", "inkshadow"),
                ("answer", "inkshadow"),
                ("seal", "seal"),
                ("cast", "imprint"),
                ("reef", "reef"),
                ("loom", "loom"),
            ]
        );
    }

    #[test]
    fn the_guide_comet_decodes_as_a_guest_and_both_inks_reach_the_maze() {
        use crate::{
            app::Save,
            fix::Pair,
            foldway::Crossings,
            parallax::VISITS,
            windpost::{Street, TURN, airmail::Postcard, walk::Map},
        };

        let book = Book::new();
        let page = &book.pages[book.find("inkwalk")];
        let code = page
            .items
            .iter()
            .find_map(|item| match item.ink {
                Ink::Card(code) => Some(code),
                _ => None,
            })
            .unwrap();
        let screen = inbox::letter(code, 0).unwrap();
        assert!(screen.guest_attempt());
        let card = Postcard::read(&Save::from_code(code, &[]).unwrap()).unwrap();
        let site = card.call().site;
        let (visit, history, _) = VISITS[site].reconstruct().unwrap();
        let land = visit.here.land.as_ref().unwrap();
        let pair = Pair::find(site, land.seed, land.radius, &history).unwrap();
        let roads = Crossings::at(&pair, &history).unwrap();
        let mut wind = card.unfold(Street::pair(&pair, &roads)).unwrap();
        assert_eq!(wind.street().name, "希比港");
        assert_eq!((wind.mass(), wind.blue()), (1884, 858));
        for _ in 0..TURN {
            assert!(wind.tick());
        }
        assert!(wind.set(2) && wind.invert());
        for _ in 0..TURN {
            assert!(wind.tick());
        }
        assert!(wind.solved());
        assert_eq!(wind.postcard().as_ref(), Some(&card));
        let maze = Map::from_letter(&card).unwrap().weave.maze;
        assert_eq!((maze.path.len() - 1, maze.w_steps), (14, 2));
    }

    #[test]
    fn canceled_questions_and_reference_cycles_never_trap_the_reader() {
        let mut r = Reader::new();
        r.waiting = true;
        r.answer(None);
        assert_eq!(r.position.number, 0);
        for i in 0..70 {
            r.visit(r.book.find(["camera", "burn"][i % 2]));
        }
        assert_eq!(r.trail.len(), 32);
        assert_eq!(r.trail[0].number, 0);
        r.waiting = true;
        r.answer(Some("同船"));
        r.visit(r.book.find("camera"));
        r.waiting = true;
        r.answer(Some("空".repeat(6000).as_str()));
        assert_eq!(r.position.number, r.book.results);
        assert!(!r.trail.iter().any(|p| p.number == r.book.results));
        assert!(matches!(
            r.book.pages[r.book.results].items[0].ink,
            Ink::Path
        ));
    }
}
