use super::*;
use crate::tide::{Coast, voyage::Check, watch::Watch};

/// The upper trace is the total tide at the lens. The second trace
/// isolates the independently orbiting first moon.
fn ruler(p: &mut Pen, c: &Coast, w: Watch, area: [f32; 4], u: f32, act: &mut Act) {
    let [x, y, width, h] = area;
    let (a, b) = w.range();
    let high = b + w.trip().leg.minutes();
    let px = |minute: f32| x + width * ((minute - f32::from(a)) / f32::from(high - a));
    let py = |level: f64| y + h * (0.90 - 0.83 * ((level as f32 + 15.) / 42.).clamp(0., 1.));
    p.ui.grad(x, y, width, h, 5. * u, of(PAPER, 0.94), of(PAPER, 0.42));
    let t = w.trip().depart;
    let finish = px(f32::from(w.trip().arrival()));
    let at = px(f32::from(t));
    let now = px(f32::from(w.now()) / f32::from(STEPS));
    let min = px(f32::from(b));
    p.ui.rect(min, y, width + x - min, h, 0., of(INK, 0.58));
    p.ui.rect(at, y, (finish - at).max(1.), h, 0., of(BRASS, 0.125));
    let z = py(0.);
    p.ui.line(x, z, x + width, z, 0.95, of(IVORY, 0.38));
    let mark_count = if high - a > 280 { 60 } else { 30 };
    let mut last = None;
    for i in (a / mark_count + 1) * mark_count..high {
        if i % mark_count != 0 {
            continue;
        }
        let xi = px(f32::from(i));
        p.ui.line(xi, y, xi, y + h, 0.85, of(IVORY, 0.105));
        if xi > x + 51. * u && xi < x + width - 51. * u && last.is_none_or(|l| xi - l > 52. * u) {
            p.text(
                xi,
                y + h + 15. * u,
                10.8 * u,
                &time(i),
                Align::Center,
                of(MUTED, 0.86),
            );
            last = Some(xi);
        }
    }
    for (i, align) in [(a, Align::Left), (high, Align::Right)] {
        p.text(
            px(f32::from(i)),
            y + h + 15. * u,
            11.2 * u,
            &time(i),
            align,
            of(IVORY, 0.9),
        );
    }
    let mut prev = None;
    let n = u32::from(high - a).min(144);
    let up = c.normals[LENS];
    for j in 0..=n {
        let tick = a * STEPS + ((u32::from((high - a) * STEPS) * j + n / 2) / n) as u16;
        let sky = c.at(tick);
        let q = px(f32::from(tick) / f32::from(STEPS));
        let water = py(sky.tide.height(up));
        let moon = py(sky.moon_height(up));
        if let Some((l, full, one)) = prev {
            if (j / 3) % 2 == 0 {
                p.ui.line(l, one, q, moon, 1.15 * u, of(BRASS, 0.92));
            }
            p.ui.line(l, full, q, water, 1.9 * u, of(WATER, 0.94));
        }
        prev = Some((q, water, moon))
    }
    p.ui.line(at, y, at, y + h, 1.2 * u, of(BRASS, 0.84));
    p.ui.line(finish, y, finish, y + h, 1. * u, of(BRASS, 0.54));
    p.ui.line(now, y, now, y + h, 1.8 * u, of(IVORY, 1.));
    let here = py(c.sample(w.now(), LENS).water);
    p.ui.disc(now, here, 6.2 * u, of(INK, 0.9));
    p.ui.disc(now, here, 4.2 * u, of(IVORY, 1.));
    if !w.underway() {
        p.touch
            .area(id("beacon-time"), x, y - 3. * u, width, h + 16. * u);
        if let Some(f) = p.touch.on(id("beacon-time"))
            && !f.lost
        {
            let value = ((f.pos[0] - x) / width).clamp(0., 1.);
            *act = Act::Set(a + (f32::from(high - a) * value).round() as u16);
        }
    }
}

fn warning(h: Hazard, c: Check) -> String {
    let p = c.point;
    match h {
        Hazard::Flood => format!("滩上积水 {:.2} 米 · 等水退", p.depth()),
        Hazard::Ground => format!("搁浅 · 水深还差 {:.2} 米", DRAUGHT - p.depth()),
        Hazard::Arch => format!("碰桥 · 舱顶超出 {:.2} 米", p.water + HEIGHT - BRIDGE),
        Hazard::Dark => "日已落 · 提前返航".into(),
        Hazard::Sun => format!("太阳尚高 · 仰角 {:.2}°", angle(p.light)),
    }
}

