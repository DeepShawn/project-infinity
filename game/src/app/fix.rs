//! A small observatory on the Atlas. One bounded worker request at a time.
//! Keeping a dial for each story lets a player switch signals and come back.
mod panel;
mod sky;
use super::{Cx, Go, Reply, Screen, explore::Explore, work::Done};
use crate::{
    courier::{meadow, survey::history_task},
    fix::{Call, Dial, Outcome, Pair, SPAN, Stage, VARIANTS},
    foldway::Crossings,
    parallax::VISITS,
    windpost::airmail::Postcard,
};
use inf_audio::{Cmd, Hit, Kind};
use inf_renderer::Look;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Desk,
    Mail,
    Compose,
}
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Stay,
    Back,
    Mail,
    Compose,
    Replay,
    Story(usize),
    Next,
    Mark,
    Pick(usize),
    Post(usize),
    Hint,
    Go,
    Bridge,
    Seal,
    Wind,
    Retry,
    From(usize),
    Array(usize),
    Test,
    Copy,
    File,
    Share,
}
struct Ticket {
    id: u64,
    world: u64,
    radius: f64,
}
struct Station {
    pair: Pair,
    crossings: Option<Crossings>,
    delivered: bool,
    call: Call,
    dial: Dial,
    /// Angle of a plane about the chord joining the two cities.
    angle: f64,
    tip: u8,
}
impl Station {
    fn new(pair: Pair, call: Call, h: &inf_life::folk::History) -> Option<Self> {
        let dial = Dial::new(pair.record(call)?);
        Some(Self {
            crossings: Crossings::at(&pair, h),
            delivered: false,
            pair,
            call,
            dial,
            angle: -0.41,
            tip: 0,
        })
    }
    fn start(&mut self, call: Call) -> bool {
        let Some(w) = self.pair.record(call) else {
            return false;
        };
        self.call = call;
        self.delivered = false;
        self.dial = Dial::new(w);
        self.tip = 0;
        true
    }
    fn hint(&self) -> String {
        let d = &self.dial;
        match d.stage() {
            Stage::Trace => match self.tip {
                1 => "让四条曲线都碰到横线，再点「记下」。".into(),
                2 => "过零处有两座城，左右各记一次。".into(),
                _ => {
                    let i = usize::from(d.marked() & 1 != 0);
                    format!(
                        "试着调到 {:.2} 毫秒处，再用正负键微调。",
                        d.wave.ms * d.wave.roots[i].time
                    )
                }
            },
            Stage::Listen => match self.tip {
                1 => "第三站两次预报相同，需要换站。".into(),
                2 => "把实录与两座城的预计到时逐一对照。".into(),
                _ => "选第一站，找与实录相同的数字。".into(),
            },
            Stage::Found(_) => "前往当年的广场，或把另一个谜题寄出去。".into(),
        }
    }
}

