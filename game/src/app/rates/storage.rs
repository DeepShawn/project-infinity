//! Kept on the device, outside a journey. Only aggregate data from completed
//! seconds can be restored. The recording switch is deliberately not persisted.
use inf_core::{
    Reader, Writer,
    cadence::{HORIZON, Log, Sample, Second},
    save::{Kind, Save, tag},
};
use std::collections::VecDeque;
use std::fmt::Write as _;
const LIMIT: usize = 128 * 1024;
const RECORD: &[u8; 4] = b"PACE";
const VERSION: u8 = 1;

// Indices are on disk. Extend at the end only. No adapter strings or inputs.
pub(super) const SCENES: &[(&str, &str)] = &[
    ("other", "其他"),
    ("home", "首页"),
    ("sandbox", "沙盒"),
    ("explore", "探索"),
    ("chamber", "房间"),
    ("atlas", "星盘"),
    ("fix", "一信两城"),
    ("seal", "四维翻印"),
    ("studio", "工坊"),
    ("letter", "来信"),
    ("journey", "旅程"),
    ("meridian", "第七星"),
    ("narrows", "引力渡口"),
    ("dark-star", "暗星天平"),
    ("caustic", "一星五影"),
    ("twins", "双生星港"),
    ("righting", "无火转身"),
    ("returning", "先到的我"),
    ("imprint", "四维拓印"),
    ("kin", "一身两祖"),
    ("umbra", "三城同刻"),
    ("harbor", "渡星"),
    ("postlight", "光行时邮局"),
    ("sling", "一箭双界"),
    ("beacon", "潮汐信标"),
    ("axiom", "世界校样"),
    ("loom", "折光工坊"),
    ("sonar", "叩门"),
    ("bezel", "归光钟"),
    ("braid", "同一刻"),
    ("undertow", "逆潮"),
    ("ripple", "相位海"),
    ("reef", "绘海"),
    ("relay", "中转"),
    ("infall", "星河溯源"),
    ("windpost", "风写回信"),
    ("inkwalk", "画中迷城"),
];
pub(super) const API: &[&str] = &[
    "Other",
    "Gl",
    "Vulkan",
    "Metal",
    "Dx12",
    "BrowserWebGpu",
    "Canvas2D",
    "softbuffer",
];
pub(super) const POWER: &[&str] = &["normal", "economise", "hot", "critical"];
pub(super) const TIERS: &[&str] = &["low", "normal", "ultra", "extreme"];

pub(super) fn pack(log: &Log) -> Vec<u8> {
    let mut w = Writer::new();
    w.u8(VERSION);
    w.uint(log.elapsed_us() / 1_000_000);
    w.uint(log.seconds().len() as u64);
    for s in log.seconds() {
        let p = s.last;
        for v in [p.scene, p.backend, p.quality, p.pressure] {
            w.u8(v)
        }
        w.uint(p.width as u64);
        w.uint(p.height as u64);
        w.uint(s.worst_us);
        for v in [s.frames, s.slow, s.same_clock, s.tier_changes, s.alerts] {
            w.uint(v as u64)
        }
    }
    let mut save = Save::new(Kind::Replay);
    save.chunks.push((tag(RECORD), w.buf));
    save.encode()
}
fn unpack_chunk(bytes: &[u8]) -> Option<Log> {
    let mut r = Reader::new(bytes);
    if r.u8().ok()? != VERSION {
        return None;
    }
    let end = r.uint().ok()?;
    let n = r.uint().ok()?;
    if n == 0 || n != end.min(HORIZON as u64) {
        return None;
    }
    let mut rows = VecDeque::with_capacity(n as usize);
    for _ in 0..n {
        let last = Sample {
            scene: r.u8().ok()?,
            backend: r.u8().ok()?,
            quality: r.u8().ok()?,
            pressure: r.u8().ok()?,
            width: r.uint().ok()?.try_into().ok()?,
            height: r.uint().ok()?.try_into().ok()?,
        };
        if last.scene as usize >= SCENES.len()
            || last.backend as usize >= API.len()
            || last.quality as usize >= TIERS.len()
            || last.pressure as usize >= POWER.len()
            || last.width == 0
            || last.height == 0
        {
            return None;
        }
        rows.push_back(Second {
            last,
            worst_us: r.uint().ok()?,
            frames: r.uint().ok()?.try_into().ok()?,
            slow: r.uint().ok()?.try_into().ok()?,
            same_clock: r.uint().ok()?.try_into().ok()?,
            tier_changes: r.uint().ok()?.try_into().ok()?,
            alerts: r.uint().ok()?.try_into().ok()?,
        });
    }
    if r.left() != 0 {
        return None;
    }
    Log::from_completed(end, rows)
}
pub(super) fn unpack(bytes: &[u8]) -> Option<Log> {
    if bytes.len() > LIMIT {
        return None;
    }
    let s = Save::bounded(bytes, &[], LIMIT).ok()?;
    if s.kind != Kind::Replay || s.chunks.len() != 1 {
        return None;
    }
    unpack_chunk(s.raw(RECORD)?)
}

pub(super) fn csv(log: &Log) -> String {
    let mut out = String::from(
        "active_second,frames,worst_interval_us,over_100ms,same_clock,tier_changes,memory_alerts,last_scene,backend,tier,power,scene_width,scene_height\r\n",
    );
    let start = log.elapsed_us() / 1_000_000 - log.seconds().len() as u64;
    for (i, s) in log.seconds().iter().enumerate() {
        let p = s.last;
        let _ = write!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{}\r\n",
            start + i as u64 + 1,
            s.frames,
            s.worst_us,
            s.slow,
            s.same_clock,
            s.tier_changes,
            s.alerts,
            SCENES[p.scene as usize].0,
            API[p.backend as usize],
            TIERS[p.quality as usize],
            POWER[p.pressure as usize],
            p.width,
            p.height
        );
    }
    out
}
