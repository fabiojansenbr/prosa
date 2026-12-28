//! Rotas independentes, congeladas ao iniciar. Nenhuma falha muda o destino dos textos.
use super::*;
use prosa_core::llm;

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    #[default]
    Off,
    Local(String),
    Configured,
    Haiku,
    Sonnet,
}

#[derive(Default, Deserialize)]
pub struct Routing {
    translation: Choice,
    summary: Choice,
    suggestions: Choice,
    expected: Option<LlmConfig>,
    share_project: bool,
}

#[derive(Default)]
pub(super) struct Models {
    pub translation: Option<LlmConfig>,
    pub summary: Option<LlmConfig>,
    pub suggestions: Option<LlmConfig>,
}

#[derive(Clone, Default, Serialize)]
pub(super) struct Labels {
    translation: Option<(LlmKind, String)>,
    summary: Option<(LlmKind, String)>,
    suggestions: Option<(LlmKind, String)>,
}

fn local_config(current: &LlmConfig) -> LlmConfig {
    LlmConfig {
        kind: LlmKind::Ollama,
        base_url: if notes::local_ollama(current) {
            current.base_url.clone()
        } else {
            String::new()
        },
        model: String::new(),
        web_search: false,
    }
}

impl Choice {
    fn resolve(
        self,
        current: &LlmConfig,
        expected: Option<&LlmConfig>,
    ) -> Result<Option<LlmConfig>, String> {
        let reject =
            || t!("Confira o provedor em Modelos e autorize a sessão novamente.").to_string();
        match self {
            Self::Off => Ok(None),
            Self::Local(model) => {
                let cfg = LlmConfig {
                    model,
                    ..local_config(current)
                };
                if cfg.model.trim().is_empty() || !notes::local_ollama(&cfg) {
                    return Err(reject());
                }
                Ok(Some(cfg))
            }
            _ => {
                if expected != Some(current) || current.kind == LlmKind::AntigravityCli {
                    return Err(reject());
                }
                let mut cfg = current.clone();
                cfg.web_search = false;
                cfg.model = match (self, current.kind) {
                    (Self::Configured, _) => current.model.clone(),
                    (Self::Haiku, LlmKind::Anthropic) => "claude-haiku-5-5".into(),
                    (Self::Sonnet, LlmKind::Anthropic) => "claude-sonnet-5-6".into(),
                    (Self::Haiku, LlmKind::ClaudeCli) => "haiku".into(),
                    (Self::Sonnet, LlmKind::ClaudeCli) => "sonnet".into(),
                    _ => return Err(reject()),
                };
                Ok(Some(cfg))
            }
        }
    }
}

impl Routing {
    pub(super) fn resolve(self, current: &LlmConfig, project: bool) -> Result<Models, String> {
        let expected = self.expected.as_ref();
        let suggestions = self
            .suggestions
            .resolve(current, expected)?
            .filter(|cfg| !project || self.share_project || notes::local_ollama(cfg));
        Ok(Models {
            translation: self.translation.resolve(current, expected)?,
            summary: self.summary.resolve(current, expected)?,
            suggestions,
        })
    }
}

impl Models {
    pub(super) fn labels(&self) -> Labels {
        let label = |cfg: &LlmConfig| {
            (
                cfg.kind,
                if cfg.model.trim().is_empty() {
                    llm::default_model(cfg.kind).into()
                } else {
                    cfg.model.clone()
                },
            )
        };
        Labels {
            translation: self.translation.as_ref().map(label),
            summary: self.summary.as_ref().map(label),
            suggestions: self.suggestions.as_ref().map(label),
        }
    }
}

#[tauri::command(async)]
pub fn assistant_models(app: Shared) -> Result<Vec<String>, String> {
    llm::local_models(&local_config(&app.config().llm)).map_err(|e| e.to_string())
}

