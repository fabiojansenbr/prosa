//! Linux: Hyprland (Omarchy) primeiro; Sway e X11 pelas ferramentas de linha de comando
//! de cada um. Em outros ambientes Wayland (GNOME, KDE) não há como saber a janela em foco
//! nem enviar teclas, então o texto vai para o cartão.
use prosa_core::{
    config::Shortcuts,
    platform::{Delivery, EditField, HotkeyEvent, Permissions, Platform, Target},
    Error, Result,
};
use prosa_i18n::{nt, t};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashSet,
    env, fs,
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex, MutexGuard, PoisonError,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use wl_clipboard_rs::copy::{self, MimeSource, MimeType, Source};

mod field;
use field::Field;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(2);
/// No X11 ainda esperamos o xclip assumir a seleção antes de enviar a tecla.
const X11_SETTLE: Duration = Duration::from_millis(60);
/// Tempo para o app de destino ler a área de transferência antes de ela ser devolvida.
const READ_TIME: Duration = Duration::from_millis(1000);
const MODIFIERS_TIMEOUT: Duration = Duration::from_secs(3);
/// Seleção mais antiga que isso provavelmente já foi esquecida pelo usuário.
const SELECTION_MAX_AGE: Duration = Duration::from_secs(5 * 60);

const FOCUS_LOST: &str = nt!("A janela de origem não está mais em foco");
const LOCKED: &str = nt!("A tela está bloqueada");
const KEY_HELD: &str = nt!("Uma tecla modificadora continuou pressionada");
const NO_WINDOW: &str = nt!("Não havia uma janela identificável em foco");
const PASSWORD: &str = nt!("O cursor está num campo de senha");
const NOT_TEXT: &str = nt!("O cursor não está num campo que aceite texto");
const CLIPBOARD_BUSY: &str = nt!("Não consegui guardar o que estava na área de transferência");

const TERMINALS: &[&str] = &[
    "alacritty",
    "blackbox",
    "com.mitchellh.ghostty",
    "com.raggesilver.blackbox",
    "contour",
    "foot",
    "footclient",
    "ghostty",
    "gnome-terminal",
    "gnome-terminal-server",
    "kgx",
    "kitty",
    "konsole",
    "org.codeberg.dnkl.foot",
    "org.gnome.console",
    "org.gnome.ptyxis",
    "org.gnome.terminal",
    "org.kde.konsole",
    "org.wezfurlong.wezterm",
    "ptyxis",
    "rio",
    "st",
    "st-256color",
    "terminator",
    "tilix",
    "warp",
    "wezterm",
    "xfce4-terminal",
];

fn is_terminal(app: &str) -> bool {
    TERMINALS.contains(&app) || app.starts_with("org.omarchy.") || app.starts_with("tui.")
}

struct Output {
    ok: bool,
    bytes: Vec<u8>,
}

impl Output {
    fn text(self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

/// Executa com prazo. `capture` precisa ser falso para programas que deixam um filho em
/// segundo plano (wl-copy, xclip), que manteria a saída aberta. O grupo próprio deixa esse filho
/// sobreviver ao fim do app e, no prazo esgotado, leva junto o `cat` que o wl-paste abre.
fn run(cmd: &mut Command, input: Option<&[u8]>, capture: bool) -> io::Result<Output> {
    run_limited(cmd, input, capture, u64::MAX, COMMAND_TIMEOUT)
}

fn run_limited(
    cmd: &mut Command,
    input: Option<&[u8]>,
    capture: bool,
    limit: u64,
    timeout: Duration,
) -> io::Result<Output> {
    run_with_child(cmd, input, capture, limit, timeout, |_| true)
}

fn run_with_child(
    cmd: &mut Command,
    input: Option<&[u8]>,
    capture: bool,
    limit: u64,
    timeout: Duration,
    before_input: impl FnOnce(u32) -> bool,
) -> io::Result<Output> {
    let piped = |on| if on { Stdio::piped() } else { Stdio::null() };
    let mut child = cmd
        .stdin(piped(input.is_some()))
        .stdout(piped(capture))
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => io::Error::new(
                e.kind(),
                t!(
                    "{programa} não está instalado",
                    programa = cmd.get_program().to_string_lossy()
                ),
            ),
            _ => e,
        })?;
    let deadline = Instant::now() + timeout;
    if !before_input(child.id()) {
        // Fechar stdin sem matar o filho poderia publicar uma cópia vazia.
        // O wl-copy pode já ter aberto um cat para consumir a entrada.
        unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
        let _ = child.wait();
        return Err(ErrorKind::Interrupted.into());
    }
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    thread::scope(|s| {
        if let (Some(mut pipe), Some(data)) = (stdin, input) {
            s.spawn(move || pipe.write_all(data));
        }
        let reader = stdout.map(|out| {
            s.spawn(move || {
                let mut bytes = vec![];
                out.take(limit).read_to_end(&mut bytes).map(|_| bytes)
            })
        });
        let status = loop {
            match child.try_wait() {
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(2)),
                Ok(Some(status)) => break Ok(status),
                other => {
                    unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
                    let _ = child.wait();
                    break Err(other.err().unwrap_or_else(|| ErrorKind::TimedOut.into()));
                }
            }
        };
        let bytes = match reader {
            Some(r) => r.join().unwrap_or_else(|_| Ok(vec![])),
            None => Ok(vec![]),
        };
        Ok(Output {
            ok: status?.success(),
            bytes: bytes?,
        })
    })
}

fn query(program: &str, args: &[&str]) -> io::Result<Output> {
    run(Command::new(program).args(args), None, true)
}

pub(crate) fn hyprland_locked() -> bool {
    env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
        && query("hyprctl", &["-j", "locked"])
            .is_ok_and(|out| out.ok && out.text().contains("true"))
}

