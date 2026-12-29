//! Page turns with an anchor into the paragraph, not a screen-space scroll
//! offset. Rotation reflows the whole article around the same sentence.
use super::Pen;
use super::book::{Ink, Page};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Anchor(pub usize, usize);

pub(super) struct Block {
    pub origin: Anchor,
    pub lines: Vec<&'static str>,
    pub ink: Ink,
    pub px: f32,
    pub lead: f32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Block {
    pub fn clickable(&self) -> bool {
        !matches!(self.ink, Ink::Text | Ink::Path)
    }
}

#[derive(Default)]
pub(super) struct Layout {
    pub sheets: Vec<Vec<Block>>,
    dimensions: [f32; 4],
    page: usize,
}

impl Layout {
    pub fn ensure(&mut self, p: &Pen, number: usize, page: &Page, width: f32, height: f32, u: f32) {
        let d = p.ui.dpr;
        let dims = [width, height, u, d];
        if self.page == number && self.dimensions == dims && !self.sheets.is_empty() {
            return;
        }
        self.dimensions = dims;
        self.page = number;
        self.sheets = impose(page, width, height, u, |s, px, w| {
            p.glyphs.wrap(s, (px * d).round(), w * d)
        });
    }

    pub fn locate(&self, anchor: Anchor) -> usize {
        self.sheets
            .partition_point(|s| s[0].origin <= anchor)
            .saturating_sub(1)
    }
}

fn impose(
    page: &Page,
    width: f32,
    height: f32,
    u: f32,
    mut wrap: impl FnMut(&'static str, f32, f32) -> Vec<&'static str>,
) -> Vec<Vec<Block>> {
    let index = page.chapter || page.key == "matches";
    let side = index && width > 430. * u;
    let gap = 7. * u;
    let cell = if side { (width - gap) * 0.5 } else { width };
    let mut sheets: Vec<Vec<Block>> = vec![vec![]];
    let mut y = 0.;
    let mut right = false;
    let mut row_h: f32 = 0.;
    for (i, it) in page.items.iter().enumerate() {
        let link = !matches!(it.ink, Ink::Text | Ink::Path);
        let px = if link {
            15.5
        } else if it.ink == Ink::Path {
            15.0
        } else {
            16.5
        } * u;
        let lead = px * if link { 1.45 } else { 1.68 };
        let pad = if link {
            52.
        } else if it.ink == Ink::Path {
            18.
        } else {
            8.
        } * u;
        let mut lines = wrap(it.label, px, (cell - pad).max(px));
        if lines.is_empty() {
            continue;
        }
        if link {
            let h = (lead * lines.len() as f32 + 13. * u).max(45. * u);
            // Keep both cells of an index row on one page when possible.
            if y + h > height && (y > 0. || right) {
                sheets.push(vec![]);
                y = 0.;
                right = false;
                row_h = 0.;
            }
            sheets.last_mut().unwrap().push(Block {
                origin: Anchor(i, 0),
                lines,
                ink: it.ink,
                px,
                lead,
                x: if right { cell + gap } else { 0. },
                y,
                width: cell,
                height: h,
            });
            row_h = row_h.max(h);
            right = side && !right;
            if !right {
                y += row_h + gap;
                row_h = 0.;
            }
        } else {
            let mut bytes = 0;
            while !lines.is_empty() {
                let fit = ((height - y) / lead).floor().max(0.) as usize;
                // Prefer a clean paragraph break over one orphaned first line.
                if y > 0. && (fit == 0 || (fit == 1 && lines.len() > 1 && height >= lead * 2.)) {
                    sheets.push(vec![]);
                    y = 0.;
                    continue;
                }
                let count = lines.len().min(fit.max(1));
                let h = lead * count as f32;
                let tail = lines.split_off(count);
                let origin = Anchor(i, bytes);
                // The renderer wraps into UTF-8 subslices of the source.
                if let Some(next) = tail.first() {
                    bytes = next.as_ptr() as usize - it.label.as_ptr() as usize;
                }
                sheets.last_mut().unwrap().push(Block {
                    origin,
                    lines,
                    ink: it.ink,
                    px,
                    lead,
                    x: 0.,
                    y,
                    width,
                    height: h,
                });
                y += h + 10. * u;
                lines = tail;
            }
        }
    }
    sheets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::guide::book::Book;

    #[test]
    fn pages_cover_every_character_without_overlaps_even_if_rotated() {
        let mut b = Book::new();
        b.search("");
        for (width, height) in [
            (246., 133.),
            (282., 275.),
            (292., 460.),
            (494., 125.),
            (540., 339.),
        ] {
            for p in &b.pages {
                let mut text = String::new();
                let sheets = impose(p, width, height, 1., |s, px, w| {
                    let count = (w / px).floor().max(1.) as usize;
                    let mut out = vec![];
                    let mut start = 0;
                    for (i, (k, _)) in s.char_indices().enumerate() {
                        if i != 0 && i % count == 0 {
                            out.push(&s[start..k]);
                            start = k
                        }
                    }
                    out.push(&s[start..]);
                    out
                });
                let layout = Layout {
                    sheets,
                    ..Layout::default()
                };
                for (n, items) in layout.sheets.iter().enumerate() {
                    assert!(!items.is_empty(), "{}", p.key);
                    for (i, it) in items.iter().enumerate() {
                        assert_eq!(layout.locate(it.origin), n);
                        assert!(
                            it.x + it.width <= width + 0.1 && it.y + it.height <= height + 0.1,
                            "{} {} {}",
                            p.key,
                            width,
                            height
                        );
                        for prev in &items[..i] {
                            assert!(prev.x + prev.width <= it.x || prev.y + prev.height <= it.y);
                        }
                        if it.clickable() {
                            assert!(it.height >= 44.);
                        }
                        text += &it.lines.concat();
                    }
                }
                assert_eq!(text, p.items.iter().map(|x| x.label).collect::<String>());
            }
        }
    }
}