/// Só uma frase de teste. Não lê o microfone, a sessão nem o projeto.
#[tauri::command(async)]
pub fn assistant_check(
    app: Shared,
    choice: Choice,
    expected: Option<LlmConfig>,
    target: String,
) -> Result<String, String> {
    let cfg = choice
        .resolve(&app.config().llm, expected.as_ref())?
        .ok_or_else(|| t!("Assistente indisponível."))?;
    let prompt = if target.is_empty() {
        llm::Prompt {
            system: "Reply only with OK.".into(),
            user: "Connection test".into(),
            web_search: false,
        }
    } else if translate::valid(&target) {
        translate::caption_prompt(&target, "The meeting starts at 10.".into())
    } else {
        return Err(t!("Escolha uma IA e um idioma para traduzir.").into());
    };
    notes::complete(&app, &cfg, &prompt, &AtomicBool::new(false))
        .map(|text| text.chars().take(500).collect())
        .map_err(|e| e.to_string())
}

/// Só a janela principal pode pedir o atalho. Nenhum argumento vem da interface.
#[tauri::command(async)]
pub fn assistant_install() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let script = include_str!("../../../../packaging/omarchy/ollama");
        for (launcher, flag) in [
            ("/usr/bin/xdg-terminal-exec", "--"),
            ("/usr/bin/ghostty", "-e"),
            ("/usr/bin/alacritty", "-e"),
            ("/usr/bin/kitty", "--"),
        ] {
            if let Ok(mut child) = Command::new(launcher)
                .args([flag, "/usr/bin/bash", "-c", script])
                .spawn()
            {
                thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(());
            }
        }
    }
    Err(t!("Abra um terminal para instalar o Ollama.").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hybrid_routes_are_independent_and_project_consent_is_separate() {
        let current = LlmConfig::default();
        let route = |share_project| Routing {
            translation: Choice::Local("small:latest".into()),
            summary: Choice::Sonnet,
            suggestions: Choice::Haiku,
            expected: Some(current.clone()),
            share_project,
        };
        let models = route(false).resolve(&current, true).unwrap();
        assert!(notes::local_ollama(&models.translation.unwrap()));
        let summary = models.summary.unwrap();
        assert_eq!(summary.model, "claude-sonnet-5-6");
        assert!(!summary.web_search && models.suggestions.is_none());
        for (share, project) in [(true, true), (false, false)] {
            assert_eq!(
                route(share)
                    .resolve(&current, project)
                    .unwrap()
                    .suggestions
                    .unwrap()
                    .model,
                "claude-haiku-5-5"
            );
        }
        let cli = LlmConfig {
            kind: LlmKind::ClaudeCli,
            ..Default::default()
        };
        assert_eq!(
            Choice::Sonnet
                .resolve(&cli, Some(&cli))
                .unwrap()
                .unwrap()
                .model,
            "sonnet"
        );
    }

    #[test]
    fn session_never_silently_inherits_a_provider() {
        let remote = LlmConfig {
            kind: LlmKind::OpenAi,
            model: "test".into(),
            ..Default::default()
        };
        assert_eq!(Choice::Off.resolve(&remote, None).unwrap(), None);
        assert!(Choice::Configured.resolve(&remote, None).is_err());
        let cfg = Choice::Configured
            .resolve(&remote, Some(&remote))
            .unwrap()
            .unwrap();
        assert_eq!(cfg.kind, remote.kind);
        assert!(!cfg.web_search);
        assert!(Choice::Sonnet.resolve(&remote, Some(&remote)).is_err());
        let mut changed = remote.clone();
        changed.base_url = "https://example.com".into();
        assert!(Choice::Configured.resolve(&changed, Some(&remote)).is_err());
        let agy = LlmConfig {
            kind: LlmKind::AntigravityCli,
            ..Default::default()
        };
        assert!(Choice::Configured.resolve(&agy, Some(&agy)).is_err());
        assert!(Choice::Local("model:cloud".into())
            .resolve(&remote, None)
            .is_err());
        let external = LlmConfig {
            kind: LlmKind::Ollama,
            ..changed
        };
        let local = Choice::Local("small".into())
            .resolve(&external, None)
            .unwrap()
            .unwrap();
        assert!(local.base_url.is_empty() && notes::local_ollama(&local));
    }
}
