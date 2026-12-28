//! A saída do ScreenCaptureKit é do sistema, independente do dispositivo padrão.
use super::input::Sink;
use std::{
    ffi::c_void,
    sync::atomic::{AtomicBool, Ordering},
};

type Callback = unsafe extern "C" fn(*mut Context, *const f32, usize, i32);
unsafe extern "C" {
    fn prosa_audio_open(context: *mut c_void, callback: Callback) -> *mut c_void;
    fn prosa_audio_close(stream: *mut c_void);
}

struct Context {
    sink: Sink,
    started: AtomicBool,
}
pub(super) struct System {
    context: Box<Context>,
    stream: *mut c_void,
}
impl System {
    pub fn open(sink: Sink) -> Self {
        let mut context = Box::new(Context {
            sink,
            started: AtomicBool::new(false),
        });
        // O Box mantém o endereço até o encerramento síncrono dos callbacks.
        let stream =
            unsafe { prosa_audio_open(std::ptr::from_mut(context.as_mut()).cast(), receive) };
        Self { context, stream }
    }
    pub fn started(&self) -> bool {
        self.context.started.load(Ordering::Acquire)
    }
}
impl Drop for System {
    fn drop(&mut self) {
        // escuta.m invalida o contexto sob a mesma trava usada para chamar receive.
        unsafe { prosa_audio_close(self.stream) }
    }
}
unsafe extern "C" fn receive(context: *mut Context, data: *const f32, len: usize, status: i32) {
    let ctx = unsafe { &*context };
    match status {
        -2 => ctx.sink.locked.store(true, Ordering::Release),
        1 => ctx.started.store(true, Ordering::Release),
        0 if !data.is_null() && len <= 160000 => {
            // A lista de áudio permanece retida pelo CoreMedia até o callback voltar.
            let pcm = unsafe { std::slice::from_raw_parts(data, len) };
            ctx.sink.push(pcm.to_vec());
        }
        _ => ctx.sink.broken.store(true, Ordering::Release),
    }
}
