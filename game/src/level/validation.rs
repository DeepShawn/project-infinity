//! Validation runs before allocating solids, spawning actors or starting a script.
//! It says nothing about the existence of a solution.
use super::*;

fn rotation(m: &M4) -> bool {
    (0..4).all(|i| (0..4).all(|j| (m.c[i].dot(m.c[j]) - if i == j { 1.0 } else { 0.0 }).abs() < 1e-3)) && m.det() > 0.0
}

impl Level {
    /// Why a level made elsewhere cannot be played, or `None` if it can.
    pub fn fault(&self) -> Option<&'static str> {
        let n = self.places.len();
        if !(1..=64).contains(&n) {
            return Some("空间数量不对");
        }
        if self.blocks.len() > 2000
            || self.things.len() > 200
            || self.portals.len() > 64
            || self.doors.len() > 64
            || self.plates.len() > 64
            || self.levers.len() > 64
            || self.panes.len() > 64
            || self.lasers.len() > 16
            || self.sensors.len() > 32
            || self.pulses.len() > 32
            || self.notes.len() > 200
            || self.script.len() > 20_000
            || self.name.len() > 256
            || self.intro.len() > 4096
            || !(1..=16).contains(&self.lives)
        {
            return Some("内容太多");
        }
        let point = |s: u16, p: V4| (s as usize) < n && p.len() < 1e4;
        let solid = |s: u16, p: V4, h: V4| point(s, p) && (0..4).all(|k| h[k] > 1e-3 && h[k] < 1e3);
        if !self.places.iter().all(|p| (p.up.len() - 1.0).abs() < 1e-3 && p.g.abs() < 200.0) {
            return Some("重力不合法");
        }
        let l = self.laws;
        if !(l.g.abs() <= 100.0
            && (0.0..=100.0).contains(&l.grip)
            && (0.0..=100.0).contains(&l.air)
            && (0.0..=1e10).contains(&l.light)
            && (0.0..=100.0).contains(&l.pace)
            && (0.0..=10.0).contains(&l.bounce))
        {
            return Some("定律超出范围");
        }
        let a = self.start;
        let b = self.goal;
        if !(point(a.space, a.pos)
            && a.yaw.abs() < 1e6
            && a.size > 0.02
            && a.size < 50.0
            && point(b.space, b.pos)
            && b.reach > 0.0
            && b.reach < 1e3)
        {
            return Some("起点或终点不合法");
        }
        if !self.blocks.iter().chain(&self.panes).all(|b| solid(b.space, b.center, b.half) && b.rot.as_ref().is_none_or(rotation))
        {
            return Some("方块超出范围");
        }
        if !self.things.iter().all(|t| {
            point(t.space, t.pos)
                && (0..4).all(|k| t.half[k] > 0.01 && t.half[k] < 20.0)
                && t.mass > 0.01
                && t.mass < 1e5
                && t.rot.as_ref().is_none_or(rotation)
                && (0.0..=100.0).contains(&t.friction)
                && (0.0..=10.0).contains(&t.bounce)
        }) {
            return Some("物体不合法");
        }
        for (i, p) in self.portals.iter().enumerate() {
            let g = &p.gate;
            let pair = |j: u16| self.portals.get(j as usize).filter(|_| j as usize != i);
            if !(point(g.space, g.pos)
                && rotation(&g.rot)
                && [g.half.x, g.half.y, g.half.z].into_iter().all(|d| d > 0.05 && d < 1e3)
                && g.link.is_none_or(|j| pair(j).is_some_and(|q| q.gate.link == Some(i as u16)))
                && p.rift.is_none_or(|j| pair(j).is_some_and(|q| q.rift == Some(i as u16))))
            {
                return Some("传送门不合法");
            }
        }
        if crate::chime::Score::parse(self).is_none() {
            return Some("合唱时钟定义无效");
        }
        if crate::survey::stations(self).is_none() {
            return Some("量尺测站定义无效");
        }
        let sig = self
            .plates
            .iter()
            .map(|p| p.signal)
            .chain(self.levers.iter().map(|p| p.signal))
            .chain(self.sensors.iter().map(|p| p.signal))
            .chain(self.pulses.iter().map(|p| p.signal))
            .chain(self.levers.iter().filter_map(|p| p.lock));
        if sig.into_iter().any(|s| s >= 64) {
            return Some("信号编号超出范围");
        }
        if !self.levers.iter().all(|p| solid(p.space, p.center, p.half))
            || !self.sensors.iter().all(|p| solid(p.space, p.center, p.half))
            || !self.plates.iter().all(|p| solid(p.space, p.center, p.half) && (0.0..1e8).contains(&p.needs))
            || !self
                .doors
                .iter()
                .all(|d| solid(d.space, d.center, d.half) && d.slide.len() < 1e3 && (0.0..1e3).contains(&d.speed))
            || !self.lasers.iter().all(|p| point(p.space, p.pos) && (p.dir.len() - 1.0).abs() < 1e-3)
            || !self
                .pulses
                .iter()
                .all(|p| (1e-5..=1e6).contains(&p.every) && (0.0..=p.every).contains(&p.on) && p.shift.abs() <= 1e6)
            || !self.notes.iter().all(|p| point(p.space, p.pos) && (0.0..1e3).contains(&p.reach) && p.text.len() <= 4096)
        {
            return Some("机关超出范围");
        }
        // A legal input count does not bound the number of pieces after cutting openings.
        if !self.portals.is_empty() && Built::pieces(self, 8192).is_none() {
            return Some("切分后的方块太多");
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_whole_campaign_is_portable() {
        for s in crate::levels::STAGES {
            assert_eq!(crate::levels::build(s).fault(), None, "{}", s.id)
        }
    }
    #[test]
    fn rejects_invalid_spaces_signals_and_non_finite_transforms() {
        let base = crate::draft::Plan::example(3).level().unwrap();
        let mut l = base.clone();
        l.doors[0].space = 1;
        assert!(l.fault().is_some());
        let mut l = base.clone();
        l.plates[0].half.w = f64::NAN;
        assert!(l.fault().is_some());
        let mut l = base.clone();
        l.start.yaw = f64::INFINITY;
        assert!(l.fault().is_some());
        let mut l = base.clone();
        l.goal.reach = f64::NAN;
        assert!(l.fault().is_some());
        let mut l = base.clone();
        l.levers.push(Lever { space: 0, center: V4::ZERO, half: v4(1.0, 1.0, 1.0, FAR), signal: 0, once: false, lock: Some(64) });
        assert!(l.fault().is_some());
        let mut l = base.clone();
        l.pulses.push(Pulse { signal: 3, every: 0.0, on: 1.0, shift: 0.0 });
        assert!(l.fault().is_some());
        let mut l = base.clone();
        l.laws.light = f64::NAN;
        assert!(l.fault().is_some());
        let mut l = base;
        l.blocks[0].rot = Some(M4 { c: [V4::ZERO; 4] });
        assert!(l.fault().is_some());
        let mut l = crate::draft::Plan::example(2).level().unwrap();
        l.portals[0].gate.half.z = 0.0;
        assert!(l.fault().is_some())
    }
    #[test]
    fn a_too_intricate_room_is_rejected_before_building() {
        let mut l = Level::new("切分");
        for _ in 0..1500 {
            l.block4(0, v4(-9.0, -9.0, -9.0, -9.0), v4(9.0, 9.0, 9.0, 9.0), Stuff::Ivory);
        }
        let gate = l.gate(0, V4::ZERO, V4::Z, 1.8, 2.8, 0, false);
        l.portals[gate as usize].gate.half.z = 1.0;
        assert_eq!(l.fault(), Some("切分后的方块太多"));
    }
}
