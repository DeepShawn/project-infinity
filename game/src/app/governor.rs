//! Match the view to the device without changing a saved preference.
//! Rendering pressure is measured in foreground frames. A dismissed call,
//! wizard or graphics restart should not be counted as evidence of a slow GPU.

use super::Caps;
use inf_core::clock::FrameStats;
use inf_renderer::{Gpu, Quality};

pub const TIERS: [Quality; 4] = [
    Quality::LOW,
    Quality::NORMAL,
    Quality::ULTRA,
    Quality::EXTREME,
];
pub const TIER_NAMES: [&str; 4] = ["省电", "标准", "精致", "极限"];

/// Signals available on a phone. No temperature in degrees is inferred.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum Power {
    #[default]
    Normal,
    Economise,
    Hot,
    Critical,
}

impl Power {
    pub fn from_level(level: u8) -> Self {
        match level {
            0 => Self::Normal,
            1 => Self::Economise,
            2 => Self::Hot,
            _ => Self::Critical,
        }
    }

    /// Minimum interval between pictures when the system asks for less work.
    pub fn fps(self) -> Option<u32> {
        match self {
            Self::Normal => None,
            Self::Economise | Self::Hot => Some(30),
            Self::Critical => Some(20),
        }
    }

    fn max_tier(self) -> usize {
        match self {
            Self::Normal => 3,
            Self::Economise => 1,
            Self::Hot | Self::Critical => 0,
        }
    }
}

pub struct Governor {
    stats: FrameStats,
    wait: f32,
    /// Current tier may be temporarily below the setting.
    pub tier: usize,
    pub auto: bool,
    start: usize,
    ceiling: usize,
    paper: bool,
    chosen: u8,
    scale: f32,
    good: f32,
    patience: f32,
    /// Milliseconds a frame may take.
    pub budget: f32,
    pub ms: f32,
    /// The most recent seven foreground intervals. A single pause must
    /// not enter the normal percentile estimator as a sustained overload.
    late: u8,
    power: Power,
    hold: f32,
    pub warnings: u32,
}

impl Governor {
    pub fn new(choice: u8, caps: &Caps, gpu: &Gpu) -> Self {
        let adapter = gpu.caps.name.to_lowercase();
        let software = [
            "swiftshader",
            "llvmpipe",
            "microsoft basic render",
            "lavapipe",
        ]
        .iter()
        .any(|name| adapter.contains(name));
        let weak = caps.memory > 0.0 && caps.memory < 4.0;
        let (start, ceiling) = if software || (caps.phone && weak) {
            (0, 0)
        } else if caps.phone {
            if gpu.caps.gl {
                (0, 1)
            } else {
                (1, if caps.memory >= 6.0 { 2 } else { 1 })
            }
        } else if gpu.caps.gl || weak {
            (1, 1)
        } else {
            (2, 2)
        };
        Self::build(choice, start, ceiling)
    }

    /// Keep the profile's preference, but neither pinning a tier nor
    /// cooling back down can raise the software scene's simulation cap.
    pub fn paper(choice: u8) -> Self {
        let mut g = Self::build(choice, 0, 0);
        g.paper = true;
        g.choose(choice);
        g
    }

    fn build(choice: u8, start: usize, ceiling: usize) -> Self {
        let mut s = Self {
            stats: FrameStats::default(),
            wait: 0.0,
            tier: start,
            auto: true,
            start,
            ceiling,
            chosen: 4,
            paper: false,
            scale: 1.0,
            good: 0.0,
            patience: 5.0,
            budget: 17.5,
            ms: 0.0,
            late: 0,
            power: Power::Normal,
            hold: 0.0,
            warnings: 0,
        };
        s.choose(choice);
        s.wait = 2.0;
        s
    }

    pub fn quality(&self) -> Quality {
        Quality {
            scale: self.scale,
            ..TIERS[self.tier]
        }
    }
    pub fn power(&self) -> Power {
        self.power
    }
    pub fn choice(&self) -> u8 {
        self.chosen
    }
    pub fn is_paper(&self) -> bool {
        self.paper
    }
    pub fn constrained(&self) -> bool {
        self.paper || self.hold > 0.0 || self.power != Power::Normal
    }

    fn max_tier(&self) -> usize {
        if self.paper || self.hold > 0.0 {
            return 0;
        }
        let target = if self.auto {
            self.ceiling
        } else {
            self.chosen as usize
        };
        target.min(self.power.max_tier())
    }

    fn max_scale(&self) -> f32 {
        if self.power == Power::Critical {
            0.55
        } else if self.hold > 0.0 || self.power == Power::Hot {
            0.75
        } else {
            1.0
        }
    }

    pub fn choose(&mut self, choice: u8) {
        self.chosen = choice.min(4);
        self.auto = choice >= 4;
        self.tier = if self.auto {
            self.start.min(self.max_tier())
        } else {
            self.max_tier()
        };
        self.scale = self.max_scale();
        self.patience = 5.0;
        self.reset();
    }

