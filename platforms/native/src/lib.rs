//! The native editions of PROJECT ∞: the same game as in the browser, compiled for the processor of
//! the device and drawn with Direct3D 12, Vulkan, Metal or OpenGL ES. There is no browser inside.
//!
//! [`shell`] is the window, [`host`] what the game may ask for, [`os`] what each system does in its
//! own way, [`selftest`] the proof that all of it works on the machine at hand.

mod files;
mod intake;
mod host;
mod note;
mod os;
mod pool;
pub mod selftest;
mod shell;
mod voice;

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
const HELP: &str = "掌中无限 · PROJECT ∞

infinity                      打开游戏
infinity <地址或 .infinity 文件>  打开别人分享的世界
infinity --selftest [--out 目录]  检查这台机器上的引擎：全部实验、速度，以及每一种图形接口
infinity --window 秒 [--out 目录]  打开窗口若干秒，然后报告帧率并留下一张画面
infinity --paper               由处理器在原生窗口绘制，保留本机存档
infinity --version

环境变量：INFINITY_GPU=dx12|vulkan|metal|gl|paper 指定图形接口，INFINITY_DATA=目录 指定存档位置";

/// The editions for computers, with their command line. Returns the exit code.
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub fn main(args: &[String]) -> i32 {
    os::console();
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let has = |name: &str| args.iter().any(|a| a == name);
    let out = after("--out").map(std::path::PathBuf::from);
    if has("--help") || has("-h") { println!("{HELP}"); return 0 }
    if has("--version") { println!("{}", selftest::version()); return 0 }
    if has("--selftest") {
        note::begin(out.as_deref());
        return i32::from(!selftest::run(&out.unwrap_or_else(|| "selftest".into())));
    }
    let stop = after("--window").and_then(|s| s.parse().ok());
    let dir = os::data();
    note::begin(Some(out.as_deref().unwrap_or(&dir)));
    log::info!("{}", selftest::version());
    let mut plan = shell::Plan { stop, out, open: None, paper: has("--paper") };
    if let Some(a) = args.first().filter(|a| !a.starts_with("--")) { if std::path::Path::new(a).is_file() { os::read(a.as_ref()) } else { plan.open = Some(a.clone()) } }
    let el = match winit::event_loop::EventLoop::new() { Ok(e) => e, Err(e) => { log::error!("无法打开窗口：{e}"); return 1 } };
    match shell::run(el, dir, plan) { Ok(()) => 0, Err(e) => { log::error!("{e}"); os::regret(&e); 1 } }
}

/// Keep the second Metal device, physics benchmarks and shader compilation
/// out of UIApplication launch. The window must present again after the test.
#[cfg(target_os = "ios")]
mod simulator {
    use std::sync::{Once, atomic::{AtomicBool, Ordering}};
    static START: Once = Once::new();
    static FINISHED: AtomicBool = AtomicBool::new(false);
    #[cfg(target_abi = "sim")]
    static CAPTURING: AtomicBool = AtomicBool::new(false);

    pub fn ready() {
        START.call_once(|| {
            if std::env::var_os("INFINITY_SELFTEST").is_none() && !std::env::args().any(|a| a == "--selftest") { return }
            let dir = crate::os::data().join("selftest");
            let work = move || {
                let ok = crate::selftest::run(&dir);
                log::info!("SELFTEST {}", if ok { "PASSED" } else { "FAILED" });
                FINISHED.store(true, Ordering::Release);
            };
            if let Err(e) = std::thread::Builder::new().name("selftest".into()).stack_size(16 << 20).spawn(work) {
                log::error!("SELFTEST FAILED {e}");
            }
        });
    }

    pub fn submitted(count: u64) {
        if FINISHED.swap(false, Ordering::AcqRel) {
            log::info!("PROBE after selftest {count}");
            // Only after every benchmark and a further presented frame.
            // Let CoreSimulator collect the image of the still-running app.
            #[cfg(target_abi = "sim")]
            CAPTURING.store(true, Ordering::Release);
        }
    }

    #[cfg(target_abi = "sim")]
    pub fn capturing() -> bool {
        CAPTURING.load(Ordering::Acquire)
    }
}

/// `main.m` calls this.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn infinity_start() {
    let dir = os::data();
    note::begin(Some(&dir));
    log::info!("{}", selftest::version());
    let el = winit::event_loop::EventLoop::new().expect("an event loop");
    if let Err(e) = shell::run(el, dir, shell::Plan::default()) { log::error!("{e}") }
}

/// The library calls this on a thread of its own when Android starts the activity.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    note::begin(None);
    log::info!("{}", selftest::version());
    os::begin(&app);
    let dir = app.internal_data_path().unwrap_or_else(|| "/data/local/tmp".into());
    let dir = files::android_dir(
        dir,
        std::env::var("INFINITY_SURVEY").as_deref() == Ok("1"),
        std::env::var("INFINITY_GPU").as_deref() == Ok("paper"),
    );
    let el = winit::event_loop::EventLoop::builder().with_android_app(app).build().expect("an event loop");
    if let Err(e) = shell::run(el, dir, shell::Plan::default()) { log::error!("{e}") }
    // Android may keep the process and start the game in it once more, but an event loop exists
    // only once in a process. Everything has been written down, so this one ends here.
    std::process::exit(0);
}
