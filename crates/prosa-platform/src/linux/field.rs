//! Tipo do campo em foco, por duas fontes. Nem todo app responde a uma delas; sem resposta, o
//! tipo é desconhecido e nunca é adivinhado.
//!
//! - Fcitx5, que o Omarchy já deixa aberto: o app avisa ao método de entrada que o campo é de
//!   senha. Chromium, Electron e o campo de senha do GTK 4 avisam; o Firefox, não.
//! - Acessibilidade (AT-SPI): GTK 3 e 4 respondem sempre. Qt e Firefox, só com a acessibilidade
//!   da sessão ligada (`gsettings set org.gnome.desktop.interface toolkit-accessibility true`).
//!   O Chromium pede, além dela, `--force-renderer-accessibility`.
//!
//! Terminais ficam de fora: um `sudo` pedindo senha é igual a qualquer outro texto.
use dbus::{
    arg::{AppendAll, ReadAll},
    blocking::Connection,
    channel::Channel,
    Message, Path,
};
use std::{
    collections::HashMap,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// Prazo da consulta inteira; roda antes de cada colagem.
const LIMIT: Duration = Duration::from_millis(400);

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";

const ACTIVE: u32 = 1;
const EDITABLE: u32 = 7;
const FOCUSED: u32 = 12;
const SHOWING: u32 = 25;
const READ_ONLY: u32 = 43;

const PASSWORD_TEXT: u32 = 40;
const TEXT: u32 = 61;
/// Caixa de seleção, imagem, rótulo, aba, botão, opção, controle deslizante, botão de
/// alternância, link, página da web e interruptor. Canvas, terminais, listas e células ficam de
/// fora: há editores próprios que se anunciam assim.
const NOT_TEXT: &[u32] = &[7, 27, 29, 37, 43, 44, 51, 62, 88, 95, 130];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Password,
    Editable,
    /// Botão, página, campo só de leitura: a tecla de colar não faria nada.
    Fixed,
}

/// `None` quando o app do processo `pid` não diz o que está em foco.
pub fn focused(pid: u32) -> Option<Field> {
    if pid == 0 {
        return None;
    }
    // Conectar ao barramento não tem prazo próprio, por isso a consulta fica numa thread.
    let (answer, wait) = mpsc::channel();
    let deadline = Instant::now() + LIMIT;
    thread::spawn(move || answer.send(search(pid, deadline)));
    wait.recv_timeout(LIMIT).ok().flatten()
}

fn search(pid: u32, deadline: Instant) -> Option<Field> {
    let session = Connection::new_session().ok()?;
    if input_method(&session).is_some_and(|report| typing_password(&report)) {
        return Some(Field::Password);
    }
    let bus = Bus::open(&session, deadline)?;
    let found = bus.focused(pid)?;
    // Alguns apps marcam também o miolo do campo.
    let kinds: Vec<Field> = found.iter().filter_map(|n| bus.kind(n)).collect();
    [Field::Password, Field::Editable, Field::Fixed]
        .into_iter()
        .find(|kind| kinds.contains(kind))
}

/// Só a falta de suporte permite tentar a seleção. Senha e falha de verificação não.
pub enum Reading {
    Text(String),
    Selection,
}

const MAX_CHARS: i32 = 60_000;

pub fn read(pid: u32, deadline: Instant) -> Option<Reading> {
    let session = Connection::new_session().ok()?;
    if pid == 0 || input_method(&session).is_some_and(|report| typing_password(&report)) {
        return None;
    }
    let Some(bus) = Bus::open(&session, deadline) else {
        return Some(Reading::Selection);
    };
    let Some(found) = bus.focused(pid) else {
        return Some(Reading::Selection);
    };
    // Confira todos os papéis antes do primeiro GetText.
    let mut editable = None;
    for node in found {
        let (role,): (u32,) = bus.call(&node, ACCESSIBLE, "GetRole", ())?;
        let states = bus.states(&node)?;
        if role == PASSWORD_TEXT || !states.has(FOCUSED) {
            return None;
        }
        if classify(role, states) == Some(Field::Editable) {
            editable = Some(node);
        }
    }
    let Some(node) = editable else {
        return Some(Reading::Selection);
    };
    let Some((text,)): Option<(String,)> = bus.call(
        &node,
        "org.a11y.atspi.Text",
        "GetText",
        (0i32, MAX_CHARS + 1),
    ) else {
        return Some(Reading::Selection);
    };
    checked_text(text)
}

