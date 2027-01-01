//! A single reader for links, documents from the OS and codes pasted on
//! the home screen. A full sandbox is accepted only from a selected file.
use super::{
    Cx, Event, Go, Kind2, Save, Screen,
    explore::Explore,
    pen::*,
    play,
    sandbox::Sandbox,
    studio::Studio,
    touch::{Key, id},
};
use crate::{draft::Plan, explore::path::Address, level::Level};
use inf_renderer::Align;

fn open(save: &Save, tier: usize, file: bool) -> Option<Box<dyn Screen>> {
    match save.kind {
        Kind2::World if save.raw(crate::windpost::walk::shadow::duet::KEY).is_some() => {
            let message = crate::windpost::walk::shadow::duet::Duet::read(save)?;
            Some(super::windpost::receive(message))
        }
        Kind2::World if save.raw(crate::windpost::airmail::KEY).is_some() => {
            let card = crate::windpost::airmail::Postcard::read(save)?;
            Some(Box::new(super::fix::Receiver::picture(card)))
        }
        Kind2::World if save.raw(crate::seal::KEY).is_some() => Some(Box::new(
            super::seal::Workshop::open(crate::seal::Seal::read(save)?, true),
        )),
        Kind2::World if save.raw(crate::fix::KEY).is_some() => Some(Box::new(
            super::fix::Receiver::letter(crate::fix::Call::read(save)?),
        )),
        Kind2::World if save.raw(crate::parallax::dispatch::KEY).is_some() => {
            let letter = crate::parallax::dispatch::Dispatch::read(save)?;
            Some(Box::new(Explore::library(letter)?))
        }
        Kind2::World if save.raw(crate::parallax::roll::KEY).is_some() => {
            let card = crate::parallax::roll::Card::read(save)?;
            Some(Box::new(Explore::glass(card)?))
        }
        Kind2::World if save.raw(crate::righting::KEY).is_some() => Some(Box::new(
            super::righting::Bridge::new(crate::righting::Flight::read(save)?),
        )),
        Kind2::World if save.raw(crate::armillary::twins::KEY).is_some() => Some(Box::new(
            super::twins::Ports::new(crate::armillary::twins::Course::read(save)?),
        )),
        Kind2::World if save.raw(crate::armillary::detour::KEY).is_some() => Some(Box::new(
            super::armillary::Chart::letter(crate::armillary::detour::Card::read(save)?),
        )),
        Kind2::World if save.raw(crate::reef::mail::KEY).is_some() => Some(Box::new(
            super::reef::Artist::guest(crate::reef::mail::Letter::read(save)?)?,
        )),
        Kind2::World if save.raw(crate::axiom::rule::KEY).is_some() => Some(Box::new(
            super::axiom::Desk::guest(crate::axiom::rule::Note::read(save)?)?,
        )),
        Kind2::World if save.raw(crate::harbor::KEY).is_some() => Some(Box::new(
            super::harbor::Harbor::letter(crate::harbor::Card::read(save)?)?,
        )),
        Kind2::World if file && save.raw(b"MANY").is_some() => {
            Sandbox::received(save, tier).map(|s| Box::new(s) as Box<dyn Screen>)
        }
        Kind2::World if save.raw(b"TALE").is_some() || save.raw(b"STIL").is_some() => {
            Some(Box::new(Sandbox::visit(save, tier)?))
        }
        Kind2::World => {
            let a = save.get::<Address>(b"ADDR").ok()??;
            if !a.sane() {
                return None;
            }
            Some(Box::new(Explore::visit(
                &a,
                save.get(b"FOLK").ok()?,
                save.get(b"FORK").ok()?,
            )))
        }
        Kind2::Chamber if save.raw(crate::facets::card::KEY).is_some() => {
            Some(Box::new(super::imprint::Desk::guest(save)?))
        }
        Kind2::Chamber if save.raw(crate::levels::loom::KEY).is_some() => Some(Box::new(
            super::loom::Desk::guest(crate::levels::loom::Card::read(save)?),
        )),
        Kind2::Chamber if save.raw(b"PLAN").is_some() => {
            Some(Box::new(Studio::guest(Plan::read(save)?)))
        }
        Kind2::Chamber => {
            if save.raw(b"LEVL")?.len() > 1024 * 1024 {
                return None;
            }
            let level = save.get::<Level>(b"LEVL").ok()??;
            if level.fault().is_some() {
                return None;
            }
            Some(Box::new(play::Play::new(
                level,
                play::Origin::Other("有人把这个房间送给了你".into()),
            )))
        }
        _ => None,
    }
}
pub(super) fn letter(code: &str, tier: usize) -> Option<Box<dyn Screen>> {
    let text = code.trim();
    let body = text
        .split_once("#w=")
        .map_or(text, |x| x.1)
        .split('&')
        .next()?;
    open(&Save::from_code(body, &[]).ok()?, tier, false)
}
fn twins(bytes: &[u8]) -> Option<crate::armillary::twins::Course> {
    if bytes.len() > 64 || !bytes.starts_with("∞W".as_bytes()) {
        return None;
    }
    crate::armillary::twins::Course::read(&Save::bounded(bytes, &[], 64).ok()?)
}
fn crossing(bytes: &[u8]) -> Option<crate::armillary::detour::Card> {
    if bytes.len() > 64 || !bytes.starts_with("∞W".as_bytes()) {
        return None;
    }
    crate::armillary::detour::Card::read(&Save::bounded(bytes, &[], 64).ok()?)
}
fn reef(bytes: &[u8]) -> Option<crate::reef::mail::Letter> {
    if bytes.len() > 64 || !bytes.starts_with("∞W".as_bytes()) {
        return None;
    }
    crate::reef::mail::Letter::read(&Save::bounded(bytes, &[], 64).ok()?)
}
fn axiom(bytes: &[u8]) -> Option<crate::axiom::rule::Note> {
    if bytes.len() > 64 || !bytes.starts_with("∞W".as_bytes()) {
        return None;
    }
    crate::axiom::rule::Note::read(&Save::bounded(bytes, &[], 64).ok()?)
}
fn flight_card(bytes: &[u8]) -> Option<crate::harbor::Card> {
    if bytes.len() > 128 || !bytes.starts_with("∞W".as_bytes()) {
        return None;
    }
    crate::harbor::Card::read(&Save::bounded(bytes, &[], 128).ok()?)
}
fn puzzle(bytes: &[u8]) -> Option<crate::levels::loom::Card> {
    if bytes.len() > 64 || !bytes.starts_with("∞C".as_bytes()) {
        return None;
    }
    crate::levels::loom::Card::read(&Save::bounded(bytes, &[], 64).ok()?)
}
fn cast(bytes: &[u8]) -> Option<Save> {
    if bytes.len() > 128 || !bytes.starts_with("∞C".as_bytes()) {
        return None;
    }
    let s = Save::bounded(bytes, &[], 128).ok()?;
    s.raw(crate::facets::card::KEY)?;
    Some(s)
}
pub(super) fn is_preview(bytes: &[u8]) -> bool {
    bytes.starts_with("∞P".as_bytes())
        || bytes.starts_with("∞R".as_bytes())
        || flight_card(bytes).is_some()
        || puzzle(bytes).is_some()
        || cast(bytes).is_some()
        || axiom(bytes).is_some()
        || reef(bytes).is_some()
        || crossing(bytes).is_some()
        || twins(bytes).is_some()
}
pub(super) fn preview(bytes: &[u8]) -> Option<Box<dyn Screen>> {
    if let Some(c) = twins(bytes) {
        return Some(Box::new(super::twins::Ports::new(c)));
    }
    if let Some(c) = crossing(bytes) {
        return Some(Box::new(super::armillary::Chart::letter(c)));
    }
    if let Some(c) = reef(bytes) {
        return Some(Box::new(super::reef::Artist::guest(c)?));
    }
    if let Some(c) = axiom(bytes) {
        return Some(Box::new(super::axiom::Desk::guest(c)?));
    }
    if let Some(c) = cast(bytes) {
        return Some(Box::new(super::imprint::Desk::guest(&c)?));
    }
    if let Some(c) = puzzle(bytes) {
        return Some(Box::new(super::loom::Desk::guest(c)));
    }
    if let Some(c) = flight_card(bytes) {
        return Some(Box::new(super::harbor::Harbor::letter(c)?));
    }
    if bytes.starts_with("∞P".as_bytes()) {
        return super::journey::Passage::incoming(bytes).map(|s| Box::new(s) as Box<dyn Screen>);
    }
    super::relay::Relay::file(bytes).map(|s| Box::new(s) as Box<dyn Screen>)
}
fn file(bytes: &[u8], tier: usize) -> Option<Box<dyn Screen>> {
    if is_preview(bytes) {
        return preview(bytes);
    }
    if bytes.len() > 64 << 20 {
        return None;
    }
    open(&Save::decode(bytes, &[]).ok()?, tier, true)
}