pub(super) struct Receiver {
    call: Call,
    guest: bool,
    stations: [Option<Station>; 3],
    ticket: Option<Ticket>,
    failed: bool,
    page: Page,
    draft: Call,
    post: Option<Postcard>,
    message: Option<(String, f32)>,
}
impl Receiver {
    pub(super) fn new() -> Self {
        Self::open(Call::story(0).unwrap(), false)
    }
    pub(super) fn letter(call: Call) -> Self {
        Self::open(call, true)
    }
    pub(super) fn picture(card: Postcard) -> Self {
        let mut box_ = Self::letter(card.call());
        box_.post = Some(card);
        box_
    }
    fn open(call: Call, guest: bool) -> Self {
        Self {
            call,
            guest,
            stations: std::array::from_fn(|_| None),
            ticket: None,
            failed: false,
            page: Page::Desk,
            draft: call,
            post: None,
            message: None,
        }
    }
    fn prepare(&mut self, cx: &mut Cx) {
        if self.ticket.is_some() || self.failed || self.stations[self.call.site].is_some() {
            return;
        }
        let create = || {
            let x = meadow(VISITS[self.call.site].seed);
            let land = x.here.land.as_ref()?;
            Some((history_task(&x, vec![])?, land.seed, land.radius))
        };
        if let Some((task, world, radius)) = create() {
            self.ticket = Some(Ticket {
                id: cx.submit(task),
                world,
                radius,
            });
        } else {
            self.failed = true
        }
    }
    fn notify(&mut self, s: impl Into<String>) {
        self.message = Some((s.into(), 3.9))
    }
    fn hit(cx: &mut Cx, i: usize) {
        cx.sound.push(Cmd::Hit(Hit {
            kind: Kind::Glass,
            pan: if i == 0 { -0.7 } else { 0.7 },
            gain: 0.6,
            pitch: if i == 0 { 0.87 } else { 1.25 },
        }));
        cx.host.buzz(14);
    }
    fn act(&mut self, cx: &mut Cx, a: Act) -> Go {
        let k = self.call.site;
        match a {
            Act::Stay => return Go::Stay,
            Act::Back if self.page == Page::Desk => return Go::Pop(Reply::Left),
            Act::Back => {
                self.page = Page::Desk;
                self.message = None;
            }
            Act::Retry => self.failed = false,
            _ if self.stations[k].is_none() => return Go::Stay,
            Act::Mail => {
                self.page = Page::Mail;
                self.message = None;
            }
            Act::Next | Act::Story(_) => {
                let i = if let Act::Story(i) = a {
                    i
                } else {
                    (k + 1) % 3
                };
                let Some(c) = Call::story(i) else {
                    return Go::Stay;
                };
                self.call = self.stations[i].as_ref().map_or(c, |s| s.call);
                self.message = None;
                self.page = Page::Desk;
            }
            Act::Compose => {
                self.page = Page::Compose;
                // Never reveal the author of an unsolved signal in the editor.
                self.draft = Call {
                    site: k,
                    array: (self.call.array + 1) % VARIANTS,
                    from: 0,
                };
                self.message = None;
            }
            Act::Array(i) if i < VARIANTS => {
                self.draft.array = i;
                self.message = None
            }
            Act::From(i) if i < 2 => {
                self.draft.from = i;
                self.message = None
            }
            Act::Array(_) | Act::From(_) => {}
            Act::Test | Act::Replay => {
                let c = if a == Act::Test {
                    self.draft
                } else {
                    self.call
                };
                if self.stations[k].as_mut().unwrap().start(c) {
                    self.call = c;
                    self.page = Page::Desk;
                    self.message = None;
                }
            }
            Act::Copy | Act::Share | Act::File => {
                let Some(file) = self.draft.save() else {
                    return Go::Stay;
                };
                let ok = match a {
                    Act::Share => cx
                        .host
                        .share("掌中无限 · 一信两城", &cx.host.link(&file.to_code())),
                    Act::File => cx.host.export("call.infinity", &file.encode()),
                    _ => cx.host.copy(&file.to_code()),
                };
                self.notify(if !ok {
                    "未能送出，请换一种方式。"
                } else if a == Act::Copy {
                    "已请求复制求救码"
                } else if a == Act::File {
                    "已请求导出题目"
                } else {
                    "已请求分享链接"
                });
            }
            Act::Wind => {
                let s = self.stations[k].as_ref().unwrap();
                if let Some(pair) = &s.crossings {
                    let sheet = crate::windpost::Street::pair(&s.pair, pair);
                    return Go::Push(Box::new(super::windpost::Letter::open(sheet, self.guest)));
                }
                self.notify("无法重建街道，可返回换信。");
            }
            Act::Seal => {
                if let Some(s) = self.stations[k].as_ref()
                    && s.delivered
                    && let Some(puzzle) = crate::seal::Seal::story(k)
                {
                    return Go::Push(Box::new(super::seal::Workshop::open(puzzle, self.guest)));
                }
            }
            Act::Bridge => {
                use super::play::{Origin, Play};
                let s = self.stations[k].as_ref().unwrap();
                if let Stage::Found(i) = s.dial.stage()
                    && let Some((level, route)) =
                        s.crossings.as_ref().and_then(|b| b.bridge(&s.pair, i))
                {
                    return Go::Push(Box::new(Play::new(level, Origin::Foldway(route))));
                }
                self.notify("无法重建街道，可返回换信。");
            }
            Act::Go => {
                let s = self.stations[k].as_ref().unwrap();
                if let Stage::Found(i) = s.dial.stage() {
                    if let Some(e) = Explore::rescue(s.pair.cities[i], &s.pair.names[i]) {
                        return Go::Push(Box::new(e));
                    }
                    self.notify("无法重建广场，可返回换信。");
                }
            }
            Act::Hint => {
                let s = self.stations[k].as_mut().unwrap();
                s.tip = (s.tip + 1).min(3);
                let msg = s.hint();
                self.notify(msg);
            }
            Act::Post(i) => {
                self.stations[k].as_mut().unwrap().dial.select(i);
                self.message = None;
            }
            Act::Mark | Act::Pick(_) => {
                let s = self.stations[k].as_mut().unwrap();
                let out = if let Act::Pick(i) = a {
                    s.dial.pick(i)
                } else {
                    s.dial.mark()
                };
                self.message = None;
                match out {
                    Outcome::Ignore => {}
                    Outcome::Noted(i) => {
                        Self::hit(cx, i);
                        let city = &s.pair.names[i];
                        let text = format!("记下了{city}。还有一个时刻也说得通。");
                        self.notify(text)
                    }
                    Outcome::Repeated => self.notify("这里记过了。找另一处过零点。"),
                    Outcome::Far => {
                        cx.play(Kind::Deny, 0.55, 1.);
                        self.notify("还差一点，移到四条线一起过零处。")
                    }
                    Outcome::Both => {
                        s.tip = 0;
                        Self::hit(cx, usize::from(s.dial.time() == s.dial.wave.roots[1].time));
                    }
                    Outcome::Ambiguous => self.notify("两城在本站同时到达。换一座听站。"),
                    Outcome::Miss => {
                        cx.play(Kind::Deny, 0.55, 1.);
                        self.notify("这座城的预报与实录不同，再核一次。")
                    }
                    Outcome::Found(_) => {
                        s.tip = 0;
                        cx.play(Kind::Goal, 0.62, 1.);
                        cx.host.buzz(26);
                    }
                }
            }
        }
        Go::Stay
    }
}
impl Screen for Receiver {
    fn name(&self) -> &'static str {
        "fix"
    }
    fn guest_attempt(&self) -> bool {
        self.guest
    }
    fn back(&mut self, _cx: &mut Cx, reply: &Reply) {
        if matches!(reply, Reply::Solved)
            && let Some(s) = self.stations[self.call.site].as_mut()
            && matches!(s.dial.stage(), Stage::Found(_))
        {
            s.delivered = true;
        }
    }
    fn done(&mut self, _cx: &mut Cx, id: u64, d: &mut Done) -> bool {
        if self.ticket.as_ref().is_none_or(|t| t.id != id) {
            return false;
        }
        let t = self.ticket.take().unwrap();
        let s = if let Done::Folk(h, _) = d {
            Pair::find(self.call.site, t.world, t.radius, h)
                .and_then(|p| Station::new(p, self.call, h))
        } else {
            None
        };
        self.failed = s.is_none();
        self.stations[self.call.site] = s;
        true
    }
    fn frame(&mut self, cx: &mut Cx) -> Go {
        self.prepare(cx);
        if self.post.is_some()
            && let Some(s) = &self.stations[self.call.site]
            && let Some(card) = self.post.as_ref()
        {
            if let Some(street) = &s.crossings
                && let Some(w) = card.unfold(crate::windpost::Street::pair(&s.pair, street))
            {
                return Go::Swap(Box::new(super::windpost::Letter::inbound(w)));
            }
            self.stations[self.call.site] = None;
            self.failed = true;
        }
        if let Some((_, seconds)) = &mut self.message {
            *seconds -= cx.dt;
            if *seconds <= 0. {
                self.message = None
            }
        }
        let a = self.panel(&mut cx.pen());
        let go = self.act(cx, a);
        cx.show(&[], Look::default(), false);
        go
    }
    fn peek(&self) -> String {
        let site = self.call.site;
        let guest = self.guest;
        let Some(s) = &self.stations[site] else {
            return format!(
                r#"{{"site":{site},"failed":{},"ready":false}}"#,
                self.failed
            );
        };
        let d = &s.dial;
        let w = &d.wave;
        let i = d.post();
        let times = w.four.map(|x| x.time * w.ms);
        let outcome = match d.stage() {
            Stage::Found(city) => city as i32,
            _ => -1,
        };
        let delivered = s.delivered;
        let msg = self.message.as_ref().map_or("", |p| p.0.as_str());
        format!(
            r#"{{"site":{site},"ready":true,"guest":{guest},"delivered":{delivered},"panel":"{:?}","cities":{:?},"four":{times:?},"fraction":{},"time":{},"errors":{:?},"angle":{},"aligned":{},"marked":{},"post":{i},"predictions":{:?},"actual":{},"land":{outcome},"tip":{},"note":{msg:?},"draft":[{},{}]}}"#,
            self.page,
            s.pair.names,
            d.time() / SPAN,
            d.time() * w.ms,
            w.offsets(d.time()),
            s.angle,
            d.near().is_some(),
            d.marked(),
            w.predictions(i).unwrap(),
            w.posts[i].tick,
            s.tip,
            self.draft.array,
            self.draft.from
        )
    }
}
