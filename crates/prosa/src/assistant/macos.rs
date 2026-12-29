//! ScreenCaptureKit com filtro por aplicativo ou saída completa explícita.
use super::input::Sink;
use prosa_i18n::t;
use std::{
    ffi::{c_char, c_void, CStr},
    sync::atomic::{AtomicBool, Ordering},
};

type Callback = unsafe extern "C" fn(*mut Context, *const f32, usize, i32);
type Append = unsafe extern "C" fn(*mut c_void, i32, i64, *const c_char);
unsafe extern "C" {
    fn prosa_audio_applications(context: *mut c_void, append: Append);
    fn prosa_audio_open(
        context: *mut c_void,
        callback: Callback,
        pid: i32,
        launched: i64,
    ) -> *mut c_void;
    fn prosa_audio_close(stream: *mut c_void);
}

pub(super) struct Application {
    pid: i32,
    launched: i64,
    pub name: String,
}

impl Application {
    pub fn id(&self) -> String {
        format!("app:{}:{}", self.pid, self.launched)
    }
}

pub(super) fn applications() -> Vec<Application> {
    unsafe extern "C" fn append(list: *mut c_void, pid: i32, launched: i64, name: *const c_char) {
        if pid <= 0 || launched <= 0 || name.is_null() {
            return;
        }
        // O callback é síncrono. Copiar o nome antes de devolver o controle ao AppKit.
        let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
        unsafe { &mut *list.cast::<Vec<Application>>() }.push(Application {
            pid,
            launched,
            name: format!("{name} · {pid}"),
        });
    }
    let mut list = Vec::<Application>::new();
    unsafe { prosa_audio_applications(std::ptr::from_mut(&mut list).cast(), append) };
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

pub(super) fn unavailable() -> &'static str {
    t!("Aplicativo indisponível. Confira se continua aberto e se o macOS permite a captura de áudio.")
}

fn target(id: &str, list: &[Application]) -> Option<(i32, i64)> {
    if id == "sck" {
        return Some((0, 0));
    }
    list.iter()
        .find(|app| app.id() == id)
        .map(|app| (app.pid, app.launched))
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
    pub fn open(id: &str, sink: Sink) -> Result<Self, String> {
        let list = if id == "sck" { vec![] } else { applications() };
        let (pid, launched) = target(id, &list).ok_or_else(unavailable)?;
        let mut context = Box::new(Context {
            sink,
            started: AtomicBool::new(false),
        });
        // O Box mantém o endereço até o encerramento síncrono dos callbacks.
        let stream = unsafe {
            prosa_audio_open(
                std::ptr::from_mut(context.as_mut()).cast(),
                receive,
                pid,
                launched,
            )
        };
        if stream.is_null() {
            return Err(unavailable().into());
        }
        Ok(Self { context, stream })
    }
    pub fn started(&self) -> bool {
        self.context.started.load(Ordering::Acquire)
            && !self.context.sink.broken.load(Ordering::Acquire)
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
    // A notificação de término pode chegar antes de um último bloco ou do início assíncrono.
    if !ctx.sink.active() {
        return;
    }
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

#[test]
fn closed_application_drops_late_callbacks() {
    let (tx, rx) = std::sync::mpsc::sync_channel(2);
    let mut context = Context {
        sink: Sink::new(tx, Default::default()),
        started: AtomicBool::new(false),
    };
    let pcm = [0.25];
    unsafe {
        receive(&mut context, std::ptr::null(), 0, -1);
        receive(&mut context, std::ptr::null(), 0, 1);
        receive(&mut context, pcm.as_ptr(), pcm.len(), 0);
    }
    assert!(context.sink.broken.load(Ordering::Acquire));
    assert!(!context.started.load(Ordering::Acquire));
    assert!(rx.try_recv().is_err());
}

#[test]
fn only_explicit_system_or_the_exact_running_instance_can_open() {
    let apps = [
        Application {
            pid: 42,
            launched: 9,
            name: "Aula".into(),
        },
        Application {
            pid: 40,
            launched: 8,
            name: "Aula".into(),
        },
    ];
    assert_eq!(target("sck", &[]), Some((0, 0)));
    assert_eq!(target("app:42:9", &apps), Some((42, 9)));
    assert_eq!(target("app:42:9", &[]), None);
    for invalid in [
        "",
        "app:",
        "app:0:0",
        "app:42:8",
        "app:42:90",
        "Aula",
        "test",
    ] {
        assert_eq!(target(invalid, &apps), None);
    }
}
