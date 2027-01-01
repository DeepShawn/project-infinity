//! A public, asynchronous exchange. Make the solution opt-in every time.
//! The immutable reply is kept separately from the branch being played.
use super::*;
use crate::{
    app::windpost::{panel::Area, paper},
    windpost::walk::shadow::duet::Duet,
};
use inf_core::save::Save;

pub(in crate::app) fn receive(letter: Duet) -> Box<dyn Screen> {
    let Duet {
        map,
        game,
        answered,
    } = letter;
    let strokes = super::super::mural::Print::new(&map).rows;
    let mut mail = Mail::new(map.picture);
    mail.incoming = true;
    if answered {
        mail.answer = Some(game.live()[1..].to_vec());
        mail.reading = true;
    }
    Box::new(Pursuit {
        guest: true,
        game,
        strokes,
        mail,
        marked: false,
        deny: 0.,
        pulse: 0.,
        last: [0; 2],
    })
}

pub(super) struct Mail {
    picture: Box<[u8]>,
    pub(super) incoming: bool,
    pub(super) answer: Option<Vec<u8>>,
    pub(super) reading: bool,
    sheet: Option<Sheet>,
}
struct Sheet {
    puzzle: Save,
    reply: Option<Save>,
    include: bool,
    status: &'static str,
}
#[derive(PartialEq)]
enum Act {
    None,
    Back,
    Puzzle,
    Reply,
    Copy,
    File,
    Share,
}
impl Mail {
    pub(super) fn new(picture: Box<[u8]>) -> Self {
        Self {
            picture,
            incoming: false,
            answer: None,
            reading: false,
            sheet: None,
        }
    }
    // Never show an answer beyond the current beat when the player takes
    // over. The incoming solution remains a separate, immutable record.
    pub(super) fn friend(&self, beat: usize) -> Option<u8> {
        if self.reading {
            return None;
        }
        let path = self.answer.as_ref()?;
        if beat == 0 {
            Some(0)
        } else {
            path.get(beat - 1).copied()
        }
    }
    pub(super) fn apart(&self, g: &Chase) -> usize {
        (1..=g.beat())
            .filter(|&t| self.friend(t).is_some_and(|tile| tile != g.live()[t]))
            .count()
    }
    pub(super) fn title(&self) -> &'static str {
        if self.reading {
            "追影回信"
        } else if self.answer.is_some() {
            "追影分岔"
        } else if self.incoming {
            "追影来信"
        } else {
            "画中追影"
        }
    }
    pub(super) fn origin(&self) -> &'static str {
        if self.reading {
            r#","mail":"reply""#
        } else if self.answer.is_some() {
            r#","mail":"fork""#
        } else if self.incoming {
            r#","mail":"challenge""#
        } else {
            ""
        }
    }
    pub(super) fn opened(&self) -> bool {
        self.sheet.is_some()
    }
    pub(super) fn open(&mut self, game: &Chase) {
        if let Some(puzzle) = Duet::post(&self.picture, game, false) {
            self.sheet = Some(Sheet {
                puzzle,
                reply: Duet::post(&self.picture, game, true),
                include: false,
                status: "",
            });
        }
    }
    pub(super) fn summary(&self) -> Option<String> {
        let s = self.sheet.as_ref()?;
        Some(format!(
            r#"{{"canReply":{},"include":{},"requested":{}}}"#,
            s.reply.is_some(),
            s.include,
            !s.status.is_empty()
        ))
    }
    pub(super) fn frame(&mut self, cx: &mut Cx, game: &Chase) {
        let Some(s) = &mut self.sheet else {
            return;
        };
        let action = s.paint(&mut cx.pen(), game);
        match action {
            Act::None => return,
            Act::Back => {
                self.sheet = None;
                return;
            }
            Act::Puzzle | Act::Reply => {
                s.include = action == Act::Reply && s.reply.is_some();
                s.status = "";
                return;
            }
            _ => {}
        }
        let save = if s.include {
            s.reply.as_ref().unwrap_or(&s.puzzle)
        } else {
            &s.puzzle
        };
        let name = if s.include {
            "reply.infinity"
        } else {
            "shadow.infinity"
        };
        let text = if s.include {
            "掌中无限 · 追影回信"
        } else {
            "掌中无限 · 画中寄影"
        };
        let ok = match action {
            Act::File => cx.host.export(name, &save.encode()),
            Act::Share => cx.host.share(text, &cx.host.link(&save.to_code())),
            _ => cx.host.copy(&save.to_code()),
        };
        s.status = if !ok {
            "没能送出，请换一种方式"
        } else if action == Act::File {
            "已请求导出文件"
        } else if action == Act::Share {
            "已请求分享链接"
        } else {
            "已请求复制影码"
        };
    }
}

