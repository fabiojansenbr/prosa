//! Janela principal, faixa de gravação, cartão e indicador do assistente. Os painéis
//! aparecem sobre as janelas sem tirar o foco do campo do usuário.
use crate::{app::App, engine::Msg};
use prosa_core::{
    config::{Config, Edge, Indicator},
    session::Mode,
};
use prosa_i18n::t;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
};
use tauri::{
    utils::config::Color, webview::PageLoadEvent, AppHandle, Emitter, Manager, Result, Theme,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

const MAIN: &str = "main";
const STRIP: &str = "faixa";
const CARD: &str = "cartao";
const STRIP_SIZE: (i32, i32) = (960, 48);
#[cfg(not(target_os = "linux"))]
const PILL_SIZE: (i32, i32) = (360, 48);
/// Distância entre a cápsula e a borda da tela; a faixa larga encosta nela.
const PILL_MARGIN: i32 = 14;
const CARD_SIZE: (i32, i32) = (560, 420);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strip {
    /// Gravando ou processando: é a presença desta faixa que liga o Esc no Hyprland.
    Recording,
    /// Erro ou aviso, que some sozinho.
    Message,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Edge(Edge),
    /// Onde a pessoa soltou a cápsula; ver `anchor`.
    Free([i32; 2]),
}

impl Place {
    fn of(config: &Config) -> Self {
        match (config.indicator, config.pill_spot) {
            (Indicator::Bar, _) => Self::Edge(config.strip_edge),
            (_, Some(spot)) if config.pill_free => Self::Free(spot),
            _ => Self::Edge(config.pill_edge),
        }
    }
}

/// Uma área: x, y, largura e altura.
type Area = [i32; 4];

/// O ponto a guardar para uma cápsula solta em `pill`: divide a tela na mesma proporção em que ela
/// divide o espaço que lhe sobra. Vale assim para qualquer largura dela, que muda com o mouse e com
/// os avisos, e diz também em que monitor ela está.
fn anchor(area: Area, pill: Area) -> [i32; 2] {
    [0, 1].map(|i| {
        let room = f64::from((area[i + 2] - pill[i + 2]).max(1));
        let share = (f64::from(pill[i] - area[i]) / room).clamp(0.0, 1.0);
        area[i] + (share * f64::from(area[i + 2] - 1)).round() as i32
    })
}

/// A proporção que `anchor` guardou, de 0 a 1 em cada eixo.
fn shares(area: Area, spot: [i32; 2]) -> [f64; 2] {
    [0, 1].map(|i| {
        (f64::from(spot[i] - area[i]) / f64::from((area[i + 2] - 1).max(1))).clamp(0.0, 1.0)
    })
}

/// Canto da janela que, com a cápsula na mesma proporção dentro dela, a deixa onde foi solta. A
/// janela fica inteira na tela: alguns gerenciadores não a aceitam de outro jeito.
fn corner(area: Area, size: [i32; 2], shares: [f64; 2]) -> [i32; 2] {
    [0, 1].map(|i| area[i] + (shares[i] * f64::from((area[i + 2] - size[i]).max(0))).round() as i32)
}

/// Diz à página em que ponto da janela desenhar a cápsula; `None` a deixa na borda.
fn tell_spot(window: &WebviewWindow, shares: Option<[f64; 2]>) {
    let _ = window.emit("spot", shares);
}

/// Guarda onde a cápsula foi solta, fora da thread principal: grava no disco.
fn save_spot(app: &AppHandle, spot: [i32; 2]) {
    if let Some(app) = app.try_state::<Arc<App>>() {
        let app = Arc::clone(&app);
        thread::spawn(move || {
            if let Err(e) = app.set_pill_spot(spot) {
                eprintln!("prosa: lugar da cápsula: {e}");
            }
        });
    }
}

/// A página do cartão pode terminar de carregar depois de uma gravação já o ter dispensado.
/// Há superfícies sobre a tela para o brilho. Só se pode perguntar na thread principal.
static GLOWS: AtomicBool = AtomicBool::new(false);
static CARD_WANTED: AtomicBool = AtomicBool::new(false);

/// Segura a faixa enquanto a página não tem o que mostrar: uma faixa vazia parece defeito. O
/// microfone não espera por isto. Só a thread principal mexe aqui.
#[derive(Default)]
struct Gate {
    open: bool,
    wanted: Option<(Strip, Place)>,
    /// Aviso ou erro que a página talvez ainda não estivesse escutando.
    message: Option<(&'static str, Value)>,
    /// Conta os preparos: o prazo de um não pode abrir a faixa no meio do seguinte.
    round: u32,
}

impl Gate {
    /// `true` se a faixa pode aparecer já; senão, ela aparece quando a página ficar pronta.
    fn show(&mut self, kind: Strip, place: Place) -> bool {
        self.wanted = (!self.open).then_some((kind, place));
        self.message = None;
        self.open
    }

    /// `true` se a janela pode sumir; escondê-la durante o preparo o interromperia.
    fn hide(&mut self) -> bool {
        (self.wanted, self.message) = (None, None);
        self.open
    }

    /// A página está pronta. Devolve o que ficou esperando, só na primeira vez.
    fn open(&mut self) -> Option<Self> {
        let ready = Self {
            open: true,
            round: self.round,
            ..Self::default()
        };
        (!self.open).then(|| std::mem::replace(self, ready))
    }
}

thread_local! {
    static GATE: RefCell<Gate> = RefCell::default();
}

/// Fundo de cada tema próprio; os mesmos `--papel` de `ui/src/estilo.css`.
const LIGHT: &str = "#f8f9f6";
const DARK: &str = "#121726";

/// O tema em uso, como a página o recebe antes de desenhar.
fn look(app: &AppHandle) -> Value {
    let theme = app
        .try_state::<Arc<App>>()
        .map_or("system".into(), |app| app.config().theme);
    json!({
        "theme": theme,
        "system": prosa_platform::omarchy_theme::read(),
        "glow": GLOWS.load(Ordering::Relaxed),
        "preview": crate::paths::PREVIEW,
    })
}

/// Fundo da janela. `system` é a aparência do sistema, que só vale sem um tema escolhido nem o
/// do Omarchy.
fn ground(look: &Value, system: Theme) -> Color {
    let own = match (look["theme"].as_str(), system) {
        (Some("dark"), _) => DARK,
        (Some("light"), _) => LIGHT,
        (_, system) => look["system"]["colors"]["background"]
            .as_str()
            .unwrap_or(match system {
                Theme::Dark => DARK,
                _ => LIGHT,
            }),
    };
    own.parse().unwrap_or_default()
}

/// Só a faixa larga ocupa a janela inteira; a cápsula deixa ver o que está atrás.
fn see_through(app: &AppHandle) -> bool {
    app.try_state::<Arc<App>>()
        .is_none_or(|app| app.config().indicator != Indicator::Bar)
}

fn backdrop(look: &Value, system: Theme, clear: bool) -> Color {
    if clear {
        Color(0, 0, 0, 0)
    } else {
        ground(look, system)
    }
}

/// Script que põe a página no tema certo antes do primeiro quadro.
fn first_look(look: &Value) -> String {
    format!("(\n{}\n)({look})", include_str!("tema.js"))
}

/// Põe no fundo das janelas a cor do tema ativo: é o que aparece antes de cada página desenhar.
pub fn retheme(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let look = look(&handle);
        for (label, window) in handle.webview_windows() {
            let clear = label == STRIP && see_through(&handle);
            let color = backdrop(&look, native::appearance(&window), clear);
            let _ = window.set_background_color(Some(color));
        }
    });
}