impl Beacon {
    pub(super) fn controls(&self, p: &mut Pen, layout: Frame, act: &mut Act) {
        let [x, y, w, h] = layout.panel;
        let u = layout.scale;
        let watch = self.watch;
        let route = watch.trip();
        let active = watch.underway();
        let hit = watch.hit().is_some();
        let (title, mission, sail) = match route.leg {
            Leg::Walk => ("镜滩取镜", "步行 15 分钟，走过露出水面的浅滩。", "步行取镜"),
            Leg::Slip => (
                "穿桥入港",
                "吃水 1.5 米，过桥时潮位须低于 4.7 米。",
                "穿桥取芯",
            ),
            Leg::Return => (
                "绕行点灯",
                "返航 30 分钟，抵达时太阳仰角须在 0° 到 4°。",
                "起航点灯",
            ),
        };
        let measured = self.coast.sample(watch.now(), LENS);
        let step = watch.log().count() + 1;
        let ty = y + 23. * u;
        p.text(
            x,
            ty,
            13.6 * u,
            &format!("0{step}  /  03"),
            Align::Left,
            of(BRASS, 1.),
        );
        p.spaced(
            x + 58. * u,
            ty,
            17.5 * u,
            0.09,
            title,
            Align::Left,
            of(IVORY, 1.),
        );
        let label = if watch.paused() {
            "暂停"
        } else if active {
            "途中"
        } else if hit {
            "遇险"
        } else {
            "出发"
        };
        let text = if active || hit {
            clock(watch.now())
        } else {
            time(watch.depart())
        };
        p.text(x + w, ty, 18. * u, &text, Align::Right, of(BRASS, 1.));
        p.text(
            x + w - if active || hit { 84. * u } else { 61. * u },
            ty - 2. * u,
            12.5 * u,
            label,
            Align::Right,
            of(IVORY, 0.84),
        );
        fit(p, x, y + 49. * u, w, 14. * u, mission, Align::Left, IVORY);
        let yy = y + h * 0.255;
        let moon = self
            .coast
            .at(watch.now())
            .moon_height(self.coast.normals[LENS]);
        let readings = format!("潮位 {:+.2} 米", measured.water);
        fit(p, x, yy, w * 0.43, 13. * u, &readings, Align::Left, WATER);
        fit(
            p,
            x + w * 0.486,
            yy,
            w * 0.284,
            12.5 * u,
            &format!("月潮 {moon:+.2}"),
            Align::Center,
            BRASS,
        );
        fit(
            p,
            x + w,
            yy,
            w * 0.34,
            12.5 * u,
            &format!("仰角 {:.1}°", angle(measured.light)),
            Align::Right,
            MUTED,
        );
        let left = x + 5. * u;
        ruler(
            p,
            &self.coast,
            watch,
            [left, yy + 10. * u, w - 10. * u, h * 0.237],
            u,
            act,
        );
        let check = watch.report(&self.coast);
        let (status, tint) = if self.error {
            ("旧航海记录无法复验，首段成功后另存。".into(), RED)
        } else if self.success > 0. && !active && !hit {
            (
                format!(
                    "{} · {}",
                    time(watch.log().earliest()),
                    if step == 2 {
                        "已取回透镜，等潮水托起船底。"
                    } else {
                        "灯芯已装好，找准日落的时刻。"
                    }
                ),
                WATER,
            )
        } else if let Some(hazard) = check.obstacle {
            let prefix = if hit { "遇险" } else { "预计" };
            (
                format!(
                    "{} {}  {}",
                    prefix,
                    clock(check.point.tick),
                    warning(hazard, check)
                ),
                if hit { RED } else { [1., 0.73, 0.54] },
            )
        } else {
            (
                format!(
                    "{}  可抵达 · {}",
                    time(route.arrival()),
                    match route.leg {
                        Leg::Walk => "全程无积水",
                        Leg::Slip => "水深与净空足够",
                        Leg::Return => "正好接住落日",
                    }
                ),
                WATER,
            )
        };
        let mid = x + w * 0.5;
        fit(
            p,
            mid,
            y + h * 0.696,
            w,
            14.4 * u,
            &status,
            Align::Center,
            tint,
        );
        let detail = if active {
            let pt = watch.position(&self.coast).point;
            if route.leg == Leg::Walk {
                format!(
                    "已行 {} 米 · 地面高于海面 {:.2} 米",
                    pt.index * 3,
                    -pt.depth()
                )
            } else {
                format!(
                    "水深 {:.2} 米 · 离靠岸还有 {} 分钟",
                    pt.depth(),
                    (route.leg.steps() - watch.step()).div_ceil(STEPS)
                )
            }
        } else if hit {
            "倒行查看遇险前的水位，或拖动潮线改时。".into()
        } else {
            "拖动潮线选时刻，左右微调 1 分钟".into()
        };
        fit(
            p,
            mid,
            y + h * 0.781,
            w,
            12.5 * u,
            &detail,
            Align::Center,
            MUTED,
        );

        let by = y + h - 51. * u;
        let bh = 45. * u;
        let gap = 7. * u;
        let side = 45. * u;
        if active || hit {
            let rewind_width = w * 0.31;
            if p.pill(
                id("beacon-backtime"),
                x,
                by,
                rewind_width,
                bh,
                "倒行 5 分",
                false,
            ) || p.touch.struck(Key::R)
            {
                *act = Act::Rewind;
            }
            let ew = w * 0.225;
            if p.pill(
                id("beacon-undo"),
                x + rewind_width + gap,
                by,
                ew,
                bh,
                "改时",
                false,
            ) || p.touch.struck(Key::Z)
            {
                *act = Act::Undo
            }
            let start = rewind_width + 2. * gap + ew;
            let name = if hit {
                "重新出发"
            } else if watch.paused() {
                "继续"
            } else {
                "暂停"
            };
            if p.pill(id("beacon-sail"), x + start, by, w - start, bh, name, true) {
                *act = Act::Sail
            }
        } else {
            let mut shift = 0;
            for (offset, delta, name, sign, key) in [
                (0., -1, "beacon-less", "−", Key::Left),
                (side + gap, 1, "beacon-more", "+", Key::Right),
            ] {
                if p.pill(id(name), x + offset, by, side, bh, sign, false) || p.touch.struck(key) {
                    shift = delta
                }
            }
            if shift != 0 {
                *act = Act::Set(watch.depart().saturating_add_signed(shift))
            }
            let mut start = (side + gap) * 2.;
            if step > 1 {
                let width = w * 0.205;
                if p.pill(id("beacon-undo"), x + start, by, width, bh, "撤段", false)
                    || p.touch.struck(Key::Z)
                {
                    *act = Act::Undo
                }
                start += width + gap;
            }
            if p.pill(id("beacon-sail"), x + start, by, w - start, bh, sail, true) {
                *act = Act::Sail
            }
        }
        if p.touch.struck(Key::Space) || p.touch.struck(Key::Enter) {
            *act = Act::Sail
        }
    }
}
