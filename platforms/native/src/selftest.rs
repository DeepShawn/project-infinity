//! Proves on the machine at hand that the engine works: every experiment of the laboratory has to
//! give the same number as everywhere else, and every kind of graphics has to draw real pictures of
//! the real game. The report is meant to be read by people and compared by programs.

use crate::{host::{memory, png}, shell::{FONT, kinds}};
use inf_game::{app::{App, Caps, Quiet}, lab};
use inf_renderer::{Gpu, wgpu::{DeviceType, Instance, InstanceDescriptor, PollType}};
use std::{fmt::Write, path::Path, time::Instant};

mod notebook;

pub fn version() -> String { format!("掌中无限 {}（{} {}，{}）", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH, option_env!("INFINITY_BUILD").unwrap_or("本地构建")) }
/// Size of the pictures.
const W: u32 = 960;
const H: u32 = 540;

/// Whether something can be seen: how much brightness varies, and how many colours there are.
fn alive(px: &[u8]) -> (f64, usize) {
    let mut seen = vec![false; 1 << 15];
    let (mut s, mut q, mut n) = (0.0f64, 0.0f64, 0.0f64);
    for p in px.chunks_exact(4) {
        let l = 0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64;
        (s, q, n) = (s + l, q + l * l, n + 1.0);
        seen[(p[0] as usize >> 3) << 10 | (p[1] as usize >> 3) << 5 | p[2] as usize >> 3] = true;
    }
    ((q / n - (s / n).powi(2)).max(0.0).sqrt(), seen.iter().filter(|s| **s).count())
}