#[derive(Default)]
pub(super) struct Inbox {
    open: bool,
    has: bool,
    waiting: bool,
    error: bool,
    next: Option<Box<dyn Screen>>,
}
fn meter(read: usize, total: Option<usize>) -> (String, Option<f32>) {
    // Avoid rounding a small first block to zero or a partial block up.
    let exact = read.is_multiple_of(1024) && total.is_none_or(|n| n.is_multiple_of(1024));
    let (scale, unit) = if exact && total.unwrap_or(read) >= 1024 {
        (1024, "KiB")
    } else {
        (1, "B")
    };
    let got = read / scale;
    if let Some(n) = total.filter(|&n| n > 0) {
        let size = n / scale;
        (
            format!("已读 {got} / {size} {unit} · 关闭取消"),
            Some((read as f32 / n as f32).min(1.0)),
        )
    } else {
        (format!("已读 {got} {unit} · 关闭取消"), None)
    }
}

impl Inbox {
    pub(super) fn visible(&self) -> bool {
        self.open || self.waiting || self.next.is_some()
    }
    pub fn event(&mut self, cx: &Cx, e: &Event) {
        self.next = match e {
            Event::File { data, .. } => file(data, cx.gov.tier),
            Event::Text(t) if self.waiting => {
                self.waiting = false;
                let Some(text) = t else { return };
                letter(text, cx.gov.tier)
            }
            _ => return,
        };
        self.open = self.next.is_none();
        self.error = self.open;
    }
    pub fn draw(&mut self, cx: &mut Cx, clicked: bool) -> Option<Go> {
        if clicked {
            self.open = true;
            self.error = false;
            self.has = cx.host.load("parcel").is_some()
        }
        if let Some(s) = self.next.take() {
            return Some(Go::Push(s));
        }
        if !self.open {
            return None;
        }
        let progress = cx.host.import_progress();
        let mut p = cx.pen();
        let [sl, st, sr, sb] = p.safe;
        let (aw, ah) = (p.w - sl - sr, p.h - st - sb);
        let u = p.u.min(aw / 322.0).min(ah / 305.0);
        let (x, y) = (sl + aw * 0.5, st + ah * 0.5);
        let w = 314.0 * u;
        let left = x - w * 0.5;
        let h = if self.has { 300.0 } else { 259.0 } * u;
        let top = y - h * 0.5;
        p.dim(id("inbox-cover"), 0.74);
        p.panel(left, top, w, h);
        p.spaced(
            x,
            top + 40.0 * u,
            18.0 * u,
            0.18,
            "打开来信",
            Align::Center,
            of(BRASS, 1.0),
        );
        if let Some((read, total)) = progress {
            let (line, fraction) = meter(read, total);
            p.text(
                x,
                top + 65.0 * u,
                12.0 * u,
                &line,
                Align::Center,
                of(IVORY, 0.94),
            );
            if let Some(f) = fraction {
                let (start, width) = (left + 28.0 * u, w - 56.0 * u);
                p.ui.rect(start, top + 78.0 * u, width, 2.0 * u, u, of(BRASS, 0.25));
                if f > 0.0 {
                    p.ui.rect(
                        start,
                        top + 78.0 * u,
                        width * f,
                        2.0 * u,
                        u,
                        of(BRASS, 0.96),
                    );
                }
            }
        } else {
            let line = if self.error {
                "未能读懂这份来信，原存档已保留"
            } else {
                "世界、沙盒、图纸与旅程行囊"
            };
            p.text(
                x,
                top + 68.0 * u,
                12.5 * u,
                line,
                Align::Center,
                of(if self.error { RED } else { IVORY }, 0.87),
            );
        }
        if p.orb(
            id("close-inbox"),
            x + w * 0.5 - 28.0 * u,
            top + 30.0 * u,
            13.0 * u,
            Icon::Close,
            0.0,
        )
        .clicked
            || p.touch.struck(Key::Escape)
            || p.touch.back
        {
            self.open = false;
            cx.host.cancel_import();
            return Some(Go::Stay);
        }
        let mut item = |key: &str, row: f32, text: &str| {
            p.pill(
                id(key),
                left + 27.0 * u,
                top + (88.0 + row * 45.0) * u,
                w - 54.0 * u,
                35.0 * u,
                text,
                false,
            )
        };
        if item("open-file", 0.0, "打开 .infinity 文件") {
            cx.host.import()
        } else if item("open-code", 1.0, "粘贴分享码或链接") {
            cx.host.cancel_import();
            self.waiting = true;
            cx.host.ask("粘贴分享码或链接", "", true)
        } else if item("journey", 2.0, "旅程行囊 · 备份与切换") {
            self.open = false;
            return Some(Go::Push(Box::new(super::journey::Passage::current(cx))));
        } else if self.has && item("open-parcel", 3.0, "继续上次收到的沙盒") {
            if let Some(s) = Sandbox::parcel(cx.host, cx.gov.tier) {
                self.open = false;
                return Some(Go::Push(Box::new(s)));
            }
            self.error = true
        }
        let mut p = cx.pen();
        p.text(
            x,
            top + h - 25.0 * u,
            11.0 * u,
            "收来的沙盒单独保存最近一份",
            Align::Center,
            of(BRASS, 0.86),
        );
        Some(Go::Stay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sandbox::{
        Eye, World,
        scenes::{Recipe, find},
    };
    #[test]
    fn progress_uses_bytes_from_the_provider_and_never_guesses_a_length() {
        assert_eq!(
            meter(0, Some(31)),
            ("已读 0 / 31 B · 关闭取消".into(), Some(0.0))
        );
        assert_eq!(meter(128, None), ("已读 128 B · 关闭取消".into(), None));
        assert_eq!(
            meter(256 << 10, Some(1 << 20)),
            ("已读 256 / 1024 KiB · 关闭取消".into(), Some(0.25))
        );
        assert_eq!(
            meter(256 << 10, Some((256 << 10) + 1)).0,
            "已读 262144 / 262145 B · 关闭取消"
        );
        assert_eq!(meter(65537, None), ("已读 65537 B · 关闭取消".into(), None));
        assert_eq!(meter(0, Some(0)).1, None);
    }
    #[test]
    fn an_os_document_and_a_web_link_reach_the_same_drawing() {
        let p = Plan::example(2);
        let disk = file(&p.save(true).encode(), 0).unwrap();
        let link = letter(
            &format!(
                "https://example.org/#w={}&from=friend",
                p.save(false).to_code()
            ),
            0,
        )
        .unwrap();
        assert_eq!(link.name(), "studio");
        assert_eq!(disk.peek(), link.peek());
        let mut bad = p.save(true);
        bad.put(b"PLAN", &[0u8; 4]);
        assert!(
            file(&bad.encode(), 0).is_none(),
            "a second LEVL section must never override an invalid plan"
        );
    }
    #[test]
    fn files_codes_and_previews_only_supply_a_cast() {
        let card = crate::facets::workshop::Album::default()
            .design()
            .card()
            .unwrap();
        let s = card.save();
        let bytes = s.encode();
        let a = file(&bytes, 0).unwrap();
        let b = letter(&s.to_code(), 0).unwrap();
        assert_eq!(a.name(), "imprint");
        assert_eq!(a.checkpoint(), Some(crate::app::imprint::INCOMING));
        assert_eq!(a.peek(), b.peek());
        assert_eq!(a.peek(), preview(&bytes).unwrap().peek());
        let mut extra = s;
        extra.put(b"TURN", &[1u8, 2, 3]);
        assert!(file(&extra.encode(), 0).is_none());
        assert!(letter(&extra.to_code(), 0).is_none());
    }
    #[test]
    fn files_and_codes_have_a_dedicated_guest_slot() {
        let r = Recipe::new(find("eight").unwrap(), 7, 0);
        let w = World::new(r, 0);
        let e = Eye::new(&r, w.now());
        let b = w.save(&e);
        let doc = file(&b, 0).unwrap();
        assert_eq!(doc.name(), "sandbox");
        assert_eq!(doc.checkpoint(), Some("parcel"));
        assert_eq!(
            letter(&w.code(&e, 7000).0, 0).unwrap().checkpoint(),
            Some("parcel")
        );
        assert!(letter(&Save::decode(&b, &[]).unwrap().to_code(), 0).is_none());
        assert!(file(&b[..b.len() / 2], 0).is_none());
    }
}
