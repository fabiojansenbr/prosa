//! Ícone da bandeja. É por ele que o app continua acessível com a janela fechada.
use crate::{app::App, capture, commands, panels};
use prosa_core::session::{Event, Mode};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};
use tauri::{
    menu::{CheckMenuItem, MenuBuilder, MenuItemBuilder, Submenu},
    tray::TrayIconBuilder,
    AppHandle, Listener, Result,
};

pub static SETTINGS: AtomicBool = AtomicBool::new(false);

fn choices(devices: Vec<capture::Microphone>, selected: &str) -> Vec<(String, String)> {
    let mut rows = vec![(String::new(), "Padrão do sistema".into())];
    rows.extend(devices.into_iter().map(|m| (m.id, m.name)));
    if !rows.iter().any(|(id, _)| id == selected) {
        rows.push((selected.into(), "Microfone desconectado".into()));
    }
    rows
}

fn populate(menu: &Submenu<tauri::Wry>, rows: &[(String, String)], selected: &str) -> Result<()> {
    for _ in menu.items()? {
        menu.remove_at(0)?;
    }
    for (id, label) in rows {
        let item = CheckMenuItem::with_id(
            menu.app_handle(),
            format!("mic:{id}"),
            label.replace('&', "&&"),
            true,
            id == selected,
            None::<&str>,
        )?;
        menu.append(&item)?;
    }
    Ok(())
}

// No Linux não há evento de abertura. Enumerar entradas não abre um fluxo de áudio.
fn watch(app: Arc<App>, menu: Submenu<tauri::Wry>, rx: mpsc::Receiver<Option<String>>) {
    let mut previous = Vec::new();
    let mut current = String::new();
    let mut clicked = false;
    loop {
        let selected = app.config().microphone;
        let rows = choices(capture::microphones().unwrap_or_default(), &selected);
        if clicked || rows != previous || selected != current {
            if let Err(e) = populate(&menu, &rows, &selected) {
                eprintln!("prosa: microfones: {e}");
            } else {
                if rows != previous {
                    app.emit("devices", ());
                }
                previous = rows;
                current = selected;
            }
        }
        clicked = false;
        match rx.recv_timeout(Duration::from_secs(30)) {
            Ok(Some(id)) => {
                clicked = true;
                match app.set_microphone(id.clone()) {
                    Ok(()) => app.emit("microphone", id),
                    Err(e) => app.show_error(e.into()),
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
    }
}

pub fn create(handle: &AppHandle, app: Arc<App>) -> Result<()> {
    let item = |id: &str, text: &str| MenuItemBuilder::with_id(id, text).build(handle);
    let microphones = Submenu::new(handle, "Microfone", true)?;
    let (tx, rx) = mpsc::channel();
    let menu = MenuBuilder::new(handle)
        .item(&item("abrir", "Abrir o Prosa")?)
        .item(&item("ajustes", "Ajustes")?)
        .item(&microphones)
        .separator()
        .item(&item("ditar", "Ditar ou encerrar")?)
        .item(&item("perguntar", "Perguntar")?)
        .item(&item("traduzir", "Traduzir")?)
        .separator()
        .item(
            &MenuItemBuilder::new(format!("Prosa {}", commands::version()))
                .enabled(false)
                .build(handle)?,
        )
        .item(&item("sair", "Sair")?)
        .build()?;
    let tray = TrayIconBuilder::with_id("prosa");
    // A barra do macOS pinta o ícone; nas outras a cor de fundo é desconhecida.
    #[cfg(target_os = "macos")]
    let tray = tray.icon_templated(tauri::include_image!("icons/bandeja.png"));
    #[cfg(not(target_os = "macos"))]
    let tray = tray.icon(tauri::include_image!("icons/32x32.png"));
    let worker = Arc::clone(&app);
    let refresh = tx.clone();
    tray.tooltip("Prosa")
        .menu(&menu)
        .on_menu_event(move |handle, event| match event.id().as_ref() {
            "abrir" => panels::show_main(handle),
            "ajustes" => {
                SETTINGS.store(true, Ordering::Relaxed);
                panels::show_main(handle);
                app.emit("settings", ());
            }
            id if id.starts_with("mic:") => {
                let _ = tx.send(Some(id[4..].into()));
            }
            "ditar" => app.event(Event::Toggle(Mode::Dictate)),
            "perguntar" => app.event(Event::Toggle(Mode::Ask)),
            "traduzir" => app.event(Event::Toggle(Mode::Translate)),
            "sair" => handle.exit(0),
            _ => {}
        })
        .build(handle)?;
    handle.listen("microphone_changed", move |_| {
        let _ = refresh.send(None);
    });
    thread::spawn(move || watch(worker, microphones, rx));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_disconnected_selection_are_always_reachable() {
        let devices = vec![capture::Microphone {
            id: "usb".into(),
            name: "Mesa".into(),
        }];
        let rows = choices(devices, "usb");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0, "");
        assert_eq!(rows[1].0, "usb");
        assert_eq!(choices(vec![], "usb")[1].0, "usb");
        assert_eq!(choices(vec![], "").len(), 1);
    }
}
