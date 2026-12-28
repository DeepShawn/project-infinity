//! A document provider need not supply a length or a seekable file.
//! Keep the provider's InputStream. The JNI array is one block for the
//! whole import, even when a provider returns many very short reads.
use crate::intake;
use jni::{
    Env, EnvUnowned, JValue,
    errors::Error,
    jni_sig, jni_str,
    objects::{JByteArray, JClass, JObject},
    sys::{jint, jlong},
};
use std::io::{self, Read};

struct Stream<'a, 'local> {
    env: &'a mut Env<'local>,
    input: JObject<'local>,
    row: JByteArray<'local>,
    signed: Vec<i8>,
}
impl Read for Stream<'_, '_> {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        if dst.is_empty() {
            return Ok(0);
        }
        let ask = dst.len().min(intake::BLOCK);
        // Return immediately on provider exceptions. No additional read
        // and no copying a partially filled row on that path.
        let got = self
            .env
            .call_method(
                &self.input,
                jni_str!("read"),
                jni_sig!("([BII)I"),
                &[
                    JValue::from(&self.row),
                    JValue::Int(0),
                    JValue::Int(ask as jint),
                ],
            )
            .and_then(|n| n.i())
            .map_err(|_| io::Error::other("文件读取中断"))?;
        if got == -1 {
            return Ok(0);
        }
        if got <= 0 || got as usize > ask {
            return Err(io::Error::other("文件提供方返回了无效的长度"));
        }
        let n = got as usize;
        self.row
            .get_region(self.env, 0, &mut self.signed[..n])
            .map_err(|_| io::Error::other("文件分块读取失败"))?;
        for (out, &v) in dst[..n].iter_mut().zip(&self.signed) {
            *out = v as u8;
        }
        Ok(n)
    }
}

fn load<'local>(
    env: &mut Env<'local>,
    input: JObject<'local>,
    ticket: Option<intake::Ticket>,
) -> Result<Option<Vec<u8>>, Error> {
    if input.is_null() {
        return Ok(None);
    }
    let row = JByteArray::new(env, intake::BLOCK)?;
    let source = Stream {
        env,
        input,
        row,
        signed: vec![0; intake::BLOCK],
    };
    Ok(intake::guarded(source, None, ticket).ok())
}

#[unsafe(no_mangle)]
extern "system" fn Java_io_github_deepshawn_infinity_Game_receive<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    visit: jlong,
    input: JObject<'a>,
) -> jint {
    env.with_env(|env| {
        // Return 2 for a superseded request. It needs no failure toast.
        let Some(ticket) = intake::Ticket::accept(visit as u64) else {
            return Ok(2);
        };
        if let Some(bytes) = load(env, input, Some(ticket))? {
            crate::host::selected(ticket, String::new(), bytes);
            return Ok::<jint, Error>(1);
        }
        Ok(if ticket.current() { 0 } else { 2 })
    })
    .resolve::<jni::errors::LogErrorAndDefault>()
}

/// Invoked by the debug APK's instrumentation and the desktop JVM test.
/// The source must be the deterministic ramp used by the test, byte for byte.
#[unsafe(no_mangle)]
extern "system" fn Java_io_github_deepshawn_infinity_EngineCheck_ramp<'a>(
    mut env: EnvUnowned<'a>,
    _: JClass<'a>,
    input: JObject<'a>,
) -> jlong {
    env.with_env(|env| {
        let Some(data) = load(env, input, None)? else {
            return Ok::<jlong, Error>(-1);
        };
        if data.iter().enumerate().any(|(i, &b)| b != i as u8) {
            return Ok(-2);
        }
        Ok(data.len() as jlong)
    })
    .resolve::<jni::errors::LogErrorAndDefault>()
}
