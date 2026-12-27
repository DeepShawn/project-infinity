//! Walk through the same worker boundary used on a living planet. Check
//! every displayed junction independently by stepping through source slots.
use super::{Notes, Report};
use crate::{
    app::work::{self, Done, Task},
    kin::{Reading, Search},
};
use inf_core::Codec;
use inf_life::fauna::{AGES, Fauna, ROLES, family::Origin};
use inf_universe::{rules::Rules, system::System};

fn sample(n: &mut Notes) -> Option<()> {
    let land = (0..5000).find_map(|k| {
        let sys = System::new(k, &Rules::home());
        Some(sys.planets[sys.garden()?].land.clone())
    })?;
    let f = Fauna::of(&land, 1., &[]);
    let mut total = 0;
    let mut hidden = 0;
    let mut longest = 0;
    let mut mutations = 0;
    let mut curves: [Vec<[f64; 2]>; 2] = Default::default();
    for i in 0..ROLES.len() {
        let origin = Origin::at(land.seed, &f, i)?;
        let answer = work::run_bytes(&Task::Kin(origin).to_bytes());
        let Done::Kin(family) = Done::from_bytes(&answer).ok()? else {
            return None;
        };
        n.must(family.confirms(land.seed, &f));
        let mut q = Search::new(family);
        n.must(q.count() > 0);
        for k in 0..q.count() {
            let mut first = None;
            let mut latest = None;
            for age in (0..AGES).rev() {
                q.seek(age);
                let [a, b] = q.view();
                n.h.bytes(&[a.slot, b.slot, a.changed as u8, b.changed as u8]);
                mutations += a.changed as usize + b.changed as usize;
                if i == 0 && k == 0 {
                    for (curve, slot) in curves.iter_mut().zip([a.slot, b.slot]) {
                        curve.push([(age + 1) as f64, (slot + 1) as f64]);
                    }
                }
                if a.slot != b.slot {
                    latest.get_or_insert(age);
                } else if latest.is_some() {
                    n.must(a.body == b.body);
                    first.get_or_insert(age);
                }
            }
            let pair = q.pair()?;
            let when = first?;
            n.must(pair.join.apart == latest? && pair.join.together == when);
            q.seek(when + 1);
            n.must(q.mark() == Some(Reading::Separate) && q.ancestor().is_none());
            q.seek(when);
            n.must(q.mark() == Some(Reading::Found));
            let ancestor = q.ancestor()?;
            let (form, worth) = f.return_shape(i, ancestor.body)?;
            n.h.f64s(&ancestor.body.0)
                .f64s(&[form.mass, form.leg, worth.speed]);
            n.must(form.mass > 0. && form.leg > 0. && worth.speed.is_finite());
            if !ancestor.winner {
                hidden += 1
            }
            longest = longest.max(latest? - when);
            total += 1;
            q.select(1)
        }
    }
    for curve in &mut curves {
        curve.reverse()
    }
    let [left, right] = curves;
    n.must(total > 0 && hidden > 0 && mutations > 0 && longest > 0)
        .fact("可以寻找", format!("五类动物中 {total} 对参数"))
        .fact("共同来源", format!("其中 {hidden} 次重逢在当世优胜者之外"))
        .fact("最长分离", format!("{longest} 世"))
        .fact(
            "图中",
            "群居动物的头部和耳长。两线交于同一编号才是同一个体。",
        );
    n.plot(
        "世代",
        "候选编号",
        false,
        vec![("头部", left, false), ("耳长", right, false)],
    );
    Some(())
}

pub(super) fn trial() -> Report {
    let mut n = Notes::new();
    if sample(&mut n).is_none() {
        n.must(false).fact("复算中断", "未找到对应的亲缘链");
    }
    n.done()
}

#[test]
fn sources_are_not_necessarily_the_best() {
    let r = trial();
    eprintln!("kin {:016x} {:?}", r.hash, r.facts);
    assert!(r.ok);
    let p = r.plot.unwrap();
    assert!(p.lines.iter().all(|l| l.1.len() == AGES));
    for i in 0..AGES {
        let same = p.lines[0].1[i][1] == p.lines[1].1[i][1];
        if i == AGES - 1 || i == 26 {
            assert!(same);
        }
        if (27..=32).contains(&i) {
            assert!(!same);
        }
    }
}
