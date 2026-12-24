//! Ícone da bandeja. É por ele que o app continua acessível com a janela fechada.
use crate::{app::App, panels};
use prosa_core::session::{Event, Mode};
use std::sync::Arc;
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder},
    tray::TrayIconBuilder,
    AppHandle, Result,
};

pub fn create(handle: &AppHandle, app: Arc<App>) -> Result<()> {
    let item = |id: &str, text: &str| MenuItemBuilder::with_id(id, text).build(handle);
    let menu = MenuBuilder::new(handle)
        .item(&item("abrir", "Abrir o Prosa")?)
        .separator()
        .item(&item("ditar", "Ditar ou encerrar")?)
        .item(&item("perguntar", "Perguntar")?)
        .item(&item("traduzir", "Traduzir")?)
        .separator()
        .item(&item("sair", "Sair")?)
        .build()?;
    let tray = TrayIconBuilder::with_id("prosa");
    // A barra do macOS pinta o ícone; nas outras a cor de fundo é desconhecida.
    #[cfg(target_os = "macos")]
    let tray = tray.icon_templated(tauri::include_image!("icons/bandeja.png"));
    #[cfg(not(target_os = "macos"))]
    let tray = tray.icon(tauri::include_image!("icons/32x32.png"));
    tray.tooltip("Prosa")
        .menu(&menu)
        .on_menu_event(move |handle, event| match event.id().as_ref() {
            "abrir" => panels::show_main(handle),
            "ditar" => app.event(Event::Toggle(Mode::Dictate)),
            "perguntar" => app.event(Event::Toggle(Mode::Ask)),
            "traduzir" => app.event(Event::Toggle(Mode::Translate)),
            "sair" => handle.exit(0),
            _ => {}
        })
        .build(handle)?;
    Ok(())
}