    /// OS signals can immediately lower the cap. Increasing it still requires
    /// fresh evidence of spare time, especially after memory pressure.
    fn restrict(&mut self) {
        self.tier = self.tier.min(self.max_tier());
        self.scale = self.scale.min(self.max_scale());
        self.reset();
    }

    pub fn thermal(&mut self, power: Power) {
        if self.power == power {
            return;
        }
        self.power = power;
        self.restrict();
    }

    pub fn memory_warning(&mut self) {
        self.warnings = self.warnings.saturating_add(1);
        self.hold = 60.0;
        self.restrict();
    }

    pub fn reset(&mut self) {
        self.stats.clear();
        self.good = 0.0;
        self.late = 0;
        self.wait = 1.2;
    }

    /// Returns true if the render settings changed.
    pub fn frame(&mut self, dt: f32) -> bool {
        if !dt.is_finite() || dt <= 0.0 {
            return false;
        }
        // A fluctuating 180/445 ms workload used to restart the emergency
        // counter on every other frame and starve the 40-sample estimator.
        // Keep the decision independent of the hiatus threshold. Consume
        // all seven bits on a decision, even at the resolution floor.
        self.late = ((self.late << 1) | u8::from(dt >= 0.100)) & 0x7f;
        if self.late.count_ones() >= 5 {
            self.late = 0;
            self.ms = dt * 1000.0;
            return self.lower(0.62);
        }
        if dt > 0.4 {
            return false;
        }
        self.hold = (self.hold - dt).max(0.0);
        self.wait -= dt;
        if self.wait > 0.0 {
            return false;
        }
        self.stats.push(dt * 1000.0);
        if self.stats.len() < 40 {
            return false;
        }
        let ms = self.stats.quantile(0.6);
        self.ms = ms;
        let mut limit = if self.tier == 0 {
            self.budget.max(34.0)
        } else {
            self.budget
        };
        if let Some(fps) = self.power.fps() {
            limit = limit.max(1000.0 / fps as f32)
        }
        if ms > limit * 1.18 {
            return self.lower((limit / ms).sqrt().clamp(0.8, 0.97));
        }
        let raising = self.scale >= self.max_scale();
        // A level change costs more than adding a few pixels. A 30 Hz phone
        // should be able to stay at a comfortable Low, without hunting.
        let healthy = if raising {
            self.budget * 1.05
        } else {
            limit * 1.05
        };
        if ms >= healthy || (raising && self.tier >= self.max_tier()) {
            self.good = 0.0;
            return false;
        }
        self.good += dt;
        if self.good
            < if raising {
                self.patience.max(16.0)
            } else {
                self.patience
            }
        {
            return false;
        }
        if raising {
            self.tier += 1;
            self.scale = 0.85;
        } else {
            self.scale = (self.scale * 1.08).min(self.max_scale());
        }
        self.reset();
        true
    }