fn insert_error(e: io::Error) -> Error {
    Error::Insert(e.to_string())
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Desktop {
    Hyprland,
    Sway,
    X11,
    /// Wayland sem interface para consultar janelas.
    Other,
}

impl Desktop {
    fn detect(var: impl Fn(&str) -> Option<String>) -> Self {
        let has = |name| var(name).is_some_and(|v| !v.is_empty());
        if has("HYPRLAND_INSTANCE_SIGNATURE") {
            Self::Hyprland
        } else if has("SWAYSOCK") {
            Self::Sway
        } else if has("DISPLAY") && !has("WAYLAND_DISPLAY") {
            Self::X11
        } else {
            Self::Other
        }
    }

    fn active(self) -> io::Result<Target> {
        self.window().map(|(target, _)| target)
    }

    /// Janela em foco e o processo dono dela, 0 quando não se sabe.
    fn window(self) -> io::Result<(Target, u32)> {
        let json = |program, args: &[&str]| -> io::Result<Value> {
            Ok(serde_json::from_slice(&query(program, args)?.bytes)?)
        };
        let pid = |window: &Value| {
            window["pid"]
                .as_u64()
                .and_then(|pid| pid.try_into().ok())
                .unwrap_or_default()
        };
        match self {
            Self::Hyprland => {
                let window = json("hyprctl", &["-j", "activewindow"])?;
                Ok((hyprland_target(&window), pid(&window)))
            }
            Self::Sway => {
                let tree = json("swaymsg", &["-t", "get_tree", "-r"])?;
                Ok(sway_focused(&tree)
                    .map(|window| (sway_target(window), pid(window)))
                    .unwrap_or_default())
            }
            Self::X11 => {
                let ask = |args: &[&str]| -> io::Result<String> {
                    Ok(query("xdotool", args)?.text().trim().to_owned())
                };
                let id = ask(&["getactivewindow"])?;
                if id.is_empty() {
                    return Ok(Default::default());
                }
                let class = ask(&["getwindowclassname", &id])?;
                let title = ask(&["getwindowname", &id])?;
                let pid = ask(&["getwindowpid", &id])?.parse().unwrap_or_default();
                Ok((target(&id, &class, &title, false), pid))
            }
            Self::Other => Ok(Default::default()),
        }
    }

    /// Envia a tecla de colar se o destino continuar em foco. `refusal` é consultada logo antes
    /// da tecla e pode dar um motivo para não colar.
    fn paste(
        self,
        target: &Target,
        refusal: &dyn Fn() -> Result<Option<&'static str>>,
    ) -> Result<Delivery> {
        if self == Self::Hyprland {
            if let Some(delivery) = hyprland_paste(target, refusal)? {
                return Ok(delivery);
            }
        }
        if self.active().map_err(insert_error)?.id != target.id {
            return Ok(Delivery::NotDelivered(prosa_i18n::text(FOCUS_LOST).into()));
        }
        if let Some(why) = refusal()? {
            return Ok(Delivery::NotDelivered(prosa_i18n::text(why).into()));
        }
        let sent = match (self, target.terminal) {
            (Self::X11, terminal) => {
                let keys = if terminal { "ctrl+shift+v" } else { "ctrl+v" };
                query("xdotool", &["key", "--clearmodifiers", keys])
            }
            (_, true) => query(
                "wtype",
                &[
                    "-M", "ctrl", "-M", "shift", "-k", "v", "-m", "shift", "-m", "ctrl",
                ],
            ),
            (_, false) => query("wtype", &["-M", "ctrl", "-k", "v", "-m", "ctrl"]),
        };
        Ok(if sent.map_err(insert_error)?.ok {
            Delivery::Pasted
        } else {
            Delivery::NotDelivered(t!("O sistema recusou a tecla de colar").into())
        })
    }
}

fn target(id: &str, app: &str, title: &str, tagged_terminal: bool) -> Target {
    let app = app.to_lowercase();
    Target {
        id: id.into(),
        terminal: tagged_terminal || is_terminal(&app),
        app,
        title: title.into(),
        editable: None,
    }
}

fn hyprland_target(window: &Value) -> Target {
    let text = |key: &str| window[key].as_str().unwrap_or_default();
    // O Omarchy marca terminais; tags vindas de regras terminam com "*".
    let tagged = window["tags"].as_array().is_some_and(|tags| {
        tags.iter()
            .filter_map(Value::as_str)
            .any(|t| t.trim_end_matches('*') == "terminal")
    });
    let class = match text("class") {
        "" => text("initialClass"),
        class => class,
    };
    target(text("address"), class, text("title"), tagged)
}

fn sway_focused(node: &Value) -> Option<&Value> {
    // Áreas de trabalho vazias também recebem foco, mas não têm pid.
    if node["focused"] == true && node["pid"].is_u64() {
        return Some(node);
    }
    ["nodes", "floating_nodes"]
        .iter()
        .filter_map(|k| node[k].as_array())
        .flatten()
        .find_map(sway_focused)
}

fn sway_target(window: &Value) -> Target {
    let class = window["app_id"]
        .as_str()
        .or_else(|| window["window_properties"]["class"].as_str());
    target(
        &window["id"].to_string(),
        class.unwrap_or_default(),
        window["name"].as_str().unwrap_or_default(),
        false,
    )
}

/// Confere o foco, confere as teclas e cola em uma única avaliação dentro do compositor, sem
/// intervalo em que a janela possa mudar. Um painel em layer-shell com teclado exclusivo não
/// muda a janela ativa, mas é ele que receberia a tecla. A tecla é solta na hora, porque com o
/// compositor ocupado o temporizador atrasa e o app começaria a repeti-la, e de novo 50 ms
/// depois, para o app que tenha perdido a primeira vez.
fn paste_script(address: &str, terminal: bool) -> String {
    let mods = if terminal { "CTRL SHIFT" } else { "CTRL" };
    // Teclas por código físico (evdev + 8): Ctrl, Shift, Alt, Super e Caps, que muitos
    // remapeiam para Ctrl. "code:55" atende layouts sem a letra V.
    format!(
        r#"local w = hl.get_active_window()
if not w or w.address ~= "{address}" then error("prosa:foco") end
for _, layer in ipairs(hl.get_layers()) do
  if layer.mapped and layer.keyboard_interactivity == 1 then error("prosa:foco") end
end
for _, code in ipairs({{ 37, 50, 62, 64, 66, 105, 108, 133, 134 }}) do
  if hl.is_key_down(code) then error("prosa:tecla") end
end
local function send(key, state)
  local r = hl.dispatch(hl.dsp.send_key_state({{ mods = "{mods}", key = key, state = state }}))
  return type(r) ~= "table" or r.ok ~= false
end
local key = "V"
if not send(key, "down") then
  key = "code:55"
  if not send(key, "down") then error("prosa:recusada") end
end
send(key, "up")
hl.timer(function() send(key, "up") end, {{ timeout = 50, type = "oneshot" }})
error("prosa:colada")"#
    )
}

/// `None` quando este Hyprland não avalia Lua e é preciso usar a reserva.
fn hyprland_paste(
    target: &Target,
    refusal: &dyn Fn() -> Result<Option<&'static str>>,
) -> Result<Option<Delivery>> {
    let ask = |args: &[&str]| {
        query("hyprctl", args)
            .map(Output::text)
            .map_err(insert_error)
    };
    let is_address = target
        .id
        .strip_prefix("0x")
        .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()));
    if !is_address {
        return Ok(Some(Delivery::NotDelivered(
            prosa_i18n::text(NO_WINDOW).into(),
        )));
    }
    // Com a tela bloqueada a janela ativa continua a mesma, mas não recebe o teclado.
    if ask(&["-j", "locked"])?.contains("true") {
        return Ok(Some(Delivery::NotDelivered(
            prosa_i18n::text(LOCKED).into(),
        )));
    }
    let script = paste_script(&target.id, target.terminal);
    let deadline = Instant::now() + MODIFIERS_TIMEOUT;
    let refused =
        |why: &'static str| Ok(Some(Delivery::NotDelivered(prosa_i18n::text(why).into())));
    loop {
        if let Some(why) = refusal()? {
            return refused(why);
        }
        // `eval` só devolve texto por erro, por isso o sucesso também é sinalizado assim.
        let reply = ask(&["eval", &script])?;
        if reply.contains("prosa:colada") {
            return Ok(Some(Delivery::Pasted));
        } else if reply.contains("prosa:foco") {
            return refused(FOCUS_LOST);
        } else if !reply.contains("prosa:tecla") {
            return Ok(None);
        } else if Instant::now() > deadline {
            return refused(KEY_HELD);
        }
        thread::sleep(Duration::from_millis(25));
    }
}

const SENSITIVE_HINT: &str = "x-kde-passwordManagerHint";
const PLAIN: &str = "text/plain";
/// Nomes com que o texto simples é oferecido.
const PLAIN_NAMES: &[&str] = &[
    "text/plain;charset=utf-8",
    PLAIN,
    "UTF8_STRING",
    "STRING",
    "TEXT",
];
/// Prazo para copiar os formatos secundários, que o app de origem gera na hora.
const EXTRAS_TIMEOUT: Duration = Duration::from_millis(600);

/// O byte a mais distingue o ditado de outra cópia que começa pelo mesmo texto.
fn read_wayland_copy(text: &str, timeout: Duration) -> io::Result<Output> {
    run_limited(
        Command::new("wl-paste").args(["--no-newline", "--type", PLAIN]),
        None,
        true,
        text.len() as u64 + 1,
        timeout,
    )
}

/// Uma leitura do compositor confirma que a cópia já está disponível no Wayland.
fn check_wayland_copy(text: &str, cancel: &AtomicBool) -> Result<Option<&'static str>> {
    let out = read_wayland_copy(text, Duration::from_millis(600));
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Cancelled);
    }
    Ok(match out {
        Ok(out) if out.ok && out.bytes == text.as_bytes() => None,
        Ok(out) if out.ok => Some(nt!("a área de transferência não aceitou o texto")),
        _ => Some(nt!("a área de transferência não pôde ser lida")),
    })
}

#[derive(Debug, Clone, Copy)]
enum Clipboard {
    Wayland,
    X11,
}

