//! Preferências do usuário. Chaves de API não ficam aqui: vão para o cofre do sistema.
use prosa_i18n::Lang;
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

/// O perfil equilibrado mantém os orçamentos de versões anteriores.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalProfile {
    Fast,
    #[default]
    Balanced,
    Accurate,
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
    /// Zero deixa o motor escolher o paralelismo.
    pub local_threads: usize,
    pub local_profile: LocalProfile,
    pub local_adaptive_idle: bool,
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
    pub assistant: Vec<String>,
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

/// O que fazer com uma versão nova.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateMode {
    /// Instala quando ninguém está usando. Onde o sistema pede a senha, vale o mesmo que avisar.
    Auto,
    #[default]
    Notify,
    /// Nem procura.
    Never,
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
    /// Idioma da interface: `pt`, `en` ou `es`; vazio segue o do sistema.
    pub interface: String,
    pub stt: SttConfig,
    pub llm: LlmConfig,
    pub cleanup: Cleanup,
    /// Até esse limite de palavras, o ditado sai sem revisão em todos os aplicativos.
    /// Zero manda todos.
    pub short_words: u32,
    /// Dispensar revisão leve de frases simples já pontuadas.
    pub skip_ready: bool,
    /// Formatar instruções explícitas de código no próprio aparelho.
    pub developer_mode: bool,
    /// Adaptar as próximas capturas ao microfone nesta sessão.
    pub voice_profile: bool,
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
    /// A cápsula pode ser arrastada e reaparece onde foi solta; até lá, vale `pill_edge`.
    pub pill_free: bool,
    /// Onde ela foi solta, como `panels::anchor` o calcula. Quem escreve é o arraste, não os Ajustes.
    pub pill_spot: Option<[i32; 2]>,
    /// Mostra na faixa o texto enquanto a pessoa fala. Só na transcrição local.
    pub live_text: bool,
    pub autostart: bool,
    pub updates: UpdateMode,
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
            local_threads: 0,
            local_profile: LocalProfile::Balanced,
            local_adaptive_idle: false,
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
            assistant: vec![],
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
            assistant: vec![],
            cancel: vec!["Escape".into()],
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            onboarded: false,
            interface: String::new(),
            stt: SttConfig::default(),
            llm: LlmConfig::default(),
            cleanup: Cleanup::default(),
            short_words: 5,
            skip_ready: false,
            developer_mode: false,
            voice_profile: false,
            app_rules: vec![],
            shortcuts: Shortcuts::default(),
            translate_targets: targets(prosa_i18n::current()),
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
            sites: sites(prosa_i18n::current()),
            terminal_lines: false,
            theme: "system".into(),
            strip_edge: Edge::Top,
            indicator: Indicator::default(),
            pill_edge: Edge::Bottom,
            pill_free: false,
            pill_spot: None,
            live_text: false,
            autostart: false,
            updates: UpdateMode::default(),
            revision: REVISION,
        }
    }
}

const REVISION: u32 = 2;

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

/// Os sites que têm uma versão por país ou por idioma mudam com a interface.
fn sites(lang: Lang) -> Vec<Site> {
    let mut sites: Vec<_> = SITES.iter().map(site).collect();
    let own = match lang {
        Lang::Pt => return sites,
        Lang::En => [
            ("Amazon", "https://www.amazon.com/s?k={q}"),
            (
                "Google Calendar",
                "https://calendar.google.com/calendar/u/0/r/search?q={q}",
            ),
            (
                "Wikipedia",
                "https://en.wikipedia.org/w/index.php?search={q}",
            ),
        ],
        // A Amazon não tem uma loja só para a América Latina; esta entrega em quase toda ela.
        Lang::Es => [
            ("Amazon", "https://www.amazon.com/s?k={q}"),
            (
                "Google Calendar",
                "https://calendar.google.com/calendar/u/0/r/search?q={q}",
            ),
            (
                "Wikipedia",
                "https://es.wikipedia.org/w/index.php?search={q}",
            ),
        ],
    };
    for (at, new) in [2, 5, 8].into_iter().zip(&own) {
        sites[at] = site(new);
    }
    sites
}

