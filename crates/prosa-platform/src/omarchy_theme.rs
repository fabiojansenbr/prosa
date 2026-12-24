//! Cores do tema ativo do Omarchy, lidas do `colors.toml` que ele mesmo publica.
use serde::Serialize;
use std::{collections::BTreeMap, env, fs, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SystemTheme {
    /// `light` ou `dark`.
    pub mode: String,
    pub colors: BTreeMap<String, String>,
}

/// Pasta em que o Omarchy troca o tema; `theme` é substituída inteira a cada troca.
fn current_dir() -> Option<PathBuf> {
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/state")))?;
    // O Omarchy fixa ~/.local/state; XDG_STATE_HOME só vale se ele estiver mesmo lá.
    let home = PathBuf::from(env::var_os("HOME")?).join(".local/state/omarchy/current");
    [home, state.join("omarchy/current")]
        .into_iter()
        .find(|p| p.is_dir())
}

/// `None` fora do Omarchy ou com um tema que não dá para ler.
pub fn read() -> Option<SystemTheme> {
    parse(&fs::read_to_string(current_dir()?.join("theme/colors.toml")).ok()?)
}

fn parse(toml: &str) -> Option<SystemTheme> {
    let mut mode = None;
    let mut colors = BTreeMap::new();
    for line in toml.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, Some(value)) = (
            key.trim(),
            value
                .trim()
                .strip_prefix('"')
                .and_then(|v| v.split('"').next()),
        ) else {
            continue;
        };
        if key == "mode" {
            mode = matches!(value, "light" | "dark").then(|| value.to_owned());
        } else if is_hex(value) && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            colors.insert(key.to_owned(), value.to_ascii_lowercase());
        }
    }
    let background = colors.get("background")?;
    let mode = mode.unwrap_or_else(|| {
        if is_light(background) {
            "light"
        } else {
            "dark"
        }
        .into()
    });
    Some(SystemTheme { mode, colors })
}

fn is_hex(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_light(hex: &str) -> bool {
    let part = |i: usize| u32::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
    part(1) * 299 + part(3) * 587 + part(5) * 114 > 128_000
}

/// Chama `on` a cada troca de tema. Dorme no inotify: sem troca, não gasta processador.
#[cfg(target_os = "linux")]
pub fn watch(on: impl Fn(SystemTheme) + Send + 'static) {
    use std::{io::Read, os::fd::FromRawFd, os::unix::ffi::OsStrExt, thread, time::Duration};
    let Some(dir) = current_dir() else { return };
    let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return;
    };
    // SAFETY: chamadas simples com um caminho válido; o descritor passa a ser do File.
    let mut events = unsafe {
        let fd = libc::inotify_init1(libc::IN_CLOEXEC);
        if fd < 0 {
            return;
        }
        let file = fs::File::from_raw_fd(fd);
        if libc::inotify_add_watch(
            fd,
            path.as_ptr(),
            libc::IN_MOVED_TO | libc::IN_CREATE | libc::IN_CLOSE_WRITE,
        ) < 0
        {
            return;
        }
        file
    };
    thread::spawn(move || {
        let mut last = read();
        let mut buffer = [0u8; 4096];
        while events.read(&mut buffer).is_ok_and(|n| n > 0) {
            // A troca mexe em vários arquivos seguidos.
            thread::sleep(Duration::from_millis(120));
            let now = read();
            if let Some(theme) = now.filter(|t| last.as_ref() != Some(t)) {
                on(theme.clone());
                last = Some(theme);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colors_and_mode() {
        let t = parse("mode = \"dark\"\n\naccent = \"#AABBCC\" # nota\nbackground = \"#101010\"\nbad = \"red\"\nx-y = \"#ffffff\"").unwrap();
        assert_eq!(t.mode, "dark");
        assert_eq!(t.colors["accent"], "#aabbcc");
        assert_eq!(t.colors.len(), 2);
    }

    #[test]
    fn guesses_mode_and_refuses_broken_files() {
        assert_eq!(parse("background = \"#fafafa\"").unwrap().mode, "light");
        assert_eq!(
            parse("mode = \"x\"\nbackground = \"#101010\"")
                .unwrap()
                .mode,
            "dark"
        );
        assert!(parse("accent = \"#ffffff\"").is_none());
        assert!(parse("background = \"#é0000\"").is_none());
    }

    // Usa a pasta pessoal de verdade; só roda em contêiner: cargo test omarchy -- --ignored
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn live_switch_is_noticed() {
        use std::{sync::mpsc, time::Duration};
        let dir = PathBuf::from(env::var_os("HOME").unwrap()).join(".local/state/omarchy/current");
        let publish = |hex: &str| {
            let _ = fs::remove_dir_all(dir.join("next-theme"));
            fs::create_dir_all(dir.join("next-theme")).unwrap();
            fs::write(
                dir.join("next-theme/colors.toml"),
                format!("mode = \"dark\"\nbackground = \"{hex}\""),
            )
            .unwrap();
            let _ = fs::remove_dir_all(dir.join("theme"));
            fs::rename(dir.join("next-theme"), dir.join("theme")).unwrap();
        };
        publish("#111111");
        let (tx, rx) = mpsc::channel();
        watch(move |t| tx.send(t.colors["background"].clone()).unwrap());
        for hex in ["#222222", "#333333"] {
            publish(hex);
            assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), hex);
        }
        publish("#333333");
        assert!(rx.recv_timeout(Duration::from_millis(600)).is_err());
    }
}
