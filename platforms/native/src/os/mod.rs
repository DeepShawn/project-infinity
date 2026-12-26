//! What each system does in its own way. All of them offer the same functions.

#[cfg(target_os = "android")]
mod android;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod desktop;
#[cfg(target_os = "ios")]
mod ios;

#[cfg(target_os = "android")]
pub use android::*;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub use desktop::*;
#[cfg(target_os = "ios")]
pub use ios::*;

/// What the few lines of Java or Objective-C that belong to a phone have to say. Both use the same
/// words, so that the shells differ as little as possible.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn said(what: &str, text: Option<String>, data: Vec<u8>) {
    use crate::host::{Mail, post};
    use inf_game::app::Event;
    let t = text.clone().unwrap_or_default();
    match what {
        // The answer to a question; nothing if it was not answered.
        "text" => post(Mail::Game(Event::Text(text))),
        "file" => post(Mail::Game(Event::File { name: t, data })),
        "open" => post(Mail::Open(t)),
        "back" => post(Mail::Game(Event::Back)),
        "power" => if let Ok(level) = t.parse::<u8>() {
            post(Mail::Power(inf_game::app::Power::from_level(level)))
        },
        "memory" => post(Mail::Memory),
        "safe" => { let v: Vec<f32> = t.split(',').filter_map(|v| v.parse().ok()).collect(); if let Ok(v) = v.try_into() { post(Mail::Safe(v)) } }
        _ => log::warn!("不认识的消息 {what}"),
    }
}
/// What the sensors of a phone feel: 0 the pull of gravity in g, 1 the turning in radians per second.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn felt(kind: i32, v: [f32; 3], quarters: i32) {
    use crate::host::{Mail, post};
    use inf_game::app::Event;
    let v = on_screen(v, quarters);
    if v.iter().all(|x| x.is_finite()) { post(Mail::Game(if kind == 0 { Event::Tilt(v) } else { Event::Spin(v) })) }
}

/// Turns the axes of a device into those of its screen, which rotates with the picture. After one
/// quarter the device lies on its left side: its right side points up, its top to the left.
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
pub fn on_screen(v: [f32; 3], quarters: i32) -> [f32; 3] {
    let [x, y, z] = v;
    match quarters.rem_euclid(4) { 1 => [-y, x, z], 2 => [-x, -y, z], 3 => [y, -x, z], _ => v }
}

#[cfg(test)]
mod tests {
    #[test] fn axes_turn_with_the_picture() {
        // However a telephone is held upright, things fall towards the lower edge of the picture.
        // What it feels then is down along its own top, right side, bottom, and left side.
        let felt = [[0.0, -1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
        for (q, v) in felt.into_iter().enumerate() { assert_eq!(super::on_screen(v, q as i32).map(|x| x + 0.0), [0.0, -1.0, 0.0], "{q}") }
        assert_eq!(super::on_screen([1.0, 2.0, 3.0], -3), [-2.0, 1.0, 3.0]);
    }
}
