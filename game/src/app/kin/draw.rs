use super::{Act, Kin, Reading, Search, figure::Figure};
use crate::app::{
    pen::*,
    touch::{Key, id},
};
use inf_life::fauna::{AGES, family::Origin};
use inf_renderer::Align::{Center, Left, Right};

const SEA: [f32; 3] = [0.36, 0.87, 0.79];
const SUN: [f32; 3] = [1.0, 0.65, 0.39];
const COLORS: [[f32; 3]; 2] = [SEA, SUN];

#[derive(Clone, Copy)]
struct Box2 {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    u: f32,
}
impl Box2 {
    fn cx(self) -> f32 {
        self.x + 0.5 * self.w
    }
}

impl Kin {
    pub(super) fn draw(&mut self, p: &mut Pen) -> Act {
        let [sl, st, sr, sb] = p.safe;
        let (w, h) = (p.w - sl - sr, p.h - st - sb);
        let (cx, cy) = (sl + w * 0.5, st + h * 0.5);
        let horiz = w >= h * 1.23;
        let u = p.u.min(w / 309.).min(h / 300.);
        let width = (w - 32. * u).min(if horiz { 902. } else { 536. } * u);
        let height = (h - 14. * u).min(if horiz { 498. } else { 810. } * u);
        let x = cx - width * 0.5;
        let top = cy - height * 0.5;
        let mut act = Act::Stay;
        p.ui.grad(
            -2.,
            -2.,
            p.w + 4.,
            p.h + 4.,
            0.,
            of([0.018, 0.044, 0.066], 1.),
            of([0.038, 0.037, 0.064], 1.),
        );
        p.ui.glow(cx - w * 0.24, cy - h * 0.25, w.min(h) * 0.98, of(SEA, 0.07));
        let head = top + 26. * u;
        if p.orb(id("kin-back"), x + 19. * u, head, 18. * u, Icon::Back, 0.)
            .clicked
        {
            act = Act::Back
        }
        if p.sign(id("kin-help"), x + width - 19. * u, head, 18. * u, "?", 0.)
            .clicked
        {
            act = Act::Help
        }
        let name = self.live.kinds[self.origin.kind()].title();
        p.spaced(
            cx,
            head - 1. * u,
            19. * u,
            0.17,
            "一身两祖",
            Center,
            of(IVORY, 0.98),
        );
        p.text(
            cx,
            head + 18. * u,
            11.5 * u,
            &format!("{name}   /   {AGES} 世"),
            Center,
            of(BRASS, 0.87),
        );
        let Some(s) = &self.search else {
            let line = if self.failed {
                "家谱复算未通过，请返回重试"
            } else {
                "正在重演五类动物的竞争…"
            };
            p.text(cx, cy, 14. * u, line, Center, of(IVORY, 0.9));
            return if self.guide { guide(p, cx, cy, u) } else { act };
        };
        let y = top + 58. * u;
        let avail = height - 62. * u;
        let narrow = horiz && width < 660. * u;
        let (art, actions) = if horiz {
            let left = width * if narrow { 0.44 } else { 0.49 };
            (
                Box2 {
                    x,
                    y,
                    w: left,
                    h: avail,
                    u,
                },
                Box2 {
                    x: x + left + 16. * u,
                    y,
                    w: width - left - 16. * u,
                    h: avail,
                    u,
                },
            )
        } else {
            let lower = (avail * 0.42).clamp(225. * u, 282. * u).min(avail * 0.64);
            (
                Box2 {
                    x,
                    y,
                    w: width,
                    h: avail - lower,
                    u,
                },
                Box2 {
                    x,
                    y: y + avail - lower,
                    w: width,
                    h: lower,
                    u,
                },
            )
        };
        let q = p.press(id("kin-turn"), art.x, art.y, art.w, art.h);
        if q.down {
            self.yaw = (self.yaw + q.by[0] / (120. * u)).rem_euclid(std::f32::consts::TAU)
        }
        let spin = self.yaw + 0.17 * (p.time as f32 * 0.45).sin();
        figures(
            p,
            art,
            &mut self.figures,
            s,
            self.origin,
            self.live.world.g,
            spin,
        );
        if let Some(a) = actions.controls(p, s, self.message) {
            act = a
        }
        if self.guide { guide(p, cx, cy, u) } else { act }
    }
}

