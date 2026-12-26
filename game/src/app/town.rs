//! A road from the meadow, and what can be touched when walking along it.

use super::{explore::Explore, pen::*, touch::id};
use crate::explore::{
    Stage, folk,
    town::{Subject, Visit},
};
use inf_audio::Kind;
use inf_core::V3;
use inf_life::{
    folk::{AGES, History, Kind as Event, STEP, of as craft},
    town::{House, Town},
};
use inf_renderer::Align;
use inf_universe::names;

fn building(house: House) -> (&'static str, &'static str) {
    match house {
        House::Fire => ("火塘", "谁要去很远的地方，就从这里借一粒火。"),
        House::Well => ("水井", "清晨，人们在这里汲水，也在这里交换消息。"),
        House::Stele => ("石碑", "这里的人把规矩刻在石头上。过路的人停下来，一行一行地读。"),
        House::Shrine => ("望天塔", "塔尖朝着天外。建塔的人相信，那里有谁在看着。"),
        House::Orrery => ("星仪", "他们把一片天空搬到了广场上，试着在白天也看清群星的路。"),
        House::Hut => ("草庐", "他们把枝条弯成屋顶，夜里把火种护在怀里。"),
        House::Farm => ("农舍", "屋檐下藏着下一季的种子。"),
        House::Shop => ("集市", "赶集的人循着大路进城，把一路的见闻也带了来。"),
        House::Hall => ("议事厅", "门开着的时候，人人都能听见楼上的争论。"),
        House::Kiln => ("陶窑", "同样的泥土，在这里过一遍火，就能盛住水。"),
        House::Mill => ("工场", "蒸汽推着活塞，活塞推着轮子。整座城听见了同一个节拍。"),
        House::Block => ("楼房", "一层又一层人家，共用一小块土地，各自点着灯。"),
        House::Spire => ("云楼", "站在最高的窗边，能看见从前整座城的轮廓。"),
        House::Ruin => ("旧址", "墙只剩下半截，街道还记得它通往哪儿。"),
        House::Lamp => ("街灯", "有了电，他们把白天延长到了夜里。"),
    }
}

// The words in quotation marks belong to a local inhabitant. The date and
// census beside them always come from the chronicle itself.
fn resident(t: &Town, seed: u64) -> (String, String) {
    let mut work = vec![("旅人", "我走过一条路，走到尽头，才发现它是圆的。")];
    for (skill, who, line) in [
        (craft::FARM, "农人", "我把最饱满的那一把种子留给明年。"),
        (craft::POTS, "陶工", "从河里取一块泥，过一遍火，再用它去河里取水。"),
        (craft::SCRIPT, "书记", "写下一个名字，人就能活得比自己久。"),
        (craft::IRON, "铁匠", "你听见的每一下锤声，都会留在刀刃里。"),
        (craft::PAPER, "抄书人", "看，这张纸比一片叶子还轻，却装得下一座城。"),
        (craft::LENS, "观星人", "我把镜片对准天外时，天外也有谁在看我吗？"),
        (craft::SPARK, "点灯人", "我喜欢黄昏。整条街的星星都从手里亮起来。"),
        (craft::SPACE, "航行员", "从天上看，连我们走了一生的这条街也找不到了。"),
    ] {
        if t.has(skill) {
            work.push((who, line))
        }
    }
    let (who, line) = work[(seed % work.len() as u64) as usize];
    (format!("{} · {who}", names::word(t.seed, seed)), format!("「{line}」"))
}

fn entry(v: &Visit, h: &History, which: Subject) -> Option<(String, String, Option<u16>)> {
    let t = &v.plan;
    if let Subject::Person(seed) = which {
        v.walkers.iter().find(|w| w.seed == seed)?;
        let (title, text) = resident(t, seed);
        return Some((title, text, t.first));
    }
    let Subject::Building(i) = which else { return None };
    let house = t.plots.get(i)?.house;
    let (name, mut text) = building(house);
    if i == 0
        && let Some((s, _)) = t.wonder
        && let Some(event) = h.events.iter().find(|e| e.place as usize == v.place && e.step == s && e.kind == Event::Wonder)
    {
        return Some((name.into(), format!("{} 年，{}", s as u32 * STEP as u32, h.tell(event)), Some(s)));
    }
    if house == House::Ruin
        && let Some(s) = t.deserted
    {
        return Some((name.into(), format!("{} 年的记录里，这一带已没有人居住。", s as u32 * STEP as u32), t.first));
    }
    if house == House::Stele && !t.has(craft::LAW) {
        text = "有些字已经磨平了。"
    }
    Some((name.into(), text.into(), t.first))
}