fn checked_text(text: String) -> Option<Reading> {
    if masked(&text) || text.chars().count() > MAX_CHARS as usize {
        return None;
    }
    Some(Reading::Text(text))
}

/// Relatório do Fcitx5 sobre quem está recebendo o que se digita. Não contém texto do usuário.
fn input_method(session: &Connection) -> Option<String> {
    const TIMEOUT: Duration = Duration::from_millis(100);
    let mut ask = Message::call_with_args(
        "org.fcitx.Fcitx5",
        "/controller",
        "org.fcitx.Fcitx.Controller1",
        "DebugInfo",
        (),
    );
    // Só pergunta a quem já está aberto; sem isto o D-Bus abriria o Fcitx5.
    ask.set_auto_start(false);
    let reply = session
        .channel()
        .send_with_reply_and_block(ask, TIMEOUT)
        .ok()?;
    reply.read1().ok()
}

/// Linhas como `IC [4d3a…] program:chromium frontend:wayland_v2 cap:7a focus:1`.
fn typing_password(report: &str) -> bool {
    const PASSWORD: u64 = 1 << 3;
    report
        .lines()
        .filter(|line| line.split_whitespace().any(|word| word == "focus:1"))
        .filter_map(|line| line.split_whitespace().find_map(|w| w.strip_prefix("cap:")))
        .filter_map(|flags| u64::from_str_radix(flags, 16).ok())
        .any(|flags| flags & PASSWORD != 0)
}