#[derive(Debug, PartialEq, Eq)]
enum Saved {
    Empty,
    Data {
        /// O principal vem primeiro.
        formats: Vec<Format>,
        sensitive: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Format {
    mime: String,
    bytes: Vec<u8>,
}

// Com ExitType=cgroup, até o dono da última cópia mantém o autostart ativo
// depois de sair do Prosa. Mover só o nosso filho enquanto ele espera stdin,
// antes que wl-copy ou xclip crie o processo que vai servir a cópia.
fn clipboard_scope(cgroups: &str, pid: u32) -> Option<Command> {
    if !cgroups
        .lines()
        .any(|line| line.starts_with("0::/") && line.ends_with("/app-prosa@autostart.service"))
    {
        return None;
    }
    let mut cmd = Command::new("busctl");
    cmd.args([
        "--user",
        "call",
        "org.freedesktop.systemd1",
        "/org/freedesktop/systemd1",
        "org.freedesktop.systemd1.Manager",
        "StartTransientUnit",
        "ssa(sv)a(sa(sv))",
        &format!("prosa-clipboard-{pid}.scope"),
        "fail",
        "1",
        "PIDs",
        "au",
        "1",
        &pid.to_string(),
        "0",
    ]);
    Some(cmd)
}

fn wait_for_scope(pid: u32, deadline: Instant, mut read: impl FnMut() -> io::Result<String>) {
    let suffix = format!("/prosa-clipboard-{pid}.scope");
    while Instant::now() < deadline {
        let Ok(groups) = read() else { break };
        if groups
            .lines()
            .any(|line| line.starts_with("0::/") && line.ends_with(&suffix))
        {
            break;
        }
        thread::sleep(Duration::from_millis(2));
    }
}

fn detach_clipboard(pid: u32, still_current: impl FnOnce() -> bool) -> bool {
    let Ok(groups) = fs::read_to_string("/proc/self/cgroup") else {
        return true;
    };
    let Some(mut cmd) = clipboard_scope(&groups, pid) else {
        return true;
    };
    // StartTransientUnit só enfileira a mudança. Se o filho criar um processo
    // antes da migração, esse processo ainda pertence ao serviço do Prosa.
    // Em caso de falha ou demora, manter a escrita única no filho original.
    let limit = Duration::from_millis(200);
    let deadline = Instant::now() + limit;
    if run_limited(&mut cmd, None, false, 0, limit).is_ok_and(|out| out.ok) {
        let file = format!("/proc/{pid}/cgroup");
        wait_for_scope(pid, deadline, || fs::read_to_string(&file));
    }
    // A cópia pode ter mudado enquanto aguardávamos o gerenciador.
    still_current()
}

impl Clipboard {
    fn types(self) -> io::Result<Vec<String>> {
        let out = match self {
            Self::Wayland => query("wl-paste", &["--list-types"]),
            Self::X11 => query("xclip", &["-o", "-selection", "clipboard", "-t", "TARGETS"]),
        }?;
        // Área vazia também é erro nos dois programas.
        let list = if out.ok { out.text() } else { String::new() };
        Ok(list.lines().map(str::to_owned).collect())
    }

    fn read(self, mime: &str) -> io::Result<Output> {
        match self {
            Self::Wayland => query("wl-paste", &["--no-newline", "--type", mime]),
            Self::X11 => query("xclip", &["-o", "-selection", "clipboard", "-t", mime]),
        }
    }

    fn write(self, mime: &str, bytes: &[u8], sensitive: bool) -> io::Result<()> {
        self.write_with(mime, bytes, sensitive, |pid| detach_clipboard(pid, || true))
    }

    fn write_with(
        self,
        mime: &str,
        bytes: &[u8],
        sensitive: bool,
        before_input: impl FnOnce(u32) -> bool,
    ) -> io::Result<()> {
        let mut cmd = match self {
            Self::Wayland => {
                let mut cmd = Command::new("wl-copy");
                cmd.args(["--type", mime]);
                if sensitive {
                    cmd.arg("--sensitive");
                }
                cmd
            }
            Self::X11 => {
                let mut cmd = Command::new("xclip");
                cmd.args(["-i", "-selection", "clipboard"]);
                if mime != PLAIN {
                    cmd.args(["-t", mime]);
                }
                cmd
            }
        };
        match run_with_child(
            &mut cmd,
            Some(bytes),
            false,
            0,
            COMMAND_TIMEOUT,
            before_input,
        )?
        .ok
        {
            true => Ok(()),
            false => Err(io::Error::other(t!(
                "a área de transferência recusou o conteúdo"
            ))),
        }
    }

    fn read_format(self, mime: &str) -> io::Result<Format> {
        let out = self.read(mime)?;
        if !out.ok {
            return Err(io::Error::other(t!(
                "a área de transferência não pôde ser lida"
            )));
        }
        Ok(Format {
            mime: if is_plain(mime) { PLAIN } else { mime }.into(),
            bytes: out.bytes,
        })
    }

    /// No X11 guarda só o formato principal: o xclip não oferece vários ao mesmo tempo.
    fn save(self) -> io::Result<Saved> {
        let types = self.types()?;
        let Some(main) = preferred_type(&types) else {
            return Ok(Saved::Empty);
        };
        let mut formats = vec![self.read_format(main)?];
        let sensitive = types.iter().any(|t| t == SENSITIVE_HINT);
        if matches!(self, Self::Wayland) && !sensitive {
            let deadline = Instant::now() + EXTRAS_TIMEOUT;
            for mime in extra_types(&types, main) {
                if Instant::now() > deadline {
                    break;
                }
                formats.extend(self.read_format(mime));
            }
        }
        Ok(Saved::Data { formats, sensitive })
    }

    /// Devolve o conteúdo anterior, a menos que alguém já tenha copiado outra coisa. O
    /// resultado é o formato principal quando quem passa a servir a cópia é este processo.
    fn restore(self, saved: Saved, ours: &str) -> io::Result<Option<Format>> {
        let current = || -> io::Result<bool> {
            let copy = match self {
                Self::Wayland => read_wayland_copy(ours, COMMAND_TIMEOUT)?,
                Self::X11 => self.read("UTF8_STRING")?,
            };
            Ok(copy.ok && copy.bytes == ours.as_bytes())
        };
        let prepare = |pid| detach_clipboard(pid, || current().unwrap_or(false));
        if !current()? {
            return Ok(None);
        }
        match (saved, self) {
            (Saved::Data { formats, sensitive }, _) => {
                let Some(main) = formats.first().cloned() else {
                    return Ok(None);
                };
                if formats.len() > 1 && serve(formats).is_ok() {
                    return Ok(Some(main));
                }
                self.write_with(&main.mime, &main.bytes, sensitive, prepare)?;
            }
            (Saved::Empty, Self::Wayland) => drop(query("wl-copy", &["--clear"])?),
            (Saved::Empty, Self::X11) => self.write_with(PLAIN, b"", false, prepare)?,
        }
        Ok(None)
    }
}

/// Oferece vários formatos ao mesmo tempo, o que o wl-copy não faz. Quem responde é uma thread
/// deste processo, então a cópia dura até outra tomar o lugar ou o app sair.
fn serve(formats: Vec<Format>) -> std::result::Result<(), copy::Error> {
    let mut sources = vec![];
    for Format { mime, bytes } in formats {
        let names: &[&str] = if mime == PLAIN { PLAIN_NAMES } else { &[&mime] };
        sources.extend(names.iter().map(|name| MimeSource {
            source: Source::Bytes(bytes.as_slice().into()),
            mime_type: MimeType::Specific(name.to_string()),
        }));
    }
    let mut options = copy::Options::new();
    options.omit_additional_text_mime_types(true);
    options.copy_multi(sources)
}

fn is_plain(mime: &str) -> bool {
    mime.starts_with(PLAIN) || matches!(mime, "UTF8_STRING" | "STRING" | "TEXT")
}

/// Arquivos copiados e imagens também se anunciam como texto; o formato que preserva o
/// sentido da cópia vem primeiro.
fn preferred_type(types: &[String]) -> Option<&str> {
    const ORDER: &[&str] = &[
        "x-special/gnome-copied-files",
        "text/uri-list",
        "text/plain;charset=utf-8",
        "UTF8_STRING",
        PLAIN,
        "image/png",
    ];
    // Nomes em maiúsculas sem barra são metadados do X11 (TARGETS, TIMESTAMP).
    ORDER
        .iter()
        .find_map(|want| types.iter().find(|t| t == want))
        .or_else(|| {
            types
                .iter()
                .find(|t| t.contains('/') && *t != SENSITIVE_HINT)
        })
        .map(String::as_str)
}

/// O que mais guardar além de `main`: texto simples, HTML, arquivos e formatos próprios dos apps.
/// Imagens ficam de fora porque o app oferece a mesma em vários formatos, caros de gerar.
fn extra_types<'a>(types: &'a [String], main: &str) -> Vec<&'a str> {
    let plain = PLAIN_NAMES
        .iter()
        .find_map(|name| types.iter().find(|t| t == name))
        .filter(|_| !is_plain(main));
    let own = types.iter().filter(|t| {
        t.contains('/')
            && *t != main
            && *t != SENSITIVE_HINT
            && !is_plain(t)
            && !t.starts_with("image/")
    });
    plain.into_iter().chain(own).map(String::as_str).collect()
}

/// Janela em que o texto foi selecionado. A seleção primária não diz de quem é nem some
/// quando o usuário desmarca, então sem isso um trecho antigo de outro app iria para a IA.
#[derive(Debug)]
struct Origin {
    window: String,
    at: Instant,
}

impl Origin {
    fn covers(&self, target: &Target, now: Instant) -> bool {
        self.window == target.id && now.saturating_duration_since(self.at) < SELECTION_MAX_AGE
    }
}

struct Watcher(Child);

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn watch_selection(desktop: Desktop, origin: Arc<Mutex<Option<Origin>>>) -> io::Result<Watcher> {
    // Se o app morrer sem encerrar o wl-paste, a próxima seleção o encerra.
    let report =
        r#"trap '' PIPE; cat >/dev/null; echo "$CLIPBOARD_STATE" 2>/dev/null || kill $PPID"#;
    let mut child = Command::new("wl-paste")
        .args(["--primary", "--watch", "sh", "-c", report])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stdout = child.stdout.take().ok_or(ErrorKind::BrokenPipe)?;
    thread::spawn(move || {
        // O primeiro aviso é o estado inicial, de origem desconhecida.
        for state in BufReader::new(stdout)
            .lines()
            .map_while(io::Result::ok)
            .skip(1)
        {
            let window = (state == "data")
                .then(|| desktop.active().ok())
                .flatten()
                .filter(|t| !t.id.is_empty());
            *lock(&origin) = window.map(|t| Origin {
                window: t.id,
                at: Instant::now(),
            });
        }
    });
    Ok(Watcher(child))
}

/// Restauração da área de transferência em andamento. Avisar pelo canal a cancela.
struct Pending {
    cancel: mpsc::Sender<()>,
    thread: JoinHandle<()>,
}

pub struct Linux {
    desktop: Desktop,
    clipboard: Clipboard,
    pending: Mutex<Option<Pending>>,
    /// Cópia do usuário que este processo está servindo.
    served: Arc<Mutex<Option<Format>>>,
    selected_in: Arc<Mutex<Option<Origin>>>,
    watcher: Mutex<Option<Watcher>>,
}

impl Default for Linux {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Linux {
    fn drop(&mut self) {
        finish(&mut lock(&self.pending));
    }
}

/// Motivo para não colar neste campo. Sem resposta do app, cola.
fn refusal(field: Option<Field>) -> Option<&'static str> {
    match field? {
        Field::Password => Some(PASSWORD),
        Field::Fixed => Some(NOT_TEXT),
        Field::Editable => None,
    }
}

fn finish(pending: &mut Option<Pending>) {
    if let Some(p) = pending.take() {
        let _ = p.thread.join();
    }
}

impl Linux {
    pub fn new() -> Self {
        let desktop = Desktop::detect(|name| env::var(name).ok());
        let selected_in = Arc::default();
        let watcher = matches!(desktop, Desktop::Hyprland | Desktop::Sway)
            .then(|| watch_selection(desktop, Arc::clone(&selected_in)).ok())
            .flatten();
        Self {
            desktop,
            clipboard: match desktop {
                Desktop::X11 => Clipboard::X11,
                _ => Clipboard::Wayland,
            },
            pending: Mutex::default(),
            served: Arc::default(),
            selected_in,
            watcher: Mutex::new(watcher),
        }
    }
}

fn editing_window(target: &Target, current: &Target, pid: u32) -> bool {
    pid != 0
        && !target.id.is_empty()
        && !target.app.is_empty()
        && target.id == current.id
        && target.app == current.app
        && target.title == current.title
        && !target.terminal
        && !current.terminal
        && target.editable != Some(false)
}

impl Platform for Linux {
    fn editing_field(&self, target: &Target) -> Option<EditField> {
        const LIMIT: Duration = Duration::from_millis(400);
        let desktop = self.desktop;
        let target = target.clone();
        let deadline = Instant::now() + LIMIT;
        // A conexão ao D-Bus e o compositor também entram no prazo. A
        // seleção primária pode estar obsoleta e nunca serve de alternativa.
        let read = move || {
            let (current, pid) = desktop.window().ok()?;
            if !editing_window(&target, &current, pid) {
                return None;
            }
            let field = field::editing(pid, deadline)?;
            let (last, owner) = desktop.window().ok()?;
            (pid == owner && editing_window(&target, &last, owner) && Instant::now() < deadline)
                .then_some(field)
        };
        let (answer, wait) = mpsc::channel();
        thread::Builder::new()
            .spawn(move || answer.send(read()))
            .ok()?;
        wait.recv_timeout(deadline.checked_duration_since(Instant::now())?)
            .ok()
            .flatten()
    }