fn figures(
    p: &mut Pen,
    b: Box2,
    figs: &mut Vec<Figure>,
    s: &Search,
    origin: Origin,
    g: f64,
    yaw: f32,
) {
    let Box2 { x, y, w, h, u } = b;
    let v = s.view();
    let same = v[0].slot == v[1].slot;
    let short = h < 194. * u;
    let title = if same {
        format!("第 {} 世  ·  同一个体", s.age() + 1)
    } else {
        format!("第 {} 世  ·  两个个体", s.age() + 1)
    };
    p.text(
        b.cx(),
        y + 18. * u,
        14. * u,
        &title,
        Center,
        of(if same { BRASS } else { IVORY }, 0.98),
    );
    let n = if same { 1 } else { 2 };
    let fw = w / n as f32;
    let fy = y + 27. * u;
    let fh = (h - (if short { 73. } else { 89. }) * u).max(10.);
    let middle = fy + 0.5 * fh;
    p.ui.line(
        x + 0.08 * w,
        middle,
        x + w * 0.92,
        middle,
        0.7 * u,
        of(SEA, 0.09),
    );
    let mut k = f32::INFINITY;
    figs.truncate(n);
    for (i, step) in v.iter().enumerate().take(n) {
        if i == figs.len() {
            figs.push(Figure::new(step.body, origin))
        }
        if figs[i].body != step.body {
            figs[i] = Figure::new(step.body, origin)
        }
        figs[i].pose(p.time * 0.66, g, yaw);
        k = k.min(figs[i].scale(fw * 0.85, fh * 0.84));
    }
    for (i, f) in figs.iter().enumerate() {
        let center = x + (i as f32 + 0.5) * fw;
        let c = if same { BRASS } else { COLORS[i] };
        let r = fw.min(fh) * 0.44;
        p.ui.ring(center, middle, r, 0.7 * u, of(c, 0.15));
        for d in [-1., 1.] {
            let low = middle + r * d;
            p.ui.line(
                center,
                low - 3. * u,
                center,
                low + 3. * u,
                1. * u,
                of(c, 0.45),
            );
        }
        f.draw(p, center, middle, k, c);
        let is_best = if v[i].winner { " · 优胜" } else { "" };
        let label = format!("{:02} 号{is_best}", v[i].slot + 1);
        p.text(
            center,
            fy + fh + 12. * u,
            11.5 * u,
            &label,
            Center,
            of(c, 0.92),
        );
    }
    if let Some(pair) = s.pair() {
        for (i, part) in v.iter().enumerate() {
            let center = x + (i as f32 + 0.5) * w * 0.5;
            let feat = pair.source(i);
            let measure = (feat.size)(&part.body.form(origin.role(), origin.legs()));
            let mark = if part.changed { " *" } else { "" };
            let info = format!("{}  {:.1} cm{mark}", feat.label, measure * 100.);
            let px = (w * 0.46 / p.width(&info, 13. * u)).min(1.) * 13. * u;
            p.text(
                center,
                fy + fh + 31. * u,
                px,
                &info,
                Center,
                of(COLORS[i], 1.),
            );
        }
    }
    if !short {
        p.text(
            b.cx(),
            y + h - 8. * u,
            10.8 * u,
            "横拖转身    * 本世发生突变",
            Center,
            of(IVORY, 0.58),
        );
    }
}

