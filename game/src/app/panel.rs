//! Shared layout and touch targets for instrument panels.
use super::pen::*;
use inf_renderer::Align::Center;

pub(super) fn label(
    p: &mut Pen,
    x: f32,
    y: f32,
    size: f32,
    text: &str,
    color: [f32; 3],
    opacity: f32,
) {
    p.text(x, y + 0.355 * size, size, text, Center, of(color, opacity));
}
#[derive(Clone, Copy)]
pub(super) struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Area {
    pub(super) fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn center(self) -> [f32; 2] {
        [self.x + 0.5 * self.w, self.y + 0.5 * self.h]
    }
    pub(super) fn row(self, d: f32, h: f32) -> Self {
        Self {
            y: self.y + d,
            h,
            ..self
        }
    }
    pub(super) fn slice(self, d: f32, w: f32) -> Self {
        Self {
            x: self.x + d,
            w,
            ..self
        }
    }
    pub(super) fn cell(self, i: usize, n: usize) -> Self {
        let step = self.w / n as f32;
        self.slice(step * i as f32, step)
    }
    pub(super) fn say(self, p: &mut Pen, text: &str, size: f32, col: [f32; 3]) {
        let [x, y] = self.center();
        let scale = ((self.w - 4.) / p.width(text, size).max(1.)).min(1.);
        label(p, x, y, size * scale, text, col, 1.);
    }
    pub(super) fn button(
        self,
        p: &mut Pen,
        key: u64,
        name: &str,
        ink: [f32; 3],
        active: bool,
        u: f32,
    ) -> bool {
        let r = p.press(key, self.x, self.y, self.w, self.h);
        let c = if r.down {
            0.32
        } else if active {
            0.17
        } else {
            0.042
        };
        let pad = 2.3 * u;
        let x = self.x + pad;
        let y = self.y + 3. * u;
        let w = self.w - 2. * pad;
        let h = self.h - 6. * u;
        p.ui.rect(x, y, w, h, 8. * u, of(ink, c));
        p.ui.stroke(
            x,
            y,
            w,
            h,
            8. * u,
            0.86 * u,
            of(ink, if r.down || active { 0.72 } else { 0.23 }),
        );
        self.slice(5. * u, self.w - 10. * u)
            .say(p, name, 14.5 * u, ink);
        r.clicked
    }
}