fn panel(app: &AppHandle, label: &str, title: &str, size: (i32, i32)) -> Result<WebviewWindow> {
    let strip = label == STRIP;
    let card = label == CARD;
    let look = look(app);
    let clear = strip && see_through(app);
    let window =
        WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("{label}.html").into()))
            .title(title)
            .inner_size(size.0.into(), size.1.into())
            .resizable(false)
            .decorations(false)
            .visible(false)
            .focused(false)
            .focusable(false)
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .skip_taskbar(true)
            .accept_first_mouse(true)
            .transparent(strip)
            // A sombra do sistema desenharia uma moldura em volta da parte transparente.
            .shadow(!strip)
            .background_color(backdrop(&look, Theme::Light, clear))
            .initialization_script(first_look(&look))
            .on_page_load(move |window, load| {
                let finished = load.event() == PageLoadEvent::Finished;
                if finished && card && CARD_WANTED.load(Ordering::Relaxed) {
                    native::show_card(&window);
                }
            })
            .build()?;
    let prepared = window.clone();
    window.run_on_main_thread(move || {
        let color = backdrop(&look, native::appearance(&prepared), clear);
        let _ = prepared.set_background_color(Some(color));
        native::prepare(&prepared, strip, size);
    })?;
    Ok(window)
}

/// Criada ao abrir o app, e não no primeiro ditado, para aparecer junto com a tecla.
pub fn create_strip(app: &AppHandle) -> Result<()> {
    #[cfg(target_os = "linux")]
    GLOWS.store(layered(), Ordering::Relaxed);
    panel(app, STRIP, t!("Prosa: gravação"), STRIP_SIZE).map(drop)
}

fn glow_needs_pill(mode: Mode, targets: usize, ending: bool) -> bool {
    ending || (mode == Mode::Translate && targets > 1)
}

/// Devolve se ainda falta mostrar a cápsula no último minuto.
pub fn show_recording(
    app: &AppHandle,
    mode: Mode,
    cfg: &prosa_core::config::Config,
    ending: bool,
) -> bool {
    let wait = cfg.indicator == Indicator::Glow
        && GLOWS.load(Ordering::Relaxed)
        && !glow_needs_pill(mode, cfg.translate_targets.len(), ending);
    #[cfg(target_os = "linux")]
    if cfg.indicator == Indicator::Glow {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let glow = crate::glow::show(crate::glow::colors(&look(&handle), mode));
            if glow && wait {
                // Um aviso de antes pode ainda estar na tela.
                hide_window(&handle);
            } else {
                show_strip(&handle, Strip::Recording);
            }
        });
        return wait;
    }
    show_strip(app, Strip::Recording);
    wait
}

pub fn countdown(app: &AppHandle) {
    show_strip(app, Strip::Recording);
}

/// O volume da voz e o último minuto, para o brilho.
pub fn hear(app: &AppHandle, rms: f32, open: bool, ending: bool) {
    #[cfg(target_os = "linux")]
    let _ = app.run_on_main_thread(move || crate::glow::hear(rms, open, ending));
    #[cfg(not(target_os = "linux"))]
    let _ = (app, rms, open, ending);
}

/// A gravação acabou e o texto está sendo escrito. A pesquisa na web é dita por escrito também
/// com o brilho: a pessoa pode tê-la desligado.
pub fn working(app: &AppHandle, searching: bool) {
    #[cfg(target_os = "linux")]
    let _ = app.run_on_main_thread(crate::glow::work);
    if searching {
        show_strip(app, Strip::Recording);
    }
}

fn show_strip(app: &AppHandle, kind: Strip) {
    if let Some(window) = app.get_webview_window(STRIP) {
        let place = app
            .try_state::<Arc<App>>()
            .map_or(Place::Edge(Edge::Bottom), |app| Place::of(&app.config()));
        let _ = app.run_on_main_thread(move || {
            #[cfg(target_os = "linux")]
            if kind == Strip::Message {
                crate::glow::hide();
            }
            if GATE.with_borrow_mut(|gate| gate.show(kind, place)) {
                native::show_strip(&window, kind, place);
            }
        });
    }
}

/// Aviso ou erro na faixa.
pub fn show_message(app: &AppHandle, event: &'static str, message: impl Serialize) {
    let message = json!(message);
    show_strip(app, Strip::Message);
    let _ = app.emit(event, message.clone());
    let _ = app.run_on_main_thread(move || {
        GATE.with_borrow_mut(|gate| gate.message = (!gate.open).then_some((event, message)));
    });
}

pub fn hide_strip(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        #[cfg(target_os = "linux")]
        crate::glow::hide();
        hide_window(&handle);
    });
}

/// Só na thread principal.
fn hide_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(STRIP) {
        if GATE.with_borrow_mut(Gate::hide) {
            let _ = window.hide();
        }
    }
}

/// A página tem o que mostrar: aparece a faixa que esperava, ou some a do preparo.
fn open_gate(window: &WebviewWindow) {
    let Some(waited) = GATE.with_borrow_mut(Gate::open) else {
        return;
    };
    match waited.wanted {
        Some((kind, place)) => native::show_strip(window, kind, place),
        None => drop(window.hide()),
    }
    if let Some((event, message)) = waited.message {
        let _ = window.emit(event, message);
    }
}

