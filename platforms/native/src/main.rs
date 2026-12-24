// Without this, Windows would open a console beside the game.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    std::process::exit(infinity::main(&std::env::args().skip(1).collect::<Vec<_>>()));
}
