//! Ícone da bandeja. É por ele que o app continua acessível com a janela fechada.
use crate::{app::App, capture, commands, panels};
use prosa_core::session::{Event, Mode};
use prosa_i18n::t;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};
use tauri::{
    menu::{CheckMenuItem, MenuBuilder, MenuItem, MenuItemBuilder, Submenu},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Listener, Manager, Result,
};

pub static SETTINGS: AtomicBool = AtomicBool::new(false);

fn choices(devices: Vec<capture::Microphone>, selected: &str) -> Vec<(String, String)> {
    let mut rows = vec![(String::new(), t!("Padrão do sistema").into())];
    rows.extend(devices.into_iter().map(|m| (m.id, m.name)));
    if !rows.iter().any(|(id, _)| id == selected) {
        rows.push((selected.into(), t!("Microfone desconectado").into()));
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

/// Na ordem de `create`; o microfone fica à parte por ser um submenu.
fn labels() -> [&'static str; 8] {
    [
        t!("Assistente"),
        t!("Encerrar assistente"),
        t!("Abrir o Prosa"),
        t!("Ajustes"),
        t!("Ditar ou encerrar"),
        t!("Perguntar"),
        t!("Traduzir"),
        if crate::paths::PREVIEW {
            t!("Sair do Prosa Assistente")
        } else {
            t!("Sair")
        },
    ]
}

struct Labels {
    items: Vec<MenuItem<tauri::Wry>>,
    microphones: Submenu<tauri::Wry>,
}

/// O idioma da interface mudou.
pub fn relabel(handle: &AppHandle) {
    let Some(menu) = handle.try_state::<Labels>() else {
        return;
    };
    for (item, label) in menu.items.iter().zip(labels()) {
        let _ = item.set_text(label);
    }
    let _ = menu.microphones.set_text(t!("Microfone"));
    let _ = handle.emit("microphone_changed", ());
}

pub fn create(handle: &AppHandle, app: Arc<App>) -> Result<()> {
    let ids = [
        "assistente",
        "encerrar-assistente",
        "abrir",
        "ajustes",
        "ditar",
        "perguntar",
        "traduzir",
        "sair",
    ];
    let items = ids
        .into_iter()
        .zip(labels())
        .map(|(id, label)| MenuItemBuilder::with_id(id, label).build(handle))
        .collect::<Result<Vec<_>>>()?;
    let microphones = Submenu::new(handle, t!("Microfone"), true)?;
    let (tx, rx) = mpsc::channel();
    let menu = MenuBuilder::new(handle)
        .item(&items[2])
        .item(&items[0])
        .item(&items[1])
        .item(&items[3])
        .item(&microphones)
        .separator()
        .item(&items[4])
        .item(&items[5])
        .item(&items[6])
        .separator()
        .item(
            &MenuItemBuilder::new(format!("Prosa {}", commands::version()))
                .enabled(false)
                .build(handle)?,
        )
        .item(&items[7])
        .build()?;
    handle.manage(Labels {
        items,
        microphones: microphones.clone(),
    });
    let tray = TrayIconBuilder::with_id("prosa");
    // A barra do macOS pinta o ícone; nas outras a cor de fundo é desconhecida.
    #[cfg(target_os = "macos")]
    let tray = tray.icon_templated(tauri::include_image!("icons/bandeja.png"));
    #[cfg(not(target_os = "macos"))]
    let tray = tray.icon(tauri::include_image!("icons/32x32.png"));
    let worker = Arc::clone(&app);
    let refresh = tx.clone();
    tray.tooltip(crate::paths::TITLE)
        .menu(&menu)
        .on_menu_event(move |handle, event| match event.id().as_ref() {
            "abrir" => panels::show_main(handle),
            "assistente" => crate::assistant::show(&app),
            "encerrar-assistente" => app.send(crate::engine::Msg::Assistant(
                crate::assistant::Action::Stop,
                mpsc::channel().0,
            )),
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
