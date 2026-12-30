//! Native reading model. This is a compile-time resource, never a save file.
//! The browser has its own DOM for the same text. See tools/guide.py.
const SOURCE: &str = include_str!("book.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Text,
    Path,
    Link(usize),
    Hint(usize),
    Answer(usize),
    Card(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Entry {
    pub label: &'static str,
    pub ink: Ink,
}

#[derive(Debug)]
pub(super) struct Page {
    pub key: &'static str,
    pub title: &'static str,
    pub items: Vec<Entry>,
    pub chapter: bool,
    pub station: Option<&'static str>,
    index: String,
    addresses: Vec<String>,
}

impl Page {
    fn new(key: &'static str, title: &'static str) -> Self {
        Self {
            key,
            title,
            chapter: false,
            station: None,
            items: vec![],
            index: String::new(),
            addresses: vec![],
        }
    }

    pub fn article(&self) -> bool {
        !self.index.is_empty()
    }

    fn push(&mut self, label: &'static str, ink: Ink) {
        self.items.push(Entry { label, ink });
    }
}

pub(super) struct Book {
    pub pages: Vec<Page>,
    pub results: usize,
}

fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap(),
            c => c,
        })
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

impl Book {
    pub fn new() -> Self {
        let mut root = Page::new("contents", "玩家 Wiki");
        root.chapter = true;
        let mut pages = vec![root];
        let mut links = vec![];
        let (mut chapter, mut article, mut at) = (0, 0, 0);
        let mut visible = true;
        for row in SOURCE.lines() {
            let mut fields = row.split('\t');
            let op = fields.next().unwrap();
            let text = fields.next().unwrap_or("");
            let label = fields.next().unwrap_or("");
            match op {
                "S" | "A" => {
                    let section = op == "S";
                    let mut page = Page::new(text, label);
                    page.chapter = section;
                    at = pages.len();
                    if section {
                        pages[0].push(label, Ink::Link(at));
                        chapter = at;
                    } else {
                        pages[chapter].push(label, Ink::Link(at));
                        let aliases = fields.next().unwrap();
                        page.index = fold(label) + &fold(aliases);
                        if text.starts_with("room-") && label.starts_with('第') {
                            let (number, name) = label.split_once('　').unwrap();
                            page.addresses = vec![fold(number), fold(name), fold(label)];
                            page.addresses.extend(
                                aliases
                                    .split_whitespace()
                                    .filter(|s| s.starts_with('第') && s.ends_with(['间', '关']))
                                    .map(fold),
                            );
                        }
                        article = at;
                    }
                    pages.push(page);
                    continue;
                }
                "?" | "!" => {
                    visible = op == "?";
                    at = pages.len();
                    let ink = if visible {
                        Ink::Hint(at)
                    } else {
                        Ink::Answer(at)
                    };
                    pages[article].push(text, ink);
                    pages.push(Page::new(if visible { "hint" } else { "answer" }, text));
                }
                "E" => {
                    at = article;
                    visible = true;
                    continue;
                }
                "P" => pages[at].push(text, Ink::Text),
                "R" => pages[at].push(text, Ink::Path),
                "L" | "J" => {
                    links.push((at, pages[at].items.len(), text));
                    pages[at].push(label, Ink::Link(0));
                    // Station numbers belong to the destination. A cross-link's
                    // surrounding paragraph already contains its own anchor text.
                    if op == "L" || pages[article].key == "room-index" {
                        continue;
                    }
                }
                "W" => pages[at].push(label, Ink::Card(text)),
                _ => unreachable!("unexpected handbook entry"),
            }
            if visible {
                let phrase = if matches!(op, "J" | "W") { label } else { text };
                pages[article].index.push_str(&fold(phrase));
            }
        }
        for (from, row, key) in links {
            let to = pages.iter().position(|p| p.key == key).unwrap();
            let link = &mut pages[from].items[row];
            link.ink = Ink::Link(to);
            if let Some((n, _)) = link.label.split_once('　')
                && n.len() == 2
                && n.bytes().all(|b| b.is_ascii_digit())
            {
                pages[to].index.push_str(n);
                pages[to].station = Some(n);
            }
        }
        let results = pages.len();
        pages.push(Page::new("matches", "查找结果"));
        Self { pages, results }
    }

    pub fn bookmark(&self, bytes: &[u8]) -> Option<usize> {
        self.pages
            .iter()
            .position(|page| page.article() && page.key.as_bytes() == bytes)
    }

    pub fn find(&self, key: &str) -> usize {
        self.pages.iter().position(|p| p.key == key).unwrap_or(0)
    }

