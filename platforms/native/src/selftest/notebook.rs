//! Exercise the shared touch router on the native application. The GPU proof
//! is read from the same texture as the five laboratory views.
use super::*;
use inf_game::app::{Event, Key};
use inf_renderer::wgpu;

fn tick(app: &mut App, n: usize) {
    for _ in 0..n {
        app.live(1.0 / 30.0)
    }
}
fn touch(app: &mut App, key: &str) -> Result<(), String> {
    for _ in 0..150 {
        if let Some([x, y, w, h]) = app.spot(key) {
            let (x, y) = (x + w * 0.5, y + h * 0.5);
            app.event(Event::Down { id: 2, x, y, mouse: false, button: 0 });
            app.react();
            app.event(Event::Up { id: 2, x, y });
            app.react();
            tick(app, 3);
            return Ok(());
        }
        tick(app, 1);
    }
    Err(format!("图册未出现控件 {key}，当前画面 {}", app.screen()))
}

pub(super) fn proof(app: &mut App, canvas: &wgpu::Texture, dir: &Path, tag: &str, note: &mut String) -> Result<bool, String> {
    tick(app, 120);
    touch(app, "studio")?;
    tick(app, 45);
    if app.screen() != "studio" || app.spot("paper").is_none() {
        return Err("图纸未打开".into());
    }
    touch(app, "book")?;
    touch(app, "template:0")?;
    touch(app, "test")?;
    tick(app, 45);
    if app.screen() != "chamber" || app.checkpoint() != "studio" {
        return Err("未进入图纸试玩".into());
    }
    app.event(Event::Key { key: Key::W, down: true });
    for _ in 0..480 {
        tick(app, 1);
        if app.spot("next").is_some() {
            break;
        }
    }
    app.event(Event::Key { key: Key::W, down: false });
    touch(app, "next")?;
    tick(app, 45);
    if app.screen() != "studio" || !app.peek().contains("\"solved\":true") {
        return Err("没有回到已解图纸".into());
    }
    // Move the entrance and undo the change. Only the exact solved plan gets its seal.
    touch(app, "brush:2")?;
    touch(app, "paper")?;
    if !app.peek().contains("\"solved\":false") {
        return Err("改画后印记未消失".into());
    }
    touch(app, "undo")?;
    if !app.peek().contains("\"solved\":true") {
        return Err("撤销未还原图纸".into());
    }
    touch(app, "book")?;
    touch(app, "template:1")?;
    touch(app, "layer:2")?;
    app.event(Event::Hide);
    app.event(Event::Show);
    app.home();
    tick(app, 42);
    app.resume_at("studio");
    tick(app, 48);
    let saved = app.peek();
    if app.screen() != "studio" || !saved.contains("\"page\":2") || !saved.contains("\"four\":true") {
        return Err("未能重开上次的四维图纸".into());
    }
    app.gov.reset();
    app.frame(1.0 / 60.0);
    app.r.hardware().expect("native device").gpu.device.poll(PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
    let px = app.r.hardware().expect("native device").gpu.read(canvas);
    let (spread, colours) = alive(&px);
    let file = format!("{tag}-studio.png");
    std::fs::write(dir.join(&file), png(W, H, &px).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let ok = spread > 5.0 && colours > 60;
    let mark = if ok { "✓" } else { "✗" };
    let _ =
        writeln!(note, "\n{mark} 图册触控、试玩、解开、改画与撤销、跨页保存重开，读回 {colours} 种颜色，\u{60}{file}\u{60}。");
    Ok(ok)
}
