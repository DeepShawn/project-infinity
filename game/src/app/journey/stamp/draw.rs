//! The 8×8 star chart is a direct reading of the sixty-four bits,
// most significant first. Each consecutive pair of rows is one word.
use super::{Mark, PAGE, State};
use crate::app::{
    panel::{Area, label},
    pen::*,
    touch::{Key, id, nth},
};

const JADE: [f32; 3] = [0.44, 0.86, 0.73];

pub(super) fn title(tag: &[u8; 4]) -> &'static str {
    match tag {
        b"PROF" => "足迹与坐标",
        b"EXPL" => "探索位置",
        b"ANNA" => "编年史",
        b"LABS" => "沙盒世界",
        b"BOOK" => "律文",
        b"POST" => "信差",
        b"DRF1" => "图纸一",
        b"DRF2" => "图纸二",
        b"DRF3" => "图纸三",
        b"NOTE" => "图册页号",
        b"RLY1" => "续行",
        b"CHRT" => "航图册",
        b"WEAV" => "折光工坊",
        b"COAS" => "潮汐信标",
        b"PLAT" => "三城同刻",
        b"ROCK" => "四维拓印",
        b"TEST" => "世界校样",
        b"SEAM" => "星路",
        b"WAVE" => "相位海",
        b"ISLE" => "手绘礁石",
        b"BOWS" => "一箭双界",
        b"RAYS" => "归光钟",
        b"EARS" => "听见第四维",
        b"TAPE" => "逆潮",
        b"STAR" => "补拍",
        b"DARK" => "暗星天平",
        b"RING" => "万象星盘",
        b"SPIN" => "干涉仪",
        b"MAIL" => "断星来信",
        b"BURN" => "引力渡口",
        b"RIFT" => "先到的我",
        b"LENS" => "一星五影",
        b"HALF" => "月影入城",
        _ => "其他",
    }
}
fn chart(p: &mut Pen, area: Area, mark: Option<u64>, ink: [f32; 3], u: f32) {
    let [x, y] = area.center();
    let r = area.h * 0.5;
    p.ui.glow(x, y, r * 1.85, of(ink, 0.45));
    p.ui.rect(x - r, y - r, 2. * r, 2. * r, 9. * u, of(INK, 0.88));
    p.ui.stroke(
        x - r,
        y - r,
        2. * r,
        2. * r,
        9. * u,
        0.95 * u,
        of(ink, 0.55),
    );
    let Some(bits) = mark else {
        area.say(p, "没有这项", 15. * u, IVORY);
        return;
    };
    let step = r * 0.215;
    for i in 0..64 {
        let col = (i % 8) as f32;
        let row = (i / 8) as f32;
        let px = x + (col - 3.5) * step;
        let py = y + (row - 3.5) * step;
        let on = bits & (1u64 << (63 - i)) != 0;
        if on {
            p.ui.glow(px, py, step * 0.88, of(ink, 0.85));
            p.ui.disc(px, py, step * 0.222, of(ink, 1.));
            p.ui.disc(px, py, step * 0.095, of(IVORY, 0.96));
        } else {
            p.ui.ring(px, py, step * 0.102, u, of(ink, 0.30));
        }
    }
    for offset in [-2., 0., 2.] {
        let y = y + offset * step;
        for sign in [-1., 1.] {
            p.ui.line(
                x + sign * r,
                y,
                x + sign * (r - 6. * u),
                y,
                u,
                of(ink, 0.74),
            );
        }
    }
}
fn print_code(code: Option<u64>) -> String {
    code.map_or_else(
        || "—".into(),
        |v| {
            let q = format!("{v:016X}");
            format!("{}  {}  {}  {}", &q[..4], &q[4..8], &q[8..12], &q[12..])
        },
    )
}
impl Mark {
    pub(in crate::app::journey) fn draw(&mut self, p: &mut Pen, view: Area) -> bool {
        let ratio = view.w / view.h;
        let wide = ratio >= 1.45;
        let square = !wide && ratio >= 0.84;
        let (w, h) = if wide {
            (566., 318.)
        } else if square {
            (326., 410.)
        } else {
            (310., 550.)
        };
        let u = (view.w / (w + 10.))
            .min(view.h / (h + 6.))
            .min(p.u.max(1.) * 1.17);
        // Fit touch padding to the same scale as this sheet, including
        // short split windows where a 40-unit parent target would overlap.
        p.u = u;
        let [cx, cy] = view.center();
        let area = Area::new(cx - w * u * 0.5, cy - h * u * 0.5, w * u, h * u);
        let (left, right) = if wide {
            (
                area.row(50. * u, 260. * u).slice(0., 254. * u),
                area.row(50. * u, 260. * u).slice(264. * u, 302. * u),
            )
        } else if square {
            (area.row(49. * u, 98. * u), area.row(149. * u, 260. * u))
        } else {
            (area.row(49. * u, 229. * u), area.row(282. * u, 260. * u))
        };
        let current = if self.away {
            "旅程副本"
        } else {
            "本机旅程"
        };
        let file = if self.incoming {
            "导入文件"
        } else {
            current
        };
        let head = area.row(0., 46. * u);
        let close = head
            .slice(0., 72. * u)
            .button(p, id("stamp-back"), "返回", IVORY, false, u)
            || p.touch.back
            || p.touch.struck(Key::Escape);
        head.slice(78. * u, head.w - 156. * u)
            .say(p, "行囊星印", 19. * u, IVORY);
        if self.peer.is_some()
            && (head.slice(head.w - 78. * u, 78. * u).button(
                p,
                id("stamp-flip"),
                if self.flip { "看文件" } else { "看当前" },
                if self.flip { BLUE } else { BRASS },
                true,
                u,
            ) || p.touch.struck(Key::G))
        {
            self.flip = !self.flip;
        }
        let from = if self.flip { current } else { file };
        let ink = if self.incoming && !self.flip {
            BLUE
        } else if self.away {
            JADE
        } else {
            BRASS
        };
        let origin = if let Some(i) = self.inspect {
            format!("{}  ·  {}", from, title(self.parts[i].tag))
        } else if self.flip {
            let count = self.parts.iter().filter(|r| r.local.is_some()).count();
            format!("{}  ·  {} 项", from, count)
        } else {
            format!("{}  ·  第 {} 版  ·  {} 项", from, self.level, self.items)
        };
        let note = if self.omitted {
            "有记录未随行，星印只含随行内容"
        } else if self.incoming && self.peer.is_none() {
            "无法读取当前旅程，仅显示文件"
        } else {
            "不计游玩时长和设备设置"
        };
        let code = print_code(self.visible());
        if square {
            let display = left.slice(100. * u, left.w - 100. * u);
            chart(
                p,
                left.slice(0., 96. * u).row(2. * u, 94. * u),
                self.visible(),
                ink,
                u,
            );
            display.row(2. * u, 25. * u).say(p, &origin, 14. * u, ink);
            display.row(29. * u, 34. * u).say(p, &code, 17.5 * u, IVORY);
            display.row(66. * u, 25. * u).say(p, note, 12.2 * u, IVORY);
        } else {
            left.row(0., 25. * u).say(p, &origin, 14. * u, ink);
            let size = if wide { 164. } else { 142. };
            chart(p, left.row(32. * u, size * u), self.visible(), ink, u);
            left.row((36. + size) * u, 28. * u)
                .say(p, &code, 17.5 * u, IVORY);
            label(
                p,
                left.center()[0],
                left.y + (size + 77.) * u,
                12.2 * u,
                note,
                IVORY,
                0.68,
            );
        }
        let head = right.row(0., 30. * u);
        let compare = self.peer.is_some();
        let text = if self.inspect.is_some() {
            "再点选中项看整份".to_owned()
        } else if !compare {
            "点一项看它的星印".to_owned()
        } else if self.changes == 0 {
            "随行内容逐项相同".to_owned()
        } else {
            format!("与当前相差 {} 项", self.changes)
        };
        head.slice(0., head.w - 80. * u).say(
            p,
            &text,
            14. * u,
            if compare && self.changes > 0 {
                BRASS
            } else {
                IVORY
            },
        );
        head.slice(head.w - 80. * u, 80. * u).say(
            p,
            &format!("{} / {}", self.page + 1, self.pages()),
            14. * u,
            BLUE,
        );

        for row in 0..PAGE {
            let i = self.page * PAGE + row;
            let Some(part) = self.parts.get(i) else { break };
            let (state, col) = match part.state {
                State::New => ("仅文件", BLUE),
                State::Local => ("仅当前", RED),
                State::Changed => ("有变化", BRASS),
                State::Same => ("相同", JADE),
                State::Present => ("随行", BLUE),
            };
            let r = right.row((30. + row as f32 * 45.) * u, 45. * u);
            let click = p.press(nth(id("stamp-part"), row), r.x, r.y, r.w, r.h);
            let active = self.inspect == Some(i);
            p.ui.rect(
                r.x + 2. * u,
                r.y + 2. * u,
                r.w - 4. * u,
                r.h - 4. * u,
                8. * u,
                of(
                    col,
                    if click.down {
                        0.29
                    } else if active {
                        0.19
                    } else {
                        0.052
                    },
                ),
            );
            if active {
                p.ui.stroke(
                    r.x + 2. * u,
                    r.y + 2. * u,
                    r.w - 4. * u,
                    r.h - 4. * u,
                    8. * u,
                    1.2 * u,
                    of(col, 0.82),
                );
            }
            r.slice(6. * u, 121. * u)
                .say(p, title(part.tag), 15. * u, IVORY);
            let short = if self.flip { part.local } else { part.file };
            let word = short.map_or_else(|| "—".into(), |q| format!("{:04X}", q >> 48));
            r.slice(128. * u, 78. * u).say(p, &word, 14.5 * u, col);
            r.slice(206. * u, r.w - 212. * u)
                .say(p, state, 13.5 * u, col);
            if click.clicked || p.touch.struck(Key::Digit((row + 1) as u8)) {
                self.inspect = if active { None } else { Some(i) };
            }
        }
        let foot = right.row(213. * u, 46. * u);
        if self.pages() > 1 {
            let prev = foot
                .cell(0, 2)
                .button(p, id("stamp-prev"), "上一页", IVORY, false, u)
                || p.touch.struck(Key::Left);
            let next = foot
                .cell(1, 2)
                .button(p, id("stamp-next"), "下一页", IVORY, false, u)
                || p.touch.struck(Key::Right);
            if prev || next {
                let n = self.pages();
                self.page = (self.page + if prev { n - 1 } else { 1 }) % n;
                self.inspect = None;
            }
        } else {
            foot.say(
                p,
                if compare {
                    "换面可看另一边的星印"
                } else {
                    "把星印与收件人核对"
                },
                13. * u,
                ink,
            );
        }
        close
    }
}