    fn lower(&mut self, by: f32) -> bool {
        self.good = 0.0;
        if self.scale > 0.52 {
            self.scale = (self.scale * by).max(0.5);
            self.patience = (self.patience * 1.6).min(60.0);
            self.reset();
            self.wait = 0.3;
            return true;
        }
        if self.auto && self.tier > 0 {
            self.tier -= 1;
            self.scale = self.max_scale().min(0.85);
            self.reset();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn governor(tier: usize, auto: bool) -> Governor {
        let mut g = Governor::build(if auto { 4 } else { tier as u8 }, tier, tier);
        g.wait = 0.0;
        g
    }
    #[test]
    fn a_device_out_of_breath_gets_help() {
        // So slow that every frame could be an interruption.
        let mut g = governor(1, true);
        let changes = (0..40).filter(|_| g.frame(0.9)).count();
        assert!(
            changes >= 3 && g.tier == 0 && g.scale <= 0.86,
            "{changes} {} {}",
            g.tier,
            g.scale
        );
        // A real interruption changes nothing.
        let mut g = governor(1, true);
        for k in 0..30 {
            assert!(!g.frame(if k % 7 == 0 { 3.0 } else { 0.0166 }))
        }
        assert_eq!((g.tier, g.scale), (1, 1.0));
    }
    #[test]
    fn emergency_needs_five_independent_intervals_per_change() {
        // All orderings of seven intervals, plus an invalid sample between
        // each pair. No decrease can spend the same evidence twice.
        for mask in 0..128_u8 {
            let mut g = Governor::build(4, 1, 1);
            let mut hits = 0;
            for i in 0..7 {
                let bad = mask & (1 << i) != 0;
                hits += usize::from(bad);
                for dt in [0., -1., f32::NAN, f32::INFINITY] {
                    assert!(!g.frame(dt));
                }
                let before = g.quality().scale;
                let changed = g.frame(if bad {
                    if i % 2 == 0 { 0.180 } else { 0.445 }
                } else {
                    0.016
                });
                assert_eq!(changed, bad && hits == 5, "mask {mask} at {i}");
                assert_eq!(g.quality().scale, if hits >= 5 { 0.62 } else { before });
            }
            assert_eq!(g.tier, 1);
        }
        let mut g = Governor::build(4, 1, 1);
        for _ in 0..4 {
            assert!(!g.frame(0.100));
        }
        g.reset();
        for _ in 0..4 {
            assert!(!g.frame(0.420));
        }
        assert!(g.frame(0.100));
        for _ in 0..4 {
            assert!(!g.frame(0.445));
        }
        assert!(g.frame(0.180));
        assert_eq!(g.scale, 0.5);
    }
    #[test]
    fn a_sparse_slow_sample_expires_and_a_limit_is_respected() {
        let mut g = Governor::build(3, 2, 2);
        for i in 0..240 {
            assert!(!g.frame(if i % 2 == 0 { 0.410 } else { 0.016 }));
        }
        assert_eq!((g.tier, g.scale), (3, 1.));
        g.thermal(Power::Critical);
        for _ in 0..1000 {
            assert!(!g.frame(0.050));
        }
        assert_eq!((g.tier, g.scale), (0, 0.55));
        for _ in 0..60 {
            g.frame(0.125);
        }
        assert_eq!((g.tier, g.scale, g.choice()), (0, 0.5, 3));
        g.thermal(Power::Normal);
        for _ in 0..50000 {
            g.frame(0.016);
        }
        assert_eq!(g.quality(), Quality::EXTREME);
    }
    #[test]
    fn quality_follows_the_time_a_frame_takes() {
        let mut g = governor(2, false);
        for _ in 0..4000 {
            g.frame(0.040);
        }
        assert!(
            g.tier == 2 && g.scale < 0.55,
            "who chose a level keeps it, with fewer pixels: {}",
            g.scale
        );
        for _ in 0..40000 {
            g.frame(0.0166);
        }
        assert_eq!(g.scale, 1.0, "and gets them back");
    }
    #[test]
    fn pressure_is_temporary_and_never_rewrites_preferences() {
        let mut g = governor(3, false);
        g.memory_warning();
        for t in 0..3500 {
            if t == 1200 {
                g.memory_warning()
            }
            g.frame(1.0 / 60.0);
            assert!(g.tier == 0 && g.scale <= 0.75);
        }
        assert_eq!(g.warnings, 2);
        assert_eq!((g.choice(), g.auto), (3, false));
        assert!(!g.frame(180.0));
        assert_eq!(g.tier, 0, "background time must not cool a game");
        let mut tier = 0;
        for _ in 0..20_000 {
            g.frame(1.0 / 60.0);
            assert!(g.tier >= tier && g.tier <= tier + 1);
            tier = g.tier;
        }
        assert_eq!(g.quality(), Quality::EXTREME);
    }

    #[test]
    fn thermal_limits_survive_manual_switches_and_memory_release() {
        let mut g = governor(2, true);
        g.thermal(Power::Economise);
        assert_eq!(g.tier, 1);
        g.choose(3);
        assert_eq!(g.tier, 1);
        g.memory_warning();
        g.thermal(Power::Critical);
        for _ in 0..6000 {
            g.frame(0.05);
        }
        assert_eq!((g.tier, g.scale), (0, 0.55));
        g.thermal(Power::Hot);
        assert_eq!(g.tier, 0);
        g.thermal(Power::Normal);
        assert_eq!(g.tier, 0);
        for _ in 0..24000 {
            g.frame(0.016);
        }
        assert_eq!(g.tier, 3);
        g.choose(4);
        assert_eq!(g.tier, 2, "auto returns to the device estimate");
    }

    #[test]
    fn software_stays_small_but_never_erases_the_requested_preset() {
        let mut g = Governor::paper(3);
        for choice in [4, 2, 0, 1, 3] {
            g.choose(choice);
            g.thermal(Power::Critical);
            g.memory_warning();
            assert!(g.scale <= 0.55);
            g.thermal(Power::Normal);
            for _ in 0..24000 {
                g.frame(0.016);
            }
            assert!(g.is_paper() && g.constrained());
            assert_eq!((g.tier, g.choice(), g.auto), (0, choice, choice == 4));
            assert!(g.scale <= 1.);
        }
    }

    #[test]
    fn a_thirty_hz_panel_does_not_hunt() {
        let mut g = Governor::build(4, 0, 1);
        for _ in 0..6000 {
            assert!(!g.frame(1.0 / 30.0))
        }
        for _ in 0..8000 {
            g.frame(1.0 / 60.0);
        }
        assert_eq!(g.tier, 1);
        for _ in 0..1200 {
            g.frame(0.048);
        }
        assert_eq!(g.tier, 0);
        for _ in 0..60_000 {
            g.frame(1.0 / 60.0);
        }
        assert_eq!(g.tier, 1);
    }
}
