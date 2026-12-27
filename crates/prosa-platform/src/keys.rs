//! Leitura dos atalhos ("Fn", "AltRight+Space", "Mouse4") e detecção deles a partir de
//! teclas cruas. Puro: recebe teclas e instantes, devolve eventos.
//!
//! Um modificador sozinho pode ser o começo de outra combinação (Fn → Fn+Space) ou de um
//! caractere (AltGr+Q). Por isso ele espera [`CHORD_MS`] antes de valer. Se a segunda tecla
//! vier depois disso, sai um `Press` do novo modo sem que o primeiro atalho deixe de valer. Quem
//! sabe se ainda é cedo para trocar de modo é a sessão.
use prosa_core::{
    config::Shortcuts,
    platform::HotkeyEvent::{self, Cancel, Press, Release},
    session::Mode,
    Error, Result,
};
use prosa_i18n::t;
use std::{
    fmt,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub const CHORD_MS: u64 = 180;

static RECORDING: AtomicBool = AtomicBool::new(false);

/// O app avisa que há algo a cancelar, gravando ou processando. Só então a tecla de cancelar
/// deixa de chegar ao programa em foco.
pub fn set_recording(on: bool) {
    RECORDING.store(on, Ordering::Relaxed);
}

const NONE: u16 = u16::MAX;
/// Bit que marca, na tabela, os códigos de varredura estendidos do Windows.
const EXT: u16 = 0xE000;

/// Nome (o mesmo de `KeyboardEvent.code`), código virtual no macOS e código de varredura no
/// Windows. Os três são posições físicas, então o atalho não muda com o layout.
#[rustfmt::skip]
const KEYS: &[(&str, u16, u16)] = &[
    ("Fn", 63, NONE),
    ("ShiftLeft", 56, 0x2A), ("ShiftRight", 60, 0x36),
    ("ControlLeft", 59, 0x1D), ("ControlRight", 62, EXT | 0x1D),
    ("AltLeft", 58, 0x38), ("AltRight", 61, EXT | 0x38),
    ("MetaLeft", 55, EXT | 0x5B), ("MetaRight", 54, EXT | 0x5C),
    ("KeyA", 0, 0x1E), ("KeyB", 11, 0x30), ("KeyC", 8, 0x2E), ("KeyD", 2, 0x20),
    ("KeyE", 14, 0x12), ("KeyF", 3, 0x21), ("KeyG", 5, 0x22), ("KeyH", 4, 0x23),
    ("KeyI", 34, 0x17), ("KeyJ", 38, 0x24), ("KeyK", 40, 0x25), ("KeyL", 37, 0x26),
    ("KeyM", 46, 0x32), ("KeyN", 45, 0x31), ("KeyO", 31, 0x18), ("KeyP", 35, 0x19),
    ("KeyQ", 12, 0x10), ("KeyR", 15, 0x13), ("KeyS", 1, 0x1F), ("KeyT", 17, 0x14),
    ("KeyU", 32, 0x16), ("KeyV", 9, 0x2F), ("KeyW", 13, 0x11), ("KeyX", 7, 0x2D),
    ("KeyY", 16, 0x15), ("KeyZ", 6, 0x2C),
    ("Digit1", 18, 0x02), ("Digit2", 19, 0x03), ("Digit3", 20, 0x04), ("Digit4", 21, 0x05),
    ("Digit5", 23, 0x06), ("Digit6", 22, 0x07), ("Digit7", 26, 0x08), ("Digit8", 28, 0x09),
    ("Digit9", 25, 0x0A), ("Digit0", 29, 0x0B),
    ("Minus", 27, 0x0C), ("Equal", 24, 0x0D), ("BracketLeft", 33, 0x1A),
    ("BracketRight", 30, 0x1B), ("Backslash", 42, 0x2B), ("Semicolon", 41, 0x27),
    ("Quote", 39, 0x28), ("Backquote", 50, 0x29), ("Comma", 43, 0x33), ("Period", 47, 0x34),
    ("Slash", 44, 0x35), ("IntlBackslash", 10, 0x56), ("IntlRo", 94, 0x73),
    ("Space", 49, 0x39), ("Tab", 48, 0x0F), ("Enter", 36, 0x1C), ("Backspace", 51, 0x0E),
    ("Escape", 53, 0x01), ("Insert", 114, EXT | 0x52), ("Delete", 117, EXT | 0x53),
    ("Home", 115, EXT | 0x47), ("End", 119, EXT | 0x4F), ("PageUp", 116, EXT | 0x49),
    ("PageDown", 121, EXT | 0x51), ("ArrowUp", 126, EXT | 0x48), ("ArrowDown", 125, EXT | 0x50),
    ("ArrowLeft", 123, EXT | 0x4B), ("ArrowRight", 124, EXT | 0x4D),
    ("ContextMenu", 110, EXT | 0x5D), ("PrintScreen", NONE, EXT | 0x37),
    ("ScrollLock", NONE, 0x46), ("Pause", NONE, 0x45),
    ("F1", 122, 0x3B), ("F2", 120, 0x3C), ("F3", 99, 0x3D), ("F4", 118, 0x3E),
    ("F5", 96, 0x3F), ("F6", 97, 0x40), ("F7", 98, 0x41), ("F8", 100, 0x42),
    ("F9", 101, 0x43), ("F10", 109, 0x44), ("F11", 103, 0x57), ("F12", 111, 0x58),
    ("F13", 105, 0x64), ("F14", 107, 0x65), ("F15", 113, 0x66), ("F16", 106, 0x67),
    ("F17", 64, 0x68), ("F18", 79, 0x69), ("F19", 80, 0x6A), ("F20", 90, 0x6B),
    ("Mouse3", NONE, NONE), ("Mouse4", NONE, NONE), ("Mouse5", NONE, NONE),
];

/// Modificadores sem lado definido: valem para os dois.
const GROUPS: &[&str] = &["Shift", "Control", "Alt", "Meta"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Named(&'static str),
    /// Tecla fora da tabela. Só serve para desfazer uma combinação em andamento.
    Other(u32),
}

impl Key {
    fn lookup(name: &str) -> Option<Self> {
        KEYS.iter().find(|k| k.0 == name).map(|k| Self::Named(k.0))
    }

    pub fn from_mac(code: u16) -> Self {
        KEYS.iter()
            .find(|k| k.1 == code && code != NONE)
            .map_or(Self::Other(code.into()), |k| Self::Named(k.0))
    }

    /// Os modificadores vêm pelo código virtual porque o gancho do Windows informa o Shift
    /// direito como estendido.
    pub fn from_windows(vk: u32, scan: u32, extended: bool) -> Self {
        let modifier = match vk {
            0x10 | 0xA0 => Some("ShiftLeft"),
            0xA1 => Some("ShiftRight"),
            0xA2 => Some("ControlLeft"),
            0xA3 => Some("ControlRight"),
            0xA4 => Some("AltLeft"),
            0xA5 => Some("AltRight"),
            0x5B => Some("MetaLeft"),
            0x5C => Some("MetaRight"),
            // O NumLock chega com a varredura da tecla Pause.
            0x90 => return Self::Other(vk),
            _ => None,
        };
        if let Some(name) = modifier {
            return Self::Named(name);
        }
        let code = scan as u16 | if extended { EXT } else { 0 };
        KEYS.iter()
            .find(|k| k.2 == code && code != NONE)
            .map_or(Self::Other(vk), |k| Self::Named(k.0))
    }

    pub fn mac_code(self) -> Option<u16> {
        match self {
            Self::Named(n) => KEYS.iter().find(|k| k.0 == n).map(|k| k.1),
            Self::Other(c) => c.try_into().ok(),
        }
        .filter(|&c| c != NONE)
    }

    /// Botão do mouse contado a partir de 1 (esquerdo, direito, meio, voltar, avançar).
    pub fn mouse(button: u32) -> Self {
        Self::lookup(&format!("Mouse{button}")).unwrap_or(Self::Other(0x1_0000 + button))
    }

    /// Código do evdev. Até 0x58 ele é o próprio código de varredura.
    fn evdev(self) -> Option<u16> {
        let Self::Named(name) = self else { return None };
        const OTHERS: &[(&str, u16)] = &[
            ("IntlRo", 89),
            ("PrintScreen", 99),
            ("Home", 102),
            ("ArrowUp", 103),
            ("PageUp", 104),
            ("ArrowLeft", 105),
            ("ArrowRight", 106),
            ("End", 107),
            ("ArrowDown", 108),
            ("PageDown", 109),
            ("Insert", 110),
            ("Delete", 111),
            ("Pause", 119),
            ("ContextMenu", 127),
        ];
        if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
            if n >= 13 {
                return Some(170 + n);
            }
        }
        let other = OTHERS.iter().find(|k| k.0 == name).map(|k| k.1);
        other.or_else(|| {
            let scan = KEYS.iter().find(|k| k.0 == name)?.2;
            (scan <= 0x58).then_some(scan)
        })
    }

    pub fn is_modifier(self) -> bool {
        matches!(self, Self::Named("Fn")) || self.group().is_some()
    }

    fn group(self) -> Option<&'static str> {
        let Self::Named(name) = self else { return None };
        let base = name
            .strip_suffix("Left")
            .or_else(|| name.strip_suffix("Right"))?;
        GROUPS.iter().copied().find(|g| *g == base)
    }

    fn is_mouse(self) -> bool {
        matches!(self, Self::Named(n) if n.starts_with("Mouse"))
    }

    /// Teclas que escrevem ou editam: sozinhas, disparariam durante a digitação.
    fn is_typing(self) -> bool {
        match self {
            Self::Named(n) => {
                n.starts_with("Key")
                    || n.starts_with("Digit")
                    || n.starts_with("Arrow")
                    || n.starts_with("Bracket")
                    || matches!(
                        n,
                        "Minus"
                            | "Equal"
                            | "Backslash"
                            | "Semicolon"
                            | "Quote"
                            | "Backquote"
                            | "Comma"
                            | "Period"
                            | "Slash"
                            | "IntlBackslash"
                            | "IntlRo"
                            | "Space"
                            | "Tab"
                            | "Enter"
                            | "Backspace"
                            | "Delete"
                    )
            }
            Self::Other(_) => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    One(Key),
    /// Qualquer um dos lados.
    Side(&'static str),
}

impl Part {
    fn parse(raw: &str) -> Option<Self> {
        let lower = raw.to_lowercase();
        let name = match lower.as_str() {
            "esc" => "escape",
            "return" => "enter",
            "globe" => "fn",
            "ctrl" => "control",
            "ctrlleft" | "leftctrl" | "leftcontrol" => "controlleft",
            "ctrlright" | "rightctrl" | "rightcontrol" => "controlright",
            "option" => "alt",
            "optionleft" | "leftoption" | "leftalt" => "altleft",
            "optionright" | "rightoption" | "rightalt" | "altgr" => "altright",
            "cmd" | "command" | "super" | "win" => "meta",
            "cmdleft" | "superleft" | "winleft" => "metaleft",
            "cmdright" | "superright" | "winright" => "metaright",
            other => other,
        };
        if let Some(group) = GROUPS.iter().find(|g| g.eq_ignore_ascii_case(name)) {
            return Some(Self::Side(group));
        }
        KEYS.iter()
            .map(|k| k.0)
            .find(|k| {
                let short = k.strip_prefix("Key").or_else(|| k.strip_prefix("Digit"));
                k.eq_ignore_ascii_case(name) || short.is_some_and(|s| s.eq_ignore_ascii_case(name))
            })
            .map(|k| Self::One(Key::Named(k)))
    }

    fn matches(self, key: Key) -> bool {
        match self {
            Self::One(k) => k == key,
            Self::Side(g) => key.group() == Some(g),
        }
    }

    fn is_modifier(self) -> bool {
        match self {
            Self::One(k) => k.is_modifier(),
            Self::Side(_) => true,
        }
    }

    fn group(self) -> Option<&'static str> {
        match self {
            Self::One(k) => k.group(),
            Self::Side(group) => Some(group),
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::One(Key::Named(n)) | Self::Side(n) => f.write_str(n),
            Self::One(Key::Other(c)) => write!(f, "{c}"),
        }
    }
}

/// Conjunto de teclas pressionadas juntas, em qualquer ordem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo(Vec<Part>);

impl Combo {
    pub fn parse(text: &str) -> Result<Self> {
        let bad = |why: &str| {
            Error::NotConfigured(t!(
                "atalho \"{atalho}\" {motivo}",
                atalho = text,
                motivo = why
            ))
        };
        let mut parts: Vec<Part> = vec![];
        for raw in text.split('+').map(str::trim) {
            let part = Part::parse(raw).ok_or_else(|| bad(t!("tem uma tecla desconhecida")))?;
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
        let typing = parts
            .iter()
            .any(|p| matches!(p, Part::One(k) if k.is_typing()));
        let guarded = parts
            .iter()
            .any(|p| p.is_modifier() && !p.to_string().starts_with("Shift"));
        if typing && !guarded {
            return Err(bad(t!(
                "dispararia durante a digitação; junte Ctrl, Alt ou outra tecla"
            )));
        }
        // Ordem fixa, para que "Space+Fn" e "Fn+Space" sejam o mesmo atalho.
        parts.sort_by_key(|p| (!p.is_modifier(), p.to_string()));
        Ok(Self(parts))
    }

    /// O mesmo atalho na sintaxe do Hyprland, que pode precisar de mais de uma ligação. Vazio
    /// para o que ele não liga: Fn, mais de uma tecla ou o Alt direito entre modificadores, que
    /// em teclado com AltGr nem se chama Alt.
    pub fn to_hyprland(&self) -> Vec<String> {
        if self.only_modifiers() {
            return self.modifiers_to_hyprland().unwrap_or_default();
        }
        let mut out = vec![];
        let mut key = None;
        for part in &self.0 {
            match (part.group(), part) {
                (Some(group), _) => out.push(match group {
                    "Control" => "CTRL".to_owned(),
                    "Meta" => "SUPER".into(),
                    group => group.to_uppercase(),
                }),
                (None, Part::One(k @ Key::Named(name))) if key.is_none() => {
                    key = match *name {
                        "Space" => Some("SPACE".into()),
                        "Escape" => Some("Escape".into()),
                        "Mouse3" => Some("mouse:274".into()),
                        "Mouse4" => Some("mouse:275".into()),
                        "Mouse5" => Some("mouse:276".into()),
                        // Pela posição física, como nos outros sistemas; o X11 soma 8.
                        _ => k.evdev().map(|code| format!("code:{}", code + 8)),
                    };
                    if key.is_none() {
                        return vec![];
                    }
                }
                _ => return vec![],
            }
        }
        out.extend(key);
        vec![out.join(" + ")]
    }

    /// O Hyprland dispara pelo último nome da lista, e aqui vale soltar qualquer um primeiro: uma
    /// ligação terminada em cada tecla. Sem lado definido, uma para cada lado.
    fn modifiers_to_hyprland(&self) -> Option<Vec<String>> {
        let mut sets: Vec<Vec<String>> = vec![vec![]];
        for part in &self.0 {
            let name = match part.group()? {
                "Meta" => "Super",
                group => group,
            };
            let sides: &[&str] = match part {
                Part::One(Key::Named("AltRight")) => return None,
                Part::One(Key::Named(n)) if n.ends_with("Right") => &["R"],
                Part::One(_) => &["L"],
                Part::Side("Alt") => &["L"],
                Part::Side(_) => &["L", "R"],
            };
            sets = sets
                .into_iter()
                .flat_map(|set| {
                    sides.iter().map(move |side| {
                        let mut set = set.clone();
                        set.push(format!("{name}_{side}"));
                        set
                    })
                })
                .collect();
        }
        let mut out = vec![];
        for mut set in sets {
            for _ in 0..set.len() {
                set.rotate_left(1);
                out.push(set.join(" + "));
            }
        }
        Some(out)
    }

    /// Máscara, nome e código com que `hyprctl binds` mostra uma ligação nas mesmas teclas, seja
    /// de quem for. `None` para atalho só de modificadores, que não disputa tecla com ninguém.
    pub fn seen_by_hyprland(&self) -> Option<(u32, String, u16)> {
        let mut mask = 0;
        let mut key = None;
        for part in &self.0 {
            match (part.group(), part) {
                (Some("Shift"), _) => mask |= 1,
                (Some("Control"), _) => mask |= 4,
                (Some("Alt"), _) => mask |= 8,
                (Some(_), _) => mask |= 64,
                (None, Part::One(k @ Key::Named(name))) => key = Some((*k, *name)),
                _ => return None,
            }
        }
        let (key, name) = key?;
        let name = match name {
            "Mouse3" => "mouse:274",
            "Mouse4" => "mouse:275",
            "Mouse5" => "mouse:276",
            "Enter" => "Return",
            "PrintScreen" => "Print",
            "PageUp" => "Prior",
            "PageDown" => "Next",
            _ => ["Key", "Digit", "Arrow"]
                .iter()
                .find_map(|prefix| name.strip_prefix(prefix))
                .unwrap_or(name),
        };
        Some((mask, name.into(), key.evdev().map_or(0, |code| code + 8)))
    }

    /// Todas as partes estão pressionadas; pode haver outras teclas.
    fn held_in(&self, held: &[Key]) -> bool {
        self.0.iter().all(|p| held.iter().any(|&k| p.matches(k)))
    }

    /// Tudo o que está pressionado pertence à combinação.
    fn covers(&self, held: &[Key]) -> bool {
        held.iter().all(|&k| self.0.iter().any(|p| p.matches(k)))
    }

    /// Falta uma tecla que não é modificador.
    fn misses_key(&self, held: &[Key]) -> bool {
        let missing = |p: &Part| !held.iter().any(|&k| p.matches(k));
        self.0.iter().any(|p| !p.is_modifier() && missing(p))
    }

    fn only_modifiers(&self) -> bool {
        self.0.iter().all(|p| p.is_modifier())
    }

    fn sided(&self) -> usize {
        self.0.iter().filter(|p| matches!(p, Part::One(_))).count()
    }

    fn uses(&self, test: impl Fn(Key) -> bool) -> bool {
        self.0.iter().any(|p| matches!(p, Part::One(k) if test(*k)))
    }
}

impl fmt::Display for Combo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, p) in self.0.iter().enumerate() {
            write!(f, "{}{p}", if i > 0 { "+" } else { "" })?;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Matcher {
    modes: Vec<(Mode, Combo)>,
    cancel: Vec<Combo>,
    assistant: Vec<Combo>,
    held: Vec<Key>,
    /// Combinação completa que ainda pode virar outra, e quando passa a valer.
    pending: Option<(usize, u64)>,
    /// Combinações cujo `Press` já saiu e cujo `Release` ainda não, na ordem. Com "Fn" e
    /// "Fn+Espaço" valendo ao mesmo tempo, é a sessão que decide qual delas segura a gravação;
    /// aqui cada uma avisa o próprio soltar.
    active: Vec<usize>,
    /// Teclas que completaram um atalho e ainda não foram soltas. O app em foco não recebe
    /// nem o apertar, nem a repetição, nem o soltar delas.
    taken: Vec<Key>,
    recording: &'static AtomicBool,
}

impl Matcher {
    pub fn new(shortcuts: &Shortcuts) -> Result<Self> {
        let parse = |list: &[String]| -> Result<Vec<Combo>> {
            list.iter()
                .filter(|s| !s.trim().is_empty())
                .map(|s| Combo::parse(s))
                .collect()
        };
        let cancel = parse(&shortcuts.cancel)?;
        let assistant = parse(&shortcuts.assistant)?;
        if let Some(combo) = assistant.iter().find(|c| cancel.contains(c)) {
            return Err(Error::NotConfigured(t!(
                "atalho \"{atalho}\" está em mais de uma função",
                atalho = combo
            )));
        }
        let mut modes: Vec<(Mode, Combo)> = vec![];
        for (mode, list) in [
            (Mode::Dictate, &shortcuts.dictate),
            (Mode::Ask, &shortcuts.ask),
            (Mode::Translate, &shortcuts.translate),
        ] {
            for combo in parse(list)? {
                let taken = modes.iter().any(|(m, c)| *m != mode && *c == combo);
                if taken || cancel.contains(&combo) || assistant.contains(&combo) {
                    let why = t!(
                        "atalho \"{atalho}\" está em mais de uma função",
                        atalho = combo
                    );
                    return Err(Error::NotConfigured(why));
                }
                modes.push((mode, combo));
            }
        }
        Ok(Self {
            modes,
            assistant,
            cancel,
            held: vec![],
            pending: None,
            active: vec![],
            taken: vec![],
            recording: &RECORDING,
        })
    }

    pub fn uses_mouse(&self) -> bool {
        self.uses(Key::is_mouse)
    }

    pub fn uses_key(&self, name: &str) -> bool {
        self.uses(|k| matches!(k, Key::Named(n) if n == name))
    }

    fn uses(&self, test: impl Fn(Key) -> bool + Copy) -> bool {
        let modes = self.modes.iter().map(|(_, c)| c);
        modes
            .chain(&self.assistant)
            .chain(&self.cancel)
            .any(|c| c.uses(test))
    }

    /// Há combinação valendo ou prestes a valer.
    pub fn engaged(&self) -> bool {
        self.pending.is_some() || !self.active.is_empty()
    }

    /// Instante em que [`Matcher::tick`] precisa ser chamado.
    pub fn deadline(&self) -> Option<u64> {
        self.pending.map(|(_, at)| at)
    }

    pub fn tick(&mut self, now: u64) -> Vec<HotkeyEvent> {
        match self.pending {
            Some((_, at)) if now >= at => self.commit().into_iter().collect(),
            _ => vec![],
        }
    }

    /// Solta as teclas que o sistema já não dá como pressionadas. Cobre o "soltar" que se
    /// perde na tela de bloqueio, em campo de senha ou quando a escuta é interrompida.
    pub fn sync(&mut self, is_down: impl Fn(Key) -> bool, now: u64) -> Vec<HotkeyEvent> {
        let lost: Vec<Key> = self.held.iter().copied().filter(|&k| !is_down(k)).collect();
        lost.into_iter()
            .flat_map(|k| self.handle(k, false, now))
            .collect()
    }

    pub fn handle(&mut self, key: Key, down: bool, now: u64) -> Vec<HotkeyEvent> {
        match (down, self.held.iter().position(|&k| k == key)) {
            (true, None) => {
                self.held.push(key);
                self.pressed(key, now)
            }
            (false, Some(i)) => {
                self.held.remove(i);
                self.taken.retain(|&k| k != key);
                self.released()
            }
            // Repetição automática, ou tecla pressionada antes de a escuta começar.
            _ => vec![],
        }
    }

    fn pressed(&mut self, key: Key, now: u64) -> Vec<HotkeyEvent> {
        let cancels = |c: &Combo| c.held_in(&self.held) && c.0.iter().any(|p| p.matches(key));
        if self.cancel.iter().any(cancels) {
            self.pending = None;
            self.active.clear();
            if self.recording.load(Ordering::Relaxed) {
                self.take(key);
            }
            return vec![Cancel];
        }
        if self
            .assistant
            .iter()
            .any(|c| c.held_in(&self.held) && c.covers(&self.held))
        {
            self.pending = None;
            self.take(key);
            return vec![HotkeyEvent::Assistant];
        }
        let best = (0..self.modes.len())
            .filter(|&i| {
                let combo = &self.modes[i].1;
                combo.held_in(&self.held) && combo.covers(&self.held)
            })
            .max_by_key(|&i| self.modes[i].1.sided());
        self.pending = None;
        let Some(i) = best else { return vec![] };
        self.take(key);
        let mode = self.modes[i].0;
        if self.active.last().is_some_and(|&a| self.modes[a].0 == mode) {
            return vec![];
        }
        // Modificador vem antes da tecla: "Mouse4" não espera por "Ctrl+Mouse4".
        let extendable = self
            .modes
            .iter()
            .any(|(m, c)| *m != mode && c.covers(&self.held) && c.misses_key(&self.held));
        let wait = extendable || self.modes[i].1.only_modifiers();
        self.pending = Some((i, now + if wait { CHORD_MS } else { 0 }));
        self.tick(now)
    }

    /// Modificadores sempre passam: retê-los deixaria o sistema com a tecla presa.
    fn take(&mut self, key: Key) {
        if !key.is_modifier() {
            self.taken.push(key);
        }
    }

    pub fn taken(&self, key: Key) -> bool {
        self.taken.contains(&key)
    }

    fn released(&mut self) -> Vec<HotkeyEvent> {
        // Toque mais curto que a espera: vale como apertar e soltar.
        let mut out: Vec<_> = self.commit().into_iter().collect();
        let (held, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.active)
            .into_iter()
            .partition(|&a| self.modes[a].1.held_in(&self.held));
        for mode in gone.into_iter().map(|a| self.modes[a].0) {
            // Outro atalho do mesmo modo pode continuar segurado.
            if !held.iter().any(|&a| self.modes[a].0 == mode) && !out.contains(&Release(mode)) {
                out.push(Release(mode));
            }
        }
        self.active = held;
        out
    }

    fn commit(&mut self) -> Option<HotkeyEvent> {
        let (i, _) = self.pending.take()?;
        self.active.push(i);
        Some(Press(self.modes[i].0))
    }
}

/// Liga o gancho do sistema ao [`Matcher`]. O gancho precisa voltar rápido, então quem
/// recebe os eventos roda em outra thread, que termina junto com o `Feed`.
pub struct Feed {
    matcher: Matcher,
    events: mpsc::Sender<HotkeyEvent>,
    start: Instant,
}

impl Feed {
    pub fn new(shortcuts: &Shortcuts, on: Box<dyn Fn(HotkeyEvent) + Send + Sync>) -> Result<Self> {
        let matcher = Matcher::new(shortcuts)?;
        let (events, rx) = mpsc::channel();
        thread::Builder::new()
            .name("prosa-atalhos".into())
            .spawn(move || rx.iter().for_each(on))
            .map_err(|e| Error::NotConfigured(t!("escuta de atalhos ({motivo})", motivo = e)))?;
        Ok(Self {
            matcher,
            events,
            start: Instant::now(),
        })
    }

    pub fn matcher(&self) -> &Matcher {
        &self.matcher
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Devolve `true` quando o app em foco não deve receber esta tecla.
    pub fn key(&mut self, key: Key, down: bool) -> bool {
        let before = self.matcher.taken(key);
        let now = self.now();
        let events = self.matcher.handle(key, down, now);
        self.send(events);
        before || self.matcher.taken(key)
    }

    pub fn sync(&mut self, is_down: impl Fn(Key) -> bool) {
        let now = self.now();
        let events = self.matcher.sync(is_down, now);
        self.send(events);
    }

    pub fn tick(&mut self) {
        let now = self.now();
        let events = self.matcher.tick(now);
        self.send(events);
    }

    /// Tempo até o próximo [`Feed::tick`] necessário.
    pub fn wait(&self) -> Option<Duration> {
        let at = self.matcher.deadline()?;
        Some(Duration::from_millis(at.saturating_sub(self.now())))
    }

    fn send(&self, events: Vec<HotkeyEvent>) {
        for e in events {
            // Só falha se quem recebe entrou em pânico; não há a quem avisar.
            let _ = self.events.send(e);
        }
    }
}

/// Os atalhos de um sistema ligados a uma sessão, como no app: cada tecla crua entra por um lado
/// e o que aconteceu com a gravação sai pelo outro.
#[cfg(all(test, not(target_os = "linux")))]
pub(crate) fn with_session(
    shortcuts: &Shortcuts,
) -> (Feed, mpsc::Receiver<prosa_core::session::Action>) {
    use prosa_core::session::{Action, Session};
    let (done, actions) = mpsc::channel();
    let session = std::sync::Mutex::new(Session::new(300, 900_000));
    let start = Instant::now();
    let on = move |e: HotkeyEvent| {
        let now = start.elapsed().as_millis() as u64;
        match session.lock().unwrap().handle(e.into(), now) {
            Action::None => {}
            action => done.send(action).unwrap(),
        }
    };
    (Feed::new(shortcuts, Box::new(on)).unwrap(), actions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use prosa_core::session::{Action, Session, State};
    use Mode::*;

    fn key(name: &str) -> Key {
        Key::lookup(name).unwrap_or_else(|| panic!("{name}"))
    }

    fn shortcuts(dictate: &[&str], ask: &[&str], translate: &[&str]) -> Shortcuts {
        let own = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        Shortcuts {
            dictate: own(dictate),
            ask: own(ask),
            translate: own(translate),
            assistant: vec![],
            cancel: vec!["Escape".into()],
        }
    }

    fn fn_keys() -> Matcher {
        Matcher::new(&shortcuts(&["Fn"], &["Fn+Space"], &["Fn+Shift"])).unwrap()
    }

    /// Roteiro "+Tecla" (aperta), "-Tecla" (solta), "." (só o tempo passa), com o instante.
    fn play(m: &mut Matcher, script: &[(&str, u64)]) -> Vec<HotkeyEvent> {
        let mut out = vec![];
        for &(step, at) in script {
            // O relógio da plataforma dispara antes da próxima tecla.
            if m.deadline().is_some_and(|d| d <= at) {
                out.extend(m.tick(at));
            }
            match step.split_at(1) {
                ("+", k) => out.extend(m.handle(key(k), true, at)),
                ("-", k) => out.extend(m.handle(key(k), false, at)),
                _ => {}
            }
        }
        out
    }

    #[test]
    fn parses_names_and_aliases() {
        for (raw, want) in [
            ("Fn", "Fn"),
            (" altgr + SPACE ", "AltRight+Space"),
            ("Space+Fn", "Fn+Space"),
            ("Ctrl+Shift+d", "Control+Shift+KeyD"),
            ("cmd+KeyD", "Meta+KeyD"),
            ("Option+1", "Alt+Digit1"),
            ("RightOption", "AltRight"),
            ("Mouse4", "Mouse4"),
            ("Esc", "Escape"),
            ("Ctrl+Ctrl+f9", "Control+F9"),
        ] {
            assert_eq!(Combo::parse(raw).unwrap().to_string(), want, "{raw}");
        }
    }

    #[test]
    fn printed_combo_parses_back() {
        for (name, ..) in KEYS {
            let combo = Combo::parse(&format!("Control+{name}")).unwrap();
            assert_eq!(Combo::parse(&combo.to_string()).unwrap(), combo);
        }
    }

    #[test]
    fn rejects_unusable_shortcuts() {
        for raw in [
            "", "+", "Fn+", "Banana", "A", "Space", "Shift+A", "Enter", "Mouse1", "Mouse9",
        ] {
            assert!(Combo::parse(raw).is_err(), "{raw}");
        }
        let clash = |s: Shortcuts| Matcher::new(&s).is_err();
        assert!(clash(shortcuts(&["Fn+Space"], &["Space+Fn"], &[])));
        assert!(clash(shortcuts(&["Escape"], &[], &[])));
        assert!(!clash(shortcuts(&["Fn", "", "Fn"], &[], &[])));
    }

    #[test]
    fn assistant_only_fires_once_on_press() {
        let mut cfg = shortcuts(&[], &[], &[]);
        cfg.assistant = vec!["Control+KeyJ".into()];
        let mut m = Matcher::new(&cfg).unwrap();
        assert_eq!(
            play(
                &mut m,
                &[
                    ("+ControlLeft", 0),
                    ("+KeyJ", 10),
                    ("+KeyJ", 11),
                    ("-KeyJ", 50)
                ]
            ),
            vec![HotkeyEvent::Assistant]
        );
        cfg.ask = cfg.assistant.clone();
        assert!(Matcher::new(&cfg).is_err());
    }
    #[test]
    fn default_shortcuts_are_valid() {
        Matcher::new(&Shortcuts::default()).unwrap();
    }

    #[test]
    fn key_table_has_no_duplicates() {
        for (i, a) in KEYS.iter().enumerate() {
            for b in &KEYS[i + 1..] {
                assert_ne!(a.0, b.0);
                assert!(a.1 != b.1 || a.1 == NONE, "{} {}", a.0, b.0);
                assert!(a.2 != b.2 || a.2 == NONE, "{} {}", a.0, b.0);
            }
        }
    }

    #[test]
    fn native_codes() {
        assert_eq!(Key::from_mac(63), key("Fn"));
        assert_eq!(Key::from_mac(61), key("AltRight"));
        assert_eq!(Key::from_mac(200), Key::Other(200));
        assert_eq!(Key::from_mac(NONE), Key::Other(NONE.into()));
        assert_eq!(Key::from_windows(0xA5, 0x38, true), key("AltRight"));
        assert_eq!(Key::from_windows(0xA1, 0x36, true), key("ShiftRight"));
        assert_eq!(Key::from_windows(0x20, 0x39, false), key("Space"));
        // Enter do teclado numérico e NumLock não são Enter nem Pause.
        assert_eq!(Key::from_windows(0x0D, 0x1C, true), Key::Other(0x0D));
        assert_eq!(Key::from_windows(0x90, 0x45, true), Key::Other(0x90));
        assert_eq!(Key::mouse(4), key("Mouse4"));
        assert_ne!(Key::mouse(1), Key::mouse(2));
    }

    #[test]
    fn hold_alone_dictates_after_the_wait() {
        let mut m = fn_keys();
        assert_eq!(play(&mut m, &[("+Fn", 0), (".", 100)]), []);
        assert_eq!(m.deadline(), Some(CHORD_MS));
        assert_eq!(play(&mut m, &[(".", CHORD_MS)]), [Press(Dictate)]);
        assert_eq!(m.deadline(), None);
        assert_eq!(
            play(&mut m, &[("+Fn", 400), ("-Fn", 900)]),
            [Release(Dictate)]
        );
        assert!(!m.engaged());
    }

    #[test]
    fn quick_tap_still_counts() {
        let events = play(&mut fn_keys(), &[("+Fn", 0), ("-Fn", 60)]);
        assert_eq!(events, [Press(Dictate), Release(Dictate)]);
    }

    #[test]
    fn second_key_never_dictates() {
        let ask = play(
            &mut fn_keys(),
            &[("+Fn", 0), ("+Space", 90), ("-Space", 700), ("-Fn", 1500)],
        );
        assert_eq!(ask, [Press(Ask), Release(Ask)]);
        let translate = play(
            &mut fn_keys(),
            &[
                ("+Fn", 0),
                ("+ShiftRight", 90),
                ("-Fn", 900),
                ("-ShiftRight", 950),
            ],
        );
        assert_eq!(translate, [Press(Translate), Release(Translate)]);
    }

    #[test]
    fn order_of_modifiers_does_not_matter() {
        let events = play(
            &mut fn_keys(),
            &[
                ("+ShiftLeft", 0),
                ("+Fn", 50),
                ("-ShiftLeft", 100),
                ("-Fn", 120),
            ],
        );
        assert_eq!(events, [Press(Translate), Release(Translate)]);
    }

    #[test]
    fn late_second_key_switches_mode() {
        let mut m = fn_keys();
        let events = play(
            &mut m,
            &[
                ("+Fn", 0),
                (".", 200),
                ("+Space", 600),
                ("-Space", 2000),
                ("-Fn", 2100),
            ],
        );
        assert_eq!(
            events,
            [Press(Dictate), Press(Ask), Release(Ask), Release(Dictate)]
        );
    }

    /// As mesmas teclas passando também pela sessão: o que aconteceu com a gravação, e quando.
    fn record(m: &mut Matcher, script: &[(&str, u64)]) -> (Vec<(Action, u64)>, State) {
        let mut session = Session::new(300, 900_000);
        let mut done = vec![];
        let mut run = |events: Vec<HotkeyEvent>, at| {
            for e in events {
                match session.handle(e.into(), at) {
                    Action::None => {}
                    action => done.push((action, at)),
                }
            }
        };
        for &(step, at) in script {
            if let Some(due) = m.deadline().filter(|&d| d <= at) {
                run(m.tick(due), due);
            }
            run(play(m, &[(step, at)]), at);
        }
        (done, session.state)
    }

    /// Os atalhos de fábrica de cada sistema que escuta o teclado.
    fn systems() -> [(Matcher, &'static str); 2] {
        let windows = shortcuts(&["AltRight"], &["AltRight+Space"], &["AltRight+Shift"]);
        [
            (fn_keys(), "Fn"),
            (Matcher::new(&windows).unwrap(), "AltRight"),
        ]
    }

    fn with_main<'a>(script: &[(&'a str, u64)], main: &'a [String; 2]) -> Vec<(&'a str, u64)> {
        let name = |step| match step {
            "+" => main[0].as_str(),
            "-" => main[1].as_str(),
            step => step,
        };
        script.iter().map(|&(s, at)| (name(s), at)).collect()
    }

    #[test]
    fn second_shortcut_in_a_long_dictation_does_not_end_it() {
        for second in ["Space", "ShiftLeft", "ShiftRight"] {
            for (mut m, main) in systems() {
                let main = [format!("+{main}"), format!("-{main}")];
                let (down, up) = (format!("+{second}"), format!("-{second}"));
                let script = [
                    ("+", 0),
                    (&down, 11_000),
                    (".", 12_000), // passa da espera de um modificador
                    (&up, 13_000),
                    (&down, 20_000),
                    (&up, 20_050),
                    ("-", 40_000),
                ];
                let (done, state) = record(&mut m, &with_main(&script, &main));
                let want = [
                    (Action::Start(Dictate), CHORD_MS),
                    (Action::Finish(Dictate), 40_000),
                ];
                assert_eq!(done, want, "{main:?} {second}");
                assert_eq!(state, State::Processing { mode: Dictate });
                assert!(!m.engaged());
            }
        }
    }

    #[test]
    fn releasing_the_main_key_first_ends_it_too() {
        for (mut m, main) in systems() {
            let main = [format!("+{main}"), format!("-{main}")];
            let script = [
                ("+", 0),
                ("+Space", 9_000),
                ("-", 15_000),
                ("-Space", 15_100),
            ];
            let (done, _) = record(&mut m, &with_main(&script, &main));
            assert_eq!(done[1..], [(Action::Finish(Dictate), 15_000)]);
            // E o próximo ditado começa do zero.
            let (done, _) = record(&mut m, &with_main(&[("+", 0), ("-", 5_000)], &main));
            assert_eq!(done.last(), Some(&(Action::Finish(Dictate), 5_000)));
        }
    }

    #[test]
    fn quick_second_key_switches_and_then_holds_the_recording() {
        for (mut m, main) in systems() {
            let main = [format!("+{main}"), format!("-{main}")];
            let script = [("+", 0), ("+Space", 600), ("-Space", 9_000), ("-", 9_100)];
            let (done, state) = record(&mut m, &with_main(&script, &main));
            let want = [
                (Action::Start(Dictate), CHORD_MS),
                (Action::Start(Ask), 600),
                (Action::Finish(Ask), 9_000),
            ];
            assert_eq!(done, want);
            assert_eq!(state, State::Processing { mode: Ask });
            // Solta a principal primeiro: a combinação se desfez, e uma vez só.
            let script = [("+", 0), ("+Space", 600), ("-", 9_000), ("-Space", 9_100)];
            let (done, _) = record(&mut m, &with_main(&script, &main));
            assert_eq!(done, want);
        }
    }

    /// Quem decide se ainda é cedo é só a sessão: em nenhum instante o segundo atalho pode ser
    /// ignorado e, mesmo assim, o soltar dele encerrar ou o do primeiro se perder.
    #[test]
    fn no_moment_of_the_second_key_loses_the_recording() {
        for at in (CHORD_MS + 1..=CHORD_MS + 1_000).step_by(7) {
            let script = [
                ("+Fn", 0),
                ("+Space", at),
                ("-Space", 9_000),
                ("-Fn", 15_000),
            ];
            let (done, state) = record(&mut fn_keys(), &script);
            let want = match done[1] {
                (Action::Start(Ask), _) => (Action::Finish(Ask), 9_000),
                _ => (Action::Finish(Dictate), 15_000),
            };
            assert_eq!(done.last(), Some(&want), "{at}");
            assert!(matches!(state, State::Processing { .. }), "{at}");
        }
    }

    #[test]
    fn main_shortcut_ends_the_other_modes_and_any_ends_hands_free() {
        let mut m = Matcher::new(&shortcuts(&["Fn+Space"], &["Fn"], &["Fn+Shift"])).unwrap();
        let script = [
            ("+Fn", 0),
            ("+Space", 9_000),
            ("-Space", 9_100),
            ("-Fn", 12_000),
        ];
        let want = [(Action::Start(Ask), CHORD_MS), (Action::Finish(Ask), 9_000)];
        assert_eq!(record(&mut m, &script).0, want);
        // Toque curto, mãos livres, e depois o atalho de outro modo.
        let script = [("+Fn", 0), ("-Fn", 90), ("+Fn", 9_000), ("+Space", 9_050)];
        let want = [
            (Action::Start(Dictate), 90),
            (Action::Finish(Dictate), 9_050),
        ];
        assert_eq!(record(&mut fn_keys(), &script).0, want);
    }

    #[test]
    fn lost_release_ends_the_recording_even_with_a_second_shortcut() {
        for still_down in [None, Some("Space")] {
            let mut m = fn_keys();
            let mut session = Session::new(300, 900_000);
            for (step, at) in [("+Fn", 0), (".", 180), ("+Space", 9_000)] {
                for e in play(&mut m, &[(step, at)]) {
                    session.handle(e.into(), at);
                }
            }
            assert!(matches!(session.state, State::Held { mode: Dictate, .. }));
            for e in m.sync(|k| still_down.is_some_and(|name| k == key(name)), 15_000) {
                session.handle(e.into(), 15_000);
            }
            assert_eq!(session.state, State::Processing { mode: Dictate });
        }
    }

    #[test]
    fn another_shortcut_of_the_same_mode_keeps_holding() {
        let mut m =
            Matcher::new(&shortcuts(&["Fn", "Fn+Space+Shift"], &["Fn+Space"], &[])).unwrap();
        let script = [
            ("+Fn", 0),
            ("+Space", 9_000),
            ("+ShiftLeft", 9_100),
            ("-ShiftLeft", 9_200),
            ("-Space", 9_300),
            ("-Fn", 15_000),
        ];
        let (done, _) = record(&mut m, &script);
        assert_eq!(done[1..], [(Action::Finish(Dictate), 15_000)]);
    }

    #[test]
    fn typing_with_the_modifier_does_not_record() {
        let mut m = Matcher::new(&shortcuts(&["AltRight"], &["AltRight+Space"], &[])).unwrap();
        let events = play(
            &mut m,
            &[
                ("+AltRight", 0),
                ("+KeyQ", 80),
                ("-KeyQ", 150),
                ("-AltRight", 400),
            ],
        );
        assert_eq!(events, []);
        assert!(!m.engaged());
    }

    #[test]
    fn unrelated_key_while_talking_does_not_stop() {
        let events = play(
            &mut fn_keys(),
            &[("+Fn", 0), ("+KeyA", 900), ("-KeyA", 950), ("-Fn", 3000)],
        );
        assert_eq!(events, [Press(Dictate), Release(Dictate)]);
        // Nem um começo de combinação que não se confirma.
        let events = play(
            &mut fn_keys(),
            &[
                ("+Fn", 0),
                ("+ShiftLeft", 900),
                ("+KeyA", 950),
                ("-KeyA", 990),
                ("-ShiftLeft", 1000),
                ("-Fn", 3000),
            ],
        );
        assert_eq!(events, [Press(Dictate), Release(Dictate)]);
    }

    #[test]
    fn extra_modifier_is_another_shortcut() {
        let mut m = Matcher::new(&shortcuts(&["Ctrl+Space"], &[], &[])).unwrap();
        let events = play(
            &mut m,
            &[
                ("+ControlLeft", 0),
                ("+ShiftLeft", 10),
                ("+Space", 20),
                ("-Space", 30),
            ],
        );
        assert_eq!(events, []);
        let events = play(
            &mut m,
            &[("-ShiftLeft", 40), ("+Space", 50), ("-Space", 90)],
        );
        assert_eq!(events, [Press(Dictate), Release(Dictate)]);
    }

    #[test]
    fn mouse_and_function_keys_fire_at_once() {
        let mut m = Matcher::new(&shortcuts(&["Mouse4", "F9"], &["Ctrl+Mouse4"], &[])).unwrap();
        assert!(m.uses_mouse());
        assert_eq!(play(&mut m, &[("+F9", 0)]), [Press(Dictate)]);
        assert_eq!(play(&mut m, &[("-F9", 5)]), [Release(Dictate)]);
        assert_eq!(play(&mut m, &[("+Mouse4", 10)]), [Press(Dictate)]);
        assert_eq!(play(&mut m, &[("-Mouse4", 15)]), [Release(Dictate)]);
        let ask = play(&mut m, &[("+ControlLeft", 20), ("+Mouse4", 25)]);
        assert_eq!(ask, [Press(Ask)]);
        assert!(!fn_keys().uses_mouse());
        assert!(fn_keys().uses_key("Fn") && !fn_keys().uses_key("Mouse4"));
    }

    #[test]
    fn sided_shortcut_wins_over_generic() {
        let mut m = Matcher::new(&shortcuts(&["Alt"], &["AltRight"], &[])).unwrap();
        assert_eq!(play(&mut m, &[("+AltRight", 0), (".", 500)]), [Press(Ask)]);
        play(&mut m, &[("-AltRight", 600)]);
        assert_eq!(
            play(&mut m, &[("+AltLeft", 700), (".", 999)]),
            [Press(Dictate)]
        );
    }

    #[test]
    fn escape_cancels_even_while_holding() {
        let mut m = fn_keys();
        assert_eq!(play(&mut m, &[("+Escape", 0), ("-Escape", 9)]), [Cancel]);
        let events = play(
            &mut m,
            &[
                ("+Fn", 10),
                ("+Escape", 900),
                ("-Escape", 950),
                ("-Fn", 999),
            ],
        );
        assert_eq!(events, [Press(Dictate), Cancel]);
        // Dentro da espera, nem chega a começar.
        assert_eq!(play(&mut m, &[("+Fn", 2000), ("+Escape", 2050)]), [Cancel]);
    }

    #[test]
    fn lost_release_does_not_jam_the_shortcuts() {
        let mut m = fn_keys();
        assert_eq!(play(&mut m, &[("+Fn", 0), (".", 300)]), [Press(Dictate)]);
        assert_eq!(m.sync(|_| true, 400), []);
        assert_eq!(m.sync(|_| false, 500), [Release(Dictate)]);
        play(&mut m, &[("+KeyA", 600)]);
        m.sync(|k| k != key("KeyA"), 700);
        let events = play(&mut m, &[("+Fn", 800), ("-Fn", 850)]);
        assert_eq!(events, [Press(Dictate), Release(Dictate)]);
    }

    #[test]
    fn holding_through_one_combo_allows_the_next() {
        let events = play(
            &mut fn_keys(),
            &[
                ("+Fn", 0),
                ("+Space", 50),
                ("-Space", 100),
                ("+Space", 5000),
                ("-Space", 5100),
                ("-Fn", 6000),
            ],
        );
        assert_eq!(events, [Press(Ask), Release(Ask), Press(Ask), Release(Ask)]);
    }

    #[test]
    fn feed_delivers_on_another_thread_and_waits_for_the_chord() {
        let (tx, rx) = mpsc::channel();
        let on = move |e| tx.send((e, thread::current().id())).unwrap();
        let mut feed = Feed::new(&shortcuts(&["Fn"], &["Fn+Space"], &[]), Box::new(on)).unwrap();
        assert!(!feed.key(key("Fn"), true));
        let wait = feed.wait().unwrap();
        assert!(wait <= Duration::from_millis(CHORD_MS));
        assert!(rx.try_recv().is_err());
        thread::sleep(wait + Duration::from_millis(2));
        feed.tick();
        assert_eq!(feed.wait(), None);
        assert!(feed.key(key("Space"), true));
        assert!(feed.key(key("Space"), false));
        assert!(!feed.key(key("Fn"), false));
        let got: Vec<_> = (0..4)
            .map(|_| rx.recv_timeout(Duration::from_secs(2)).unwrap())
            .collect();
        assert_eq!(
            got.iter().map(|g| g.0).collect::<Vec<_>>(),
            [Press(Dictate), Press(Ask), Release(Ask), Release(Dictate)]
        );
        assert_ne!(got[0].1, thread::current().id());
        drop(feed);
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_err());
    }

    /// Aperta ou solta e diz se a tecla ficou com o Prosa.
    fn feed(shortcuts: &Shortcuts, recording: &'static AtomicBool) -> impl FnMut(&str) -> bool {
        let mut feed = Feed::new(shortcuts, Box::new(|_| {})).unwrap();
        feed.matcher.recording = recording;
        move |step| feed.key(key(&step[1..]), step.starts_with('+'))
    }

    #[test]
    fn only_the_typing_key_of_a_shortcut_is_taken() {
        static IDLE: AtomicBool = AtomicBool::new(false);
        let mut step = feed(&shortcuts(&["Fn"], &["Fn+Space"], &["Fn+Shift"]), &IDLE);
        for (name, taken) in [
            ("+Fn", false),
            ("+Space", true),
            ("+Space", true), // repetição automática
            ("-Fn", false),
            ("+Space", true), // ainda segurada depois de o atalho acabar
            ("+KeyA", false),
            ("-KeyA", false),
            ("-Space", true),
            ("+Space", false),
            ("-Space", false),
            ("+Fn", false),
            ("+ShiftLeft", false),
            ("-ShiftLeft", false),
            ("+KeyA", false),
            ("-KeyA", false),
            ("-Fn", false),
        ] {
            assert_eq!(step(name), taken, "{name}");
        }
        // Segundo atalho do mesmo modo, e um que ainda espera por outro maior.
        let mut step = feed(&shortcuts(&[], &["Fn", "Fn+Space"], &[]), &IDLE);
        assert!(!step("+Fn"));
        assert!(step("+Space"));
        let mut step = feed(&shortcuts(&["Ctrl+Space"], &["Ctrl+Space+J"], &[]), &IDLE);
        assert!(!step("+ControlLeft"));
        assert!(step("+Space"));
        assert!(step("+KeyJ"));
    }

    #[test]
    fn cancel_key_is_taken_only_while_recording() {
        static RECORDING: AtomicBool = AtomicBool::new(false);
        let mut step = feed(&shortcuts(&["Fn"], &[], &[]), &RECORDING);
        assert!(!step("+Escape"));
        RECORDING.store(true, Ordering::Relaxed);
        // Apertada antes de gravar: o app já a recebeu e precisa vê-la soltar.
        assert!(!step("+Escape"));
        assert!(!step("-Escape"));
        assert!(step("+Escape"));
        RECORDING.store(false, Ordering::Relaxed);
        assert!(step("+Escape"));
        assert!(step("-Escape"));
        assert!(!step("+Escape"));
    }

    #[test]
    fn hyprland_syntax() {
        let of = |text: &str| Combo::parse(text).unwrap().to_hyprland();
        let is = |text: &str, want: &str| assert_eq!(of(text), [want], "{text}");
        is("Alt+Shift+Space", "ALT + SHIFT + SPACE");
        is("Control+Alt+Space", "ALT + CTRL + SPACE");
        is("ControlLeft+Space", "CTRL + SPACE");
        is("Escape", "Escape");
        is("Super+J", "SUPER + code:44");
        is("AltRight+F9", "ALT + code:75");
        is("F13", "code:191");
        is("Mouse4", "mouse:275");
        is("ControlRight", "Control_R");
        assert_eq!(
            of("ControlLeft+ShiftLeft"),
            ["Shift_L + Control_L", "Control_L + Shift_L"]
        );
        // Sem lado, os quatro pares, cada um terminado em cada tecla.
        let any = of("Ctrl+Shift");
        assert_eq!(any.len(), 8);
        assert!(any.contains(&"Control_R + Shift_L".into()));
        assert_eq!(of("Ctrl+Alt+Super").len(), 12);
        for unsupported in ["AltRight", "Fn", "Fn+Space", "AltRight+Shift", "Alt+A+B"] {
            assert!(of(unsupported).is_empty(), "{unsupported}");
        }
    }

    #[test]
    fn hyprland_listing() {
        let of = |text: &str| Combo::parse(text).unwrap().seen_by_hyprland();
        assert_eq!(of("ControlLeft+Space"), Some((4, "Space".into(), 65)));
        assert_eq!(of("Super+Shift+J"), Some((65, "J".into(), 44)));
        assert_eq!(of("Alt+ArrowLeft"), Some((8, "Left".into(), 113)));
        assert_eq!(of("Mouse4"), Some((0, "mouse:275".into(), 0)));
        assert_eq!(of("ControlLeft+ShiftLeft"), None);
    }
}
