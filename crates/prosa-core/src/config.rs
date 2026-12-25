//! Preferências do usuário. Chaves de API não ficam aqui: vão para o cofre do sistema.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SttKind {
    OpenAi,
    Groq,
    Mistral,
    OpenRouter,
    Deepgram,
    ElevenLabs,
    Gemini,
    /// Qualquer endpoint no formato da OpenAI, com URL própria.
    Custom,
    /// Whisper neste computador, dentro do próprio Prosa.
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LlmKind {
    Anthropic,
    OpenAi,
    Gemini,
    Groq,
    OpenRouter,
    Ollama,
    Custom,
    /// Assinatura, pelo CLI oficial já instalado e logado pelo usuário.
    ClaudeCli,
    CodexCli,
    AntigravityCli,
}

impl LlmKind {
    pub fn is_subscription(self) -> bool {
        matches!(
            self,
            Self::ClaudeCli | Self::CodexCli | Self::AntigravityCli
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SttConfig {
    pub kind: SttKind,
    /// Vazio usa o modelo recomendado do provedor.
    pub model: String,
    pub base_url: String,
    /// Códigos ISO/BCP-47; vazio detecta automaticamente.
    pub languages: Vec<String>,
    /// Arquivo próprio no formato do whisper.cpp, no lugar dos modelos que o Prosa baixa.
    pub local_model_path: String,
    /// `id` do aparelho que roda o modelo local; vazio escolhe o melhor, `cpu` não usa a placa.
    pub local_device: String,
    /// Minutos sem uso até o modelo local sair da memória; zero o mantém aberto.
    pub local_idle_minutes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LlmConfig {
    pub kind: LlmKind,
    pub model: String,
    pub base_url: String,
    pub web_search: bool,
}

/// Quanto a IA pode mexer no que foi dito.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cleanup {
    /// Texto da transcrição, sem passar pela IA.
    Verbatim,
    /// Pontuação, vícios de fala e autocorreções; mantém as palavras.
    Light,
    #[default]
    Full,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    #[default]
    Auto,
    Casual,
    Neutral,
    Formal,
    Technical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRule {
    /// Trecho procurado em `Target::app`.
    pub app: String,
    pub cleanup: Option<Cleanup>,
    pub tone: Tone,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    /// Combinações como "Fn", "AltRight", "AltRight+Space", "Mouse4".
    pub dictate: Vec<String>,
    pub ask: Vec<String>,
    pub translate: Vec<String>,
    pub cancel: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Retention {
    Forever,
    Year,
    Month,
    Week,
    Day,
    Never,
}

/// Borda da tela em que a faixa de gravação aparece, sem cobrir a barra do sistema.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    #[default]
    Top,
    Bottom,
}

/// O que aparece enquanto o Prosa ouve e escreve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Indicator {
    /// Luz nas bordas da tela. Só no Linux com layer-shell; nos outros, vale a cápsula.
    Glow,
    Pill,
    /// A faixa larga, que também diz para onde vão o áudio e o texto.
    Bar,
}

impl Default for Indicator {
    fn default() -> Self {
        if cfg!(target_os = "linux") {
            Self::Glow
        } else {
            Self::Pill
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    pub name: String,
    /// `{q}` é trocado pela busca codificada.
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub onboarded: bool,
    pub stt: SttConfig,
    pub llm: LlmConfig,
    pub cleanup: Cleanup,
    /// Ditados de até tantas palavras saem sem passar pela IA, se não houver o que revisar neles.
    /// Zero manda todos.
    pub short_words: u32,
    pub app_rules: Vec<AppRule>,
    pub shortcuts: Shortcuts,
    pub translate_targets: Vec<String>,
    /// Vazio usa o microfone padrão do sistema.
    pub microphone: String,
    pub sounds: bool,
    pub mute_others: bool,
    pub whisper_boost: bool,
    pub max_minutes: u32,
    pub tap_ms: u64,
    pub retention: Retention,
    pub keep_audio: bool,
    pub learn_style: bool,
    pub learn_words: bool,
    pub send_app_context: bool,
    pub cjk_latin_space: bool,
    pub typing_wpm: u32,
    pub sites: Vec<Site>,
    /// Cola num terminal textos de várias linhas, em vez de mostrar no cartão.
    pub terminal_lines: bool,
    pub theme: String,
    pub strip_edge: Edge,
    pub indicator: Indicator,
    /// Onde ficam a cápsula e os avisos; `strip_edge` é só da faixa larga.
    pub pill_edge: Edge,
    /// Mostra na faixa o texto enquanto a pessoa fala. Só na transcrição local.
    pub live_text: bool,
    pub autostart: bool,
    /// Que ajustes de versões novas este arquivo já recebeu; um arquivo antigo não tem o campo.
    #[serde(default)]
    pub revision: u32,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            kind: SttKind::Local,
            model: String::new(),
            base_url: String::new(),
            languages: vec![],
            local_model_path: String::new(),
            local_device: String::new(),
            local_idle_minutes: 30,
        }
    }
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            kind: LlmKind::Anthropic,
            model: String::new(),
            base_url: String::new(),
            web_search: true,
        }
    }
}

impl Default for Shortcuts {
    /// No Hyprland quem liga as teclas é ele: estes são os atalhos de `packaging/omarchy`.
    #[cfg(target_os = "linux")]
    fn default() -> Self {
        Self {
            dictate: vec!["AltRight".into(), "Alt+Space".into()],
            ask: vec!["Alt+Shift+Space".into()],
            translate: vec!["Alt+Control+Space".into()],
            cancel: vec!["Escape".into()],
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn default() -> Self {
        let main = if cfg!(target_os = "macos") {
            "Fn"
        } else {
            "AltRight"
        };
        Self {
            dictate: vec![main.into()],
            ask: vec![format!("{main}+Space")],
            translate: vec![format!("{main}+Shift")],
            cancel: vec!["Escape".into()],
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            onboarded: false,
            stt: SttConfig::default(),
            llm: LlmConfig::default(),
            cleanup: Cleanup::default(),
            short_words: 5,
            app_rules: vec![],
            shortcuts: Shortcuts::default(),
            translate_targets: vec!["en".into(), "es".into()],
            microphone: String::new(),
            sounds: true,
            mute_others: false,
            whisper_boost: true,
            max_minutes: 15,
            tap_ms: 300,
            retention: Retention::Forever,
            keep_audio: true,
            learn_style: true,
            learn_words: true,
            send_app_context: true,
            cjk_latin_space: false,
            typing_wpm: 45,
            sites: SITES.iter().map(site).collect(),
            terminal_lines: false,
            theme: "system".into(),
            strip_edge: Edge::Top,
            indicator: Indicator::default(),
            pill_edge: Edge::Bottom,
            live_text: false,
            autostart: false,
            revision: REVISION,
        }
    }
}

const REVISION: u32 = 1;

/// Os quatro primeiros são os que já vinham antes da revisão 1.
const SITES: [(&str, &str); 9] = [
    ("Google", "https://www.google.com/search?q={q}"),
    (
        "YouTube",
        "https://www.youtube.com/results?search_query={q}",
    ),
    ("Amazon", "https://www.amazon.com.br/s?k={q}"),
    ("GitHub", "https://github.com/search?q={q}"),
    ("Gmail", "https://mail.google.com/mail/u/0/#search/{q}"),
    (
        "Google Agenda",
        "https://calendar.google.com/calendar/u/0/r/search?q={q}",
    ),
    (
        "Google Drive",
        "https://drive.google.com/drive/search?q={q}",
    ),
    ("Google Maps", "https://maps.google.com/?q={q}"),
    (
        "Wikipédia",
        "https://pt.wikipedia.org/w/index.php?search={q}",
    ),
];

fn site((name, url): &(&str, &str)) -> Site {
    Site {
        name: (*name).into(),
        url: (*url).into(),
    }
}

impl Config {
    /// Leva a um arquivo de uma versão anterior o que mudou no padrão, sem mexer no que a pessoa
    /// escolheu.
    pub fn upgraded(mut self) -> Self {
        if self.revision < 1 && self.sites == SITES[..4].iter().map(site).collect::<Vec<_>>() {
            self.sites = SITES.iter().map(site).collect();
        }
        self.revision = REVISION;
        self
    }

    /// Regra do app em foco; a mais específica (nome mais longo) vence.
    pub fn rule_for(&self, app: &str) -> Option<&AppRule> {
        let app = app.to_lowercase();
        self.app_rules
            .iter()
            .filter(|r| !r.app.is_empty() && app.contains(&r.app.to_lowercase()))
            .max_by_key(|r| r.app.len())
    }

    /// Nível que vale para o app: o da regra dele, senão o geral.
    pub fn cleanup_for(&self, app: &str) -> Cleanup {
        self.rule_for(app)
            .and_then(|r| r.cleanup)
            .unwrap_or(self.cleanup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_or_partial_config_still_loads() {
        let c: Config = serde_json::from_str(r#"{"sounds":false,"stt":{"kind":"local"}}"#).unwrap();
        assert!(!c.sounds);
        assert_eq!(c.stt.kind, SttKind::Local);
        assert_eq!(
            (c.max_minutes, c.strip_edge, c.pill_edge),
            (15, Edge::Top, Edge::Bottom)
        );
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn new_default_sites_reach_only_an_untouched_list() {
        let old = |n: usize| Config {
            sites: SITES[..n].iter().map(site).collect(),
            revision: 0,
            ..Default::default()
        };
        assert_eq!(old(4).upgraded(), Config::default());
        assert_eq!(old(3).upgraded().sites.len(), 3);
        // Quem tirou os novos depois não os recebe de novo.
        let chosen = Config {
            revision: 1,
            ..old(4)
        };
        assert_eq!(chosen.upgraded().sites.len(), 4);
        let file: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(file.revision, 0);
    }

    #[test]
    fn most_specific_rule_wins() {
        let rule = |app: &str, tone| AppRule {
            app: app.into(),
            cleanup: None,
            tone,
            note: String::new(),
        };
        let c = Config {
            app_rules: vec![
                rule("code", Tone::Technical),
                rule("", Tone::Formal),
                rule("code-insiders", Tone::Casual),
            ],
            ..Default::default()
        };
        assert_eq!(c.rule_for("Code-Insiders").unwrap().tone, Tone::Casual);
        assert_eq!(c.rule_for("code").unwrap().tone, Tone::Technical);
        assert!(c.rule_for("firefox").is_none());
    }

    #[test]
    fn the_app_rule_decides_the_cleanup_when_it_says_so() {
        let rule = |app: &str, cleanup| AppRule {
            app: app.into(),
            cleanup,
            tone: Tone::Auto,
            note: String::new(),
        };
        let c = Config {
            cleanup: Cleanup::Light,
            app_rules: vec![rule("foot", Some(Cleanup::Verbatim)), rule("slack", None)],
            ..Default::default()
        };
        assert_eq!(c.cleanup_for("Foot"), Cleanup::Verbatim);
        assert_eq!(c.cleanup_for("slack"), Cleanup::Light);
        assert_eq!(c.cleanup_for("firefox"), Cleanup::Light);
    }
}
