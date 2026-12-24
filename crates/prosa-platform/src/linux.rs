//! Linux: Hyprland (Omarchy) primeiro; Sway e X11 pelas ferramentas de linha de comando
//! de cada um. Em outros ambientes Wayland (GNOME, KDE) não há como saber a janela em foco
//! nem enviar teclas, então o texto vai para o cartão.
use prosa_core::{
    config::Shortcuts,
    platform::{Delivery, HotkeyEvent, Permissions, Platform, Target},
    Error, Result,
};
use serde_json::Value;
use std::{
    collections::HashSet,
    env, fs,
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const COMMAND_TIMEOUT: Duration = Duration::from_secs(2);
/// Folga entre assumir a área de transferência e enviar a tecla.
const SETTLE: Duration = Duration::from_millis(60);
/// Tempo para o app de destino ler a área de transferência antes de ela ser devolvida.
const READ_TIME: Duration = Duration::from_millis(1000);
const MODIFIERS_TIMEOUT: Duration = Duration::from_secs(3);
/// Seleção mais antiga que isso provavelmente já foi esquecida pelo usuário.
const SELECTION_MAX_AGE: Duration = Duration::from_secs(5 * 60);

const FOCUS_LOST: &str = "A janela de origem não está mais em foco";
const LOCKED: &str = "A tela está bloqueada";
const KEY_HELD: &str = "Uma tecla modificadora continuou pressionada";
const NO_WINDOW: &str = "Não havia uma janela identificável em foco";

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
/// segundo plano (wl-copy, xclip), que manteria a saída aberta.
fn run(cmd: &mut Command, input: Option<&[u8]>, capture: bool) -> io::Result<Output> {
    let piped = |on| if on { Stdio::piped() } else { Stdio::null() };
    let mut child = cmd
        .stdin(piped(input.is_some()))
        .stdout(piped(capture))
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => io::Error::new(
                e.kind(),
                format!("{} não está instalado", cmd.get_program().to_string_lossy()),
            ),
            _ => e,
        })?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    thread::scope(|s| {
        if let (Some(mut pipe), Some(data)) = (stdin, input) {
            s.spawn(move || pipe.write_all(data));
        }
        let reader = stdout.map(|mut out| {
            s.spawn(move || {
                let mut bytes = vec![];
                out.read_to_end(&mut bytes).map(|_| bytes)
            })
        });
        let deadline = Instant::now() + COMMAND_TIMEOUT;
        let status = loop {
            match child.try_wait() {
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(2)),
                Ok(Some(status)) => break Ok(status),
                other => {
                    let _ = child.kill();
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
        let json = |program, args: &[&str]| -> io::Result<Value> {
            Ok(serde_json::from_slice(&query(program, args)?.bytes)?)
        };
        match self {
            Self::Hyprland => Ok(hyprland_target(&json("hyprctl", &["-j", "activewindow"])?)),
            Self::Sway => Ok(sway_target(&json("swaymsg", &["-t", "get_tree", "-r"])?)),
            Self::X11 => {
                let ask = |args: &[&str]| -> io::Result<String> {
                    Ok(query("xdotool", args)?.text().trim().to_owned())
                };
                let id = ask(&["getactivewindow"])?;
                if id.is_empty() {
                    return Ok(Target::default());
                }
                let class = ask(&["getwindowclassname", &id])?;
                let title = ask(&["getwindowname", &id])?;
                Ok(target(&id, &class, &title, false))
            }
            Self::Other => Ok(Target::default()),
        }
    }

    /// Envia a tecla de colar se o destino continuar em foco.
    fn paste(self, target: &Target) -> io::Result<Delivery> {
        if self == Self::Hyprland {
            if let Some(delivery) = hyprland_paste(target)? {
                return Ok(delivery);
            }
        }
        if self.active()?.id != target.id {
            return Ok(Delivery::NotDelivered(FOCUS_LOST.into()));
        }
        let sent = match (self, target.terminal) {
            (Self::X11, terminal) => {
                let keys = if terminal { "ctrl+shift+v" } else { "ctrl+v" };
                query("xdotool", &["key", "--clearmodifiers", keys])?
            }
            (_, true) => query(
                "wtype",
                &[
                    "-M", "ctrl", "-M", "shift", "-k", "v", "-m", "shift", "-m", "ctrl",
                ],
            )?,
            (_, false) => query("wtype", &["-M", "ctrl", "-k", "v", "-m", "ctrl"])?,
        };
        Ok(if sent.ok {
            Delivery::Pasted
        } else {
            Delivery::NotDelivered("O sistema recusou a tecla de colar".into())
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

fn sway_target(node: &Value) -> Target {
    fn focused(node: &Value) -> Option<&Value> {
        // Áreas de trabalho vazias também recebem foco, mas não têm pid.
        if node["focused"] == true && node["pid"].is_u64() {
            return Some(node);
        }
        ["nodes", "floating_nodes"]
            .iter()
            .filter_map(|k| node[k].as_array())
            .flatten()
            .find_map(focused)
    }
    focused(node).map_or_else(Target::default, |n| {
        let class = n["app_id"]
            .as_str()
            .or_else(|| n["window_properties"]["class"].as_str());
        target(
            &n["id"].to_string(),
            class.unwrap_or_default(),
            n["name"].as_str().unwrap_or_default(),
            false,
        )
    })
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
fn hyprland_paste(target: &Target) -> io::Result<Option<Delivery>> {
    let is_address = target
        .id
        .strip_prefix("0x")
        .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()));
    if !is_address {
        return Ok(Some(Delivery::NotDelivered(NO_WINDOW.into())));
    }
    // Com a tela bloqueada a janela ativa continua a mesma, mas não recebe o teclado.
    if query("hyprctl", &["-j", "locked"])?.text().contains("true") {
        return Ok(Some(Delivery::NotDelivered(LOCKED.into())));
    }
    let script = paste_script(&target.id, target.terminal);
    let deadline = Instant::now() + MODIFIERS_TIMEOUT;
    loop {
        // `eval` só devolve texto por erro, por isso o sucesso também é sinalizado assim.
        let reply = query("hyprctl", &["eval", &script])?.text();
        let refused = |why: &str| Ok(Some(Delivery::NotDelivered(why.into())));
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

#[derive(Debug, Clone, Copy)]
enum Clipboard {
    Wayland,
    X11,
}

#[derive(Debug, PartialEq, Eq)]
enum Saved {
    Empty,
    Data {
        mime: String,
        bytes: Vec<u8>,
        sensitive: bool,
    },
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
        // Grupo próprio: o processo que serve o conteúdo sobrevive ao fim do app.
        match run(cmd.process_group(0), Some(bytes), false)?.ok {
            true => Ok(()),
            false => Err(io::Error::other(
                "a área de transferência recusou o conteúdo",
            )),
        }
    }

    /// Guarda um formato só: wl-copy e xclip não oferecem vários ao mesmo tempo.
    fn save(self) -> io::Result<Saved> {
        let types = self.types()?;
        let Some(mime) = preferred_type(&types) else {
            return Ok(Saved::Empty);
        };
        let out = self.read(mime)?;
        if !out.ok {
            return Err(io::Error::other(
                "a área de transferência não pôde ser lida",
            ));
        }
        Ok(Saved::Data {
            mime: if is_plain(mime) { PLAIN } else { mime }.into(),
            bytes: out.bytes,
            sensitive: types.iter().any(|t| t == SENSITIVE_HINT),
        })
    }

    /// Devolve o conteúdo anterior, a menos que alguém já tenha copiado outra coisa.
    fn restore(self, saved: &Saved, ours: &str) -> io::Result<()> {
        let plain = match self {
            Self::Wayland => PLAIN,
            Self::X11 => "UTF8_STRING",
        };
        if self.read(plain)?.bytes != ours.as_bytes() {
            return Ok(());
        }
        match (saved, self) {
            (
                Saved::Data {
                    mime,
                    bytes,
                    sensitive,
                },
                _,
            ) => self.write(mime, bytes, *sensitive),
            (Saved::Empty, Self::Wayland) => query("wl-copy", &["--clear"]).map(drop),
            (Saved::Empty, Self::X11) => self.write(PLAIN, b"", false),
        }
    }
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
    selected_in: Arc<Mutex<Option<Origin>>>,
    last_selection: Mutex<String>,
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
            selected_in,
            last_selection: Mutex::default(),
            watcher: Mutex::new(watcher),
        }
    }
}

impl Platform for Linux {
    fn active_target(&self) -> Result<Target> {
        self.desktop.active().map_err(insert_error)
    }

    fn selected_text(&self, target: &Target) -> Result<Option<String>> {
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
            Desktop::X11 => query("xclip", &["-o", "-selection", "primary"]),
            // Sem data-control, o wl-paste rouba o foco para ler.
            _ => return Ok(None),
        }
        .map_err(insert_error)?;
        let text = if out.ok { out.text() } else { String::new() };
        if text.trim().is_empty() {
            return Ok(None);
        }
        // No X11 não há como saber a origem; ao menos o mesmo trecho nunca é usado duas vezes.
        if self.desktop == Desktop::X11 {
            let mut last = lock(&self.last_selection);
            if *last == text {
                return Ok(None);
            }
            last.clone_from(&text);
        }
        Ok(Some(text))
    }

    /// Sem leitura do campo pelo Wayland, vale o trecho que o usuário selecionar nele.
    fn field_text(&self, target: &Target) -> Result<Option<String>> {
        match self.desktop {
            Desktop::Hyprland | Desktop::Sway => self.selected_text(target),
            _ => Ok(None),
        }
    }

    fn insert(&self, target: &Target, text: &str) -> Result<Delivery> {
        let refused = |why: &str| Ok(Delivery::NotDelivered(why.into()));
        if text.is_empty() {
            return refused("Não há texto para inserir");
        }
        if self.desktop == Desktop::Other {
            return refused("Este ambiente não permite colar automaticamente");
        }
        if target.id.is_empty() {
            return refused(NO_WINDOW);
        }
        let mut pending = lock(&self.pending);
        finish(&mut pending);
        if self.desktop.active().map_err(insert_error)?.id != target.id {
            return refused(FOCUS_LOST);
        }

        let clipboard = self.clipboard;
        let saved = clipboard.save();
        clipboard
            .write(PLAIN, text.as_bytes(), true)
            .map_err(insert_error)?;
        thread::sleep(SETTLE);
        let delivery = self.desktop.paste(target);
        let pasted = matches!(delivery, Ok(Delivery::Pasted));
        if pasted {
            // O trecho selecionado foi substituído ou desmarcado.
            *lock(&self.selected_in) = None;
        }
        if let Ok(saved) = saved {
            let text = text.to_owned();
            let (cancel, cancelled) = mpsc::channel();
            let wait = if pasted { READ_TIME } else { Duration::ZERO };
            let thread = thread::spawn(move || {
                if cancelled.recv_timeout(wait).is_err() {
                    let _ = clipboard.restore(&saved, &text);
                }
            });
            *pending = Some(Pending { cancel, thread });
        }
        delivery.map_err(insert_error)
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
        let streams = streams().map_err(|e| Error::NotConfigured(format!("pactl ({e})")))?;
        let own = std::process::id().to_string();
        let mut muted = Muted {
            known: streams.iter().map(|s| s.index).collect(),
            streams: vec![],
        };
        for stream in streams {
            if !stream.muted && stream.pid != own && set_mute(stream.index, true) {
                muted.streams.push(stream);
            }
        }
        Ok(Box::new(muted))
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
        Permissions::default()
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
            return Err(fail("endereço não permitido".into()));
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
                Ok(Some(_)) => return Err(fail("nenhum navegador atendeu".into())),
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
            .ok_or_else(|| Error::Storage("HOME não está definido".into()))?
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

#[derive(Debug, PartialEq, Eq)]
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
        return Err(io::Error::other("sem servidor de áudio"));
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

struct Muted {
    known: HashSet<u64>,
    streams: Vec<Stream>,
}

impl Drop for Muted {
    fn drop(&mut self) {
        for stream in &self.streams {
            set_mute(stream.index, false);
        }
        // O WirePlumber lembra o mudo por aplicativo: um som aberto durante a gravação, no
        // lugar de um que silenciamos, nasce mudo e ficaria assim.
        for new in streams().unwrap_or_default() {
            let inherited = new.muted
                && !self.known.contains(&new.index)
                && self.streams.iter().any(|s| s.app == new.app);
            if inherited {
                set_mute(new.index, false);
            }
        }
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
        let t = sway_target(&tree);
        assert_eq!((t.id.as_str(), t.app.as_str()), ("9", "gimp"));
        let empty = json!({"nodes": [{"focused": true, "type": "workspace", "id": 3}]});
        assert_eq!(sway_target(&empty), Target::default());
    }

    #[test]
    fn never_puts_a_strange_address_in_the_script() {
        for id in ["", "0x", "12", r#"0x1" then os.execute("x") --"#] {
            let t = target(id, "foot", "", false);
            assert!(matches!(
                hyprland_paste(&t),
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
    fn commands_have_a_deadline_and_receive_input() {
        let echoed = run(&mut Command::new("cat"), Some("ação".as_bytes()), true).unwrap();
        assert_eq!(echoed.text(), "ação");
        let started = Instant::now();
        assert!(run(Command::new("sleep").arg("30"), None, true).is_err());
        assert!(started.elapsed() < COMMAND_TIMEOUT * 2);
        let missing = query("prosa-programa-inexistente", &[]).err().unwrap();
        assert!(missing.to_string().contains("não está instalado"));
    }

    #[test]
    fn opens_only_web_addresses() {
        for url in ["file:///etc/passwd", "--help", "javascript:alert(1)", ""] {
            assert!(Linux::new().open_url(url).is_err(), "{url}");
        }
    }

    /// Testes contra uma sessão real (Hyprland ou Sway) com foot, wl-clipboard e jq:
    /// `cargo test -p prosa-platform live_ -- --ignored --test-threads=1`
    mod live {
        use super::*;

        const TEXT: &str =
            "Olá, você já viu a ação do avô? “Não”, disse João…\nÀ noite: €5, 漢字 🎉";

        /// Terminal que grava em arquivo tudo o que recebe.
        struct Field {
            child: Child,
            file: PathBuf,
            target: Target,
        }

        impl Field {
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

        impl Drop for Field {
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

        fn copied() -> String {
            Clipboard::Wayland.read(PLAIN).unwrap().text()
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_pastes_and_gives_the_clipboard_back() {
            let p = Linux::new();
            p.set_clipboard("cópia anterior: maçã").unwrap();
            let field = Field::open(&p, "campo");
            assert!(field.target.terminal);
            assert_eq!(p.insert(&field.target, TEXT).unwrap(), Delivery::Pasted);
            until(|| (field.received() == TEXT).then_some(()));
            until(|| (copied() == "cópia anterior: maçã").then_some(()));
            // Duas inserções seguidas não trocam a cópia original pela ditada.
            p.insert(&field.target, "um ").unwrap();
            p.insert(&field.target, "dois").unwrap();
            until(|| (field.received() == format!("{TEXT}um dois")).then_some(()));
            until(|| (copied() == "cópia anterior: maçã").then_some(()));
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_refuses_when_focus_changed_or_window_closed() {
            let p = Linux::new();
            p.set_clipboard("intacta").unwrap();
            let origin = Field::open(&p, "origem");
            let other = Field::open(&p, "outra");
            let refused = Delivery::NotDelivered(FOCUS_LOST.into());
            assert_eq!(p.insert(&origin.target, TEXT).unwrap(), refused);
            // A troca também é notada depois que o texto já está na área de transferência.
            assert_eq!(p.desktop.paste(&origin.target).unwrap(), refused);
            let gone = origin.target.clone();
            let received = origin.received();
            drop(origin);
            assert_eq!(p.insert(&gone, TEXT).unwrap(), refused);
            thread::sleep(Duration::from_millis(500));
            assert_eq!((received.as_str(), other.received().as_str()), ("", ""));
            assert_eq!(copied(), "intacta");
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_restores_images_and_empty_clipboard() {
            let p = Linux::new();
            let field = Field::open(&p, "imagem");
            let png: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
            let clip = Clipboard::Wayland;
            clip.write("image/png", &png, false).unwrap();
            p.insert(&field.target, "x").unwrap();
            until(|| (clip.types().unwrap() == ["image/png"]).then_some(()));
            assert_eq!(clip.read("image/png").unwrap().bytes, png);

            query("wl-copy", &["--clear"]).unwrap();
            p.insert(&field.target, "y").unwrap();
            until(|| (field.received() == "xy").then_some(()));
            until(|| clip.types().unwrap().is_empty().then_some(()));
        }

        #[test]
        #[ignore = "precisa de uma sessão gráfica"]
        fn live_keeps_what_the_user_copied_meanwhile() {
            let p = Linux::new();
            p.set_clipboard("antes").unwrap();
            let field = Field::open(&p, "concorrente");
            p.insert(&field.target, TEXT).unwrap();
            until(|| (field.received() == TEXT).then_some(()));
            Clipboard::Wayland.write(PLAIN, b"nova", false).unwrap();
            finish(&mut lock(&p.pending));
            assert_eq!(copied(), "nova");
            // O botão copiar cancela a restauração em andamento.
            p.insert(&field.target, TEXT).unwrap();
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
            let first = Field::open(&p, "seleção");
            thread::sleep(Duration::from_secs(1));
            assert_eq!(p.selected_text(&first.target).unwrap(), None);
            select("trecho com ção");
            let found = until(|| p.selected_text(&first.target).unwrap());
            assert_eq!(found, "trecho com ção");
            let second = Field::open(&p, "vizinha");
            assert_eq!(p.selected_text(&second.target).unwrap(), None);
            query("wl-copy", &["--primary", "--clear"]).unwrap();
            until(|| {
                p.selected_text(&first.target)
                    .unwrap()
                    .is_none()
                    .then_some(())
            });
        }

        /// Precisa de um teclado real: segure Ctrl por um instante quando o teste pedir.
        #[test]
        #[ignore = "precisa de uma sessão Hyprland e de alguém no teclado"]
        fn live_waits_for_held_modifiers() {
            let p = Linux::new();
            let field = Field::open(&p, "segurando");
            println!("segure Ctrl");
            let down = || {
                let out = query("hyprctl", &["repl", "hl.is_key_down(37)"]).unwrap();
                out.text().contains("true").then_some(())
            };
            until(down);
            assert_eq!(p.insert(&field.target, TEXT).unwrap(), Delivery::Pasted);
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
            for mut child in players {
                child.kill().unwrap();
                child.wait().unwrap();
            }
        }
    }
}