    fn active_target(&self) -> Result<Target> {
        let (target, pid) = self.desktop.window().map_err(insert_error)?;
        let editable = field::focused(pid).map(|field| field == Field::Editable);
        Ok(Target { editable, ..target })
    }

    fn still_focused(&self, target: &Target) -> bool {
        // A leitura do campo já consulta a acessibilidade.
        self.desktop.active().is_ok_and(|t| t.id == target.id)
    }

    fn selected_text(&self, target: &Target) -> Result<Option<String>> {
        let (_, pid) = self.desktop.window().map_err(insert_error)?;
        if field::focused(pid) == Some(Field::Password) {
            return Ok(None);
        }
        let out = match self.desktop {
            Desktop::Hyprland | Desktop::Sway if lock(&self.watcher).is_some() => {
                let fresh = lock(&self.selected_in)
                    .as_ref()
                    .is_some_and(|o| o.covers(target, Instant::now()));
                if !fresh {
                    return Ok(None);
                }
                query("wl-paste", &["--primary", "--no-newline", "--type", "text"])
            }
            // O X11 não diz de que janela veio a seleção: um trecho antigo de outro app iria para a
            // IA. Nos outros ambientes Wayland, sem data-control, o wl-paste rouba o foco para ler.
            _ => Err(io::ErrorKind::Unsupported.into()),
        }
        .map_err(insert_error)?;
        let text = if out.ok { out.text() } else { String::new() };
        Ok((!text.trim().is_empty()).then_some(text))
    }

    fn field_text(&self, target: &Target) -> Result<Option<String>> {
        const LIMIT: Duration = Duration::from_millis(300);
        if target.id.is_empty() || target.terminal {
            return Ok(None);
        }
        let desktop = self.desktop;
        let target = target.clone();
        let origin = Arc::clone(&self.selected_in);
        let deadline = Instant::now() + LIMIT;
        // Até a conexão ao D-Bus pode travar. O prazo inclui a consulta ao compositor.
        let read = move || {
            let (current, pid) = desktop.window().ok()?;
            if current.id != target.id || current.terminal {
                return None;
            }
            let text = match field::read(pid, deadline)? {
                field::Reading::Text(text) => text,
                field::Reading::Selection => {
                    if !matches!(desktop, Desktop::Hyprland | Desktop::Sway)
                        || !lock(&origin).as_ref()?.covers(&target, Instant::now())
                    {
                        return None;
                    }
                    let mut cmd = Command::new("wl-paste");
                    cmd.args(["--primary", "--no-newline", "--type", "text"]);
                    let left = deadline.checked_duration_since(Instant::now())?;
                    let out = run_limited(&mut cmd, None, true, 60_001, left).ok()?;
                    if !out.ok || out.bytes.len() > 60_000 {
                        return None;
                    }
                    out.text()
                }
            };
            (desktop.active().ok()?.id == target.id).then_some(text)
        };
        let (answer, wait) = mpsc::channel();
        thread::spawn(move || answer.send(read()));
        Ok(wait.recv_timeout(LIMIT).ok().flatten())
    }

    fn insert_checked(
        &self,
        target: &Target,
        text: &str,
        cancel: &AtomicBool,
        expected: Option<&prosa_core::platform::EditField>,
    ) -> Result<Delivery> {
        let refused = |why: &'static str| Ok(Delivery::NotDelivered(prosa_i18n::text(why).into()));
        if text.is_empty() {
            return refused(nt!("Não há texto para inserir"));
        }
        if self.desktop == Desktop::Other {
            return refused(nt!("Este ambiente não permite colar automaticamente"));
        }
        if target.id.is_empty() {
            return refused(NO_WINDOW);
        }
        let mut pending = lock(&self.pending);
        finish(&mut pending);
        let (current, pid) = self.desktop.window().map_err(insert_error)?;
        if current.id != target.id {
            return refused(FOCUS_LOST);
        }
        // O foco pode ter mudado de campo dentro da mesma janela desde o início da gravação.
        let refusal = || {
            let why = refusal(field::focused(pid))
                .or_else(|| (!self.field_matches(target, expected)).then_some(FOCUS_LOST));
            match cancel.load(Ordering::SeqCst) {
                true => Err(Error::Cancelled),
                false => Ok(why),
            }
        };
        if let Some(why) = refusal()? {
            return refused(why);
        }

        let clipboard = self.clipboard;
        // Sem uma cópia do que estava lá, colar custaria ao usuário o que ele tinha copiado.
        let Ok(saved) = clipboard.save() else {
            return refused(CLIPBOARD_BUSY);
        };
        // O ditado é temporário. Só a cópia restaurada precisa sobreviver ao app.
        let written = clipboard.write_with(PLAIN, text.as_bytes(), true, |_| true);
        let delivery = written.map_err(insert_error).and_then(|()| {
            match clipboard {
                Clipboard::X11 => thread::sleep(X11_SETTLE),
                Clipboard::Wayland if self.desktop == Desktop::Hyprland => {
                    // Cada tentativa após soltar modificadores ou recorrer ao wtype
                    // precisa confirmar a cópia novamente antes de conferir o campo.
                    return self.desktop.paste(
                        target,
                        &|| match check_wayland_copy(text, cancel)? {
                            Some(why) => Ok(Some(why)),
                            None => refusal(),
                        },
                    );
                }
                Clipboard::Wayland => {
                    if let Some(why) = check_wayland_copy(text, cancel)? {
                        return refused(why);
                    }
                }
            }
            self.desktop.paste(target, &refusal)
        });
        let pasted = matches!(delivery, Ok(Delivery::Pasted));
        if pasted {
            // O trecho selecionado foi substituído ou desmarcado.
            *lock(&self.selected_in) = None;
        }
        let (text, served) = (text.to_owned(), Arc::clone(&self.served));
        let (cancel, cancelled) = mpsc::channel();
        let wait = if pasted { READ_TIME } else { Duration::ZERO };
        let thread = thread::spawn(move || {
            if cancelled.recv_timeout(wait).is_err() {
                *lock(&served) = clipboard.restore(saved, &text).unwrap_or_default();
            }
        });
        *pending = Some(Pending { cancel, thread });
        delivery
    }

    fn set_clipboard(&self, text: &str) -> Result<()> {
        let mut pending = lock(&self.pending);
        if let Some(p) = pending.as_ref() {
            let _ = p.cancel.send(());
        }
        finish(&mut pending);
        self.clipboard
            .write(PLAIN, text.as_bytes(), false)
            .map_err(insert_error)
    }

    fn mute_others(&self) -> Result<Box<dyn Send>> {
        // Espera a gravação anterior terminar de devolver o som.
        let mut turn = lock(&AUDIO);
        let streams = streams().map_err(|e| Error::NotConfigured(format!("pactl ({e})")))?;
        let own = std::process::id().to_string();
        let file = state_file();
        let left = file.as_deref().and_then(Muted::load);
        let muted = Muted::take(streams, &own, left);
        if !muted.streams.is_empty() {
            *turn += 1;
        }
        // Anotado antes de silenciar: uma queda no meio do caminho também é desfeita.
        muted.save(file.as_deref());
        // Mesmo com o `pactl` falhando, nenhum sai da lista: ele pode ter silenciado antes de
        // travar, e o que veio de uma queda já estava mudo. Devolver só mexe no que está mudo.
        for stream in &muted.streams {
            set_mute(stream.index, true);
        }
        Ok(Box::new(Hush(muted)))
    }

    /// Com o `pactl` travado isto leva uns 10 s, e quem chama é a thread que atende os atalhos.
    fn recover_audio(&self) {
        let Some(file) = state_file().filter(|f| f.exists()) else {
            return;
        };
        let turn = *lock(&AUDIO);
        thread::spawn(move || recover(&AUDIO, turn, &file, streams, |i| set_mute(i, false)));
    }

    /// Vazio: no Hyprland e no Sway quem chama o Prosa é o atalho do compositor, e no X11 o do
    /// ambiente.
    fn listen(
        &self,
        _: &Shortcuts,
        _: Box<dyn Fn(HotkeyEvent) + Send + Sync>,
    ) -> Result<Box<dyn Send>> {
        Ok(Box::new(()))
    }

    fn permissions(&self) -> Permissions {
        Permissions {
            selection: lock(&self.watcher).is_some(),
            ..Permissions::default()
        }
    }

    fn request_permissions(&self) {}

    /// Só http(s): o endereço pode ter vindo da resposta de um modelo.
    fn open_url(&self, url: &str) -> Result<()> {
        let fail = |why: String| Error::Provider {
            provider: "xdg-open".into(),
            message: why,
        };
        let lower = url.to_ascii_lowercase();
        if !lower.starts_with("https://") && !lower.starts_with("http://") {
            return Err(fail(t!("endereço não permitido").into()));
        }
        let mut child = Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| fail(e.to_string()))?;
        // Sem navegador aberto, o xdg-open pode durar o quanto ele durar; espera só o bastante
        // para notar uma falha imediata.
        let deadline = Instant::now() + Duration::from_millis(400);
        while Instant::now() < deadline {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(_)) => return Err(fail(t!("nenhum navegador atendeu").into())),
                _ => thread::sleep(Duration::from_millis(20)),
            }
        }
        thread::spawn(move || child.wait());
        Ok(())
    }

    fn set_autostart(&self, on: bool) -> Result<()> {
        let storage = |e: io::Error| Error::Storage(e.to_string());
        let dir = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .ok_or_else(|| Error::Storage(t!("HOME não está definido").into()))?
            .join("autostart");
        let file = dir.join("prosa.desktop");
        if !on {
            return match fs::remove_file(file) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(storage(e)),
                _ => Ok(()),
            };
        }
        let exe = env::current_exe().map_err(storage)?;
        fs::create_dir_all(dir).map_err(storage)?;
        // Depois de uma atualização com o app aberto, o kernel anota que o binário foi trocado.
        let exe = exe.to_string_lossy();
        let exe = exe.trim_end_matches(" (deleted)");
        fs::write(file, autostart_entry(exe)).map_err(storage)
    }

    fn shutdown(&self) {
        finish(&mut lock(&self.pending));
        lock(&self.watcher).take();
        // O wl-copy continua servindo depois que o app sai, mas só o formato principal.
        if let Some(Format { mime, bytes }) = lock(&self.served).take() {
            let same = |out: Output| out.ok && out.bytes == bytes;
            let current = || self.clipboard.read(&mime).is_ok_and(same);
            if current() {
                let _ = self
                    .clipboard
                    .write_with(&mime, &bytes, false, |pid| detach_clipboard(pid, current));
            }
        }
    }
}

