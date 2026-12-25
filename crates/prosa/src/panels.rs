//! As três janelas: a principal, a faixa de gravação e o cartão. As duas últimas aparecem
//! sobre tudo, em todas as áreas de trabalho, e nunca tiram o foco do campo do usuário.
use crate::app::App;
use prosa_core::config::Edge;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
};
use tauri::{
    utils::config::Color, webview::PageLoadEvent, AppHandle, Manager, Result, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

const MAIN: &str = "main";
const STRIP: &str = "faixa";
const CARD: &str = "cartao";
const STRIP_SIZE: (i32, i32) = (960, 48);
const CARD_SIZE: (i32, i32) = (560, 420);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strip {
    /// Gravando ou processando: é a presença desta faixa que liga o Esc no Hyprland.
    Recording,
    /// Erro ou aviso, que some sozinho.
    Message,
}

/// A página do cartão pode terminar de carregar depois de uma gravação já o ter dispensado.
static CARD_WANTED: AtomicBool = AtomicBool::new(false);

/// Cor da janela até a página desenhar; sem isto, um clarão branco num tema escuro.
fn backdrop() -> Option<Color> {
    #[cfg(target_os = "linux")]
    return prosa_platform::omarchy_theme::read()?
        .colors
        .get("background")?
        .parse()
        .ok();
    #[cfg(not(target_os = "linux"))]
    None
}

fn panel(app: &AppHandle, label: &str, title: &str, size: (i32, i32)) -> Result<WebviewWindow> {
    let strip = label == STRIP;
    let mut window =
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
            .on_page_load(move |window, load| {
                if load.event() == PageLoadEvent::Finished {
                    if strip {
                        native::warm_up(&window);
                    } else if CARD_WANTED.load(Ordering::Relaxed) {
                        native::show_card(&window);
                    }
                }
            });
    if let Some(color) = backdrop() {
        window = window.background_color(color);
    }
    let window = window.build()?;
    let prepared = window.clone();
    window.run_on_main_thread(move || native::prepare(&prepared, strip, size))?;
    Ok(window)
}

/// Criada ao abrir o app, e não no primeiro ditado, para aparecer junto com a tecla.
pub fn create_strip(app: &AppHandle) -> Result<()> {
    panel(app, STRIP, "Prosa: gravação", STRIP_SIZE).map(drop)
}

pub fn show_strip(app: &AppHandle, kind: Strip) {
    if let Some(window) = app.get_webview_window(STRIP) {
        let edge = app
            .try_state::<Arc<App>>()
            .map_or(Edge::Top, |app| app.config().strip_edge);
        let _ = app.run_on_main_thread(move || native::show_strip(&window, kind, edge));
    }
}

pub fn hide_strip(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(STRIP) {
        let _ = window.hide();
    }
}

/// Não pode ser chamada da thread principal: no Windows, criar a janela travaria.
pub fn show_card(app: &AppHandle) {
    CARD_WANTED.store(true, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window(CARD) {
        let _ = app.run_on_main_thread(move || native::show_card(&window));
    } else if let Err(e) = panel(app, CARD, "Prosa: resposta", CARD_SIZE) {
        // Criado, ele aparece sozinho quando a página termina de carregar.
        eprintln!("prosa: cartão: {e}");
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

/// A página da faixa desenhou o primeiro quadro.
pub fn strip_painted(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(STRIP) {
        let _ = app.run_on_main_thread(move || native::end_warm_up(&window));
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
        let built = WebviewWindowBuilder::new(&app, MAIN, WebviewUrl::App("index.html".into()))
            .title("Prosa")
            .inner_size(1080.0, 720.0)
            .min_inner_size(420.0, 420.0)
            .visible(false)
            .on_page_load(|window, load| {
                if load.event() == PageLoadEvent::Finished {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            })
            .build();
        if let Err(e) = built {
            eprintln!("prosa: janela: {e}");
        }
    });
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
mod native {
    use super::*;
    use gtk::{cairo, ffi::GtkWindow, glib, glib::translate::ToGlibPtr, prelude::*};
    use std::{
        cell::Cell,
        ffi::{c_char, c_int, CStr},
        time::Duration,
    };

    // As bibliotecas prontas para isto dependem de uma versão do GTK que o Tauri não usa mais.
    #[link(name = "gtk-layer-shell")]
    extern "C" {
        fn gtk_layer_is_supported() -> c_int;
        fn gtk_layer_init_for_window(window: *mut GtkWindow);
        fn gtk_layer_set_namespace(window: *mut GtkWindow, name: *const c_char);
        fn gtk_layer_set_layer(window: *mut GtkWindow, layer: c_int);
        fn gtk_layer_set_anchor(window: *mut GtkWindow, edge: c_int, on: c_int);
        fn gtk_layer_set_margin(window: *mut GtkWindow, edge: c_int, margin: c_int);
        fn gtk_layer_set_exclusive_zone(window: *mut GtkWindow, zone: c_int);
        fn gtk_layer_set_keyboard_mode(window: *mut GtkWindow, mode: c_int);
    }
    const LAYER_OVERLAY: c_int = 3;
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
        /// `None` antes da primeira faixa de verdade.
        static SHOWN: Cell<Option<Strip>> = const { Cell::new(None) };
    }

    fn layered() -> bool {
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
        if !strip {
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
    }

    /// O WebKit só prepara o desenho quando a janela aparece pela primeira vez, e isso deixaria
    /// a primeira faixa em branco. Ela fica com um só pixel dentro da tela até a página avisar
    /// que desenhou, o que no início da sessão pode levar vários segundos.
    pub fn warm_up(webview: &WebviewWindow) {
        const LIMIT: Duration = Duration::from_secs(20);
        let Ok(window) = webview.gtk_window() else {
            return;
        };
        if !layered() || window.is_visible() {
            return;
        }
        SHOWN.set(None);
        // Medido da borda da tela; ao lado da barra, ela seria coberta.
        attach(&window, Edge::Top, 1 - STRIP_SIZE.1, OVER_BARS);
        set_namespace(&window, Strip::Message);
        window.show_all();
        let webview = webview.clone();
        glib::timeout_add_local_once(LIMIT, move || end_warm_up(&webview));
    }

    pub fn end_warm_up(window: &WebviewWindow) {
        if SHOWN.get().is_none() {
            let _ = window.hide();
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
            for side in [EDGE_TOP, EDGE_BOTTOM] {
                gtk_layer_set_anchor(window, side, (side == at).into());
                gtk_layer_set_margin(window, side, if side == at { margin } else { 0 });
            }
            gtk_layer_set_exclusive_zone(window, zone);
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

    pub fn show_strip(window: &WebviewWindow, kind: Strip, edge: Edge) {
        let Ok(window) = window.gtk_window() else {
            return;
        };
        if window.is_visible() && SHOWN.get() == Some(kind) {
            return;
        }
        SHOWN.set(Some(kind));
        // O nome só vale para uma superfície nova.
        window.hide();
        if layered() {
            attach(&window, edge, 0, BESIDE_BARS);
            set_namespace(&window, kind);
        } else {
            center(&window, edge, 0);
        }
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
    use tauri::{LogicalPosition, LogicalSize};

    const CARD_MARGIN: f64 = 64.0;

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

    pub fn show_strip(window: &WebviewWindow, _: Strip, edge: Edge) {
        place(window, STRIP_SIZE, edge, 0.0);
        present(window);
    }

    pub fn show_card(window: &WebviewWindow) {
        place(window, CARD_SIZE, Edge::Top, CARD_MARGIN);
        present(window);
    }

    pub fn set_controls(_: &WebviewWindow, _: &[[f64; 4]]) {}

    pub fn warm_up(_: &WebviewWindow) {}

    pub fn end_warm_up(_: &WebviewWindow) {}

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