/// Nome no barramento e caminho do objeto.
type Node = (String, Path<'static>);

/// Objeto, app, pai, posição, número de filhos, interfaces, nome, papel, descrição, estados.
type Item = (
    Node,
    Node,
    Node,
    i32,
    i32,
    Vec<String>,
    String,
    u32,
    String,
    Vec<u32>,
);

/// No GTK 4 cada janela tem o seu campo em foco; vale o da janela pedida.
fn in_window(items: Vec<Item>, window: &Node) -> Vec<Node> {
    let parents: HashMap<Node, Node> = items
        .iter()
        .map(|item| (item.0.clone(), item.2.clone()))
        .collect();
    let inside = |node: &Node| {
        std::iter::successors(Some(node), |n| parents.get(*n))
            .take(parents.len() + 1)
            .any(|n| n == window)
    };
    items
        .into_iter()
        .filter(|item| States::new(&item.9).has(FOCUSED))
        .map(|item| item.0)
        .filter(inside)
        .collect()
}

#[derive(Clone, Copy)]
struct States(u64);

impl States {
    fn new(words: &[u32]) -> Self {
        let word = |i| u64::from(words.get(i).copied().unwrap_or_default());
        Self(word(0) | word(1) << 32)
    }

    fn has(self, state: u32) -> bool {
        self.0 >> state & 1 == 1
    }
}

struct Bus {
    conn: Connection,
    deadline: Instant,
}

impl Bus {
    fn open(session: &Connection, deadline: Instant) -> Option<Self> {
        let left = deadline.saturating_duration_since(Instant::now());
        let (address,): (String,) = session
            .with_proxy("org.a11y.Bus", "/org/a11y/bus", left)
            .method_call("org.a11y.Bus", "GetAddress", ())
            .ok()?;
        let mut channel = Channel::open_private(&address).ok()?;
        channel.register().ok()?;
        Some(Self {
            conn: channel.into(),
            deadline,
        })
    }

    /// `None` também quando o prazo acaba: a busca toda para por aí.
    fn call<R: ReadAll + 'static>(
        &self,
        (name, path): &Node,
        interface: &str,
        method: &str,
        args: impl AppendAll,
    ) -> Option<R> {
        let left = self.deadline.checked_duration_since(Instant::now())?;
        self.conn
            .with_proxy(name.as_str(), path, left)
            .method_call(interface, method, args)
            .ok()
    }

    fn children(&self, node: &Node) -> Option<Vec<Node>> {
        self.call(node, ACCESSIBLE, "GetChildren", ())
            .map(|(list,)| list)
    }

    fn states(&self, node: &Node) -> Option<States> {
        let (words,): (Vec<u32>,) = self.call(node, ACCESSIBLE, "GetState", ())?;
        Some(States::new(&words))
    }

    fn belongs(&self, name: &str, pid: u32) -> bool {
        const DBUS: &str = "org.freedesktop.DBus";
        let daemon = (DBUS.to_owned(), Path::from("/org/freedesktop/DBus"));
        self.call(&daemon, DBUS, "GetConnectionUnixProcessID", (name,)) == Some((pid,))
    }

    fn focused(&self, pid: u32) -> Option<Vec<Node>> {
        let registry = (
            "org.a11y.atspi.Registry".to_owned(),
            Path::from("/org/a11y/atspi/accessible/root"),
        );
        let mut windows: Vec<Node> = self
            .children(&registry)?
            .iter()
            .filter(|app| self.belongs(&app.0, pid))
            .flat_map(|app| self.children(app).unwrap_or_default())
            .collect();
        let active = windows
            .iter()
            .position(|w| self.states(w).is_some_and(|s| s.has(ACTIVE)));
        // O Chromium demora a se dizer ativo; com uma janela só, o compositor já respondeu.
        let window = match (active, windows.len()) {
            (Some(i), _) => windows.swap_remove(i),
            (None, 1) => windows.remove(0),
            _ => return None,
        };
        let mut found = self.matches(&window);
        if found.is_empty() {
            found = self.cached(&window);
        }
        if found.is_empty() {
            self.walk(&window, 0, &mut found)?;
        }
        Some(found)
    }

    /// Busca feita dentro do app, numa chamada só.
    fn matches(&self, window: &Node) -> Vec<Node> {
        const ALL: i32 = 1;
        const IN_ORDER: u32 = 1;
        let none = Vec::<i32>::new();
        let rule = (
            vec![1i32 << FOCUSED, 0],
            ALL,
            HashMap::<String, String>::new(),
            ALL,
            none,
            ALL,
            Vec::<String>::new(),
            ALL,
            false,
        );
        let args = (rule, IN_ORDER, 8i32, true);
        self.call(window, "org.a11y.atspi.Collection", "GetMatches", args)
            .map(|(list,)| list)
            .unwrap_or_default()
    }

    /// Também numa chamada só, e a que o GTK 4 oferece: o app entrega os objetos que já montou,
    /// entre eles o que está em foco e todos acima dele.
    fn cached(&self, window: &Node) -> Vec<Node> {
        let cache = (window.0.clone(), Path::from("/org/a11y/atspi/cache"));
        let items: Option<(Vec<Item>,)> = self.call(&cache, "org.a11y.atspi.Cache", "GetItems", ());
        in_window(items.map(|(list,)| list).unwrap_or_default(), window)
    }

    fn walk(&self, node: &Node, depth: u32, found: &mut Vec<Node>) -> Option<()> {
        const MAX_DEPTH: u32 = 60;
        let states = self.states(node)?;
        if depth > MAX_DEPTH || !states.has(SHOWING) {
            return Some(());
        }
        if states.has(FOCUSED) {
            found.push(node.clone());
        }
        for child in self.children(node)? {
            self.walk(&child, depth + 1, found)?;
        }
        Some(())
    }

    fn kind(&self, node: &Node) -> Option<Field> {
        let (role,): (u32,) = self.call(node, ACCESSIBLE, "GetRole", ())?;
        let kind = classify(role, self.states(node)?);
        // No GTK 4, um campo comum com o texto oculto não se declara de senha, mas entrega as
        // bolinhas no lugar das letras. Vazio, ele é indistinguível.
        if role == TEXT && kind == Some(Field::Editable) {
            let shown: Option<(String,)> =
                self.call(node, "org.a11y.atspi.Text", "GetText", (0i32, 64i32));
            if shown.is_some_and(|(text,)| masked(&text)) {
                return Some(Field::Password);
            }
        }
        kind
    }
}