/// `PROSA_HIDDEN` pede ao app que abra só na bandeja.
fn autostart_entry(exe: &str) -> String {
    // Duas camadas de escape: a do Exec entre aspas e a do valor no arquivo .desktop.
    let mut exec = String::new();
    for c in exe.chars() {
        match c {
            '"' | '`' | '$' => exec.extend(['\\', '\\', c]),
            '\\' => exec.push_str(r"\\\\"),
            '%' => exec.push_str("%%"),
            _ => exec.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Prosa\nComment=Ditado por voz\nExec=env PROSA_HIDDEN=1 \"{exec}\"\nIcon=prosa\nTerminal=false\n"
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Stream {
    index: u64,
    muted: bool,
    pid: String,
    app: String,
}

fn streams() -> io::Result<Vec<Stream>> {
    // Versões antigas do pactl escrevem os números com a vírgula do locale, o que não é JSON.
    let out = run(
        Command::new("pactl")
            .args(["-f", "json", "list", "sink-inputs"])
            .env_remove("LC_ALL")
            .env("LC_NUMERIC", "C"),
        None,
        true,
    )?;
    if !out.ok {
        return Err(io::Error::other(t!("sem servidor de áudio")));
    }
    parse_streams(&out.bytes)
}

fn parse_streams(json: &[u8]) -> io::Result<Vec<Stream>> {
    let list: Vec<Value> = serde_json::from_slice(json)?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    Ok(list
        .iter()
        .filter_map(|s| {
            let props = &s["properties"];
            Some(Stream {
                index: s["index"].as_u64()?,
                muted: s["mute"].as_bool()?,
                pid: text(&props["application.process.id"]),
                app: text(&props["application.name"]),
            })
        })
        .collect())
}

fn set_mute(index: u64, on: bool) -> bool {
    let state = if on { "1" } else { "0" };
    query("pactl", &["set-sink-input-mute", &index.to_string(), state]).is_ok_and(|o| o.ok)
}

/// Fica na pasta da sessão, que some junto com os números dos fluxos. `PROSA_HOME` isola as
/// instâncias de teste, como no resto do app.
fn state_file() -> Option<PathBuf> {
    ["PROSA_HOME", "XDG_RUNTIME_DIR"]
        .iter()
        .filter_map(|name| env::var_os(name).map(PathBuf::from))
        .find(|dir| dir.is_absolute())
        .map(|dir| dir.join("prosa-mudos.json"))
}

/// Um de cada vez: silenciar no meio de uma devolução deixaria um app mudo. O número conta as
/// gravações que silenciaram algo e, com isso, assumiram a anotação.
static AUDIO: Mutex<u64> = Mutex::new(0);
/// Com a máquina ocupada transcrevendo, o `pactl` pode passar do prazo.
const RESTORE_TRIES: u32 = 4;
const RESTORE_PAUSE: Duration = Duration::from_millis(400);

/// Fluxos de som que o Prosa silenciou.
#[derive(Debug, Serialize, Deserialize)]
struct Muted {
    known: HashSet<u64>,
    streams: Vec<Stream>,
}

impl Muted {
    /// O que vai ser silenciado agora. `left` é o que uma gravação anterior não conseguiu
    /// devolver: continua sendo do Prosa, e não um mudo do usuário.
    fn take(now: Vec<Stream>, own: &str, left: Option<Self>) -> Self {
        let left = left.map_or(vec![], |left| left.to_release(&now));
        Self {
            known: now.iter().map(|s| s.index).collect(),
            streams: now
                .into_iter()
                .filter(|s| (!s.muted || left.contains(&s.index)) && s.pid != own)
                .collect(),
        }
    }

    fn load(file: &Path) -> Option<Self> {
        serde_json::from_slice(&fs::read(file).ok()?).ok()
    }

    fn give_back(
        &self,
        streams: impl Fn() -> io::Result<Vec<Stream>>,
        unmute: impl Fn(u64) -> bool,
    ) -> bool {
        streams().is_ok_and(|now| {
            // Uma faixa que falhe não impede as outras.
            let failed = |i: &u64| !unmute(*i);
            self.to_release(&now).iter().filter(|i| failed(i)).count() == 0
        })
    }

    fn save(&self, file: Option<&Path>) {
        let (false, Some(file)) = (self.streams.is_empty(), file) else {
            return;
        };
        let json = serde_json::to_vec(self).map_err(io::Error::from);
        if let Err(e) = json.and_then(|json| fs::write(file, json)) {
            eprintln!("prosa: {}: {e}", file.display());
        }
    }

    /// O WirePlumber lembra o mudo por aplicativo: um som aberto durante a gravação, no lugar
    /// de um que silenciamos, nasce mudo e ficaria assim.
    fn to_release(&self, now: &[Stream]) -> Vec<u64> {
        let ours = |s: &Stream| {
            let same_app = |o: &Stream| o.app == s.app;
            match self.known.contains(&s.index) {
                true => self
                    .streams
                    .iter()
                    .any(|o| o.index == s.index && same_app(o)),
                false => self.streams.iter().any(same_app),
            }
        };
        now.iter()
            .filter(|s| s.muted && ours(s))
            .map(|s| s.index)
            .collect()
    }
}

/// Devolve o que uma queda deixou mudo. A trava é solta entre as tentativas para uma gravação que
/// comece agora não esperar por todas; se ela silenciar algo, o que sobrou passa a ser dela, e
/// mexer aqui devolveria o som no meio da fala.
fn recover(
    audio: &Mutex<u64>,
    turn: u64,
    file: &Path,
    streams: impl Fn() -> io::Result<Vec<Stream>>,
    unmute: impl Fn(u64) -> bool,
) {
    for i in 0..RESTORE_TRIES {
        thread::sleep(RESTORE_PAUSE * i);
        let now = lock(audio);
        if *now != turn {
            return;
        }
        let Some(left) = Muted::load(file) else {
            return;
        };
        if left.give_back(&streams, &unmute) {
            let _ = fs::remove_file(file);
            return;
        }
    }
    eprintln!("prosa: {NOT_GIVEN_BACK}");
}

const NOT_GIVEN_BACK: &str = "não consegui devolver o som dos outros apps";

/// Soltar devolve o som e apaga a anotação.
struct Hush(Muted);

impl Drop for Hush {
    fn drop(&mut self) {
        if self.0.streams.is_empty() {
            return;
        }
        let _turn = lock(&AUDIO);
        for i in 0..RESTORE_TRIES {
            thread::sleep(RESTORE_PAUSE * i);
            if self.0.give_back(streams, |index| set_mute(index, false)) {
                if let Some(file) = state_file() {
                    let _ = fs::remove_file(file);
                }
                return;
            }
        }
        // A anotação fica para a próxima gravação ou abertura.
        eprintln!("prosa: {NOT_GIVEN_BACK}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picks_the_desktop_from_the_environment() {
        let with = |vars: &'static [&str]| {
            Desktop::detect(move |name| vars.contains(&name).then(|| "x".to_owned()))
        };
        assert_eq!(
            with(&["HYPRLAND_INSTANCE_SIGNATURE", "WAYLAND_DISPLAY", "DISPLAY"]),
            Desktop::Hyprland
        );
        assert_eq!(with(&["SWAYSOCK", "WAYLAND_DISPLAY"]), Desktop::Sway);
        assert_eq!(with(&["WAYLAND_DISPLAY", "DISPLAY"]), Desktop::Other);
        assert_eq!(with(&["DISPLAY"]), Desktop::X11);
        assert_eq!(Desktop::detect(|_| Some(String::new())), Desktop::Other);
    }

    #[test]
    fn editing_requires_a_known_owner_and_the_same_non_terminal_window() {
        let original = target("42", "editor", "nota", false);
        assert!(editing_window(&original, &original, 123));
        assert!(!editing_window(&original, &original, 0));
        for changed in [
            target("43", "editor", "nota", false),
            target("42", "outro", "nota", false),
            target("42", "editor", "outra", false),
            target("42", "editor", "nota", true),
        ] {
            assert!(!editing_window(&original, &changed, 123));
        }
        let fixed = Target {
            editable: Some(false),
            ..original.clone()
        };
        assert!(!editing_window(&fixed, &original, 123));
        assert!(!editing_window(&Target::default(), &Target::default(), 123));
    }

    #[test]
    fn reads_the_hyprland_window() {
        let t = hyprland_target(&json!({
            "address": "0xaaaac9bf4ab0", "class": "Firefox", "title": "Ação", "tags": []
        }));
        assert_eq!(
            (t.id.as_str(), t.app.as_str()),
            ("0xaaaac9bf4ab0", "firefox")
        );
        assert_eq!((t.title.as_str(), t.terminal), ("Ação", false));
        // Nenhuma janela em foco.
        assert_eq!(hyprland_target(&json!({})), Target::default());
    }

    #[test]
    fn terminals_are_known_by_tag_or_class() {
        let terminal = |v: Value| hyprland_target(&v).terminal;
        assert!(terminal(json!({"class": "Alacritty"})));
        assert!(terminal(json!({"class": "org.omarchy.btop"})));
        assert!(terminal(json!({"class": "meuterm", "tags": ["terminal*"]})));
        assert!(!terminal(
            json!({"class": "code", "tags": ["terminal-like"]})
        ));
        assert!(terminal(json!({"class": "", "initialClass": "kitty"})));
    }

    #[test]
    fn finds_the_focused_sway_window() {
        let tree = json!({"focused": false, "nodes": [{"focused": false,
            "nodes": [{"focused": false, "pid": 1, "id": 5, "app_id": "firefox"}],
            "floating_nodes": [{"focused": true, "pid": 2, "id": 9, "app_id": null,
                "name": "Editor", "window_properties": {"class": "Gimp"}}]}]});
        let t = sway_target(sway_focused(&tree).unwrap());
        assert_eq!((t.id.as_str(), t.app.as_str()), ("9", "gimp"));
        let empty = json!({"nodes": [{"focused": true, "type": "workspace", "id": 3}]});
        assert!(sway_focused(&empty).is_none());
    }

    #[test]
    fn never_puts_a_strange_address_in_the_script() {
        for id in ["", "0x", "12", r#"0x1" then os.execute("x") --"#] {
            let t = target(id, "foot", "", false);
            assert!(matches!(
                hyprland_paste(&t, &|| Ok(None)),
                Ok(Some(Delivery::NotDelivered(_)))
            ));
        }
    }

    #[test]
    fn keeps_the_most_meaningful_clipboard_format() {
        let pick = |types: &[&str]| {
            let types: Vec<String> = types.iter().map(|t| t.to_string()).collect();
            preferred_type(&types).map(str::to_owned)
        };
        assert_eq!(
            pick(&["text/plain", "text/uri-list"]).as_deref(),
            Some("text/uri-list")
        );
        assert_eq!(
            pick(&["text/html", "text/plain;charset=utf-8"]).as_deref(),
            Some("text/plain;charset=utf-8")
        );
        assert_eq!(
            pick(&["text/html", "image/png"]).as_deref(),
            Some("image/png")
        );
        assert_eq!(
            pick(&["TARGETS", "audio/ogg"]).as_deref(),
            Some("audio/ogg")
        );
        assert_eq!(pick(&["TARGETS", "TIMESTAMP"]), None);
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn keeps_the_other_formats_of_a_rich_copy() {
        let extra = |types: &[&str]| {
            let types: Vec<String> = types.iter().map(|t| t.to_string()).collect();
            let main = preferred_type(&types).unwrap();
            extra_types(&types, main).join(" ")
        };
        let web = [
            "text/html",
            "text/plain",
            "text/plain;charset=utf-8",
            "UTF8_STRING",
            "TARGETS",
        ];
        assert_eq!(extra(&web), "text/html");
        assert_eq!(
            extra(&["x-special/gnome-copied-files", "text/uri-list", "STRING"]),
            "STRING text/uri-list"
        );
        assert_eq!(extra(&["image/png", "image/bmp", "text/html"]), "text/html");
        assert_eq!(extra(&["UTF8_STRING", "TEXT", SENSITIVE_HINT]), "");
    }

    #[test]
    fn only_a_known_wrong_field_stops_the_paste() {
        assert_eq!(refusal(None), None);
        assert_eq!(refusal(Some(Field::Editable)), None);
        assert_eq!(refusal(Some(Field::Password)), Some(PASSWORD));
        assert_eq!(refusal(Some(Field::Fixed)), Some(NOT_TEXT));
    }

    #[test]
    fn gives_sound_back_only_to_what_was_muted_here() {
        let stream = |index, app: &str, muted| Stream {
            index,
            muted,
            pid: String::new(),
            app: app.into(),
        };
        // 7 foi silenciado aqui; o usuário já tinha silenciado o 8, do mesmo app.
        let saved = Muted {
            known: HashSet::from([7, 8]),
            streams: vec![stream(7, "player", false)],
        };
        let json = serde_json::to_vec(&saved).unwrap();
        let read: Muted = serde_json::from_slice(&json).unwrap();
        let now = [
            stream(7, "player", true),
            stream(8, "player", true),
            stream(9, "player", true),
            stream(10, "player", false),
            stream(11, "outro", true),
        ];
        assert_eq!(read.to_release(&now), [7, 9]);
        // Depois de um reinício do servidor de áudio o mesmo número é de outro app.
        assert!(read.to_release(&[stream(7, "outro", true)]).is_empty());
    }

    #[test]
    fn selection_counts_only_for_its_window_while_fresh() {
        let now = Instant::now();
        let origin = Origin {
            window: "0x1".into(),
            at: now,
        };
        assert!(origin.covers(&target("0x1", "", "", false), now));
        assert!(!origin.covers(&target("0x2", "", "", false), now));
        assert!(!origin.covers(&target("0x1", "", "", false), now + SELECTION_MAX_AGE));
    }

    #[test]
    fn sound_not_given_back_is_retried_and_stays_ours() {
        let stream = |index, muted| Stream {
            index,
            muted,
            pid: "9".into(),
            app: "player".into(),
        };
        let muted = Muted::take(vec![stream(7, false), stream(8, true)], "1", None);
        assert_eq!(muted.streams, [stream(7, false)]);
        let now = || Ok(vec![stream(7, true), stream(8, true)]);
        assert!(!muted.give_back(|| Err(ErrorKind::TimedOut.into()), |_| true));
        assert!(!muted.give_back(now, |_| false));
        assert!(muted.give_back(now, |index| index == 7));
        // A gravação seguinte encontra o 7 ainda mudo e fica responsável por ele.
        let next = Muted::take(now().unwrap(), "1", Some(muted));
        assert_eq!(next.to_release(&now().unwrap()), [7]);
    }

    /// Uma anotação deixada por uma queda, numa pasta só do teste.
    fn note(name: &str, index: u64) -> PathBuf {
        let file = env::temp_dir().join(format!("prosa-{}-{name}.json", std::process::id()));
        left_muted(index).save(Some(&file));
        file
    }

    fn left_muted(index: u64) -> Muted {
        let stream = Stream {
            index,
            muted: false,
            pid: "9".into(),
            app: "player".into(),
        };
        Muted::take(vec![stream], "1", None)
    }

    fn muted_now(index: u64) -> Vec<Stream> {
        let mut now = left_muted(index).streams;
        now[0].muted = true;
        now
    }

    #[test]
    fn recovery_insists_and_then_forgets_the_note() {
        let file = note("insiste", 7);
        let tries = Mutex::new(0);
        let streams = || {
            *lock(&tries) += 1;
            match *lock(&tries) {
                1 => Err(ErrorKind::TimedOut.into()),
                _ => Ok(muted_now(7)),
            }
        };
        let given = Mutex::new(vec![]);
        let unmute = |i| {
            lock(&given).push(i);
            true
        };
        recover(&Mutex::new(0), 0, &file, streams, unmute);
        assert_eq!((*lock(&tries), lock(&given).clone()), (2, vec![7]));
        assert!(!file.exists());
    }

    #[test]
    fn recording_that_starts_during_the_recovery_takes_over() {
        let file = note("assume", 7);
        let audio = Mutex::new(0);
        let (asked, hung) = mpsc::channel();
        thread::scope(|s| {
            let recovery = s.spawn(|| {
                let streams = move || {
                    asked.send(()).unwrap();
                    Err(ErrorKind::TimedOut.into())
                };
                recover(&audio, 0, &file, streams, |_| {
                    panic!("devolveu no meio da fala")
                });
            });
            hung.recv().unwrap();
            // O `pactl` não respondeu; a gravação entra entre uma tentativa e outra.
            let started = Instant::now();
            let mut turn = lock(&audio);
            assert!(started.elapsed() < RESTORE_PAUSE);
            let next = Muted::take(muted_now(7), "1", Muted::load(&file));
            assert_eq!(next.streams.len(), 1);
            next.save(Some(&file));
            *turn += 1;
            drop(turn);
            recovery.join().unwrap();
        });
        // Quem devolve agora é o fim da gravação, que ainda precisa da anotação.
        assert!(hung.try_recv().is_err());
        assert!(file.exists());
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn reads_pactl_streams() {
        let json = br#"[
            {"index": 7, "mute": false, "properties":
                {"application.name": "Firefox", "application.process.id": "42"}},
            {"index": 8, "mute": true, "properties": {}}]"#;
        let found = parse_streams(json).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].pid.as_str(), found[0].muted), ("42", false));
        assert_eq!((found[1].index, found[1].muted), (8, true));
        assert!(parse_streams(b"[]").unwrap().is_empty());
        assert!(parse_streams(b"Connection failure").is_err());
    }

    #[test]
    fn autostart_entry_escapes_the_path() {
        let entry = autostart_entry(r#"/opt/Meu "App" 100%/$x/prosa"#);
        assert!(entry.contains(r#"Exec=env PROSA_HIDDEN=1 "/opt/Meu \\"App\\" 100%%/\\$x/prosa""#));
    }

    #[test]
    fn only_the_prosa_autostart_moves_its_clipboard_helper() {
        let group = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-prosa@autostart.service";
        for other in [
            "0::/",
            "0::/app-other@autostart.service",
            "1:name=systemd:/app-prosa@autostart.service",
            &format!("{group}/child.scope"),
            &format!("{group}.bak"),
        ] {
            assert!(clipboard_scope(other, 1234).is_none());
        }
        let cmd = clipboard_scope(&format!("{group}\n"), 1234).unwrap();
        assert_eq!(cmd.get_program(), "busctl");
        let args: Vec<_> = cmd.get_args().map(|s| s.to_str().unwrap()).collect();
        assert_eq!(args[0], "--user");
        assert_eq!(
            &args[5..],
            &[
                "StartTransientUnit",
                "ssa(sv)a(sa(sv))",
                "prosa-clipboard-1234.scope",
                "fail",
                "1",
                "PIDs",
                "au",
                "1",
                "1234",
                "0",
            ]
        );
    }

    #[test]
    fn clipboard_waits_for_actual_migration_with_a_deadline() {
        let mut reads = [
            "0::/app-prosa@autostart.service",
            "0::/prosa-clipboard-12345.scope",
            "0::/app.slice/prosa-clipboard-1234.scope\n",
        ]
        .into_iter();
        wait_for_scope(1234, Instant::now() + COMMAND_TIMEOUT, || {
            Ok(reads.next().unwrap().into())
        });
        assert_eq!(reads.len(), 0);
        wait_for_scope(1234, Instant::now(), || panic!("prazo esgotado"));
        let mut attempts = 0;
        wait_for_scope(1234, Instant::now() + COMMAND_TIMEOUT, || {
            attempts += 1;
            Err(ErrorKind::NotFound.into())
        });
        assert_eq!(attempts, 1);
    }

    #[test]
    fn clipboard_input_reaches_the_same_child_even_if_scope_fails() {
        let mut seen = None;
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo $$; cat"]);
        let output = run_with_child(&mut cmd, Some(b"a\0b"), true, 128, COMMAND_TIMEOUT, |pid| {
            seen = Some(pid);
            let failure = run_limited(&mut Command::new("false"), None, false, 0, COMMAND_TIMEOUT);
            assert!(!failure.unwrap().ok);
            true
        })
        .unwrap();
        assert!(output.ok);
        assert_eq!(output.bytes, format!("{}\na\0b", seen.unwrap()).as_bytes());
    }

    #[test]
    fn aborts_before_writing_if_the_copy_changed_during_setup() {
        let result = run_with_child(
            &mut Command::new("cat"),
            Some(b"antiga"),
            true,
            128,
            COMMAND_TIMEOUT,
            |_| false,
        );
        assert_eq!(result.err().unwrap().kind(), ErrorKind::Interrupted);
    }

    #[test]
    fn commands_have_a_deadline_and_receive_input() {
        let echoed = run(&mut Command::new("cat"), Some("ação".as_bytes()), true).unwrap();
        assert_eq!(echoed.text(), "ação");
        let started = Instant::now();
        // O filho também segura a saída, como o `cat` do wl-paste.
        let mut stuck = Command::new("sh");
        stuck.args(["-c", "sleep 30 & wait"]);
        assert!(run(&mut stuck, None, true).is_err());
        assert!(started.elapsed() < COMMAND_TIMEOUT * 2);
    }

    // Falha sob o Rosetta do Docker, cujo posix_spawnp aceita programa que não existe.
    #[test]
    fn missing_programs_are_named() {
        let missing = query("prosa-programa-inexistente", &[]).err().unwrap();
        assert!(missing.to_string().contains("não está instalado"));
    }

    #[test]
    fn opens_only_web_addresses() {
        for url in ["file:///etc/passwd", "--help", "javascript:alert(1)", ""] {
            assert!(Linux::new().open_url(url).is_err(), "{url}");
        }
    }

    /// Testes contra uma sessão real (Hyprland ou Sway) com foot, wl-clipboard e zenity:
    /// `cargo test -p prosa-platform live_ -- --ignored --test-threads=1`
    mod live {
        use super::*;

        const TEXT: &str =
            "Olá, você já viu a ação do avô? “Não”, disse João…\nÀ noite: €5, 漢字 🎉";

        /// Terminal que grava em arquivo tudo o que recebe.
        struct Terminal {
            child: Child,
            file: PathBuf,
            target: Target,
        }

        impl Terminal {
            fn open(p: &Linux, name: &str) -> Self {
                let file = env::temp_dir().join(format!("prosa-{name}"));
                let _ = fs::remove_file(&file);
                let script = format!("stty -icanon -echo; exec cat > {}", file.display());
                let child = Command::new("foot")
                    .args(["-T", name, "sh", "-c", &script])
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap();
                let target = until(|| {
                    let t = p.active_target().unwrap();
                    (t.title == name && file.exists()).then_some(t)
                });
                Self {
                    child,
                    file,
                    target,
                }
            }

            fn received(&self) -> String {
                fs::read_to_string(&self.file).unwrap()
            }
        }

        impl Drop for Terminal {
            fn drop(&mut self) {
                let _ = self.child.kill();
                let _ = self.child.wait();
            }
        }

        fn until<T>(f: impl Fn() -> Option<T>) -> T {
            let started = Instant::now();
            loop {
                if let Some(v) = f() {
                    return v;
                }
                assert!(
                    started.elapsed() < Duration::from_secs(20),
                    "tempo esgotado"
                );
                thread::sleep(Duration::from_millis(50));
            }
        }

        fn insert(p: &Linux, target: &Target, text: &str) -> Result<Delivery> {
            p.insert(target, text, &AtomicBool::new(false))
        }

        fn copied() -> String {
            Clipboard::Wayland.read(PLAIN).unwrap().text()
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_pastes_and_gives_the_clipboard_back() {
            let p = Linux::new();
            p.set_clipboard("cópia anterior: maçã").unwrap();
            let field = Terminal::open(&p, "campo");
            assert!(field.target.terminal);
            assert_eq!(insert(&p, &field.target, TEXT).unwrap(), Delivery::Pasted);
            until(|| (field.received() == TEXT).then_some(()));
            until(|| (copied() == "cópia anterior: maçã").then_some(()));
            // Duas inserções seguidas não trocam a cópia original pela ditada.
            insert(&p, &field.target, "um ").unwrap();
            insert(&p, &field.target, "dois").unwrap();
            until(|| (field.received() == format!("{TEXT}um dois")).then_some(()));
            until(|| (copied() == "cópia anterior: maçã").then_some(()));
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_pastes_repeated_and_distinct_text_in_order() {
            let p = Linux::new();
            let field = Terminal::open(&p, "sequência");
            p.set_clipboard("ação").unwrap();
            // O primeiro ditado já estava na área de transferência. Pedimos as
            // próximas inserções sem aguardar o terminal entre elas.
            let parts = ["ação", "ação", " ~ ", "café\n🎉", "fim"];
            for part in parts {
                assert_eq!(insert(&p, &field.target, part).unwrap(), Delivery::Pasted);
            }
            finish(&mut lock(&p.pending));
            until(|| (field.received() == parts.concat()).then_some(()));
            assert_eq!(copied(), "ação");
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_refuses_a_replaced_clipboard_before_paste() {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

            const REPLACEMENT: &str = "PROSA_TEST_CLIPBOARD_REPLACEMENT";
            let p = Linux::new();
            if env::var_os(REPLACEMENT).is_some() {
                let target = p.active_target().unwrap();
                assert_eq!(target.title, "troca-antes-da-tecla");
                assert!(matches!(
                    insert(&p, &target, "ditado").unwrap(),
                    Delivery::NotDelivered(_)
                ));
                finish(&mut lock(&p.pending));
                return;
            }

            let field = Terminal::open(&p, "troca-antes-da-tecla");
            p.set_clipboard("antes").unwrap();
            // Só o processo filho recebe o PATH alterado. Após a escrita real do
            // ditado e antes de retornar ao Prosa, simula outra cópia com o mesmo
            // prefixo. Comparar apenas os primeiros bytes deixaria passar a troca.
            let dir = env::temp_dir().join(format!("prosa-clipboard-{}", std::process::id()));
            fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
            let wrapper = dir.join("wl-copy");
            fs::write(
                &wrapper,
                r#"#!/bin/sh
set -e
PATH="${PATH#*:}"
wl-copy "$@"
if [ "$3" = "--sensitive" ]; then
    printf %s "$PROSA_TEST_CLIPBOARD_REPLACEMENT" | wl-copy --type text/plain
fi
"#,
            )
            .unwrap();
            fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
            let path = env::var_os("PATH").unwrap();
            let paths = std::iter::once(dir.clone()).chain(env::split_paths(&path));
            let other = "ditado de outro aplicativo";
            let status = Command::new(env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    "linux::tests::live::live_refuses_a_replaced_clipboard_before_paste",
                ])
                .env("PATH", env::join_paths(paths).unwrap())
                .env(REPLACEMENT, other)
                .status();
            fs::remove_file(wrapper).unwrap();
            fs::remove_dir(dir).unwrap();
            assert!(status.unwrap().success());
            assert_eq!(copied(), other);
            // Uma colagem de controle comprova que o terminal recebe teclas e
            // não recebeu o ditado nem a cópia concorrente.
            assert_eq!(insert(&p, &field.target, "ok").unwrap(), Delivery::Pasted);
            finish(&mut lock(&p.pending));
            until(|| (field.received() == "ok").then_some(()));
            assert_eq!(copied(), other);
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_refuses_when_focus_changed_or_window_closed() {
            let p = Linux::new();
            p.set_clipboard("intacta").unwrap();
            let origin = Terminal::open(&p, "origem");
            let other = Terminal::open(&p, "outra");
            let refused = Delivery::NotDelivered(FOCUS_LOST.into());
            assert_eq!(insert(&p, &origin.target, TEXT).unwrap(), refused);
            // A troca também é notada depois que o texto já está na área de transferência.
            assert_eq!(
                p.desktop.paste(&origin.target, &|| Ok(None)).unwrap(),
                refused
            );
            let gone = origin.target.clone();
            let received = origin.received();
            drop(origin);
            assert_eq!(insert(&p, &gone, TEXT).unwrap(), refused);
            thread::sleep(Duration::from_millis(500));
            assert_eq!((received.as_str(), other.received().as_str()), ("", ""));
            assert_eq!(copied(), "intacta");
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_restores_images_and_empty_clipboard() {
            let p = Linux::new();
            let field = Terminal::open(&p, "imagem");
            let png: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
            let clip = Clipboard::Wayland;
            clip.write("image/png", &png, false).unwrap();
            insert(&p, &field.target, "x").unwrap();
            until(|| (clip.types().unwrap() == ["image/png"]).then_some(()));
            assert_eq!(clip.read("image/png").unwrap().bytes, png);

            query("wl-copy", &["--clear"]).unwrap();
            insert(&p, &field.target, "y").unwrap();
            until(|| (field.received() == "xy").then_some(()));
            until(|| clip.types().unwrap().is_empty().then_some(()));
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_gives_back_every_format_of_a_rich_copy() {
            let format = |mime: &str, text: &str| Format {
                mime: mime.into(),
                bytes: text.into(),
            };
            let rich = [
                format(PLAIN, "negrito"),
                format("text/html", "<b>negrito</b>"),
                format("application/x-proprio", "\0\u{1}"),
            ];
            serve(rich.to_vec()).unwrap();
            let clip = Clipboard::Wayland;
            let intact = || {
                rich.iter()
                    .all(|f| clip.read(&f.mime).unwrap().bytes == f.bytes)
            };
            assert!(intact());
            let p = Linux::new();
            let field = Terminal::open(&p, "formatado");
            for (typed, all) in [("um ", "um "), ("dois", "um dois")] {
                assert_eq!(insert(&p, &field.target, typed).unwrap(), Delivery::Pasted);
                until(|| (field.received() == all).then_some(()));
                finish(&mut lock(&p.pending));
                assert!(intact());
            }
            // Ao sair, o wl-copy assume pelo menos o texto.
            p.shutdown();
            until(|| (!clip.types().unwrap().iter().any(|t| t == "text/html")).then_some(()));
            assert_eq!(copied(), "negrito");
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_keeps_a_clipboard_it_cannot_read() {
            let p = Linux::new();
            let field = Terminal::open(&p, "travada");
            // Um dono que nunca entrega o conteúdo, como um app travado.
            let owner = Helper(
                Command::new("wl-copy")
                    .args(["--foreground", "insubstituível"])
                    .spawn()
                    .unwrap(),
            );
            until(|| (copied() == "insubstituível").then_some(()));
            let signal = |s| unsafe { libc::kill(owner.0.id() as i32, s) };
            signal(libc::SIGSTOP);
            let delivery = insert(&p, &field.target, TEXT);
            signal(libc::SIGCONT);
            assert_eq!(
                delivery.unwrap(),
                Delivery::NotDelivered(CLIPBOARD_BUSY.into())
            );
            assert_eq!(
                (copied().as_str(), field.received().as_str()),
                ("insubstituível", "")
            );
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_cancel_stops_the_paste() {
            let p = Linux::new();
            p.set_clipboard("intacta").unwrap();
            let field = Terminal::open(&p, "cancelada");
            let on = AtomicBool::new(true);
            let cancelled = p.insert(&field.target, TEXT, &on);
            assert!(matches!(cancelled, Err(Error::Cancelled)));
            // Cancelar com o texto já na área de transferência também vale.
            let late = p.desktop.paste(&field.target, &|| Err(Error::Cancelled));
            assert!(matches!(late, Err(Error::Cancelled)));
            thread::sleep(Duration::from_millis(500));
            assert_eq!(
                (copied().as_str(), field.received().as_str()),
                ("intacta", "")
            );
        }

        /// Processo encerrado ao soltar.
        struct Helper(Child);

        impl Drop for Helper {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        /// Diálogo do zenity (GTK) já em foco e respondendo pela acessibilidade.
        fn dialog(p: &Linux, kind: &str) -> (Helper, Target) {
            let child = Command::new("zenity")
                .args([kind.to_owned(), format!("--title={kind}")])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let target = until(|| {
                let t = p.active_target().unwrap();
                (t.title == kind && t.editable.is_some()).then_some(t)
            });
            (Helper(child), target)
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_reads_gtk_text_but_never_passwords() {
            let p = Linux::new();
            let (entry, target) = dialog(&p, "--entry");
            assert_eq!(p.field_text(&target).unwrap().as_deref(), Some(""));
            let text = "Fala com a Thaís";
            assert_eq!(insert(&p, &target, text).unwrap(), Delivery::Pasted);
            until(|| (p.field_text(&target).unwrap().as_deref() == Some(text)).then_some(()));
            drop(entry);
            let (_password, password) = dialog(&p, "--password");
            assert_eq!(password.editable, Some(false));
            assert!(query("wtype", &["teste"]).unwrap().ok);
            assert_eq!(p.field_text(&password).unwrap(), None);
            assert_eq!(p.field_text(&target).unwrap(), None);
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_never_pastes_into_a_password_field() {
            let p = Linux::new();
            p.set_clipboard("intacta").unwrap();
            // Terminais não respondem, e isso não pode virar "não aceita texto".
            assert_eq!(Terminal::open(&p, "mudo").target.editable, None);
            let (entry, target) = dialog(&p, "--entry");
            assert_eq!(target.editable, Some(true));
            assert_eq!(insert(&p, &target, TEXT).unwrap(), Delivery::Pasted);
            finish(&mut lock(&p.pending));
            drop(entry);

            let (_password, target) = dialog(&p, "--password");
            assert_eq!(target.editable, Some(false));
            // O foco chegou à senha só depois do início da gravação.
            let before = Target {
                editable: None,
                ..target
            };
            assert_eq!(
                insert(&p, &before, TEXT).unwrap(),
                Delivery::NotDelivered(PASSWORD.into())
            );
            assert_eq!(copied(), "intacta");
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_keeps_what_the_user_copied_meanwhile() {
            let p = Linux::new();
            p.set_clipboard("antes").unwrap();
            let field = Terminal::open(&p, "concorrente");
            insert(&p, &field.target, TEXT).unwrap();
            until(|| (field.received() == TEXT).then_some(()));
            Clipboard::Wayland.write(PLAIN, b"nova", false).unwrap();
            finish(&mut lock(&p.pending));
            assert_eq!(copied(), "nova");
            // O botão copiar cancela a restauração em andamento.
            insert(&p, &field.target, TEXT).unwrap();
            p.set_clipboard("do cartão").unwrap();
            thread::sleep(READ_TIME + Duration::from_millis(500));
            assert_eq!(copied(), "do cartão");
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_selection_belongs_to_the_window_where_it_was_made() {
            let select = |text: &str| {
                run(
                    Command::new("wl-copy").arg("--primary"),
                    Some(text.as_bytes()),
                    false,
                )
                .unwrap();
            };
            select("antiga, de antes do app abrir");
            let p = Linux::new();
            let first = Terminal::open(&p, "seleção");
            thread::sleep(Duration::from_secs(1));
            assert_eq!(p.selected_text(&first.target).unwrap(), None);
            select("trecho com ção");
            let found = until(|| p.selected_text(&first.target).unwrap());
            assert_eq!(found, "trecho com ção");
            let second = Terminal::open(&p, "vizinha");
            assert_eq!(p.selected_text(&second.target).unwrap(), None);
            query("wl-copy", &["--primary", "--clear"]).unwrap();
            until(|| {
                p.selected_text(&first.target)
                    .unwrap()
                    .is_none()
                    .then_some(())
            });
        }

        /// Para ver o que cada app responde: deixe-o em foco e rode com `--nocapture`.
        #[test]
        #[ignore = "diagnóstico"]
        fn live_prints_the_focused_field() {
            let (target, pid) = Linux::new().desktop.window().unwrap();
            let started = Instant::now();
            let field = field::focused(pid);
            println!(
                "{} ({pid}): {field:?} em {:?}",
                target.app,
                started.elapsed()
            );
        }

        /// Precisa de um teclado real: segure Ctrl por um instante quando o teste pedir.
        #[test]
        #[ignore = "precisa de uma sessão Hyprland e de alguém no teclado"]
        fn live_waits_for_held_modifiers() {
            let p = Linux::new();
            let field = Terminal::open(&p, "segurando");
            println!("segure Ctrl");
            let down = || {
                let out = query("hyprctl", &["repl", "hl.is_key_down(37)"]).unwrap();
                out.text().contains("true").then_some(())
            };
            until(down);
            assert_eq!(insert(&p, &field.target, TEXT).unwrap(), Delivery::Pasted);
            assert!(down().is_none());
            until(|| (field.received() == TEXT).then_some(()));
        }

        #[test]
        #[ignore = "precisa de um servidor de áudio"]
        fn live_mutes_and_restores_each_stream() {
            let play = |app: &str| {
                let child = Command::new("pacat")
                    .args(["--client-name", app, "/dev/zero"])
                    .spawn()
                    .unwrap();
                until(|| {
                    streams()
                        .unwrap()
                        .into_iter()
                        .find(|s| s.app == app)
                        .map(|s| s.index)
                });
                child
            };
            let muted = |app: &str| {
                let found = streams().unwrap().into_iter().find(|s| s.app == app);
                found.unwrap().muted
            };
            let mut players = vec![play("player"), play("silenciado")];
            let silent = streams()
                .unwrap()
                .into_iter()
                .find(|s| s.app == "silenciado");
            assert!(set_mute(silent.unwrap().index, true));

            let guard = Linux::new().mute_others().unwrap();
            assert!(muted("player") && muted("silenciado"));
            // A faixa acaba e o mesmo app abre outra, ainda durante a gravação.
            let mut ended = players.remove(0);
            ended.kill().unwrap();
            ended.wait().unwrap();
            until(|| {
                streams()
                    .unwrap()
                    .iter()
                    .all(|s| s.app != "player")
                    .then_some(())
            });
            players.push(play("player"));
            println!("a nova faixa nasceu muda: {}", muted("player"));
            drop(guard);
            assert!(!muted("player"));
            assert!(muted("silenciado"));
            let file = state_file().unwrap();
            assert!(!file.exists());
            // Uma queda durante a gravação: ninguém solta o guarda, a próxima abertura desfaz.
            std::mem::forget(Linux::new().mute_others().unwrap());
            assert!(muted("player") && file.exists());
            Linux::new().recover_audio();
            until(|| (!muted("player") && !file.exists()).then_some(()));
            assert!(muted("silenciado"));
            for mut child in players {
                child.kill().unwrap();
                child.wait().unwrap();
            }
        }
    }
}
