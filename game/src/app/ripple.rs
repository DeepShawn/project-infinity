//! The map, the observation buoys and the experiment share one wave
//! solution. Moving the clock only selects a slice of the current record.
use super::{Cx, Go, Host, Reply, Screen, touch::Key};
use crate::ripple::{Bench, Plates, ROOMS, SLOT};
use inf_audio::Kind;
use inf_renderer::Look;

mod draw;
pub(super) struct Coast {
    pool: Bench,
    book: Plates,
    help: bool,
    notice: f32,
    saved: bool,
}

#[derive(Default, Clone, Copy)]
enum Act {
    #[default]
    None,
    Back,
    Help,
    Phase(usize),
    Shift(i32),
    Port(usize),
    Replay,
    Seek(usize),
    Probe(usize),
    Room(usize),
    Print,
    Draw,
    Reverse,
}
impl Coast {
    pub(super) fn open(h: &dyn Host) -> Self {
        let book = h
            .load(SLOT)
            .and_then(|b| Plates::read(&b))
            .unwrap_or_default();
        let room = book.start();
        let pool = Bench::new(room, book.setting(room).unwrap_or_default()).unwrap();
        Self {
            pool,
            book,
            notice: 0.,
            help: false,
            saved: false,
        }
    }

    fn act(&mut self, action: Act, cx: &mut Cx) -> Go {
        let b = &mut self.pool;
        let old = b.setting;
        match action {
            Act::None => {}
            Act::Back if !self.help => return Go::Pop(Reply::Left),
            Act::Help | Act::Back => self.help = !self.help,
            Act::Phase(t) => b.turn(t as i32 - old.phase as i32),
            Act::Shift(s) => b.turn(s),
            Act::Port(i) => {
                if b.connect(i) {
                    cx.play(Kind::Sew, 0.53, 0.86)
                }
            }
            Act::Replay => b.toggle(),
            Act::Seek(t) => b.seek(t),
            Act::Probe(i) => {
                b.focus(i);
            }
            Act::Room(i) if i < ROOMS => {
                *b = Bench::new(i, self.book.setting(i).unwrap_or_default()).unwrap();
                self.notice = 0.;
            }
            Act::Room(_) => {}
            Act::Reverse => return Go::Push(Box::new(super::undertow::Harbour::open(cx.host, cx.profile.seed))),
            Act::Draw => return Go::Push(Box::new(super::reef::Artist::new(cx.host))),
            Act::Print => {
                self.saved = self.book.collect(b);
                self.notice = 1.8;
                if self.saved {
                    cx.host.save(SLOT, Some(&self.book.write()));
                    cx.play(Kind::Bell, 0.68, 0.95 + b.room as f32 * 0.11);
                } else {
                    cx.play(Kind::Deny, 0.40, 0.9);
                }
            }
        }
        if old != b.setting {
            self.notice = 0.;
            if old.phase != b.setting.phase {
                cx.play(Kind::Tick, 0.34, 0.72 + 0.028 * b.setting.phase as f32);
            }
        }
        Go::Stay
    }
}
impl Screen for Coast {
    fn name(&self) -> &'static str {
        "ripple"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(SLOT)
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.notice = (self.notice - cx.dt).max(0.);
        if !self.help {
            self.pool.update(cx.dt);
        }
        let mut a = self.draw(&mut cx.pen());
        if cx.touch.back || cx.touch.struck(Key::Escape) {
            a = Act::Back
        }
        let go = self.act(a, cx);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let b = &self.pool;
        let read = |v: Option<u16>| v.map_or_else(|| "null".to_owned(), |n| n.to_string());
        let [a, c] = b.lights().map(read);
        let marked = self.book.setting(b.room) == Some(b.setting);
        format!(
            r#"{{"room":{},"port":{},"phase":{},"tick":{},"cursor":{},"playing":{},"lights":[{a},{c}],"probe":{},"power":{},"solved":{},"done":{},"marked":{marked},"guide":{}}}"#,
            b.room,
            b.setting.port,
            b.setting.phase,
            b.sea.tick(),
            b.cursor,
            b.playing,
            b.probe,
            read(b.power(b.probe)),
            b.solved(),
            self.book.count(),
            self.help
        )
    }
}

pub(super) fn surface(
    p: &mut super::pen::Pen,
    x: f32,
    y: f32,
    pitch: f32,
    v: &[f32; crate::ripple::N],
) {
    paint(p, x, y, pitch, v, inf_renderer::Ui::ripple);
}

pub(super) fn paint(
    p: &mut super::pen::Pen,
    x: f32,
    y: f32,
    pitch: f32,
    v: &[f32; crate::ripple::N],
    sample: impl Fn(&mut inf_renderer::Ui, f32, f32, f32, f32, [f32;4]),
) {
    use crate::ripple::{H, W, cell};
    for row in 0..H - 1 {
        for col in 0..W - 1 {
            let i = cell(col, row);
            let l = x + pitch * col as f32;
            let t = y + pitch * row as f32;
            sample(p.ui, l, t, pitch, pitch, [v[i], v[i + 1], v[i + W], v[i + W + 1]]);
        }
    }
}