fn classify(role: u32, states: States) -> Option<Field> {
    if role == PASSWORD_TEXT {
        Some(Field::Password)
    } else if states.has(READ_ONLY) {
        Some(Field::Fixed)
    } else if states.has(EDITABLE) {
        Some(Field::Editable)
    } else {
        NOT_TEXT.contains(&role).then_some(Field::Fixed)
    }
}

fn masked(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c == '●')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn states(list: &[u32]) -> States {
        States(list.iter().fold(0, |all, s| all | 1 << s))
    }

    #[test]
    fn a_password_is_never_an_editable_field() {
        let on = states(&[EDITABLE, FOCUSED, SHOWING]);
        assert_eq!(classify(PASSWORD_TEXT, on), Some(Field::Password));
        assert_eq!(classify(TEXT, on), Some(Field::Editable));
        assert!(masked("●●●"));
        assert!(!masked("") && !masked("● item") && !masked("texto"));
    }

    #[test]
    fn a_clear_is_distinct_from_hidden_or_truncated_text() {
        assert!(matches!(checked_text(String::new()), Some(Reading::Text(t)) if t.is_empty()));
        assert!(checked_text("●●●".into()).is_none());
        assert!(checked_text("á".repeat(MAX_CHARS as usize)).is_some());
        assert!(checked_text("a".repeat(MAX_CHARS as usize + 1)).is_none());
    }

    #[test]
    fn the_input_method_tells_a_password_apart() {
        // Respostas reais do Fcitx5 5.1.25 com o Chromium em cada campo.
        let report = |cap, focus| {
            format!(
                "Group [wayland:] has 2 InputContext(s)\n  IC [2514f7824ac24935a2998a02ec15fe58] \
                 program:chromium frontend:wayland_v2 cap:{cap} focus:{focus}\n  \
                 IC [957cb0b2a3c249fe8d747a590a3a8a88] program: frontend:wayland_v2 cap:{cap} \
                 focus:0\nGroup [x11::0] has 0 InputContext(s)\nInput Context without group\n"
            )
        };
        assert!(typing_password(&report("100000007a", 1)));
        assert!(!typing_password(&report("80072", 1)));
        // Botão em foco logo depois da senha: a marca fica, o foco não.
        assert!(!typing_password(&report("100000007a", 0)));
        assert!(!typing_password("") && !typing_password("focus:1 cap:zz"));
    }

    #[test]
    fn focus_counts_only_inside_the_asked_window() {
        let node = |path: &str| (":1.5".to_owned(), Path::from(path.to_owned()));
        let item = |path, parent, states: u32| -> Item {
            let app = node("/raiz");
            let (path, parent) = (node(path), node(parent));
            let text = String::new;
            let states = vec![states, 0];
            (
                path,
                app,
                parent,
                0,
                0,
                vec![],
                text(),
                TEXT,
                text(),
                states,
            )
        };
        let focus = 1 << FOCUSED;
        let items = vec![
            item("/raiz", "/raiz", 0),
            item("/a", "/raiz", 0),
            item("/a/caixa", "/a", 0),
            item("/a/campo", "/a/caixa", focus),
            item("/b", "/raiz", 0),
            item("/b/campo", "/b", focus),
        ];
        assert_eq!(in_window(items, &node("/a")), [node("/a/campo")]);
    }

    #[test]
    fn unknown_stays_unknown() {
        const TERMINAL: u32 = 60;
        const CANVAS: u32 = 6;
        const BUTTON: u32 = 43;
        let focus = states(&[FOCUSED]);
        assert_eq!(classify(TERMINAL, focus), None);
        assert_eq!(classify(CANVAS, focus), None);
        assert_eq!(classify(TEXT, focus), None);
        assert_eq!(classify(BUTTON, focus), Some(Field::Fixed));
        // O Qt mantém "editável" num campo só de leitura.
        let read_only = states(&[EDITABLE, READ_ONLY]);
        assert_eq!(classify(TEXT, read_only), Some(Field::Fixed));
        assert_eq!(focused(0), None);
    }
}
