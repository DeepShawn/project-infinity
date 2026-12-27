//! Android: `Game.java` does what only Java can do, and calls back with `said` and `felt`.

use super::{felt, said};
use jni::{EnvUnowned, JValue, JavaVM, errors::Error, jni_sig, jni_str, objects::{JByteArray, JClass, JObject, JString}, refs::Global, sys::{jfloat, jint}};
use std::sync::OnceLock;
use winit::platform::android::activity::AndroidApp;

static GAME: OnceLock<(JavaVM, Global<JObject<'static>>)> = OnceLock::new();

/// Invoked only by the debug APK's instrumentation. The surface of the game
/// and the offscreen renderers never contend for the same emulator GPU.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_deepshawn_infinity_EngineCheck_check<'a>(
    mut env: EnvUnowned<'a>, _: JClass<'a>, folder: JString<'a>,
) -> jint {
    env.with_env(|env| {
        let dir = std::path::PathBuf::from(folder.try_to_string(env)?);
        let test = move || {
            crate::note::begin(Some(&dir));
            crate::selftest::run(&dir)
        };
        let ok = std::thread::Builder::new().name("selftest".into()).stack_size(16 << 20)
            .spawn(test).ok().and_then(|work| work.join().ok()).unwrap_or(false);
        Ok::<jint, Error>(jint::from(ok))
    }).resolve::<jni::errors::LogErrorAndDefault>()
}

/// Remembers the activity.
pub fn begin(app: &AndroidApp) {
    // SAFETY: both pointers come from the system and are valid while the activity runs.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let r = vm.attach_current_thread(|env| { let game = unsafe { JObject::from_raw(env, app.activity_as_ptr().cast()) }; env.new_global_ref(&game) });
    match r { Ok(g) => { let _ = GAME.set((vm, g)); } Err(e) => log::error!("没有找到活动：{e}") }
}
/// Asks `Game.call` to do something on the thread of the interface.
fn call(what: &str, a: &str, b: &str, data: &[u8]) -> bool {
    let Some((vm, game)) = GAME.get() else { return false };
    let r = vm.attach_current_thread(|env| {
        let (what, a, b, data) = (env.new_string(what)?, env.new_string(a)?, env.new_string(b)?, env.byte_array_from_slice(data)?);
        env.call_method(game, jni_str!("call"), jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[B)V"), &[JValue::from(&what), JValue::from(&a), JValue::from(&b), JValue::from(&data)])?;
        Ok::<(), Error>(())
    });
    if let Err(e) = &r { log::warn!("系统没有答应 {what}：{e}") }
    r.is_ok()
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_deepshawn_infinity_Game_said<'a>(mut env: EnvUnowned<'a>, _: JClass<'a>, what: JString<'a>, text: JString<'a>, data: JByteArray<'a>) {
    env.with_env(|env| {
        let what = what.try_to_string(env)?;
        let text = if text.is_null() { None } else { Some(text.try_to_string(env)?) };
        let data = if data.is_null() { vec![] } else { env.convert_byte_array(&data)? };
        said(&what, text, data);
        Ok::<(), Error>(())
    }).resolve::<jni::errors::LogErrorAndDefault>()
}
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_deepshawn_infinity_Game_felt<'a>(_: EnvUnowned<'a>, _: JClass<'a>, kind: jint, x: jfloat, y: jfloat, z: jfloat, quarters: jint) { felt(kind, [x, y, z], quarters) }

pub fn buzz(ms: u32) { call("buzz", &ms.to_string(), "", &[]); }
pub fn copy(text: &str) -> bool { call("copy", text, "", &[]) }
pub fn paste() -> Option<String> { None }
pub fn share(title: &str, text: &str) -> bool { call("share", title, text, &[]) }
pub fn ask(title: &str, text: &str, long: bool) -> bool { call(if long { "ask long" } else { "ask" }, title, text, &[]) }
pub fn motion() { call("motion", "", "", &[]); }
pub fn end_motion() { call("end_motion", "", "", &[]); }
pub fn photo(name: &str, data: Vec<u8>) { call("photo", name, "", &data); }
pub fn export(name: &str, data: Vec<u8>) -> bool { call("export", name, "", &data) }
pub fn import() { call("import", "", "", &[]); }
