//! Leva os atalhos escolhidos no app para o Hyprland, que é quem escuta o teclado.
use prosa_core::{config::Shortcuts, Error, Result};
use prosa_i18n::t;
use prosa_platform::keys::Combo;
use serde_json::Value;
use std::{env, fs, path::PathBuf, process::Command};

const INSTALLER: &str = "omarchy-install-dictation-prosa";
const SHORTCUTS: &str = include_str!("../../../packaging/omarchy/shortcuts.lua");
const WITHOUT_OMARCHY: &str = include_str!("../../../packaging/omarchy/hyprland.lua");
/// Já ligados pelo Omarchy e por `hyprland.lua`.
const BUILT_IN: &[&str] = &["AltRight", "Alt+Space"];
/// Como `shortcuts.lua` ligava as teclas até o teste 3. Não sabia de atalho só de modificadores.
const OLD_BIND: &str = "\
local function bind(keys, command, description)
  local binds = {}
  for _, key in ipairs(keys) do
    binds[#binds + 1] = hl.bind(key, hl.dsp.exec_cmd(command), { description = description })
  end
  return binds
end
";

/// Põe as funções de hoje num arquivo antigo, sem mexer no que a pessoa mudou em volta.
fn upgrade(file: &str) -> String {
    let start = SHORTCUTS.find("-- Ctrl+Space is also");
    let end = SHORTCUTS.find("bind(dictate,");
    match (start, end) {
        (Some(start), Some(end)) => file.replacen(OLD_BIND, &SHORTCUTS[start..end], 1),
        _ => file.into(),
    }
}

/// Troca só as linhas de atalhos; o resto do arquivo pode ter mudanças do usuário. Devolve
/// também o que não tem como ser ligado.
fn write_keys(file: &str, shortcuts: &Shortcuts) -> Result<(String, Vec<String>)> {
    let mut refused = vec![];
    let mut out = file.to_owned();
    if !shortcuts.assistant.is_empty()
        && !out.contains("local assistant = ")
        && out.contains("bind(dictate,")
    {
        out=out.replacen("bind(dictate,", "local assistant = {}\nbind(assistant, \"prosa assistant\", \"Prosa: Assistant\")\nbind(dictate,",1);
    }
    for (name, combos) in [
        ("dictate", &shortcuts.dictate),
        ("ask", &shortcuts.ask),
        ("translate", &shortcuts.translate),
        ("assistant", &shortcuts.assistant),
        ("cancel", &shortcuts.cancel),
    ] {
        if name == "assistant" && combos.is_empty() && !out.contains("local assistant = ") {
            continue;
        }
        let mut keys = vec![];
        for text in combos {
            let combo = Combo::parse(text)?;
            if name == "dictate" && BUILT_IN.contains(&combo.to_string().as_str()) {
                continue;
            }
            let binds = combo.to_hyprland();
            // Quem reescreveu o arquivo pode não ter a parte que trata os modificadores: ali eles
            // disparariam ao apertar, no meio de um Ctrl+Shift+V.
            let modifiers = combo.seen_by_hyprland().is_none();
            if binds.is_empty() || modifiers && !file.contains("options.ignore_mods") {
                refused.push(text.clone());
            } else {
                keys.extend(binds.iter().map(|key| format!("\"{key}\"")));
            }
        }
        let start = format!("local {name} = ");
        let line = out
            .lines()
            .find(|l| l.starts_with(&start))
            .ok_or_else(|| {
                Error::NotConfigured(t!(
                    "a linha “local {nome}” sumiu de shortcuts.lua; apague o arquivo e grave de novo",
                    nome = name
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

fn label(combo: &str) -> String {
    let part = |key: &str| match key {
        "Space" => t!("Espaço").to_owned(),
        "AltRight" => t!("Alt direito").into(),
        _ => key
            .replace("Left", "")
            .replace("Right", "")
            .replace("Control", "Ctrl")
            .replace("Meta", "Super")
            .replace("Key", "")
            .replace("Digit", ""),
    };
    combo.split('+').map(part).collect::<Vec<_>>().join("+")
}

/// O que mais dispara com as mesmas teclas, para a pessoa saber antes de estranhar.
fn clashes(binds: &Value, shortcuts: &Shortcuts) -> Vec<String> {
    let of = |text: &String| {
        let (mask, name, code) = Combo::parse(text).ok()?.seen_by_hyprland()?;
        let bind = binds.as_array()?.iter().find(|b| {
            let same = b["key"]
                .as_str()
                .is_some_and(|k| k.eq_ignore_ascii_case(&name))
                || code > 0 && b["keycode"] == code;
            same && b["modmask"] == mask
                && b["submap"].as_str().unwrap_or_default().is_empty()
                // Este deixa a tecla passar, como o do prefixo do terminal no Omarchy.
                && b["non_consuming"] != true
                && !b["description"].as_str().unwrap_or_default().starts_with("Prosa: ")
        })?;
        let what = match bind["description"].as_str().unwrap_or_default() {
            "" => t!("outro atalho").to_owned(),
            description => format!("“{description}”"),
        };
        Some(t!(
            "{atalho} também aciona {funcao}",
            atalho = label(text),
            funcao = what
        ))
    };
    // Os de fábrica para ditar são do próprio Omarchy.
    let dictate = shortcuts.dictate.iter().filter(|text| {
        Combo::parse(text).is_ok_and(|c| !BUILT_IN.contains(&c.to_string().as_str()))
    });
    dictate
        .chain(&shortcuts.assistant)
        .chain(&shortcuts.ask)
        .chain(&shortcuts.translate)
        .filter_map(of)
        .collect()
}

fn file() -> Result<PathBuf> {
    dirs::config_dir()
        .map(|dir| dir.join("prosa/shortcuts.lua"))
        .ok_or_else(|| Error::Storage(t!("a pasta de configuração não existe").into()))
}

/// Mudou um atalho em Ajustes: vale na hora, para quem já ligou o Prosa ao Hyprland. `None` para
/// os outros.
pub fn sync(shortcuts: &Shortcuts) -> Result<Option<String>> {
    if crate::paths::PREVIEW {
        return Ok(None);
    }
    match file()?.exists() && env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        true => apply(shortcuts, false).map(Some),
        false => Ok(None),
    }
}

/// No Omarchy, também escolhe o Prosa como ditado. Fora dele, diz a linha que falta: a
/// configuração do usuário nunca é editada.
pub fn setup(shortcuts: &Shortcuts) -> Result<String> {
    if crate::paths::PREVIEW {
        return Err(Error::Internal);
    }
    apply(shortcuts, true)
}

fn apply(shortcuts: &Shortcuts, first: bool) -> Result<String> {
    let storage = |e: std::io::Error| Error::Storage(e.to_string());
    let file = file()?;
    let current = fs::read_to_string(&file).unwrap_or_else(|_| SHORTCUTS.into());
    let (text, refused) = write_keys(&upgrade(&current), shortcuts)?;
    let dir = file.parent().unwrap_or(&file);
    fs::create_dir_all(dir).map_err(storage)?;
    fs::write(&file, text).map_err(storage)?;

    let reload = || Command::new("hyprctl").arg("reload").output();
    let mut said = if !first {
        reload().map_err(storage)?;
        t!("Atalhos gravados e carregados.").to_owned()
    } else if installed(INSTALLER) && installed("omarchy-dictation-use") {
        let out = Command::new(INSTALLER).output().map_err(storage)?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(Error::NotConfigured(why));
        }
        t!("Atalhos gravados e carregados.").to_owned()
    } else {
        let main = dir.join("hyprland.lua");
        fs::write(&main, WITHOUT_OMARCHY).map_err(storage)?;
        let _ = reload();
        t!(
            "Atalhos gravados. Na primeira vez, acrescente ao seu hyprland.lua: dofile(\"{arquivo}\")",
            arquivo = main.display()
        )
    };
    if !refused.is_empty() {
        let refused: Vec<_> = refused.iter().map(|text| label(text)).collect();
        said += &t!(
            " O Hyprland não aceita {atalhos} aqui: junte outra tecla ou escolha outro.",
            atalhos = refused.join(", ")
        );
    }
    let listed = Command::new("hyprctl").args(["binds", "-j"]).output();
    if let Some(binds) = listed
        .ok()
        .and_then(|out| serde_json::from_slice(&out.stdout).ok())
    {
        for clash in clashes(&binds, shortcuts) {
            said += &t!(" Atenção: {conflito}.", conflito = clash);
        }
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
                assistant: vec![],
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

    #[test]
    fn modifiers_alone_need_todays_functions() {
        let mine = Shortcuts {
            ask: vec!["ControlLeft+ShiftLeft".into()],
            translate: vec!["ControlLeft+Space".into()],
            ..Default::default()
        };
        let start = SHORTCUTS.find("-- Ctrl+Space is also").unwrap();
        let end = SHORTCUTS.find("bind(dictate,").unwrap();
        let old = format!(
            "{}{OLD_BIND}{}-- meu\n",
            &SHORTCUTS[..start],
            &SHORTCUTS[end..]
        );
        assert_eq!(upgrade(&old), format!("{SHORTCUTS}-- meu\n"));
        assert_eq!(upgrade(SHORTCUTS), SHORTCUTS);
        let (text, refused) = write_keys(&upgrade(&old), &mine).unwrap();
        assert!(refused.is_empty());
        assert!(text.contains("local ask = { \"Shift_L + Control_L\", \"Control_L + Shift_L\" }\n"));
        assert!(text.contains("local translate = { \"CTRL + SPACE\" }\n"));
        // Arquivo reescrito pela pessoa: melhor recusar do que disparar ao apertar.
        let (text, refused) =
            write_keys(&old.replace("binds[#binds + 1]", "binds[1]"), &mine).unwrap();
        assert!(text.contains("local ask = {}\n"));
        assert_eq!(refused, ["ControlLeft+ShiftLeft"]);
    }

    /// Dentro de um Hyprland de verdade, com `shortcuts.lua` já em uso.
    #[test]
    #[ignore]
    fn a_change_is_live_at_once() {
        let mine = Shortcuts {
            ask: vec!["ControlLeft+ShiftLeft".into()],
            translate: vec!["ControlLeft+Space".into(), "Super+KeyJ".into()],
            ..Default::default()
        };
        println!("{:?}", sync(&mine).unwrap());
    }

    #[test]
    fn tells_who_else_uses_the_keys() {
        let bind = |mask, key: &str, code, free, what: &str| {
            serde_json::json!({"modmask": mask, "key": key, "keycode": code, "submap": "",
                "non_consuming": free, "description": what})
        };
        let binds = Value::Array(vec![
            bind(4, "SPACE", 0, true, "Direct input for the terminal prefix"),
            bind(4, "SPACE", 0, false, "Prosa: traduzir"),
            bind(64, "J", 0, false, "Toggle split"),
            bind(65, "", 44, false, ""),
        ]);
        let of = |ask: &str| {
            let list = vec![ask.to_owned()];
            clashes(
                &binds,
                &Shortcuts {
                    ask: list,
                    translate: vec![],
                    ..Default::default()
                },
            )
        };
        assert!(of("ControlLeft+Space").is_empty());
        assert!(of("ControlLeft+ShiftLeft").is_empty());
        assert_eq!(
            of("MetaLeft+KeyJ"),
            ["Super+J também aciona “Toggle split”"]
        );
        assert_eq!(
            of("Super+Shift+KeyJ"),
            ["Super+Shift+J também aciona outro atalho"]
        );
    }
}