/// Não pode ser chamada da thread principal: no Windows, criar a janela travaria.
pub fn show_card(app: &AppHandle) {
    CARD_WANTED.store(true, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window(CARD) {
        let _ = app.run_on_main_thread(move || native::show_card(&window));
    } else if let Err(e) = panel(app, CARD, t!("Prosa: resposta"), CARD_SIZE) {
        // Criado, ele aparece sozinho quando a página termina de carregar.
        eprintln!("prosa: cartão: {e}");
    }
}

const ASSISTANT_SIZE: (i32, i32) = (680, 164);
pub fn show_assistant(app: &AppHandle) -> Result<()> {
    let window = match app.get_webview_window("escuta") {
        // Retomar a escuta não deve recentralizar a janela que a pessoa moveu.
        Some(w) if w.is_visible()? => return Ok(()),
        Some(w) => w,
        None => panel(app, "escuta", t!("Assistente"), ASSISTANT_SIZE)?,
    };
    app.run_on_main_thread(move || native::show_card(&window))
}

pub fn drag_assistant(window: WebviewWindow, origin: [f64; 2]) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        let panel = window.clone();
        window.run_on_main_thread(move || {
            if layered() {
                native::start_drag(&panel, origin, None);
            } else {
                let _ = panel.start_dragging();
            }
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = origin;
        window.start_dragging()
    }
}

/// Arrasta a cápsula. `pill` é a área dela na janela, cuja parte transparente pode sair da tela.
pub fn drag_strip(window: WebviewWindow, origin: [f64; 2], pill: [f64; 4]) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        let panel = window.clone();
        window.run_on_main_thread(move || {
            let pill = pill.map(|v| v.round() as i32);
            if layered() {
                native::start_drag(&panel, origin, Some(pill));
            } else if panel.start_dragging().is_ok() {
                native::watch_drop(&panel, pill);
            }
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = origin;
        // O arraste pode terminar antes da primeira leitura da thread.
        let start = window.outer_position().ok();
        window.start_dragging()?;
        native::watch_drop(window, pill, start);
        Ok(())
    }
}

/// Margem nova de uma janela arrastada. Só `size`, que começa em `offset` dentro dela, precisa
/// continuar na tela.
#[cfg(any(target_os = "linux", test))]
fn drag_margin(current: i32, delta: f64, available: i32, offset: i32, size: i32) -> i32 {
    current
        .saturating_add(delta.round() as i32)
        .clamp(-offset, (available - size).max(0) - offset)
}

pub fn hide_assistant(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("escuta") {
        let _ = window.hide();
    }
}

pub fn hide_card(app: &AppHandle) {
    CARD_WANTED.store(false, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window(CARD) {
        let _ = window.hide();
    }
}

/// Áreas da faixa que recebem cliques; o resto deixa o clique passar para o app de baixo.
pub fn set_strip_controls(app: &AppHandle, controls: Vec<[f64; 4]>) {
    if let Some(window) = app.get_webview_window(STRIP) {
        let _ = app.run_on_main_thread(move || native::set_controls(&window, &controls));
    }
}

/// A página da faixa já recebe eventos. Devolve se ela deve ensaiar o desenho: só quando ninguém
/// vê, porque o ensaio mostra uma gravação que não existe.
pub fn strip_ready(window: &WebviewWindow) -> bool {
    let rehearse = native::warms_up();
    if !rehearse {
        open_gate(window);
    }
    rehearse
}

/// Recomeça a página da faixa, que está em outro idioma. Com a janela na tela não: o que ela mostra
/// se perderia. O que chegar enquanto a página carrega fica esperando por ela.
pub fn strip_reload(window: &WebviewWindow) {
    let busy = GATE.with_borrow_mut(|gate| {
        let busy = gate.open && window.is_visible().unwrap_or(true);
        if !busy {
            gate.open = false;
            gate.round += 1;
        }
        busy
    });
    if !busy {
        // Sem outro preparo, a primeira faixa no idioma novo apareceria pela metade.
        native::warm_up(window);
        let _ = window.reload();
    }
}

/// A página da faixa desenhou o primeiro quadro.
pub fn strip_painted(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(STRIP) {
        let _ = app.run_on_main_thread(move || open_gate(&window));
    }
}

pub fn show_main(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        if let Some(window) = app.get_webview_window(MAIN) {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            return;
        }
        #[cfg(target_os = "macos")]
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        // Só aparece com a página pronta, sem piscar em branco.
        let look = look(&app);
        let shown = AtomicBool::new(false);
        let built = WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::App("index.html".into()))
            .initialization_script(first_look(&look))
            .background_color(ground(&look, Theme::Light))
            .title(crate::paths::TITLE)
            .inner_size(1080.0, 720.0)
            .min_inner_size(420.0, 420.0)
            .visible(false)
            .on_page_load(move |window, load| {
                // A página anterior pode ter deixado o microfone em teste.
                if let Some(app) = window.try_state::<Arc<App>>() {
                    if load.event() == PageLoadEvent::Started {
                        app.project_words.clear();
                    }
                    app.send(Msg::MicTest(false, mpsc::channel().0));
                }
                // Recarregada, ela não pode tomar o foco de quem está ditando em outro app.
                if load.event() == PageLoadEvent::Finished && !shown.swap(true, Ordering::Relaxed) {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            })
            .build();
        // A aparência do sistema só pode ser lida com a janela criada e na thread principal; a
        // página ainda está carregando, então a janela aparece já com o fundo certo.
        let themed = built.and_then(|window| {
            window.clone().run_on_main_thread(move || {
                let color = ground(&look, native::appearance(&window));
                let _ = window.set_background_color(Some(color));
            })
        });
        if let Err(e) = themed {
            eprintln!("prosa: janela: {e}");
        }
    });
}

pub fn main_open(app: &AppHandle) -> bool {
    app.get_webview_window(MAIN).is_some()
}