impl Box2 {
    fn controls(self, p: &mut Pen, s: &Search, feedback: Option<Reading>) -> Option<Act> {
        let Box2 { x, y, w, h, u } = self;
        let cx = self.cx();
        let compact = h < 203. * u;
        let base = y + h - 46. * u;
        let mut act = None;
        let instructions = match feedback {
            Some(Reading::Found) => "找到了。带这副身体回到今天",
            Some(Reading::Present) => "先向左找，两条线还没有分开",
            Some(Reading::Separate) => "仍在两个个体身上，继续向左",
            Some(Reading::Missed) => "走得太远了，向右找第一次重逢",
            None if s.recorded() => "已记住重逢时的身体",
            None if s.count() == 0 => "本支没有重逢，可沿腿长回看",
            None => "从今天向左，找到分开后第一次重逢",
        };
        let scale = (w * 0.98 / p.width(instructions, 14. * u)).min(1.);
        let title = y + if compact { 17. } else { 24. } * u;
        p.text(
            cx,
            title,
            14. * u * scale,
            instructions,
            Center,
            of(if s.recorded() { SEA } else { IVORY }, 0.95),
        );
        let mid = title + (base - title) * 0.38;
        let (l, r) = (x + 12. * u, x + w - 12. * u);
        let spread = ((base - title) * 0.093).min(21. * u);
        let q = p.press(
            id("kin-line"),
            l,
            mid - spread - 12. * u,
            r - l,
            2. * spread + 24. * u,
        );
        if q.down || q.clicked {
            let age =
                (((q.at[0] - l) / (r - l)).clamp(0., 1.) * (AGES - 1) as f32).round() as usize;
            act = Some(Act::Seek(age));
        }
        let axis = |i: usize| l + (r - l) * i as f32 / (AGES - 1) as f32;
        for i in 0..AGES {
            let sx = axis(i);
            let line = |t| {
                if s.pair().is_none_or(|pair| pair.together(s.family(), t)) {
                    0.
                } else {
                    spread
                }
            };
            let offset = line(i);
            if i == s.age() {
                p.ui.glow(sx, mid, spread * 2.1, of(BRASS, 0.18));
                p.ui.line(
                    sx,
                    mid - spread - 9. * u,
                    sx,
                    mid + spread + 9. * u,
                    1.0 * u,
                    of(IVORY, 0.75),
                );
            }
            let next = line((i + 1).min(AGES - 1));
            for j in 0..2 {
                if j == 1 && offset == 0. && next == 0. {
                    continue;
                }
                let dir = if j == 0 { -1. } else { 1. };
                let color = if offset == 0. && next == 0. {
                    BRASS
                } else {
                    COLORS[j]
                };
                let sy = mid + offset * dir;
                if i + 1 < AGES {
                    p.ui.line(
                        sx,
                        sy,
                        axis(i + 1),
                        mid + next * dir,
                        1.3 * u,
                        of(color, 0.72),
                    );
                }
                let selected = s.age() == i;
                p.ui.disc(
                    sx,
                    sy,
                    u * if selected { 3.7 } else { 1.45 },
                    of(
                        if selected {
                            IVORY
                        } else if offset == 0. {
                            BRASS
                        } else {
                            color
                        },
                        1.,
                    ),
                );
            }
        }
        if !compact {
            p.text(
                l,
                mid + spread + 19. * u,
                11. * u,
                "第一世",
                Left,
                of(IVORY, 0.66),
            );
            p.text(
                r,
                mid + spread + 19. * u,
                11. * u,
                "今天",
                Right,
                of(IVORY, 0.66),
            );
        }
        let row = base - 29. * u;
        if p.orb(
            id("kin-before"),
            cx - 72. * u,
            row,
            18. * u,
            Icon::Minus,
            0.,
        )
        .clicked
            || p.touch.struck(Key::Left)
        {
            act = Some(Act::Seek(s.age().saturating_sub(1)))
        }
        if p.orb(id("kin-after"), cx + 72. * u, row, 18. * u, Icon::Plus, 0.)
            .clicked
            || p.touch.struck(Key::Right)
        {
            act = Some(Act::Seek((s.age() + 1).min(AGES - 1)))
        }
        p.text(
            cx,
            row + 5. * u,
            15. * u,
            &format!("{} / {}", s.age() + 1, AGES),
            Center,
            of(IVORY, 0.95),
        );
        if s.count() == 0 {
            if p.pill(id("kin-close"), x, base, w, 42. * u, "回到草原", true) {
                act = Some(Act::Back)
            }
            return act;
        }
        let half = (w - 10. * u) * 0.48;
        if s.count() > 1
            && p.pill(
                id("kin-pair"),
                x,
                base,
                half,
                42. * u,
                &format!("换一对  {}/{}", s.number() + 1, s.count()),
                false,
            )
        {
            act = Some(Act::Switch)
        }
        let back = s.recorded();
        let text = if back { "走进祖形" } else { "标记重逢" };
        let key = if back { "kin-wear" } else { "kin-mark" };
        if p.pill(
            id(key),
            x + half + 10. * u,
            base,
            w - half - 10. * u,
            42. * u,
            text,
            true,
        ) || p.touch.struck(Key::Enter)
        {
            act = Some(if back { Act::Return } else { Act::Mark })
        }
        act
    }
}

fn guide(p: &mut Pen, cx: f32, cy: f32, u: f32) -> Act {
    p.dim(id("kin-shade"), 0.88);
    let w = 280. * u;
    let top = cy - 138. * u;
    let l = cx - w * 0.5;
    p.panel(l, top, w, 276. * u);
    p.spaced(
        cx,
        top + 33. * u,
        17. * u,
        0.13,
        "寻根",
        Center,
        of(BRASS, 1.),
    );
    let body = "每一世有 24 个候选个体。追踪两个形态参数，从今天往左拖，先看它们分开，再找第一次回到同一编号的那一世。\n\n星号标出参数突变。厘米值是全身共同决定的。重逢者可能没赢过那一世，却把一部分自己留到了今天。\n\n猜对后，可以借它的身体在今天奔跑。离开身体，整群恢复。";
    p.para(
        l + 17. * u,
        top + 57. * u,
        w - 34. * u,
        12.3 * u,
        1.38,
        body,
        Left,
        of(IVORY, 0.91),
    );
    if p.pill(
        id("kin-understood"),
        l + 20. * u,
        top + 224. * u,
        w - 40. * u,
        37. * u,
        "去找它",
        true,
    ) {
        Act::Help
    } else {
        Act::Stay
    }
}
