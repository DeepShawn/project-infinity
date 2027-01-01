use super::*;
use inf_physics::ink::{ROWS, WIDTH};

// Fixed hit ids follow the paper when a finger is held across a beat.
// Their meaning never changes from 'the chosen tile' to a compass heading.
const KEYS: [&str; 32] = [
    "shadow-t0",
    "shadow-t1",
    "shadow-t2",
    "shadow-t3",
    "shadow-t4",
    "shadow-t5",
    "shadow-t6",
    "shadow-t7",
    "shadow-t8",
    "shadow-t9",
    "shadow-t10",
    "shadow-t11",
    "shadow-t12",
    "shadow-t13",
    "shadow-t14",
    "shadow-t15",
    "shadow-t16",
    "shadow-t17",
    "shadow-t18",
    "shadow-t19",
    "shadow-t20",
    "shadow-t21",
    "shadow-t22",
    "shadow-t23",
    "shadow-t24",
    "shadow-t25",
    "shadow-t26",
    "shadow-t27",
    "shadow-t28",
    "shadow-t29",
    "shadow-t30",
    "shadow-t31",
];

fn pair(k: u8) -> [f32; 3] {
    if k < 16 { GOLD } else { AQUA }
}

impl Pursuit {
    pub(super) fn star(&self, p: &mut Pen, [x, y]: [f32; 2], r: f32, c: [f32; 3], alpha: f32) {
        let d = r * 0.30;
        let vs = [
            [x, y - r],
            [x + d, y - d],
            [x + r, y],
            [x + d, y + d],
            [x, y + r],
            [x - d, y + d],
            [x - r, y],
            [x - d, y - d],
        ];
        p.ui.glow(x, y, r * 2.3, of(c, alpha * 0.38));
        for n in 0..8 {
            p.ui.facet(
                [x, y],
                vs[n],
                vs[(n + 1) % 8],
                of(mix(c, IVORY, 0.58), alpha),
                of(c, alpha),
            );
        }
    }
    pub(super) fn paper(&self, p: &mut Pen, k: Layout) {
        let [w, h] = [p.w, p.h];
        p.ui.grad(
            0.,
            0.,
            w,
            h,
            0.,
            of([0.050, 0.069, 0.107], 1.),
            of([0.012, 0.032, 0.063], 1.),
        );
        let mut bits = 1741u32;
        for _ in 0..146 {
            bits = bits.wrapping_mul(1664525).wrapping_add(1013904223);
            let a = (bits & 65535) as f32 / 65535.;
            let b = (bits >> 16) as f32 / 65535.;
            p.ui.disc(
                w * a,
                h * b,
                (0.52 + 0.12 * (bits % 5) as f32) * k.u,
                of(IVORY, 0.10 + 0.036 * (bits % 7) as f32),
            );
        }
        for (layer, colour) in [GOLD, AQUA].into_iter().enumerate() {
            let [x, y] = k.plates[layer];
            let m = k.side * 0.5;
            p.ui.glow(x + m, y + m, k.side, of(colour, 0.105));
            for r in [1.32, 1.39, 1.88] {
                p.ui.ring(x + m, y + m, r * m, 0.8 * k.u, of(colour, 0.086));
            }
        }
    }
    fn sheet(&self, p: &mut Pen, k: Layout, layer: usize) {
        let [x, y] = k.plates[layer];
        let s = k.side;
        let u = k.u;
        let unit = s * 0.25;
        let base = 16 * layer as u8;
        let ink = pair(base);
        let light = if self.game.here() / 16 == layer as u8 {
            0.8
        } else {
            0.43
        };
        p.ui.shade(x, y, s, s, 9. * u, 21. * u, of(INK, 0.67));
        p.ui.grad(
            x - 5. * u,
            y - 5. * u,
            s + 10. * u,
            s + 10. * u,
            12. * u,
            of(mix(NIGHT, ink, 0.105), 1.),
            of(mix(NIGHT, ink, 0.025), 1.),
        );
        p.ui.stroke(
            x - 5. * u,
            y - 5. * u,
            s + 10. * u,
            s + 10. * u,
            12. * u,
            1.25 * u,
            of(ink, light),
        );
        let dx = s / WIDTH as f32;
        let dy = s / ROWS as f32;
        for &[a, b, row] in &self.strokes[layer] {
            p.ui.rect(
                x + dx * a as f32,
                y + dy * row as f32,
                dx * (b - a) as f32,
                dy + 0.1,
                0.,
                of(ink, 0.24),
            );
        }
        // Two independent nib plates. Names and rendezvous times occupy
        // the gutters, leaving every face of a tile tappable.
        let face = self.game.stars()[layer];
        let name = ["金笔", "青笔"][layer];
        let status = if self.game.caught() > layer {
            "已接".to_owned()
        } else {
            format!("{} 拍", face.beat)
        };
        let em = 13.2 * u;
        if k.row {
            let xx = x + s * 0.5;
            let yy = y - 14. * u;
            p.text(xx - 9. * u, yy, em, name, Align::Right, of(ink, 0.95));
            self.star(p, [xx, yy - 4.6 * u], 4.2 * u, ink, 0.92);
            p.text(xx + 9. * u, yy, em, &status, Align::Left, of(ink, 0.92));
        } else {
            let xx = x - 22. * u;
            p.text(
                xx,
                y + 11. * u,
                em,
                ["金", "青"][layer],
                Align::Center,
                of(ink, 0.94),
            );
            p.text(xx, y + 29. * u, em, "笔", Align::Center, of(ink, 0.94));
            let [_, fy] = k.point(face.tile);
            let rx = x + s + 22. * u;
            self.star(p, [rx, fy - 10. * u], 6.7 * u, ink, 0.9);
            let em = em.min((p.w - p.safe[2] - rx).max(1.) * 2. / 3.1);
            p.text(rx, fy + 12. * u, em, &status, Align::Center, of(ink, 0.93));
        }
        for i in 1..4 {
            let v = i as f32 * unit;
            p.ui.line(x + v, y, x + v, y + s, 0.9 * u, of(ink, 0.10));
            p.ui.line(x, y + v, x + s, y + v, 0.9 * u, of(ink, 0.10));
        }
        // Each stroke connecting two nodes is a traversable edge. The dark
        // underlay keeps a painted line from being mistaken for a corridor.
        for i in base..base + 16 {
            let [a, b] = k.point(i);
            for j in [i + 1, i + 4] {
                if j >= base + 16 || self.game.links(i) & (1 << j) == 0 {
                    continue;
                }
                let [c, d] = k.point(j);
                p.ui.line(a, b, c, d, 0.172 * unit, of(NIGHT, 0.84));
                p.ui.line(a, b, c, d, 0.063 * unit, of(ink, 0.78));
            }
        }
    }
    fn trail(&self, p: &mut Pen, k: Layout, tiles: &[u8], color: [f32; 3], n: f32) {
        let mut current = k.point(tiles[self.game.beat()]);
        for (i, pair) in tiles[..=self.game.beat()]
            .windows(2)
            .rev()
            .take(4)
            .enumerate()
        {
            let [x, y] = k.point(pair[0]);
            let [a, b] = current;
            let q = (4 - i) as f32 * 0.18;
            if pair[0] / 16 == pair[1] / 16 {
                p.ui.line(x + n, y + n, a + n, b + n, 1.65 * k.u, of(color, q));
            }
            current = [x, y];
        }
    }
    pub(super) fn gem(&self, p: &mut Pen, x: f32, y: f32, r: f32) {
        p.ui.glow(x, y, r * 2.8, of(IRIS, 0.3));
        let corners = [[x, y - r], [x + r, y], [x, y + r], [x - r, y], [x, y - r]];
        for (i, pair) in corners.windows(2).enumerate() {
            let c = of(if i == 3 { IVORY } else { IRIS }, 1.);
            // At 320 px the gem spans just a few pixels. Keep the three
            // coloured facets violet even next to the central highlight.
            let core = if i == 3 { IVORY } else { [0.86, 0.73, 1.] };
            p.ui.facet([x, y], pair[0], pair[1], of(core, 1.), c);
        }
        if r > 4. {
            for pair in corners.windows(2) {
                let [[a, b], [c, d]] = [pair[0], pair[1]];
                p.ui.line(a, b, c, d, r * 0.22, of(NIGHT, 0.94));
            }
        }
    }
    fn pawn(&self, p: &mut Pen, k: Layout, who: usize) {
        let current = self.positions()[who];
        let [x, y] = k.point(current);
        let u = k.side / 210.;
        let [from_x, from_y] = k.point(self.last[who]);
        // Follow edges on a sheet. Crossing W fades at its two endpoints,
        // so the marker never travels across an unrelated third street.
        let fade = smooth(self.pulse);
        let across = current / 16 != self.last[who] / 16;
        let [a, b, fade_in] = if across {
            if fade > 0.5 {
                [from_x, from_y, 2. * fade - 1.]
            } else {
                [x, y, 1. - 2. * fade]
            }
        } else {
            [x + (from_x - x) * fade, y + (from_y - y) * fade, 1.]
        };
        let marker = if who == 1 { CORAL } else { IVORY };
        let r = if who == 1 { 10. * u } else { 5.7 * u };
        p.ui.glow(a, b, 27. * u, of(marker, fade_in * 0.5));
        if who == 1 {
            p.ui.ring(a, b, r, 2.5 * u, of(marker, fade_in));
            p.ui.disc(a, b - r, 2.6 * u, of(marker, fade_in));
        } else {
            p.ui.disc(a, b, r + 1.8 * u, of(NIGHT, fade_in));
            p.ui.disc(a, b, r, of(marker, fade_in));
        }
    }
    fn marker(&self, p: &mut Pen, k: Layout, i: u8) {
        let g = &self.game;
        let [x, y] = k.point(i);
        let s = k.side / 4.;
        let tint = pair(i);
        let open = !self.mail.reading && g.can_step() && g.links(g.here()) & (1 << i) != 0;
        let well = g.links(i) & (1 << (i ^ 16)) != 0;
        let target = g.stars()[(i / 16) as usize].tile == i;
        let hint = if self.mail.reading {
            g.live().get(g.beat() + 1) == Some(&i)
        } else {
            self.marked && g.hint() == Some(i)
        };
        let act = g.next().is_some_and(|m| m.tile == i);
        p.ui.disc(x, y, s * 0.085, of(NIGHT, 0.97));
        p.ui.disc(x, y, s * 0.046, of(tint, 0.86));
        if well {
            p.ui.ring(x, y, s * 0.24, s * 0.024, of(tint, 0.99));
            p.ui.ring(x, y, s * 0.18, s * 0.014, of(tint, 0.90));
        }
        if open {
            let c = if hint { IVORY } else { tint };
            p.ui.glow(x, y, s * 0.70, of(c, 0.39));
            p.ui.disc(x, y, s * 0.32, of(c, 0.11));
            p.ui.ring(x, y, s * 0.32, s * 0.036, of(c, 1.));
        }
        if target {
            let caught = g.caught() > i as usize / 16;
            let r = if act || caught { 0.33 } else { 0.20 };
            self.star(
                p,
                [x, y],
                s * r,
                tint,
                if act || caught { 1. } else { 0.55 },
            );
            if caught {
                p.ui.ring(x, y, s * 0.37, 1.3 * k.u, of(tint, 0.74))
            }
        }
        if hint {
            let [a, b] = k.point(g.here());
            if g.here() / 16 == i / 16 {
                p.ui.line(a, b, x, y, 3. * k.u, of(IVORY, 0.98))
            }
            p.ui.ring(x, y, s * 0.43, 2.6 * k.u, of(IVORY, 1.));
        }
    }
    pub(super) fn boards(&self, p: &mut Pen, k: Layout) -> Act {
        let g = &self.game;
        let mut a = Act::Idle;
        for n in 0..2 {
            self.sheet(p, k, n)
        }
        self.trail(p, k, g.echo().feet(), CORAL, -4. * k.u);
        self.trail(p, k, g.live(), IVORY, 4. * k.u);
        let t = g.beat();
        if g.caught() > 0 && g.here() ^ g.shadow() == 16 && g.stars().iter().any(|m| m.beat == t) {
            let [x, y] = k.point(g.here());
            let [x1, y1] = k.point(g.shadow());
            p.ui.line2(
                x,
                y,
                x1,
                y1,
                6. * k.u,
                of(pair(g.here()), 0.18),
                of(CORAL, 0.22),
            );
            p.ui.line2(
                x,
                y,
                x1,
                y1,
                1.6 * k.u,
                of(pair(g.here()), 0.92),
                of(CORAL, 0.90),
            );
        }
        let tile = k.side / 4.;
        for i in 0u8..32 {
            self.marker(p, k, i);
            if self.mail.reading {
                continue;
            }
            let [x, y] = k.point(i);
            let key = id(KEYS[i as usize]);
            p.touch.area(key, x - tile / 2., y - tile / 2., tile, tile);
            if p.touch.clicked(key) {
                a = Act::Step(i)
            }
        }
        self.pawn(p, k, 1);
        self.pawn(p, k, 0);
        // Keep the diamond in a corner of its own cell. The red ring
        // can share this tile with the original white route.
        if let Some(friend) = self.mail.friend(t)
            && friend != g.here()
        {
            let [x, y] = k.point(friend);
            self.gem(p, x + tile * 0.27, y - tile * 0.27, tile * 0.156);
        }
        if self.mail.reading {
            return Act::Idle;
        }
        for (delta, keys) in [
            (4, [Key::Up, Key::W]),
            (-4, [Key::Down, Key::S]),
            (1, [Key::Right, Key::D]),
            (-1, [Key::Left, Key::A]),
            (16, [Key::E, Key::Enter]),
        ] {
            if keys.iter().any(|&key| p.touch.struck(key)) {
                let h = g.here();
                let next = if delta == 16 {
                    h ^ 16
                } else {
                    h.wrapping_add_signed(delta)
                };
                // At the back of a page, north must not turn into a
                // request to enter the other paper.
                let invalid =
                    delta != 16 && (h / 16 != next / 16 || (delta.abs() == 1 && h / 4 != next / 4));
                return Act::Step(if invalid { u8::MAX } else { next });
            }
        }
        a
    }
}
