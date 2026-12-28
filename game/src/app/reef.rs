//! A coastline is a question. The player chooses the islands, and
//! the waves tell us where to place the two towers.
use super::{
    Cx, Event, Go, Host, Reply, Screen, Touch,
    touch::{Key, id},
};
use crate::reef::{Chart, Desk, INCOMING, SLOT, mail::Letter};
use crate::ripple::{H, W};
use inf_audio::Kind;
use inf_core::save::Save;
use inf_physics::membrane::PERIOD;
use inf_renderer::Look;
mod draw;

const MAP: u64 = id("reef-map");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Ocean,
    Guide,
    Mail(Letter),
}
#[derive(Clone, Copy, Default)]
enum Act {
    #[default]
    None,
    Back,
    Help,
    Undo,
    Erase,
    Phase(usize),
    Send,
    Copy,
    Link,
    File,
}
pub(super) struct Artist {
    desk: Desk,
    panel: Panel,
    message: (&'static str, f32),
    arriving: bool,
    finger: Option<i64>,
    changed: bool,
}
impl Artist {
    pub(super) fn new(h: &dyn Host) -> Self {
        let chart = h
            .load(SLOT)
            .and_then(|b| Chart::read(&b))
            .unwrap_or_default();
        Self {
            desk: Desk::author(chart),
            panel: Panel::Ocean,
            message: Default::default(),
            arriving: false,
            finger: None,
            changed: false,
        }
    }
    pub(super) fn guest(note: Letter) -> Option<Self> {
        Some(Self {
            desk: note.open()?,
            panel: Panel::Ocean,
            message: Default::default(),
            arriving: true,
            finger: None,
            changed: false,
        })
    }
    pub(super) fn resume(h: &dyn Host) -> Option<Self> {
        let data = h.load(INCOMING)?;
        let [1, phase, bytes @ ..] = data.as_slice() else {
            return None;
        };
        if usize::from(*phase) >= PERIOD || bytes.len() > 64 {
            return None;
        }
        // Validate the original request or answer first. A dial position
        // in a local checkpoint is never proof of solving a puzzle.
        let mut guest = Self::guest(Letter::read(&Save::bounded(bytes, &[], 64).ok()?)?)?;
        guest.desk.set_phase(usize::from(*phase));
        Some(guest)
    }
    fn save_chart(&self, h: &mut dyn Host) {
        if self.desk.incoming().is_none() {
            let chart = self.desk.chart();
            // An empty sea is the default. Do not require a newer journey
            // format once the author has removed their last island.
            h.save(SLOT, (chart != Chart::default()).then_some(&chart.write()))
        }
    }
    fn save_guest(&self, h: &mut dyn Host) {
        if let Some(incoming) = self.desk.incoming() {
            let mut data = vec![1, self.desk.phase() as u8];
            data.extend(incoming.save().encode());
            h.save(INCOMING, Some(&data))
        }
    }
    fn lift(&mut self) {
        self.finger = None;
        self.changed |= self.desk.lift();
    }
    fn flush(&mut self, h: &mut dyn Host) -> bool {
        if self.finger.is_none() && std::mem::take(&mut self.changed) {
            self.save_chart(h);
            return true;
        }
        false
    }
    fn act(&mut self, a: Act, cx: &mut Cx) -> Go {
        match a {
            Act::None => (),
            Act::Back if self.panel == Panel::Ocean => return Go::Pop(Reply::Left),
            Act::Back => {
                self.panel = Panel::Ocean;
                self.message = Default::default();
            }
            Act::Help => self.panel = Panel::Guide,
            Act::Undo | Act::Erase => {
                let changed = match a {
                    Act::Undo => self.desk.undo(),
                    _ => self.desk.clear(),
                };
                if changed {
                    self.save_chart(cx.host);
                    self.message = Default::default();
                } else {
                    self.message = (
                        if matches!(a, Act::Undo) {
                            "没有上一笔"
                        } else {
                            "海面已经清空"
                        },
                        1.2,
                    );
                }
            }
            Act::Phase(t) => {
                if t != self.desk.phase() {
                    self.desk.set_phase(t);
                    self.message = Default::default();
                    if self.desk.solved() {
                        cx.play(Kind::Bell, 0.55, 1.24)
                    } else {
                        cx.play(Kind::Tick, 0.38, 0.75 + 0.02 * t as f32)
                    }
                }
            }
            Act::Send => {
                let note = if self.desk.incoming().is_some() {
                    self.desk.answered()
                } else {
                    self.desk.challenge()
                };
                if let Some(note) = note {
                    self.message = Default::default();
                    self.panel = Panel::Mail(note)
                } else {
                    self.message = (
                        if self.desk.incoming().is_some() {
                            "两座塔都要达标，才能回信"
                        } else if self.desk.ready() {
                            "找不到唯一解 · 擦掉几块礁石"
                        } else {
                            "正在演算海面"
                        },
                        1.8,
                    );
                }
            }
            Act::Copy | Act::Link | Act::File => {
                let Panel::Mail(note) = self.panel else {
                    return Go::Stay;
                };
                let file = note.save();
                let (ok, msg) = match a {
                    Act::Link => (
                        cx.host
                            .share("掌中无限 · 绘海", &cx.host.link(&file.to_code())),
                        "已请求分享海图",
                    ),
                    Act::Copy => (cx.host.copy(&file.to_code()), "已请求复制海图"),
                    _ => (
                        cx.host.export(
                            if note.reply.is_some() {
                                "wave-answer.infinity"
                            } else {
                                "wave-map.infinity"
                            },
                            &file.encode(),
                        ),
                        "已请求导出海图",
                    ),
                };
                self.message = (
                    if ok {
                        msg
                    } else {
                        "暂时不可用，试试另一种方式"
                    },
                    1.7,
                );
            }
        }
        Go::Stay
    }
}
impl Screen for Artist {
    fn name(&self) -> &'static str {
        "reef"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(if self.desk.incoming().is_some() {
            INCOMING
        } else {
            SLOT
        })
    }
    fn pointer(&mut self, touch: &Touch, e: &Event) {
        if self.panel != Panel::Ocean || self.desk.incoming().is_some() {
            return;
        }
        let (finger, x, y) = match *e {
            Event::Down { id, x, y, .. } => {
                if self.finger == Some(id) {
                    self.lift();
                }
                if self.finger.is_some() || !touch.list.iter().any(|p| p.id == id && p.owner == MAP)
                {
                    return;
                }
                self.finger = Some(id);
                (id, x, y)
            }
            Event::Move { id, x, y } | Event::Up { id, x, y } => (id, x, y),
            Event::Cancel { id } if self.finger == Some(id) => return self.lift(),
            _ => return,
        };
        if self.finger != Some(finger) {
            return;
        }
        let Some([left, top, width, height]) = touch.find(MAP) else {
            return self.lift();
        };
        let cell = |offset: f32, span: f32, n: usize| {
            ((offset / span).clamp(0., 1.) * (n - 1) as f32).round() as usize
        };
        if x.is_finite()
            && y.is_finite()
            && let Some(i) = crate::reef::tile(cell(x - left, width, W), cell(y - top, height, H))
        {
            self.desk.paint(i);
            self.message = Default::default();
        }
        if matches!(e, Event::Up { .. }) {
            self.lift();
        }
    }
    fn hide(&mut self, cx: &mut Cx) {
        self.lift();
        self.flush(cx.host);
        self.save_guest(cx.host)
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if self.arriving {
            self.save_guest(cx.host);
            self.arriving = false;
        }
        // Resizing retires all hit areas, including the captured finger.
        if self.finger.is_some_and(|id| {
            !cx.touch
                .list
                .iter()
                .any(|p| p.id == id && !p.up && p.owner == MAP)
        }) {
            self.lift();
        }
        self.message.1 = (self.message.1 - cx.dt).max(0.);
        self.desk.step();
        let mut a = self.draw(&mut cx.pen());
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            a = Act::Back
        }
        if matches!(a, Act::Back) {
            self.lift();
        } else if self.finger.is_some() {
            a = Act::None;
        }
        if self.flush(cx.host) {
            cx.play(Kind::Stone, 0.46, 1.5);
        }
        let go = self.act(a, cx);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let d = &self.desk;
        let [lo, hi] = d
            .lights()
            .map(|x| x.map_or_else(|| "null".to_owned(), |v| v.to_string()));
        let sites = d
            .sites()
            .map_or_else(|| "null".to_owned(), |v| format!("{v:?}"));
        let panel = match self.panel {
            Panel::Ocean => "water",
            Panel::Guide => "guide",
            Panel::Mail(_) => "mail",
        };
        format!(
            r#"{{"panel":"{panel}","guest":{},"reply":{},"phase":{},"rocks":{},"undo":{},"solving":{},"painting":{},"sites":{sites},"readings":[{lo},{hi}],"correct":{}}}"#,
            d.incoming().is_some(),
            d.received(),
            d.phase(),
            d.chart().count(),
            d.can_undo(),
            !d.ready(),
            d.painting(),
            d.solved()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Quiet;

    #[test]
    fn the_local_dial_is_neither_a_sent_answer_nor_a_personal_island() {
        let mut host = Quiet::default();
        let mut owner = Artist::new(&host);
        owner.desk.paint(8);
        owner.lift();
        assert!(owner.flush(&mut host));
        let own = host.load(SLOT).unwrap();
        let mut chart = Chart::default();
        chart.line(23, 71, true);
        let note = Letter {
            chart,
            sites: [862, 926],
            reply: None,
        };
        let mut guest = Artist::guest(note).unwrap();
        guest.desk.set_phase(14);
        guest.save_guest(&mut host);
        let mut restored = Artist::resume(&host).unwrap();
        assert_eq!(restored.desk.phase(), 14);
        assert_eq!(restored.desk.challenge(), Some(note));
        assert_eq!(restored.desk.answered(), None);
        restored.desk.set_phase(15);
        restored.save_guest(&mut host);
        let solved = Artist::resume(&host).unwrap();
        assert!(solved.desk.solved() && !solved.desk.received());
        assert_eq!(solved.desk.answered().unwrap().reply, Some(15));

        let mut forged = host.load(INCOMING).unwrap();
        forged[1] = 24;
        host.save(INCOMING, Some(&forged));
        assert!(Artist::resume(&host).is_none());
        let mut bad = vec![1, 15];
        bad.extend(
            Letter {
                reply: Some(14),
                ..note
            }
            .save()
            .encode(),
        );
        host.save(INCOMING, Some(&bad));
        assert!(Artist::resume(&host).is_none());
        assert_eq!(host.load(SLOT), Some(own));
        assert!(owner.desk.undo());
        owner.save_chart(&mut host);
        assert!(host.load(SLOT).is_none());
    }
}