impl Explore {
    pub(super) fn here_in_town(&self) -> Option<usize> {
        self.c
            .wild
            .town
            .as_ref()
            .filter(|v| self.stage == Stage::Ground && !self.riding() && v.nearby_eye(&self.x))
            .map(|v| v.place)
    }
    pub(super) fn town_name(&self) -> Option<(String, String)> {
        let place = self.here_in_town()?;
        let h = self.c.folk.tale.as_ref()?;
        let t = &self.c.wild.town.as_ref()?.plan;
        let now = History::step(self.c.folk.year()) as f64 * STEP;
        let v = if t.deserted.is_some() {
            "遗址".into()
        } else if t.first.is_none() {
            "尚无人定居".into()
        } else {
            format!("{}时代 · 全境 {}", AGES[t.age], folk::people(t.population))
        };
        Some((h.city(place), format!("{now:.0} 年 · {v}")))
    }
    pub(super) fn arrive_at(&mut self, i: usize) {
        let Some(p) = self.c.folk.tale.as_ref().and_then(|t| t.places.get(i)) else { return };
        self.way = None;
        self.pet = None;
        self.subject = None;
        self.x.visit(p.dir, p.seed, self.tan[0].min(self.tan[1]));
        self.dial.close();
    }
    pub(super) fn touch_street(&mut self, ray: V3, slack: f64, animal: Option<usize>) -> bool {
        if self.here_in_town().is_none() {
            return false;
        }
        let Some((which, d)) = self.c.wild.town.as_ref().and_then(|v| v.pick(self.x.land_eye(), ray, slack)) else {
            return false;
        };
        if let Some(i) = animal
            && self.c.beasts.seen.iter().any(|(j, c, r)| *j == i && c.len() - r < d)
        {
            return false;
        }
        self.subject = Some(which);
        self.x.goal = None;
        self.pet = None;
        true
    }
    pub(super) fn street(&mut self, p: &mut Pen) -> Option<crate::draft::Plan> {
        if self.stage != Stage::Ground
            || self.riding()
            || self.pet.is_some()
            || self.dial.open
            || self.x.landing
            || self.x.lg < 0.0
        {
            self.subject = None;
            return None;
        }
        if self.dial.room > 0.0 {
            return None;
        }
        let (Some(v), Some(h)) = (&self.c.wild.town, &self.c.folk.tale) else {
            self.subject = None;
            return None;
        };
        let u = p.u;
        let [sl, st, sr, sb] = p.safe;
        let here = v.nearby_eye(&self.x);
        if !here {
            self.subject = None
        }
        let eye = 0.5 * (sl + p.w - sr);
        if let Some((title, text, year)) = self.subject.and_then(|s| entry(v, h, s)) {
            let w = (p.w - sl - sr - 28.0 * u).min(352.0 * u);
            let x = eye - w * 0.5;
            let lines = p.lines(&text, 13.5 * u, w - 38.0 * u);
            let deep = (100.0 + 20.0 * lines as f32) * u;
            let y = p.h - sb - 64.0 * u - deep;
            p.touch.area(id("street-card"), x, y, w, deep);
            p.ui.shade(x - 2.0 * u, y, w + 4.0 * u, deep + 3.0 * u, 15.0 * u, 15.0 * u, of(INK, 0.55));
            p.ui.grad(x, y, w, deep, 13.0 * u, of([0.065, 0.077, 0.105], 0.91), of(INK, 0.94));
            p.ui.stroke(x, y, w, deep, 13.0 * u, 1.0, of(BRASS, 0.42));
            p.spaced(x + 18.0 * u, y + 29.0 * u, 17.0 * u, 0.1, &title, Align::Left, of(BRASS, 1.0));
            p.para(x + 18.0 * u, y + 54.0 * u, w - 38.0 * u, 13.5 * u, 1.46, &text, Align::Left, of(IVORY, 0.92));
            let base = y + deep - 43.0 * u;
            let close = p.orb(id("street-close"), x + w - 24.0 * u, y + 24.0 * u, 12.0 * u, Icon::Close, 0.0).clicked;
            if matches!(self.subject, Some(Subject::Building(_)))
                && !self.c.folk.waits()
                && p.pill(id("imprint"), x + w - 136.0 * u, y + 10.0 * u, 86.0 * u, 27.0 * u, "拓成谜题", false)
            {
                let f = &self.c.folk;
                let dawn = Town::at(h, v.place, v.plan.first.unwrap_or(0) as f64 * STEP)?;
                let later = if f.can_switch() {
                    Town::at(f.before.as_deref()?, v.place, f.year())?
                } else {
                    Town::at(h, v.place, (inf_life::folk::STEPS - 1) as f64 * STEP)?
                };
                p.play(Kind::Choose, 0.8, 0.72);
                return Some(crate::draft::Plan::rubbing(&h.city(v.place), [&dawn, &v.plan, &later]));
            }
            let read = p.pill(id("street-record"), x + w - 111.0 * u, base, 94.0 * u, 29.0 * u, "读城史", true);
            let jump = year.filter(|&s| {
                p.pill(
                    id("street-year"),
                    x + 17.0 * u,
                    base,
                    119.0 * u,
                    29.0 * u,
                    &format!("回到 {} 年", s as u32 * STEP as u32),
                    false,
                )
            });
            if close || read || jump.is_some() {
                self.subject = None
            }
            if read || jump.is_some() {
                if let Some(s) = jump {
                    self.c.folk.go(s as f64 * STEP)
                }
                self.dial.begin();
            }
            return None;
        }
        self.subject = None;
        if self.x.goal.is_some() || self.x.lg > 3.2 {
            return None;
        }
        let distance = v.distance(&self.x);
        let label = if here {
            "城 史".into()
        } else if distance < 1900.0 && v.plan.first.is_some() {
            format!("往{} · {:.0} 米", h.city(v.place), distance)
        } else {
            return None;
        };
        let width = if here { 78.0 } else { 153.0 } * u;
        if p.pill(
            id(if here { "city-record" } else { "city-road" }),
            eye - width * 0.5,
            st + 81.0 * u,
            width,
            28.0 * u,
            &label,
            false,
        ) {
            if here {
                self.dial.begin()
            } else {
                self.arrive_at(v.place)
            }
            p.play(Kind::Choose, 0.6, 1.06);
        }
        None
    }
}
