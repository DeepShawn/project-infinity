//! A pocket book of chambers. No platform UI or JavaScript is needed to paint,
//! undo, compile, play or share a page. Only a win in a local session marks it.
mod book;
mod draw;

use super::{
    Cx, Go, Host, Reply, Screen,
    pen::*,
    play::{Origin, Play},
    touch::{Event, Key, id},
};
use crate::draft::{PAGE, Plan, WIDTH, cell, ink};
use inf_audio::{Cmd, Kind};
use inf_core::save::Save;
use inf_renderer::Look;

pub(super) const SLOTS: [&str; 3] = ["draft1", "draft2", "draft3"];
const PAPER: &str = "received";
const LIMIT: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Shut,
    Book,
    Send,
    Confirm(usize),
    Leave,
}
#[derive(Clone, Copy)]
enum Action {
    None,
    Back,
    Rename,
    AskCode,
    OpenFile,
    Export,
    Share,
    Copy,
    Play,
    Look,
    Slot(usize),
    Store(usize),
    New(usize),
    Mood,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    None,
    Name,
    Code,
    File,
}

pub struct Studio {
    plan: Plan,
    slot: Option<usize>,
    page: usize,
    brush: u8,
    undo: Vec<Plan>,
    redo: Vec<Plan>,
    stroke: Option<(usize, bool)>,
    solved: Option<Plan>,
    carried: Option<Plan>,
    menu: Menu,
    slots: [Option<String>; 3],
    ask: Ask,
    info: (&'static str, f32),
    preview: Option<Box<Play>>,
    dirty: bool,
    heard: bool,
}

impl Studio {
    fn new(plan: Plan, slot: Option<usize>) -> Self {
        Self {
            page: plan.start_page(),
            brush: ink::WALL,
            plan,
            slot,
            solved: None,
            carried: None,
            stroke: None,
            undo: Vec::new(),
            redo: Vec::new(),
            info: ("", 0.0),
            menu: Menu::Shut,
            slots: Default::default(),
            ask: Ask::None,
            preview: None,
            dirty: false,
            heard: false,
        }
    }
    pub fn guest(plan: Plan) -> Self {
        let mut s = Self::new(plan, None);
        s.say("临时图纸 · 点「图册」可存入本机");
        s
    }
    fn stored(host: &dyn Host, slot: Option<usize>) -> Option<Self> {
        let data = host.load(slot.map_or(PAPER, |i| SLOTS[i]))?;
        if data.len() > 2048 {
            return None;
        }
        let save = Save::bounded(&data, &[], 2048).ok()?;
        let mut s = Self::new(Plan::read(&save)?, slot);
        // Read these flags only from the local notebook, never from a link or a file.
        if save.get::<bool>(b"DONE").ok().flatten() == Some(true) && s.plan.issue().is_none() {
            s.solved = Some(s.plan.clone())
        } else if host.cabin().away() && save.get::<bool>(b"VIST").ok().flatten() == Some(true) && s.plan.issue().is_none() {
            s.carried = Some(s.plan.clone())
        }
        if let Ok(Some(page)) = save.get::<u8>(b"PAGE")
            && page < 3
            && s.plan.four
        {
            s.page = page as usize
        }
        Some(s)
    }
    pub fn resume(host: &dyn Host, guest: bool) -> Self {
        if guest && let Some(s) = Self::stored(host, None) {
            return s;
        }
        let i = host.load("notebook").and_then(|b| b.first().copied()).filter(|&i| i < 3).unwrap_or(0) as usize;
        Self::stored(host, Some(i)).unwrap_or_else(|| Self::new(Plan::example(if i == 0 { 2 } else { 0 }), Some(i)))
    }
    fn won(&self) -> bool {
        self.solved.as_ref() == Some(&self.plan)
    }
    fn keep(&mut self, host: &mut dyn Host) {
        let mut save = self.plan.save(false);
        save.put(b"DONE", &self.won());
        if !self.won() && self.carried.as_ref() == Some(&self.plan) {
            save.put(b"VIST", &true);
        }
        save.put(b"PAGE", &(self.page as u8));
        host.save(self.slot.map_or(PAPER, |i| SLOTS[i]), Some(&save.encode()));
        if let Some(i) = self.slot {
            host.save("notebook", Some(&[i as u8]))
        }
        self.dirty = false;
    }
    fn say(&mut self, s: &'static str) {
        self.info = (s, 3.2)
    }
    fn record(&mut self, old: Plan) {
        self.undo.push(old);
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
        self.info.1 = 0.0;
    }
    fn change(&mut self, op: impl FnOnce(&mut Plan)) {
        let old = self.plan.clone();
        op(&mut self.plan);
        if old != self.plan {
            self.record(old)
        }
    }
    fn turn_back(&mut self, forward: bool) {
        let (from, to) = if forward { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let Some(p) = from.pop() {
            if !p.four {
                self.page = 1
            } else if let Some(at) = p.paper.iter().zip(&self.plan.paper).position(|(a, b)| a != b) {
                self.page = at / PAGE
            }
            to.push(std::mem::replace(&mut self.plan, p));
            self.info.1 = 0.0;
            self.dirty = true;
            self.stroke = None;
        }
    }
    // Touch samples may be much farther apart than a cell. Complete the stroke
    // on the grid, and keep just one undo point even for a very long line.
    fn stroke_to(&mut self, at: usize) -> bool {
        let cont = self.stroke;
        let (prev, mut recorded) = cont.unwrap_or((at, false));
        if cont.is_some() && (prev == at || prev / PAGE != at / PAGE || !matches!(self.brush, ink::WALL | ink::EMPTY)) {
            return false;
        }
        let (x, z) = ((prev % WIDTH) as f32, (prev % PAGE / WIDTH) as f32);
        let (dx, dz) = ((at % WIDTH) as f32 - x, (at % PAGE / WIDTH) as f32 - z);
        let n = dx.abs().max(dz.abs()).max(1.0);
        let old = (!recorded).then(|| self.plan.clone());
        let mut changed = false;
        for i in 1..=n as usize {
            let k = i as f32 / n;
            let c = cell((x + dx * k).round() as usize, (z + dz * k).round() as usize, at / PAGE);
            match self.plan.paint(c, self.brush) {
                Ok(ok) => changed |= ok,
                Err(s) => self.say(s),
            }
        }
        if changed && let Some(old) = old {
            self.record(old);
            recorded = true
        }
        self.stroke = Some((at, recorded));
        changed
    }
    fn accept(&mut self, p: Option<Plan>) {
        if let Some(p) = p {
            *self = Self::guest(p)
        } else {
            self.menu = Menu::Shut;
            self.say("无法读取图纸，原作已保留")
        }
    }
    fn act(&mut self, cx: &mut Cx, action: Action) -> Go {
        let h = &mut *cx.host;
        match action {
            Action::None => {}
            Action::Back => {
                if self.preview.take().is_some() {
                    return Go::Stay;
                }
                if self.menu == Menu::Leave {
                    return Go::Pop(Reply::Left);
                }
                if self.menu != Menu::Shut {
                    self.menu = Menu::Shut
                } else if self.slot.is_none() {
                    self.menu = Menu::Leave
                } else {
                    return Go::Pop(Reply::Left);
                }
            }
            Action::Rename => {
                self.ask = Ask::Name;
                h.ask("图纸题名 · 最多八字", &self.plan.name, false)
            }
            Action::AskCode => {
                self.ask = Ask::Code;
                h.ask("粘贴图码或链接", "", true)
            }
            Action::OpenFile => {
                self.ask = Ask::File;
                h.import()
            }
            Action::Share | Action::Copy | Action::Export => {
                self.menu = Menu::Shut;
                let ok = match action {
                    Action::Export => h.export("chamber.infinity", &self.plan.save(true).encode()),
                    Action::Copy => h.copy(&self.plan.save(false).to_code()),
                    _ => h.share(&self.plan.name, &h.link(&self.plan.save(false).to_code())),
                };
                self.say(if !ok {
                    "此设备未响应，请试试另一种方式"
                } else {
                    match action {
                        Action::Export => "已请求导出图纸文件",
                        Action::Copy => "已请求复制图码",
                        _ => "已把链接交给系统",
                    }
                })
            }
            Action::Play | Action::Look => {
                let Ok(level) = self.plan.level() else {
                    self.say(self.plan.issue().unwrap_or("无法建造这个房间"));
                    return Go::Stay;
                };
                let play = Box::new(Play::new(level, Origin::Draft).drawing(self.plan.clone()));
                if matches!(action, Action::Look) {
                    self.preview = Some(play)
                } else {
                    self.keep(h);
                    self.heard = false;
                    return Go::Push(play);
                }
            }
            Action::Slot(i) => {
                if self.slot.is_none() {
                    self.menu = Menu::Confirm(i)
                } else if self.slot == Some(i) {
                    self.menu = Menu::Shut
                } else {
                    self.keep(h);
                    *self = Self::stored(h, Some(i)).unwrap_or_else(|| Self::new(Plan::example(0), Some(i)));
                    self.keep(h)
                }
            }
            Action::Store(i) => {
                self.slot = Some(i);
                self.keep(h);
                self.menu = Menu::Shut;
                self.say("图纸已放入本机图册")
            }
            Action::New(i) => {
                self.change(|p| *p = Plan::example(i));
                self.brush = ink::WALL;
                self.page = 1;
                self.menu = Menu::Shut;
                self.say("已换用样图 · 撤销可还原")
            }
            Action::Mood => {
                self.change(|p| p.mood = (p.mood + 1) % crate::level::Mood::ALL.len() as u8);
                self.heard = false;
            }
        }
        Go::Stay
    }
}

impl Screen for Studio {
    fn name(&self) -> &'static str {
        "studio"
    }
    fn checkpoint(&self) -> Option<&'static str> {
        Some(if self.slot.is_some() { "studio" } else { PAPER })
    }
    fn peek(&self) -> String {
        let p = &self.plan;
        format!(
            r#"{{"name":{},"page":{},"brush":{},"slot":{},"walls":{},"gates":{},"four":{},"echo":{},"mood":{},"undo":{},"redo":{},"valid":{},"solved":{},"preview":{},"paper":{:?}}}"#,
            inf_core::codec::quoted(&p.name),
            self.page,
            self.brush,
            self.slot.map_or(0, |i| i + 1),
            p.count(ink::WALL),
            p.count(ink::GOLD) + p.count(ink::BLUE),
            p.four,
            p.echo,
            p.mood,
            self.undo.len(),
            self.redo.len(),
            p.issue().is_none(),
            self.won(),
            self.preview.is_some(),
            p.paper
        )
    }
    fn hide(&mut self, cx: &mut Cx) {
        self.keep(cx.host)
    }
    fn back(&mut self, cx: &mut Cx, r: &Reply) {
        self.heard = false;
        if matches!(r, Reply::Solved) {
            self.solved = Some(self.plan.clone());
            self.keep(cx.host);
            self.say("你解开了自己画的房间")
        }
    }
    fn event(&mut self, _: &mut Cx, e: &Event) {
        match (self.ask, e) {
            (Ask::File, Event::File { data, .. }) => self.accept(Plan::from_bytes(data)),
            (Ask::Code, Event::Text(Some(t))) => self.accept(Plan::from_code(t)),
            (Ask::Name, Event::Text(Some(t))) => self.change(|p| {
                p.rename(t);
            }),
            (_, Event::Text(None)) => {}
            _ => return,
        }
        self.ask = Ask::None;
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        if !self.heard {
            let (root, scale, bright) = super::play::tune(crate::level::Mood::ALL[self.plan.mood as usize]);
            cx.sound.push(Cmd::Pad { root, scale, bright, gain: 0.35 });
            cx.sound.push(Cmd::Space(0.46));
            self.heard = true;
        }
        self.info.1 -= cx.dt;
        let prior = self.menu;
        let mut action = Action::None;
        let back = cx.touch.struck(Key::Escape) || cx.touch.back;
        if let Some(view) = &mut self.preview {
            let mut p = cx.pen();
            let (u, x, y) = (p.u, p.safe[0], p.safe[1]);
            if p.orb(id("close-view"), x + 31.0 * u, y + 31.0 * u, 18.0 * u, Icon::Back, 0.0).clicked {
                action = Action::Back
            }
            p.caption(p.w * 0.5, p.h - p.safe[3] - 38.0 * u, 14.0 * u, p.w - 28.0 * u, "起点视野 · 返回继续绘制", 1.0);
            view.preview(cx, Look::default());
        } else {
            let mut p = cx.pen();
            self.draw(&mut p, &mut action);
            if self.menu != prior && self.menu == Menu::Book {
                self.slots = std::array::from_fn(|i| Self::stored(cx.host, Some(i)).map(|s| s.plan.name))
            }
        }
        if self.dirty && self.stroke.is_none() {
            self.keep(cx.host)
        }
        if back && prior != Menu::Leave {
            action = Action::Back
        } else if back {
            self.menu = Menu::Shut
        }
        self.act(cx, action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Quiet;

    #[test]
    fn one_move_can_cross_an_entire_wall_but_records_only_one_edit() {
        let mut s = Studio::new(Plan::example(0), Some(0));
        assert!(s.stroke_to(cell(0, 3, 1)));
        assert!(s.stroke_to(cell(6, 3, 1)));
        assert_eq!(s.plan.count(ink::WALL), 7);
        assert_eq!(s.undo.len(), 1);
        s.stroke = None;
        s.turn_back(false);
        assert_eq!(s.plan, Plan::example(0));
        s.turn_back(true);
        assert_eq!(s.plan.count(ink::WALL), 7);
        for _ in 0..200 {
            s.change(|p| p.echo = !p.echo)
        }
        assert_eq!(s.undo.len(), LIMIT);
    }
    #[test]
    fn holding_a_gate_does_not_spin_it() {
        let mut s = Studio::guest(Plan::example(2));
        s.brush = ink::GOLD;
        let gate = cell(3, 3, 1);
        for i in 0..100 {
            assert_eq!(s.stroke_to(gate), i == 0)
        }
        assert_eq!(s.plan.paper[gate], ink::GOLD + 1);
        assert_eq!(s.undo.len(), 1);
    }
    #[test]
    fn a_guest_cannot_mark_a_local_room_as_won_or_replace_it() {
        let mut host = Quiet::default();
        let mut local = Studio::new(Plan::example(0), Some(2));
        local.keep(&mut host);
        let mut file = Plan::example(1).save(true);
        file.put(b"DONE", &true);
        local.accept(Plan::from_bytes(&file.encode()));
        assert!(!local.won());
        assert_eq!(local.slot, None);
        local.page = 2;
        local.keep(&mut host);
        assert_eq!(Studio::resume(&host, false).plan, Plan::example(0));
        let guest = Studio::resume(&host, true);
        assert_eq!(guest.plan, Plan::example(1));
        assert_eq!(guest.page, 2);
        assert!(!guest.won());
    }
}