fn targets(lang: Lang) -> Vec<String> {
    let codes = match lang {
        Lang::Pt => ["en", "es"],
        Lang::En => ["es", "pt-BR"],
        Lang::Es => ["en", "pt-BR"],
    };
    codes.map(Into::into).into()
}

impl Config {
    pub fn lang(&self) -> Lang {
        Lang::choose(&self.interface)
    }

    /// A pessoa trocou o idioma da interface: o que ainda está como veio acompanha a troca.
    pub fn relocalized(mut self, old: Lang, new: Lang) -> Self {
        if self.sites == sites(old) {
            self.sites = sites(new);
        }
        if self.translate_targets == targets(old) {
            self.translate_targets = targets(new);
        }
        self
    }

    /// Leva a um arquivo de uma versão anterior o que mudou no padrão, sem mexer no que a pessoa
    /// escolheu.
    pub fn upgraded(mut self) -> Self {
        if self.revision < 1 && self.sites == SITES[..4].iter().map(site).collect::<Vec<_>>() {
            self.sites = SITES.iter().map(site).collect();
        }
        // Até a revisão 1 só havia português: quem já usava não troca de idioma ao atualizar.
        if self.revision < 2 && self.interface.is_empty() {
            self.interface = Lang::Pt.code().into();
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
    fn old_configs_preserve_inference_and_new_options_round_trip() {
        let mut cfg: Config = serde_json::from_str(r#"{"stt":{"local_idle_minutes":0}}"#).unwrap();
        assert_eq!(cfg.stt.local_profile, LocalProfile::Balanced);
        assert_eq!(cfg.stt.local_threads, 0);
        assert!(!cfg.stt.local_adaptive_idle);
        assert_eq!(cfg.stt.local_idle_minutes, 0);
        assert!(!cfg.skip_ready && !cfg.voice_profile && !cfg.developer_mode);
        cfg.stt.local_profile = LocalProfile::Accurate;
        cfg.stt.local_threads = 4;
        cfg.stt.local_adaptive_idle = true;
        cfg.skip_ready = true;
        cfg.developer_mode = true;
        cfg.voice_profile = true;
        let encoded = serde_json::to_value(&cfg).unwrap();
        assert_eq!(encoded["stt"]["local_profile"], "accurate");
        assert_eq!(serde_json::from_value::<Config>(encoded).unwrap(), cfg);
    }

    #[test]
    fn old_or_partial_config_still_loads() {
        let c: Config = serde_json::from_str(r#"{"sounds":false,"stt":{"kind":"local"}}"#).unwrap();
        assert!(!c.sounds);
        assert_eq!(c.stt.kind, SttKind::Local);
        assert_eq!(
            (c.max_minutes, c.strip_edge, c.pill_edge),
            (15, Edge::Top, Edge::Bottom)
        );
        assert_eq!((c.pill_free, c.pill_spot), (false, None));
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
        assert_eq!(
            old(4).upgraded(),
            Config {
                interface: "pt".into(),
                ..Default::default()
            }
        );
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
    fn the_interface_language_brings_its_own_defaults() {
        let spanish = Config::default().relocalized(Lang::Pt, Lang::Es);
        assert_eq!(spanish.translate_targets, ["en", "pt-BR"]);
        assert!(spanish.sites[8].url.contains("es.wikipedia.org"));
        assert_eq!(spanish.sites.len(), SITES.len());
        let back = spanish.relocalized(Lang::Es, Lang::Pt);
        assert_eq!(back, Config::default());
        let mut chosen = back;
        chosen.sites.remove(0);
        chosen.translate_targets = vec!["ja".into()];
        assert_eq!(
            chosen.clone().relocalized(Lang::Pt, Lang::En),
            chosen,
            "o que a pessoa mudou fica como está"
        );
        // Uma instalação nova segue o sistema; uma antiga continua em português.
        assert_eq!(Config::default().upgraded().interface, "");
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