/// A janela principal fechou: o app segue só na bandeja.
pub fn main_closed(app: &AppHandle, label: &str) -> bool {
    let closed = label == MAIN;
    #[cfg(target_os = "macos")]
    if closed {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    closed
}

#[cfg(target_os = "linux")]
pub use native::{attach_sides, layered};

#[cfg(target_os = "linux")]
mod native {
    use super::*;
    use gtk::{
        cairo, ffi::GtkWindow, gdk, gdk::ffi::GdkMonitor, glib, glib::translate::ToGlibPtr,
        prelude::*,
    };
    use std::{
        cell::Cell,
        ffi::{c_char, c_int, CStr},
        ptr,
        time::Duration,
    };

    // As bibliotecas prontas para isto dependem de uma versão do GTK que o Tauri não usa mais.
    #[link(name = "gtk-layer-shell")]
    extern "C" {
        fn gtk_layer_is_supported() -> c_int;
        fn gtk_layer_init_for_window(window: *mut GtkWindow);
        fn gtk_layer_set_namespace(window: *mut GtkWindow, name: *const c_char);
        fn gtk_layer_set_layer(window: *mut GtkWindow, layer: c_int);
        fn gtk_layer_set_monitor(window: *mut GtkWindow, monitor: *mut GdkMonitor);
        fn gtk_layer_set_anchor(window: *mut GtkWindow, edge: c_int, on: c_int);
        fn gtk_layer_get_anchor(window: *mut GtkWindow, edge: c_int) -> c_int;
        fn gtk_layer_get_margin(window: *mut GtkWindow, edge: c_int) -> c_int;
        fn gtk_layer_set_margin(window: *mut GtkWindow, edge: c_int, margin: c_int);
        fn gtk_layer_set_exclusive_zone(window: *mut GtkWindow, zone: c_int);
        fn gtk_layer_set_keyboard_mode(window: *mut GtkWindow, mode: c_int);
    }
    const LAYER_OVERLAY: c_int = 3;
    const EDGE_LEFT: c_int = 0;
    const EDGE_RIGHT: c_int = 1;
    const EDGE_TOP: c_int = 2;
    const EDGE_BOTTOM: c_int = 3;
    const KEYBOARD_NONE: c_int = 0;
    const KEYBOARD_EXCLUSIVE: c_int = 1;
    const KEYBOARD_ON_DEMAND: c_int = 2;
    /// O compositor encosta a faixa no espaço que as barras reservaram, qualquer que seja a
    /// altura delas, e sem reservar nada para ela.
    const BESIDE_BARS: c_int = 0;
    const OVER_BARS: c_int = -1;
    const CARD_MARGIN: c_int = 64;

    thread_local! {
        /// O que a faixa mostrou por último; `None` antes da primeira de verdade.
        static SHOWN: Cell<Option<Strip>> = const { Cell::new(None) };
    }

    // O layer-shell não aceita o arraste de uma janela normal. Durante a captura
    // do ponteiro, o deslocamento é relativo ao local onde começou o gesto. Com `pill`, é a cápsula
    // que não pode sair da tela, e o lugar dela é guardado ao soltar.
    pub fn start_drag(panel: &WebviewWindow, origin: [f64; 2], pill: Option<Area>) {
        let Ok(window) = panel.gtk_window() else {
            return;
        };
        let Some(surface) = window.window() else {
            return;
        };
        let display = WidgetExt::display(&window);
        let Some(monitor) = display.monitor_at_window(&surface) else {
            return;
        };
        let Some(pointer) = display.default_seat().and_then(|seat| seat.pointer()) else {
            return;
        };
        let area = match pill {
            Some(_) => monitor.geometry(),
            None => monitor.workarea(),
        };
        let (width, height) = (window.allocated_width(), window.allocated_height());
        let inner = pill.unwrap_or([0, 0, width, height]);
        let app = panel.app_handle().clone();
        let layer = raw(&window);
        let (left, top) = unsafe {
            let left = if gtk_layer_get_anchor(layer, EDGE_LEFT) == 0 {
                (area.width() - width) / 2
            } else {
                gtk_layer_get_margin(layer, EDGE_LEFT)
            };
            let top = if gtk_layer_get_anchor(layer, EDGE_BOTTOM) == 0 {
                gtk_layer_get_margin(layer, EDGE_TOP)
            } else {
                area.height() - height - gtk_layer_get_margin(layer, EDGE_BOTTOM)
            };
            (left, top)
        };
        let last = Cell::new([left, top]);
        // O WebKit deixa de receber movimentos ao sair da área original da janela.
        window.add_tick_callback(move |window, _| {
            let (_, px, py, mask) = surface.device_position_double(&pointer);
            if !mask.contains(gdk::ModifierType::BUTTON1_MASK) {
                if pill.is_some() && last.get() != [left, top] {
                    let [x, y] = last.get();
                    let area = rect(&area);
                    let dropped = [
                        area[0] + x + inner[0],
                        area[1] + y + inner[1],
                        inner[2],
                        inner[3],
                    ];
                    save_spot(&app, anchor(area, dropped));
                }
                return glib::ControlFlow::Break;
            }
            let x = drag_margin(left, px - origin[0], area.width(), inner[0], inner[2]);
            let y = drag_margin(top, py - origin[1], area.height(), inner[1], inner[3]);
            last.set([x, y]);
            let layer = raw(window);
            unsafe {
                if pill.is_some() {
                    gtk_layer_set_anchor(layer, EDGE_TOP, 1);
                    gtk_layer_set_anchor(layer, EDGE_BOTTOM, 0);
                    gtk_layer_set_exclusive_zone(layer, OVER_BARS);
                }
                gtk_layer_set_anchor(layer, EDGE_LEFT, 1);
                gtk_layer_set_margin(layer, EDGE_LEFT, x);
                gtk_layer_set_margin(layer, EDGE_TOP, y);
            }
            glib::ControlFlow::Continue
        });
    }

    /// No X11 quem move a janela é o gerenciador, que não avisa quando acaba. No Wayland sem
    /// layer-shell ele também move, mas nenhum app sabe onde a própria janela está.
    pub fn watch_drop(panel: &WebviewWindow, pill: Area) {
        const STEP: Duration = Duration::from_millis(50);
        let Ok(window) = panel.gtk_window() else {
            return;
        };
        let display = WidgetExt::display(&window);
        let Some(pointer) = display.default_seat().and_then(|seat| seat.pointer()) else {
            return;
        };
        let Some(surface) = window.window().filter(|_| display.backend().is_x11()) else {
            return;
        };
        let app = panel.app_handle().clone();
        let place = move || {
            let (_, x, y) = surface.origin();
            [x + pill[0], y + pill[1], pill[2], pill[3]]
        };
        let start = place();
        let released = Cell::new(false);
        glib::timeout_add_local(STEP, move || {
            let held = window.window().is_some_and(|surface| {
                let (_, _, _, mask) = surface.device_position(&pointer);
                mask.contains(gdk::ModifierType::BUTTON1_MASK)
            });
            // Um passo a mais: o último movimento pode chegar depois de o botão subir.
            if held || !released.replace(true) {
                return glib::ControlFlow::Continue;
            }
            let pill = place();
            let middle = (pill[0] + pill[2] / 2, pill[1] + pill[3] / 2);
            let monitor = display.monitor_at_point(middle.0, middle.1);
            if let Some(monitor) = monitor.filter(|_| pill != start) {
                save_spot(&app, anchor(rect(&monitor.workarea()), pill));
            }
            glib::ControlFlow::Break
        });
    }

    fn rect(area: &gdk::Rectangle) -> Area {
        [area.x(), area.y(), area.width(), area.height()]
    }

    pub fn layered() -> bool {
        unsafe { gtk_layer_is_supported() != 0 }
    }

    /// Atalhos do Hyprland procuram `prosa-faixa`; ver `packaging/omarchy/shortcuts.lua`.
    fn namespace(kind: Strip) -> &'static CStr {
        match kind {
            Strip::Recording => c"prosa-faixa",
            Strip::Message => c"prosa-aviso",
        }
    }

    pub fn prepare(webview: &WebviewWindow, strip: bool, (width, height): (i32, i32)) {
        let Ok(window) = webview.gtk_window() else {
            return;
        };
        let display = WidgetExt::display(&window);
        let narrowest = (0..display.n_monitors())
            .filter_map(|i| Some(display.monitor(i)?.geometry().width()))
            .min();
        window.set_size_request(width.min(narrowest.unwrap_or(width)), height);
        if !layered() {
            window.set_accept_focus(false);
            return;
        }
        if webview.label() == CARD {
            // Aceitar o teclado antes do clique tiraria o foco de quem está digitando: no
            // Hyprland basta o cartão nascer sob o mouse.
            let _ = webview.with_webview(|view| {
                view.inner().connect_button_press_event(|view, _| {
                    if let Some(window) = view.toplevel().and_downcast() {
                        take_keyboard(window);
                    }
                    glib::Propagation::Proceed
                });
            });
        }
        let window = raw(&window);
        let name = if strip {
            namespace(Strip::Recording)
        } else if webview.label() == "escuta" {
            c"prosa-escuta"
        } else {
            c"prosa-cartao"
        };
        unsafe {
            gtk_layer_init_for_window(window);
            gtk_layer_set_namespace(window, name.as_ptr());
            gtk_layer_set_layer(window, LAYER_OVERLAY);
            gtk_layer_set_anchor(window, EDGE_TOP, 1);
            gtk_layer_set_keyboard_mode(window, KEYBOARD_NONE);
            gtk_layer_set_exclusive_zone(window, BESIDE_BARS);
            if !strip {
                gtk_layer_set_margin(window, EDGE_TOP, CARD_MARGIN);
            }
        }
        if strip {
            warm_up(webview);
        }
    }

    /// Só numa layer dá para preparar o desenho sem que ninguém veja.
    pub fn warms_up() -> bool {
        layered()
    }

    /// O WebKit só prepara o desenho quando a janela aparece pela primeira vez, e isso deixaria
    /// a primeira faixa em branco. Ela fica com um só pixel dentro da tela até a página avisar
    /// que desenhou, o que no início da sessão pode levar vários segundos. Começa antes mesmo de
    /// a página carregar, para as duas coisas andarem juntas.
    pub fn warm_up(webview: &WebviewWindow) {
        const LIMIT: Duration = Duration::from_secs(20);
        if !layered() {
            return;
        }
        let Ok(window) = webview.gtk_window() else {
            return;
        };
        // Medido da borda da tela; ao lado da barra, ela seria coberta.
        attach(&window, Edge::Top, 1 - STRIP_SIZE.1, OVER_BARS);
        set_namespace(&window, Strip::Message);
        window.show_all();
        SHOWN.set(None);
        let webview = webview.clone();
        let round = GATE.with_borrow(|gate| gate.round);
        glib::timeout_add_local_once(LIMIT, move || {
            if GATE.with_borrow(|gate| gate.round) == round {
                open_gate(&webview);
            }
        });
    }

    /// `Adwaita-dark` nas configurações, `Adwaita:dark` na variável.
    fn dark_name(theme: &str) -> bool {
        let name = theme.to_lowercase();
        name.ends_with("-dark") || name.ends_with(":dark")
    }

    /// O mesmo critério do WebKit para `prefers-color-scheme`.
    pub fn appearance(_: &WebviewWindow) -> Theme {
        // `GTK_THEME` manda no GTK sem aparecer nas configurações dele.
        let forced = std::env::var("GTK_THEME")
            .ok()
            .filter(|name| !name.is_empty());
        let dark = match forced {
            Some(name) => dark_name(&name),
            None => gtk::Settings::default().is_some_and(|s| {
                s.is_gtk_application_prefer_dark_theme()
                    || s.gtk_theme_name().is_some_and(|name| dark_name(&name))
            }),
        };
        if dark {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    fn raw(window: &gtk::ApplicationWindow) -> *mut GtkWindow {
        window.upcast_ref::<gtk::Window>().to_glib_none().0
    }

    fn attach(window: &gtk::ApplicationWindow, edge: Edge, margin: c_int, zone: c_int) {
        let window = raw(window);
        let at = match edge {
            Edge::Top => EDGE_TOP,
            Edge::Bottom => EDGE_BOTTOM,
        };
        unsafe {
            gtk_layer_set_monitor(window, ptr::null_mut());
            gtk_layer_set_anchor(window, EDGE_LEFT, 0);
            gtk_layer_set_margin(window, EDGE_LEFT, 0);
            for side in [EDGE_TOP, EDGE_BOTTOM] {
                gtk_layer_set_anchor(window, side, (side == at).into());
                gtk_layer_set_margin(window, side, if side == at { margin } else { 0 });
            }
            gtk_layer_set_exclusive_zone(window, zone);
        }
    }

    /// Põe a cápsula onde ela foi solta e devolve em que ponto da janela a página a desenha.
    fn put(window: &gtk::ApplicationWindow, spot: [i32; 2]) -> Option<[f64; 2]> {
        // O mais próximo, se o monitor em que ela estava foi desligado.
        let monitor = WidgetExt::display(window).monitor_at_point(spot[0], spot[1])?;
        let area = rect(&if layered() {
            monitor.geometry()
        } else {
            monitor.workarea()
        });
        let (width, height) = window.size_request();
        let shares = shares(area, spot);
        let [x, y] = corner(area, [width, height], shares);
        if !layered() {
            window.move_(x, y);
            return Some(shares);
        }
        attach(window, Edge::Top, y - area[1], OVER_BARS);
        let layer = raw(window);
        unsafe {
            gtk_layer_set_monitor(layer, monitor.to_glib_none().0);
            gtk_layer_set_anchor(layer, EDGE_LEFT, 1);
            gtk_layer_set_margin(layer, EDGE_LEFT, x - area[0]);
        }
        Some(shares)
    }

    /// Prende uma janela nova às bordas da tela, por cima até das barras. `sides` segue a ordem
    /// do CSS: cima, direita, baixo e esquerda.
    pub fn attach_sides(window: &gtk::Window, name: &CStr, sides: [bool; 4]) {
        let window = window.to_glib_none().0;
        unsafe {
            gtk_layer_init_for_window(window);
            gtk_layer_set_namespace(window, name.as_ptr());
            gtk_layer_set_layer(window, LAYER_OVERLAY);
            gtk_layer_set_keyboard_mode(window, KEYBOARD_NONE);
            for (edge, on) in [EDGE_TOP, EDGE_RIGHT, EDGE_BOTTOM, EDGE_LEFT]
                .into_iter()
                .zip(sides)
            {
                gtk_layer_set_anchor(window, edge, on.into());
            }
            gtk_layer_set_exclusive_zone(window, OVER_BARS);
        }
    }

    fn set_namespace(window: &gtk::ApplicationWindow, kind: Strip) {
        unsafe { gtk_layer_set_namespace(raw(window), namespace(kind).as_ptr()) };
    }

    fn set_keyboard(window: &gtk::ApplicationWindow, mode: c_int) {
        unsafe { gtk_layer_set_keyboard_mode(raw(window), mode) };
    }

    /// O clique já passou quando o cartão passa a aceitar o teclado; só o modo exclusivo o
    /// entrega na hora. Logo depois o cartão volta a dividi-lo com as janelas.
    fn take_keyboard(window: gtk::ApplicationWindow) {
        set_keyboard(&window, KEYBOARD_EXCLUSIVE);
        glib::timeout_add_local_once(Duration::from_millis(150), move || {
            set_keyboard(&window, KEYBOARD_ON_DEMAND);
        });
    }

    pub fn show_strip(webview: &WebviewWindow, kind: Strip, place: Place) {
        let margin = if see_through(webview.app_handle()) {
            PILL_MARGIN
        } else {
            0
        };
        let Ok(window) = webview.gtk_window() else {
            return;
        };
        if window.is_visible() && SHOWN.get() == Some(kind) {
            return;
        }
        SHOWN.set(Some(kind));
        // O nome só vale para uma superfície nova.
        window.hide();
        let shares = match place {
            Place::Free(spot) => put(&window, spot),
            Place::Edge(edge) => {
                if layered() {
                    attach(&window, edge, margin, BESIDE_BARS);
                } else {
                    center(&window, edge, margin);
                }
                None
            }
        };
        if layered() {
            set_namespace(&window, kind);
        }
        tell_spot(webview, shares);
        window.show_all();
    }

    pub fn show_card(window: &WebviewWindow) {
        let Ok(window) = window.gtk_window() else {
            return;
        };
        if !layered() {
            center(&window, Edge::Top, CARD_MARGIN);
            window.show_all();
            return;
        }
        if !window.is_visible() {
            set_keyboard(&window, KEYBOARD_NONE);
            window.show_all();
        }
    }

    fn center(window: &gtk::ApplicationWindow, edge: Edge, margin: i32) {
        let display = WidgetExt::display(window);
        if let Some(monitor) = display.primary_monitor().or_else(|| display.monitor(0)) {
            let area = monitor.workarea();
            let (width, height) = window.size_request();
            let left = area.x() + (area.width() - width).max(0) / 2;
            let top = match edge {
                Edge::Top => margin,
                Edge::Bottom => (area.height() - height - margin).max(0),
            };
            window.move_(left, area.y() + top);
        }
    }

    pub fn set_controls(window: &WebviewWindow, controls: &[[f64; 4]]) {
        let Ok(window) = window.gtk_window() else {
            return;
        };
        let region = cairo::Region::create();
        for [x, y, width, height] in controls {
            let _ = region.union_rectangle(&cairo::RectangleInt::new(
                x.floor() as i32,
                y.floor() as i32,
                width.ceil() as i32,
                height.ceil() as i32,
            ));
        }
        window.input_shape_combine_region(Some(&region));
    }
}

#[cfg(not(target_os = "linux"))]
mod native {
    use super::*;
    use std::{sync::atomic::AtomicU32, time::Duration};
    use tauri::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalRect, PhysicalSize};

    const CARD_MARGIN: f64 = 64.0;
    /// Conta as vezes em que a faixa apareceu ou foi arrastada: cada uma encerra a espera anterior.
    static MOVES: AtomicU32 = AtomicU32::new(0);

    /// Centrada junto a uma borda da área livre da tela em que o mouse está.
    fn place(window: &WebviewWindow, size: (i32, i32), edge: Edge, margin: f64) {
        let pointer = window.cursor_position().ok();
        let monitor = pointer
            .and_then(|p| window.monitor_from_point(p.x, p.y).ok().flatten())
            .or_else(|| window.primary_monitor().ok().flatten());
        let Some(monitor) = monitor else { return };
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let position = area.position.to_logical::<f64>(scale);
        let free = area.size.to_logical::<f64>(scale);
        let (width, height) = (f64::from(size.0).min(free.width), f64::from(size.1));
        let top = match edge {
            Edge::Top => margin,
            Edge::Bottom => free.height - height - margin,
        };
        let _ = window.set_size(LogicalSize::new(width, height));
        let _ = window.set_position(LogicalPosition::new(
            position.x + (free.width - width) / 2.0,
            position.y + top,
        ));
    }

    // A unidade de pill_spot é a de monitor_from_point: pontos no macOS e pixels físicos no
    // Windows. A escala da janela ao soltar pode ser diferente da do monitor ao restaurar.
    fn dropped_pill(at: PhysicalPosition<i32>, scale: f64, pill: [f64; 4]) -> Area {
        let (left, top, scale) = if cfg!(target_os = "macos") {
            let at = at.to_logical::<i32>(scale);
            (at.x, at.y, 1.0)
        } else {
            (at.x, at.y, scale)
        };
        let [x, y, width, height] = pill.map(|v| (v * scale).round() as i32);
        [left + x, top + y, width, height]
    }

    /// Área livre e fator para converter o tamanho da página à unidade do desktop.
    fn desktop_area(area: &PhysicalRect<i32, u32>, scale: f64) -> (Area, f64) {
        if cfg!(target_os = "macos") {
            let at = area.position.to_logical::<i32>(scale);
            let size = area.size.to_logical::<i32>(scale);
            ([at.x, at.y, size.width, size.height], 1.0)
        } else {
            let (at, size) = (area.position, area.size);
            ([at.x, at.y, size.width as i32, size.height as i32], scale)
        }
    }

    fn work_area(window: &WebviewWindow, [x, y]: [i32; 2]) -> Option<(Area, f64)> {
        let monitor = window.monitor_from_point(x.into(), y.into()).ok()??;
        Some(desktop_area(monitor.work_area(), monitor.scale_factor()))
    }

    /// Põe a cápsula onde ela foi solta. `None` se o monitor em que ela estava foi desligado.
    fn put(window: &WebviewWindow, size: (i32, i32), spot: [i32; 2]) -> Option<[f64; 2]> {
        let (area, scale) = work_area(window, spot)?;
        let size = [size.0, size.1].map(|v| (f64::from(v) * scale).round() as i32);
        let size = [size[0].min(area[2]), size[1]];
        let shares = shares(area, spot);
        let [x, y] = corner(area, size, shares);
        // Primeiro a posição: numa tela de outra escala, o sistema refaz o tamanho ao chegar.
        if cfg!(target_os = "macos") {
            let _ = window.set_position(LogicalPosition::new(x, y));
            let _ = window.set_size(LogicalSize::new(size[0], size[1]));
        } else {
            let _ = window.set_position(PhysicalPosition::new(x, y));
            let _ = window.set_size(PhysicalSize::new(size[0] as u32, size[1] as u32));
        }
        Some(shares)
    }

    /// O sistema move a janela e não avisa quando ela foi solta: guarda cada lugar em que ela parar,
    /// até sumir ou aparecer de novo.
    pub fn watch_drop(window: WebviewWindow, pill: [f64; 4], start: Option<PhysicalPosition<i32>>) {
        const STEP: Duration = Duration::from_millis(150);
        let round = MOVES.fetch_add(1, Ordering::Relaxed) + 1;
        thread::spawn(move || {
            let mut saved = start;
            let mut last = saved;
            loop {
                thread::sleep(STEP);
                let here = window.outer_position().ok();
                let shown = window.is_visible().unwrap_or(false);
                if !shown || MOVES.load(Ordering::Relaxed) != round {
                    return;
                }
                let still = here == last;
                last = here;
                let Some(at) = here.filter(|_| still && here != saved) else {
                    continue;
                };
                let Ok(scale) = window.scale_factor() else {
                    continue;
                };
                let pill = dropped_pill(at, scale, pill);
                let middle = [pill[0] + pill[2] / 2, pill[1] + pill[3] / 2];
                if let Some((area, _)) = work_area(&window, middle) {
                    saved = here;
                    save_spot(window.app_handle(), anchor(area, pill));
                }
            }
        });
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn retina_drop_and_restore_use_screen_points() {
        // O centro em pixels (2400, 1400) estaria fora da tela de 1824 × 1026 pontos.
        let pill = dropped_pill(PhysicalPosition::new(2040, 1352), 2.0, [80., 6., 200., 36.]);
        assert_eq!(pill, [1100, 682, 200, 36]);
        let screen = PhysicalRect {
            position: PhysicalPosition::new(0, 48),
            size: PhysicalSize::new(3648, 2004),
        };
        let (area, scale) = desktop_area(&screen, 2.0);
        assert_eq!(area, [0, 24, 1824, 1002]);
        assert_eq!(scale, 1.0);
        let spot = anchor(area, pill);
        assert!(spot[0] < 1824 && spot[1] < 1026);
        let part = shares(area, spot);
        let at = corner(area, [360, 48], part);
        for i in 0..2 {
            let drawn = f64::from(at[i]) + part[i] * [160., 12.][i];
            assert!((drawn - f64::from(pill[i])).abs() <= 1.0);
        }
    }

    pub fn show_strip(window: &WebviewWindow, kind: Strip, at: Place) {
        MOVES.fetch_add(1, Ordering::Relaxed);
        // Aqui a parte transparente da janela ainda recebe cliques: ela fica só do tamanho da
        // cápsula.
        let pill = see_through(window.app_handle());
        let size = match kind {
            Strip::Recording if pill => PILL_SIZE,
            _ => STRIP_SIZE,
        };
        let margin = if pill { PILL_MARGIN.into() } else { 0.0 };
        let shares = match at {
            Place::Free(spot) => put(window, size, spot),
            Place::Edge(_) => None,
        };
        if shares.is_none() {
            let edge = match at {
                Place::Edge(edge) => edge,
                Place::Free(_) => Edge::Bottom,
            };
            place(window, size, edge, margin);
        }
        tell_spot(window, shares);
        present(window);
    }

    pub fn show_card(window: &WebviewWindow) {
        place(
            window,
            if window.label() == "escuta" {
                ASSISTANT_SIZE
            } else {
                CARD_SIZE
            },
            Edge::Top,
            CARD_MARGIN,
        );
        present(window);
    }

    pub fn set_controls(_: &WebviewWindow, _: &[[f64; 4]]) {}

    pub fn warms_up() -> bool {
        false
    }

    pub fn warm_up(_: &WebviewWindow) {}

    pub fn appearance(window: &WebviewWindow) -> Theme {
        window.theme().unwrap_or(Theme::Light)
    }

    #[cfg(target_os = "macos")]
    pub fn prepare(window: &WebviewWindow, _: bool, _: (i32, i32)) {
        use objc2::{runtime::AnyObject, ClassType};
        use objc2_app_kit::{NSPanel, NSWindowCollectionBehavior, NSWindowStyleMask};
        let Ok(raw) = window.ns_window() else { return };
        // Só um NSPanel pode receber cliques sem ativar o app, e o Tauri cria um NSWindow.
        // NSPanel não acrescenta campos, e a janela dura o tempo do processo.
        unsafe {
            AnyObject::set_class(&*raw.cast::<AnyObject>(), NSPanel::class());
            let panel = &*raw.cast::<NSPanel>();
            panel.setStyleMask(panel.styleMask() | NSWindowStyleMask::NonactivatingPanel);
            panel.setHidesOnDeactivate(false);
            panel.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
        }
    }

    #[cfg(target_os = "macos")]
    fn present(window: &WebviewWindow) {
        if let Ok(raw) = window.ns_window() {
            unsafe { (*raw.cast::<objc2_app_kit::NSWindow>()).orderFrontRegardless() };
        }
    }

    #[cfg(windows)]
    pub fn prepare(_: &WebviewWindow, _: bool, _: (i32, i32)) {}

    #[cfg(windows)]
    fn present(window: &WebviewWindow) {
        let _ = window.show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_assistant_panel_fits_the_pill_and_the_three_caption_rows() {
        // 46 px da cápsula e 118 px de `.legenda` em `ui/src/Escuta.svelte`.
        assert_eq!(ASSISTANT_SIZE, (680, 46 + 118));
    }

    #[test]
    fn dragging_follows_the_pointer_and_keeps_controls_visible() {
        assert_eq!(drag_margin(300, 90., 1280, 0, 680), 390);
        assert_eq!(drag_margin(390, -500., 1280, 0, 680), 0);
        assert_eq!(drag_margin(64, 900., 800, 0, 146), 654);
        assert_eq!(drag_margin(64, 25., 600, 0, 680), 0);
        // A cápsula vai até a borda, com a parte transparente da janela fora da tela.
        assert_eq!(drag_margin(160, -900., 1280, 400, 160), -400);
        assert_eq!(drag_margin(160, 900., 1280, 400, 160), 720);
    }

    #[test]
    fn a_dropped_pill_comes_back_to_the_same_place() {
        // O segundo monitor, à esquerda do principal e com uma barra no alto.
        let area = [-1920, 30, 1920, 1050];
        for window in [[960, 48], [360, 48]] {
            for pill in [
                [-1920, 30, 200, 36],
                [-200, 1044, 200, 36],
                [-1000, 500, 200, 36],
                [-1700, 900, 90, 36],
            ] {
                let spot = anchor(area, pill);
                assert!((-1920..0).contains(&spot[0]) && (30..1080).contains(&spot[1]));
                let shares = shares(area, spot);
                let at = corner(area, window, shares);
                for i in [0, 1] {
                    assert!(at[i] >= area[i] && at[i] + window[i] <= area[i] + area[i + 2]);
                    // Onde a página desenha a cápsula, somado a onde a janela está.
                    let inside = shares[i] * f64::from(window[i] - pill[i + 2]);
                    let drawn = f64::from(at[i]) + inside;
                    assert!(
                        (drawn - f64::from(pill[i])).abs() <= 1.5,
                        "{pill:?}: {drawn}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_pill_dropped_off_screen_or_on_a_smaller_screen_is_whole() {
        let area = [0, 0, 1920, 1080];
        assert_eq!(anchor(area, [-90, 1070, 200, 36]), [0, 1079]);
        assert_eq!(shares([0, 0, 1280, 720], [1919, 1079]), [1.0, 1.0]);
        assert_eq!(corner([0, 0, 800, 600], [960, 48], [1.0, 1.0]), [0, 552]);
    }

    #[test]
    fn only_a_free_pill_leaves_the_edge() {
        let mut config = Config {
            indicator: Indicator::Pill,
            pill_spot: Some([5, 9]),
            ..Config::default()
        };
        assert_eq!(Place::of(&config), Place::Edge(Edge::Bottom));
        config.pill_free = true;
        assert_eq!(Place::of(&config), Place::Free([5, 9]));
        config.indicator = Indicator::Bar;
        assert_eq!(Place::of(&config), Place::Edge(Edge::Top));
        // Antes do primeiro arraste ela nasce na borda.
        (config.indicator, config.pill_spot) = (Indicator::Glow, None);
        assert_eq!(Place::of(&config), Place::Edge(Edge::Bottom));
    }

    #[test]
    fn glow_shows_the_picker_or_the_countdown() {
        for mode in [Mode::Dictate, Mode::Ask, Mode::Translate] {
            assert!(!glow_needs_pill(mode, 1, false));
            assert_eq!(glow_needs_pill(mode, 2, false), mode == Mode::Translate);
            assert!(glow_needs_pill(mode, 1, true));
        }
    }

    const RECORDING: (Strip, Place) = (Strip::Recording, Place::Edge(Edge::Top));

    #[test]
    fn strip_waits_for_the_page_and_appears_as_soon_as_it_is_ready() {
        let mut gate = Gate::default();
        assert!(!gate.show(RECORDING.0, RECORDING.1));
        assert_eq!(gate.open().unwrap().wanted, Some(RECORDING));
        // Pronta, ela aparece e some na hora; o segundo aviso da página não esconde nada.
        assert!(gate.show(RECORDING.0, RECORDING.1));
        assert!(gate.open().is_none());
        assert!(gate.hide());
        assert!(gate.show(RECORDING.0, RECORDING.1));
    }

    #[test]
    fn recording_that_ended_while_waiting_does_not_appear() {
        let mut gate = Gate::default();
        gate.show(RECORDING.0, RECORDING.1);
        // A janela do preparo continua: escondê-la deixaria a próxima faixa vazia.
        assert!(!gate.hide());
        assert_eq!(gate.open().unwrap().wanted, None);
        assert!(gate.show(RECORDING.0, RECORDING.1));
    }

    #[test]
    fn a_page_that_starts_over_keeps_what_arrives_meanwhile() {
        let mut gate = Gate::default();
        gate.open();
        (gate.open, gate.round) = (false, 1);
        assert!(!gate.show(RECORDING.0, RECORDING.1));
        assert_eq!(gate.open().unwrap().wanted, Some(RECORDING));
        assert_eq!(gate.round, 1);
    }

    #[test]
    fn message_waits_with_its_text() {
        let mut gate = Gate::default();
        gate.show(Strip::Message, Place::Edge(Edge::Bottom));
        gate.message = Some(("error", json!({ "kind": "microphone" })));
        let waited = gate.open().unwrap();
        assert_eq!(
            waited.wanted,
            Some((Strip::Message, Place::Edge(Edge::Bottom)))
        );
        assert_eq!(waited.message.unwrap().0, "error");
        // Uma gravação que começa enquanto o aviso espera toma o lugar dele.
        let mut gate = Gate {
            message: Some(("error", Value::Null)),
            ..Gate::default()
        };
        gate.show(RECORDING.0, RECORDING.1);
        assert!(gate.open().unwrap().message.is_none());
    }

    #[test]
    fn ground_follows_the_theme() {
        let color = |theme: &str, own: Option<&str>, system| {
            let system_theme =
                own.map(|c| json!({ "mode": "dark", "colors": { "background": c } }));
            let look = json!({ "theme": theme, "system": system_theme });
            ground(&look, system)
        };
        let is = |hex: &str| hex.parse::<Color>().unwrap();
        assert_eq!(color("dark", None, Theme::Light), is(DARK));
        assert_eq!(color("light", Some("#1a1b26"), Theme::Dark), is(LIGHT));
        assert_eq!(
            color("system", Some("#1a1b26"), Theme::Light),
            is("#1a1b26")
        );
        assert_eq!(color("system", None, Theme::Dark), is(DARK));
        assert_eq!(color("system", None, Theme::Light), is(LIGHT));
        let css = include_str!("../../../ui/src/estilo.css");
        for paper in [LIGHT, DARK] {
            assert!(css.contains(&format!("--papel: {paper};")), "{paper}");
        }
    }
}