/// Opens the views of the laboratory in the whole game, as if someone had sent them.
fn pictures(gpu: Gpu, tag: &str, dir: &Path, note: &mut String) -> Result<bool, String> {
    let mut app = App::new(gpu, FONT, Box::new(Quiet { caps: Caps { platform: "selftest".into(), mouse: true, ..Caps::default() }, ..Quiet::default() }))?;
    app.resize(W as f32, H as f32, 1.0, [0.0; 4]);
    let canvas = app.r.hardware().expect("native device").gpu.canvas();
    app.out = Some(canvas.create_view(&Default::default()));
    let mut all = true;
    for (i, (name, screen, code)) in lab::views().into_iter().enumerate() {
        if !code.is_empty() {
            if !app.link(&code) { return Err(format!("{name} 打不开")) }
            for _ in 0..120 { app.live(1.0 / 30.0); if app.screen() == screen { break } }
        }
        // Lands and webs grow while time passes.
        for _ in 0..150 { app.live(1.0 / 30.0) }
        if let Some(control) = lab::ready(name) {
            for _ in 0..240 { if app.spot(control).is_some() { break } app.live(1.0 / 30.0) }
            if app.spot(control).is_none() { return Err(format!("{name} 没有等到 {control}")) }
        }
        for _ in 0..4 { app.frame(1.0 / 60.0) }
        let wait = |a: &App| a.r.hardware().expect("native device").gpu.device.poll(PollType::wait_indefinitely()).map_err(|e| e.to_string());
        wait(&app)?;
        let (from, mut n) = (Instant::now(), 0);
        while n < 60 && (n < 3 || from.elapsed().as_secs_f32() < 1.5) { app.gov.reset(); app.frame(1.0 / 60.0); wait(&app)?; n += 1 }
        let ms = from.elapsed().as_secs_f64() * 1000.0 / n as f64;
        let px = app.r.hardware().expect("native device").gpu.read(&canvas);
        let (spread, colours) = alive(&px);
        let (lens_bytes, lens_idle) = app.r.lens_copy();
        let (lens_w, lens_h) = app.r.lens_size();
        if lab::ready(name) == Some("photon-clock") {
            if lens_bytes == 0 || lens_idle != 0 { return Err(format!("{name} 没有活跃的透镜副本")) }
            log::info!("{name} 持有透镜副本 {lens_bytes} 字节");
        }
        let ok = app.screen() == screen && spread > 5.0 && colours > 60;
        all &= ok;
        let file = format!("{tag}-{i}.png");
        std::fs::write(dir.join(&file), png(W, H, &px).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let mark = if ok { "✓" } else { "✗" };
        log::info!("{mark} {name}：每帧 {ms:.1} 毫秒，{colours} 种颜色");
        let _ = writeln!(note, "| {mark} | {name} | {ms:.1} | {:.0} | {colours} | `{file}` |", 1000.0 / ms);
        // Submit a native pressure signal between presentations. Only
        // compare simulation state before the next advancing frame.
        if lab::ready(name) == Some("photon-clock") {
            let state = app.peek();
            app.memory_warning();
            if app.peek() != state || app.r.lens_copy() != (0, 0) {
                return Err(format!("{name} 回收后透镜仍然存活或世界发生改变"));
            }
            app.frame(1.0 / 60.0);
            wait(&app)?;
            let (again, idle) = app.r.lens_copy();
            let (w, h) = app.r.lens_size();
            let (scene_w, scene_h) = app.r.scene_size();
            let shot = app.r.hardware().expect("native device").gpu.read(&canvas);
            let (variation, tones) = alive(&shot);
            if again == 0 || again > lens_bytes || w < scene_w || h < scene_h || idle != 0 || variation <= 5. || tones <= 60 {
                return Err(format!("{name} 内存预警后没有重建透镜画面"));
            }
            let recovered = format!("{tag}-lens.png");
            let path = dir.join(&recovered);
            std::fs::write(path, png(W,H,&shot).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            let _ = writeln!(note, "\n✓ 透镜副本 {lens_bytes} → 0 → {again} 字节（{lens_w}×{lens_h} → {w}×{h}），世界保持原状，重建后读回 {tones} 种颜色，`{recovered}`。");
        }
        app.home();
        for _ in 0..60 { app.live(1.0 / 30.0); if app.screen() == "home" { break } }
    }
    all &= notebook::proof(&mut app, &canvas, dir, tag, note)?;
    Ok(all)
}

/// Runs everything and writes `report.md` and pictures. Returns whether all of it holds.
pub fn run(dir: &Path) -> bool {
    if let Err(e) = std::fs::create_dir_all(dir) { log::error!("无法建立 {}：{e}", dir.display()); return false }
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    let mut md = format!("# 自检报告\n\n- {}\n- 处理器线程 {cores}，内存 {:.1} GB\n\n## 实验\n\n每个实验先与理论比较，再与其他平台的结果逐位比较。\n\n| 成立 | 逐位相同 | 实验 | 毫秒 | 指纹 |\n|---|---|---|---|---|\n", version(), memory());
    log::info!("{}，{cores} 线程，{:.1} GB", version(), memory());
    let (mut held, mut same) = (0, 0);
    for t in lab::TRIALS {
        let from = Instant::now();
        let r = (t.run)();
        let (ms, equal) = (from.elapsed().as_secs_f64() * 1000.0, lab::golden(t.id) == Some(r.hash));
        held += r.ok as usize;
        same += equal as usize;
        let mark = |b: bool| if b { "✓" } else { "✗" };
        log::info!("{} {} {}（{ms:.0} 毫秒）", mark(r.ok), mark(equal), t.name);
        if !r.ok || !equal { log::warn!("{}：{:016x} {:?}", t.id, r.hash, r.facts) }
        let _ = writeln!(md, "| {} | {} | {} `{}` | {ms:.1} | `{:016x}` |", mark(r.ok), mark(equal), t.name, t.id, r.hash);
    }
    let n = lab::TRIALS.len();
    let mut good = held == n && same == n;
    log::info!("实验：{held}/{n} 成立，{same}/{n} 与其他平台逐位相同");
    let _ = write!(md, "\n**{held}/{n} 成立，{same}/{n} 逐位相同。**\n\n## 速度\n\n单个线程，每项约半秒。\n\n| 项目 | 速度 | 单位 |\n|---|---|---|\n");
    for b in lab::BENCHES {
        let mut f = (b.make)();
        f();
        let (from, mut done) = (Instant::now(), 0.0);
        while from.elapsed().as_secs_f64() < 0.4 { done += f() }
        let v = done / from.elapsed().as_secs_f64() / b.scale;
        log::info!("{}：{v:.1} {}", b.name, b.unit);
        let _ = writeln!(md, "| {} | {v:.1} | {} |", b.name, b.unit);
    }
    let _ = write!(md, "\n## 图形\n\n同一个游戏在每一种图形接口上打开五个场景，{W}×{H}。\n");
    let mut drawn = 0;
    for (kind, backends) in kinds() {
        let mut d = InstanceDescriptor::new_without_display_handle();
        d.backends = backends;
        let found = pollster::block_on(Instance::new(d).enumerate_adapters(backends));
        if found.is_empty() { log::info!("{kind}：这台机器上没有"); let _ = write!(md, "\n### {kind}\n\n这台机器上没有。\n"); }
        let mut names = vec![];
        for (i, a) in found.into_iter().enumerate() {
            let info = a.get_info();
            // Some systems list the same chip more than once.
            if names.contains(&info.name) { continue }
            names.push(info.name.clone());
            let soft = if info.device_type == DeviceType::Cpu { "，用处理器模拟的显卡" } else { "" };
            log::info!("{kind}：{} {}{soft}", info.name, info.driver_info);
            let _ = write!(md, "\n### {kind}：{}{soft}\n\n{} {}\n\n| | 场景 | 毫秒/帧 | 帧/秒 | 颜色 | 画面 |\n|---|---|---|---|---|---|\n", info.name, info.driver, info.driver_info);
            let mut rows = String::new();
            let r = pollster::block_on(Gpu::with(a, None, W, H)).and_then(|g| pictures(g, &format!("{kind}-{i}"), dir, &mut rows));
            md += &rows;
            match r { Ok(ok) => { good &= ok; drawn += ok as usize } Err(e) => { log::error!("{kind}：{e}"); let _ = write!(md, "\n失败：{e}\n"); good = false } }
        }
    }
    // Without any graphics there is no game.
    good &= drawn > 0;
    let _ = write!(md, "\n## 结论\n\n{}\n", if good { "全部通过。" } else { "**有项目没有通过。**" });
    if let Err(e) = std::fs::write(dir.join("report.md"), md) { log::error!("无法写报告：{e}"); return false }
    log::info!("报告：{}", dir.join("report.md").display());
    good
}

#[cfg(test)]
mod tests {
    #[test] fn an_empty_picture_is_not_alive() {
        assert_eq!(super::alive(&[7; 400]).1, 1);
        let px: Vec<u8> = (0..4000u32).flat_map(|i| [(i % 256) as u8, (i / 9) as u8, (i * 7) as u8, 255]).collect();
        let (s, c) = super::alive(&px);
        assert!(s > 20.0 && c > 200);
    }
}
