//! Verificações de bloqueio feitas fora da thread de áudio. No Mac a notificação vem
//! junto da captura no ScreenCaptureKit.
#[cfg(windows)]
pub fn locked() -> bool {
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS,
    };
    // Um desktop seguro, como a tela de bloqueio, não é acessível ao app.
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                false
            }
            Err(_) => true,
        }
    }
}

#[cfg(target_os = "linux")]
pub fn locked() -> bool {
    use dbus::blocking::{stdintf::org_freedesktop_dbus::Properties, Connection};
    use std::time::Duration;
    if crate::linux::hyprland_locked() {
        return true;
    }
    let Ok(conn) = Connection::new_system() else {
        return false;
    };
    let proxy = conn.with_proxy(
        "org.freedesktop.login1",
        "/org/freedesktop/login1/session/auto",
        Duration::from_millis(400),
    );
    proxy
        .get::<bool>("org.freedesktop.login1.Session", "LockedHint")
        .unwrap_or(false)
}