impl Sheet {
    // One point per landing. A higher mark is on the gold sheet.
    // Draw exactly what will be sent, including waits and reversals.
    fn thread(&self, p: &mut Pen, a: Area, g: &Chase) {
        let u = a.u;
        let n = (g.echo().feet().len() - 1) as f32;
        let dx = ((a.w - 20. * u) / n).min(19. * u);
        let x = a.x + (a.w - n * dx) * 0.5;
        let mut trace = |path: &[u8], row: f32, color| {
            let mut prev: Option<[f32; 2]> = None;
            for (t, &cell) in path.iter().enumerate() {
                let px = x + t as f32 * dx;
                let py = a.y + (row + 9. * (cell / 16) as f32) * u;
                if let Some([sx, sy]) = prev {
                    p.ui.line(sx, sy, px, py, 1.3 * u, of(color, 0.62));
                }
                p.ui.disc(px, py, 2.15 * u, of(color, 1.));
                if g.stars().iter().any(|m| m.beat == t) {
                    p.ui.ring(px, py, 4.5 * u, 1.2 * u, of(color, 1.));
                }
                prev = Some([px, py]);
            }
        };
        trace(g.echo().feet(), if self.include { 45. } else { 55. }, CORAL);
        if self.include {
            trace(g.live(), 67., IVORY);
        }
    }
    fn paint(&self, p: &mut Pen, g: &Chase) -> Act {
        paper::night(p);
        let [l, t, r, b] = p.safe;
        let (w, h) = (p.w - l - r, p.h - t - b);
        let u = p.u.min(w / 308.).min(h / 321.);
        let width = (w - 24. * u).min(410. * u);
        let a = Area {
            x: l + (w - width) * 0.5,
            y: t + (h - 305. * u) * 0.5,
            w: width,
            h: 305. * u,
            u,
        };
        a.line(p, 24., 20., "画中寄影", IVORY);
        self.thread(p, a, g);
        let columns = if self.reply.is_some() { 2. } else { 1. };
        let half = (a.w + 8. * u) / columns;
        let mut act = Act::None;
        if p.pill(
            id("duet-ask"),
            a.x,
            a.y + 90. * u,
            half - 8. * u,
            41. * u,
            "只寄题",
            !self.include,
        ) {
            act = Act::Puzzle;
        }
        if self.reply.is_some()
            && p.pill(
                id("duet-reply"),
                a.x + half,
                a.y + 90. * u,
                half - 8. * u,
                41. * u,
                "附上解法",
                self.include,
            )
        {
            act = Act::Reply;
        }
        let red = g.echo().feet().len() - 1;
        let label = if self.include {
            format!("原画、红影 {} 步和白点 {} 拍，朋友能接手", red, g.beat())
        } else {
            format!("原画和红影 {} 步，朋友自己追两束光", red)
        };
        a.line(p, 153., 14., &label, BRASS);
        a.line(
            p,
            174.,
            13.,
            "从首页「来信」读入。拿到的人都可以转发",
            IVORY,
        );
        for (i, (k, text, choice)) in [
            ("duet-copy", "复制影码", Act::Copy),
            ("duet-file", "导出文件", Act::File),
            ("duet-share", "分享链接", Act::Share),
        ]
        .into_iter()
        .enumerate()
        {
            let step = (a.w + 8. * u) / 3.;
            if p.pill(
                id(k),
                a.x + i as f32 * step,
                a.y + 187. * u,
                step - 8. * u,
                44. * u,
                text,
                i == 2,
            ) {
                act = choice;
            }
        }
        a.line(p, 251., 13., self.status, BRASS);
        if p.pill(
            id("back"),
            a.x,
            a.y + 261. * u,
            a.w,
            44. * u,
            "回到追影",
            false,
        ) || p.touch.back
            || p.touch.struck(Key::Escape)
        {
            return Act::Back;
        }
        act
    }
}