    /// No answer text or card bytes enter the keyword index. Only the
    /// bounded list of matching page references survives a query.
    pub fn search(&mut self, text: &str) -> usize {
        let words: Vec<_> = text.split_whitespace().map(fold).collect();
        let mut results = Vec::new();
        let key = words.concat();
        let mut direct = None;
        for (i, page) in self.pages.iter().enumerate() {
            if page.article() && words.iter().all(|w| page.index.contains(w)) {
                if page.station == Some(&key) || page.addresses.contains(&key) {
                    direct = Some(results.len());
                }
                results.push(Entry {
                    label: page.title,
                    ink: Ink::Link(i),
                });
            }
        }
        if let Some(j) = direct {
            results[..=j].rotate_right(1);
        }
        let count = results.len();
        if count == 0 {
            results.push(Entry {
                label: "没有找到。试试「星印」「沙盒」或两位站号。",
                ink: Ink::Path,
            });
        }
        self.pages[self.results].items = results;
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_reaches_every_article_and_station_once() {
        let b = Book::new();
        let mut articles = vec![];
        for chapter in &b.pages[0].items {
            let Ink::Link(c) = chapter.ink else { panic!() };
            assert!(b.pages[c].chapter);
            for item in &b.pages[c].items {
                let Ink::Link(i) = item.ink else { panic!() };
                assert!(!articles.contains(&i));
                assert!(!b.pages[i].items.is_empty());
                articles.push(i);
            }
        }
        // The directory and an empty search must both reach the actual
        // public entries. Hints and solutions also have physical pages.
        let source: Vec<_> = SOURCE.lines()
            .filter_map(|row| row.strip_prefix("A\t")?.split('\t').next())
            .collect();
        // Use the separately maintained player-facing table of contents.
        // A stale generated index or two swapped chapters both need to fail.
        const HTML: &str = include_str!("../../../../platforms/web/wiki.html");
        let values = |tag: &str| {
            HTML.split(tag).skip(1).map(|s| s.split_once('"').unwrap().0).collect::<Vec<_>>()
        };
        assert!(source.len() >= 70);
        assert_eq!(source, values("<article id=\""));
        assert_eq!(
            articles.iter().map(|&i| b.pages[i].key).collect::<Vec<_>>(),
            source
        );
        let mut numbers: Vec<_> = articles
            .iter()
            .filter_map(|&i| b.pages[i].station)
            .collect();
        numbers.sort();
        assert_eq!(
            numbers,
            (1..=24).map(|i| format!("{i:02}")).collect::<Vec<_>>()
        );
        let count = |matches: fn(Ink) -> bool| {
            b.pages
                .iter()
                .flat_map(|p| p.items.iter())
                .filter(|it| matches(it.ink))
                .count()
        };
        let answers = HTML.matches("<details class=\"answer\">").count();
        let hints = HTML.matches("<details>").count();
        assert!(answers >= 35 && hints >= 51);
        assert_eq!(count(|i| matches!(i, Ink::Answer(_))), answers);
        assert_eq!(count(|i| matches!(i, Ink::Hint(_))), hints);
        let mut cards = b.pages.iter().flat_map(|p| p.items.iter()).filter_map(|item| {
            if let Ink::Card(address) = item.ink { Some(address) } else { None }
        }).collect::<Vec<_>>();
        let mut links = values("href=\"./#w=");
        assert!(cards.len() >= 10);
        cards.sort_unstable();
        links.sort_unstable();
        assert_eq!(cards, links);
        assert_eq!(count(|i| matches!(i, Ink::Link(0))), 0);
    }

    #[test]
    fn each_chamber_has_a_direct_entry_by_title_and_number() {
        let mut b = Book::new();
        for (i, stage) in crate::levels::STAGES.iter().enumerate() {
            let key = crate::app::play::Play::stage(i).article();
            let j = b.bookmark(key.as_bytes()).unwrap();
            let title = format!("第 {} 间　{}", i + 1, stage.name);
            assert_eq!(b.pages[j].title, title);
            let links = &b.pages[j].items;
            assert_eq!(
                links
                    .iter()
                    .filter(|it| matches!(it.ink, Ink::Hint(_)))
                    .count(),
                1
            );
            assert_eq!(
                links
                    .iter()
                    .filter(|it| matches!(it.ink, Ink::Answer(_)))
                    .count(),
                1
            );
            for term in [&title, stage.name, &format!("第 {} 关", i + 1)] {
                assert_ne!(b.search(term), 0);
                assert_eq!(b.pages[b.results].items[0].ink, Ink::Link(j), "{term}");
            }
        }
        for term in ["第十关", "第十间", "第１０间", "平行线"] {
            assert_ne!(b.search(term), 0);
            assert_eq!(
                b.pages[b.results].items[0].ink,
                Ink::Link(b.find("room-lines"))
            );
        }
    }

    #[test]
    fn bookmarks_only_address_public_articles() {
        let book = Book::new();
        assert_eq!(book.bookmark(b"camera"), Some(book.find("camera")));
        for key in [
            "",
            "contents",
            "help",
            "answer",
            "matches",
            "atlas",
            "hint",
            "triangle#spoiler",
        ] {
            assert_eq!(book.bookmark(key.as_bytes()), None);
        }
    }

    #[test]
    fn hidden_text_cannot_be_discovered_through_search() {
        let mut b = Book::new();
        for (term, first) in [
            ("０４", "sling"),
            ("换手机", "carry"),
            ("家谱", "kin"),
            ("同船 光路", "camera"),
            ("无火 角动量", "righting"),
            ("金圈 我来试", "practice"),
            ("纸上星海", "softdraw"),
            ("双片码", "parallax"),
            ("藏书码", "library"),
            ("求救码", "fix"),
        ] {
            assert_ne!(b.search(term), 0, "{term}");
            assert_eq!(b.pages[b.results].items[0].ink, Ink::Link(b.find(first)));
        }
        assert_eq!(b.search("02 → 12 → 01"), 0);
        assert_eq!(b.search("2.1837"), 0);
        assert_eq!(b.search("15 → 22 → 01"), 0);
        assert_eq!(b.search("4oieVw"), 0);
        let visible = b.pages.iter().filter(|p| p.article()).count();
        assert_eq!(b.search("    "), visible);
        assert!(b.pages[b.results].items.iter().all(|entry| {
            matches!(entry.ink, Ink::Link(i) if b.pages[i].article())
        }));
        let t = &b.pages[b.find("triangle")];
        let Ink::Answer(id) = t.items.last().unwrap().ink else {
            panic!()
        };
        assert!(b.pages[id].items[0].label.contains("02 → 12 → 01"));
    }
}
