//! Leva os atalhos escolhidos no app para o Hyprland, que é quem escuta o teclado.
use prosa_core::{config::Shortcuts, Error, Result};
use prosa_platform::keys::Combo;
use std::{env, fs, process::Command};

const INSTALLER: &str = "omarchy-install-dictation-prosa";
const SHORTCUTS: &str = include_str!("../../../packaging/omarchy/shortcuts.lua");
const WITHOUT_OMARCHY: &str = include_str!("../../../packaging/omarchy/hyprland.lua");
/// Já ligados pelo Omarchy e por `hyprland.lua`.
const BUILT_IN: &[&str] = &["AltRight", "Alt+Space"];

/// Troca só as linhas de atalhos; o resto do arquivo pode ter mudanças do usuário. Devolve
/// também o que não tem como ser ligado.
fn write_keys(file: &str, shortcuts: &Shortcuts) -> Result<(String, Vec<String>)> {
    let mut refused = vec![];
    let mut out = file.to_owned();
    for (name, combos) in [
        ("dictate", &shortcuts.dictate),
        ("ask", &shortcuts.ask),
        ("translate", &shortcuts.translate),
        ("cancel", &shortcuts.cancel),
    ] {
        let mut keys = vec![];
        for text in combos {
            let combo = Combo::parse(text)?;
            if name == "dictate" && BUILT_IN.contains(&combo.to_string().as_str()) {
                continue;
            }
            match combo.to_hyprland() {
                Some(key) => keys.push(format!("\"{key}\"")),
                None => refused.push(text.clone()),
            }
        }
        let start = format!("local {name} = ");
        let line = out
            .lines()
            .find(|l| l.starts_with(&start))
            .ok_or_else(|| {
                Error::NotConfigured(format!(
                    "a linha “local {name}” sumiu de shortcuts.lua; apague o arquivo e grave de novo"
                ))
            })?
            .to_owned();
        let new = match keys.is_empty() {
            true => format!("{start}{{}}"),
            false => format!("{start}{{ {} }}", keys.join(", ")),
        };
        out = out.replacen(&line, &new, 1);
    }
    Ok((out, refused))
}

fn installed(program: &str) -> bool {
    env::var_os("PATH")
        .is_some_and(|path| env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

/// No Omarchy, também escolhe o Prosa como ditado. Fora dele, diz a linha que falta: a
/// configuração do usuário nunca é editada.
pub fn setup(shortcuts: &Shortcuts) -> Result<String> {
    let storage = |e: std::io::Error| Error::Storage(e.to_string());
    let dir = dirs::config_dir()
        .ok_or_else(|| Error::Storage("a pasta de configuração não existe".into()))?
        .join("prosa");
    let file = dir.join("shortcuts.lua");
    let current = fs::read_to_string(&file).unwrap_or_else(|_| SHORTCUTS.into());
    let (text, refused) = write_keys(&current, shortcuts)?;
    fs::create_dir_all(&dir).map_err(storage)?;
    fs::write(&file, text).map_err(storage)?;

    let mut said = if installed(INSTALLER) && installed("omarchy-dictation-use") {
        let out = Command::new(INSTALLER).output().map_err(storage)?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(Error::NotConfigured(why));
        }
        "Atalhos gravados e carregados.".to_owned()
    } else {
        let main = dir.join("hyprland.lua");
        fs::write(&main, WITHOUT_OMARCHY).map_err(storage)?;
        let _ = Command::new("hyprctl").arg("reload").output();
        format!(
            "Atalhos gravados. Na primeira vez, acrescente ao seu hyprland.lua: dofile(\"{}\")",
            main.display()
        )
    };
    if !refused.is_empty() {
        said += &format!(
            " O Hyprland não aceita {}: use uma tecla junto com Ctrl, Alt, Shift ou Super.",
            refused.join(", ")
        );
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_shortcuts_are_the_packaged_file() {
        assert_eq!(
            write_keys(SHORTCUTS, &Shortcuts::default()).unwrap(),
            (SHORTCUTS.to_owned(), vec![])
        );
    }

    #[test]
    fn rewrites_only_the_key_lines() {
        let list = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mine = format!("{SHORTCUTS}\n-- minha mudança\n");
        let (text, refused) = write_keys(
            &mine,
            &Shortcuts {
                dictate: list(&["AltRight", "Mouse4"]),
                ask: list(&["Super+J", "AltRight+Shift"]),
                translate: vec![],
                cancel: list(&["Escape"]),
            },
        )
        .unwrap();
        assert!(text.contains("local dictate = { \"mouse:275\" }\n"));
        assert!(text.contains("local ask = { \"SUPER + code:44\" }\n"));
        assert!(text.contains("local translate = {}\n"));
        assert!(text.ends_with("-- minha mudança\n"));
        assert_eq!(refused, ["AltRight+Shift"]);
        assert!(write_keys("-- outro arquivo", &Shortcuts::default()).is_err());
    }
}
