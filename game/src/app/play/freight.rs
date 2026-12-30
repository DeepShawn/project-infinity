//! The owner of a letter has two addresses. The carrier and the seal
//! may be on different sides of a gate, so report each independently.
use super::*;
use crate::foldway::{Route, Stride};

fn weighed(c: &Chamber) -> bool {
    c.sheets[0].kept & 1 != 0
}
pub(super) fn controls(
    p: &mut Pen,
    route: &Route,
    c: &Chamber,
    stride: &mut Stride,
) -> Option<[i16; 2]> {
    let a = c.me()?;
    let b = c.bodies.first()?;
    let [l, t, r, bot] = p.safe;
    let u = p.u;
    let y = p.h - bot - 67. * u;
    let x = l + 14. * u;
    let stop = *stride == Stride::Braking;
    let held = p.touch.held(id("seal-walk"));
    p.pill(
        id("seal-walk"),
        x,
        y,
        98. * u,
        48. * u,
        if stop { "松开" } else { "按住直行" },
        held,
    );
    stride.press(c, p.touch.held(id("seal-walk")));
    let tap = Stride::reach(c);
    let take = tap.is_some()
        && !weighed(c)
        && p.pill(
            id("seal-pick"),
            x + 106. * u,
            y,
            78. * u,
            48. * u,
            "取印",
            true,
        );

    let loaded = weighed(c);
    let amber = if loaded { BLUE } else { BRASS };
    let s = if loaded {
        format!("已称重  ·  {} 千克以上", route.limit)
    } else {
        format!("方印 {:.2} / {} 千克", b.mass, route.limit)
    };
    let line = format!("{}  ·  身长 ×{:.2}", route.names[c.local(a.space)], a.size);
    let w = (p.w - l - r - 148. * u).min(220. * u);
    let mid = l + 54. * u + w * 0.5 + (p.w - l - r - 148. * u - w) * 0.5;
    let px = |p: &Pen, s: &str| {
        let sz = 14. * u;
        sz.min(sz * (w - 16. * u) / p.width(s, sz).max(1.))
    };
    let (top, base) = (t + 5. * u, t + 53. * u);
    p.ui.rect(mid - w * 0.5, top, w, 48. * u, 12. * u, of(INK, 0.79));
    p.text(
        mid,
        t + 22. * u,
        px(p, &s),
        &s,
        Align::Center,
        of(amber, 1.),
    );
    p.text(
        mid,
        t + 40. * u,
        px(p, &line).min(12. * u),
        &line,
        Align::Center,
        of(IVORY, 0.92),
    );
    let width = w - 32. * u;
    let x = mid - width * 0.5;
    p.ui.line(
        x,
        base - 5. * u,
        x + width,
        base - 5. * u,
        1.4 * u,
        of(IVORY, 0.2),
    );
    let amount = if loaded {
        1.
    } else {
        (b.mass as f32 / route.limit as f32).clamp(0., 1.)
    };
    p.ui.line(
        x,
        base - 5. * u,
        x + width * amount,
        base - 5. * u,
        2. * u,
        of(amber, 0.95),
    );
    if take { tap } else { None }
}

pub(super) fn hint(p: &mut Pen, r: &Route, c: &Chamber, stride: Stride) {
    if c.done {
        return;
    }
    let (Some(a), Some(b)) = (c.me(), c.bodies.first()) else {
        return;
    };
    let enough = b.mass >= f64::from(r.limit);
    let s = if weighed(c) {
        "秤已记下重量。走进夜城的光环。"
    } else if a.held.is_none() {
        if Stride::reach(c).is_some() {
            "点方印或「取印」，再按住直行。"
        } else if b.space != a.space {
            "方印在另一座城，穿门回去找它。"
        } else {
            "走近方印，点它拿起。"
        }
    } else if Stride::over(c, 1.1) && stride != Stride::Leaving {
        if enough {
            "够重了。松开直行，点右下箭头放下。"
        } else {
            "还差一点。松开直行，再按住绕一圈。"
        }
    } else if b.space != a.space {
        "你和方印正分处两城。"
    } else if b.mass < crate::foldway::LETTER - 1e-6 {
        "方印变轻了。转身试试。"
    } else if a.space == 0 {
        "穿过前门，看看方印的重量。"
    } else if enough {
        "到秤上方，点右下箭头放下。"
    } else {
        "穿过另一道门，再绕回来。"
    };
    let u = p.u;
    let [l, t, r, _] = p.safe;
    p.caption(
        0.5 * (p.w + l - r),
        t + 78. * u,
        13.3 * u,
        (p.w - r - l - 32. * u).min(438. * u),
        s,
        1.,
    );
}

pub(super) fn peek(r: &Route, c: &Chamber, stride: Stride) -> String {
    let (Some(a), Some(b)) = (c.me(), c.bodies.first()) else {
        return String::new();
    };
    let [ref from, ref to] = r.names;
    let q = inf_core::codec::quoted;
    format!(
        r#""freight":{{"from":{},"to":{},"km":{},"homes":{:?},"limit":{},"street":{},"scale":{:.9},"cargo":{},"mass":{:.9},"z":{:.6},"brake":{},"overPan":{},"weighed":{}}},"#,
        q(from),
        q(to),
        r.km,
        r.homes,
        r.limit,
        a.space,
        a.size,
        b.space,
        b.mass,
        b.pos.z,
        stride == Stride::Braking,
        Stride::over(c, 1.1),
        weighed(c)
    )
}
