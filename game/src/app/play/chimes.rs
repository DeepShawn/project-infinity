//! A hand-stepped clock over the actual, paused chamber. No precomputed
//! solution is sent to the simulation. Even the long skip emits every tick.
use super::*;
use crate::{
    app::strand::{CORAL, MARKS, MINT},
    chime::{Clock, REST, Score},
};
use inf_renderer::Align::{Center, Left};

#[derive(Default)]
pub(super) struct Console {
    pending: u32,
    help: bool,
    hint: bool,
}
pub(super) enum Action {
    None,
    Close,
    Key(u8),
    Window,
    Reprise,
}

const PALETTE: [[f32; 3]; 4] = [MINT, BLUE, CORAL, BRASS];

/// The operator always reads their own sheet, including carried or split rooms.
struct Readout<'a> {
    score: &'a Score,
    c: Clock,
    signals: u64,
    open: bool,
    pads: usize,
    pressure: u64,
    echo: bool,
    can_repeat: bool,
}
impl<'a> Readout<'a> {
    fn new(s: &'a Session) -> Option<Self> {
        let w = s.now();
        let me = s.me()?;
        let score = &w.built.chime;
        let sheet = w.sheets.get(w.sheet_of(me.space))?;
        let c = score.clock(sheet)?;
        let open = sheet.doors.first().is_some_and(|p| *p > 0.);
        let echo = w.lives.len() > 1;
        let pads = w.level.plates.len();
        let can_repeat = pads == 2
            && !open
            && !echo
            && w.level.powers & power::REWIND != 0
            && c.started()
            && c.elapsed() <= w.tick
            && c.beat(score) > 0;
        Some(Self {
            score,
            c,
            signals: sheet.signals,
            open,
            pads,
            pressure: sheet.pressed,
            echo,
            can_repeat,
        })
    }
    fn beat(&self) -> u64 {
        self.c.beat(self.score)
    }
    fn status(&self) -> String {
        let (c, q) = (self.c, self.score);
        if self.open {
            return "门已解锁 · 退出时钟向前走".into();
        }
        if self.echo && self.pads == 2 && self.pressure != 3 {
            return "回声守住原地 · 走到右边踏板".into();
        }
        if let Some(m) = c.meeting(q) {
            if self.pads == 2 && self.pressure != 3 {
                if self.can_repeat && self.beat() > q.target as u64 {
                    return "已留下合奏 · 倒回首拍去右边".into();
                }
                return format!("第 {m} 拍合奏 · 还需两块踏板");
            }
            return format!("第 {m} 拍合奏 · 星门将响应");
        }
        if !c.started() {
            return "每拍敲一个键 · 等回声重合".into();
        }
        if let Some(i) = (0..q.periods.len()).find(|&i| c.strike(i).is_none()) {
            return format!("还没敲过「{}」", MARKS[i]);
        }
        let missed = (0..q.periods.len())
            .filter(|&i| !c.in_phase(q, i))
            .map(|i| MARKS[i])
            .collect::<String>();
        format!("「{missed}」错过星门 · 可重新敲")
    }
}

impl Console {
    pub fn open(&mut self) {
        *self = Self::default()
    }
    pub fn busy(&self) -> bool {
        self.pending > 0
    }
    pub fn take_ticks(&mut self) -> u32 {
        // Bounded independently of frame speed and the number of skipped beats.
        let n = self.pending.min(12);
        self.pending -= n;
        n
    }
    pub fn peek(&self, s: &Session, visible: bool) -> String {
        let Some(r) = Readout::new(s) else {
            return "null".into();
        };
        let c = r.c;
        let q = r.score;
        let marks: Vec<_> = (0..q.periods.len())
            .map(|i| c.strike(i).map_or(-1, |b| b as i64))
            .collect();
        let meeting = c.meeting(q).map_or(-1, |b| b as i64);
        format!(
            r#"{{"visible":{visible},"started":{},"pending":{},"beat":{},"elapsed":{},"periods":{:?},"target":{},"measure":{},"keys":{marks:?},"signals":{},"open":{},"pads":{},"pressed":{},"echo":{},"meeting":{meeting},"help":{},"hint":{}}}"#,
            c.started(),
            self.pending,
            r.beat(),
            c.elapsed(),
            q.periods,
            q.target,
            q.measure,
            r.signals,
            r.open,
            r.pads,
            r.pressure,
            r.echo,
            self.help,
            self.hint
        )
    }
    fn schedule(&mut self, c: Clock, q: &Score, key: Option<u8>, cmds: &mut Vec<Cmd>) {
        self.pending = u32::from(c.to_next(q));
        if let Some(i) = key {
            cmds.push(Cmd::Strike(i));
        } else {
            let b = c.beat(q);
            let mut target = c.next_window(q);
            if target == b {
                target += u64::from(q.measure);
            }
            // Let the latch move and keep the old life on the plate
            // until the window closes. No ticks are actually skipped.
            self.pending += ((target - b) as u32) * u32::from(q.ticks);
            if !c.started() {
                cmds.push(Cmd::Strike(REST))
            }
        }
    }
    fn reprise(s: &mut Session, c: Clock) -> bool {
        let Some(at) = s.now().tick.checked_sub(c.elapsed()) else {
            return false;
        };
        if at >= s.now().tick || !s.leave(false) {
            return false;
        }
        s.watch(at);
        if s.now().tick != at || !s.arrive() {
            s.give_up();
            return false;
        }
        // Arrival adds a life. Its body only appears on the next ordinary
        // step. Complete the handoff here, even when the touch-up arrived
        // during a zero-dt frame. No redraw may see a room without a player.
        s.step(Input::default());
        true
    }
    pub fn frame(&mut self, cx: &mut Cx, s: &mut Session, cmds: &mut Vec<Cmd>) -> bool {
        let Some(r) = Readout::new(s) else {
            return true;
        };
        let q = r.score;
        let c = r.c;
        let action = self.draw(&mut cx.pen(), &r);
        if self.busy() {
            return false;
        }
        match action {
            Action::Close => return true,
            Action::None => return false,
            Action::Reprise => {
                // Follow the same path as the hourglass. Rewinding to the
                // instant before the first key makes the old life play it.
                if r.can_repeat {
                    let ok = Self::reprise(s, c);
                    cx.play(if ok { Kind::Turn } else { Kind::Deny }, 0.7, 1.);
                }
                return false;
            }
            Action::Key(i) => self.schedule(c, q, Some(i), cmds),
            Action::Window => self.schedule(c, q, None, cmds),
        }
        false
    }
}

fn label(p: &mut Pen, x: f32, y: f32, w: f32, px: f32, s: &str, col: [f32; 3]) {
    let size = px * (w / p.width(s, px).max(1.)).min(1.);
    p.text(x, y + size * 0.34, size, s, Center, of(col, 1.));
}
mod controls;
mod dial;
#[cfg(test)]
mod tests;
