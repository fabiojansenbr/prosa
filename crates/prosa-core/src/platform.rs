//! Contrato entre o app e cada sistema operacional.
use crate::{
    config::Shortcuts,
    session::{Event, Mode},
    Result,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;

/// Janela que estava em foco quando a gravação começou.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// Identificador da janela no SO (endereço no Hyprland, HWND, PID no macOS).
    pub id: String,
    /// Classe, bundle id ou executável, em minúsculas.
    pub app: String,
    pub title: String,
    pub terminal: bool,
    /// `None` quando o SO não informa se o campo aceita texto.
    pub editable: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    /// A tecla de colar foi aceita com a janela de origem ainda em foco.
    Pasted,
    /// Nada foi colado; o motivo é mostrado e o texto vai para o cartão.
    NotDelivered(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyEvent {
    Assistant,
    Press(Mode),
    Release(Mode),
    Cancel,
}

impl From<HotkeyEvent> for Event {
    fn from(hotkey: HotkeyEvent) -> Self {
        match hotkey {
            HotkeyEvent::Assistant => Self::Assistant,
            HotkeyEvent::Press(m) => Self::Press(m),
            HotkeyEvent::Release(m) => Self::Release(m),
            HotkeyEvent::Cancel => Self::Cancel,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Permissions {
    /// `None` quando o SO não exige a permissão.
    pub microphone: Option<bool>,
    pub accessibility: Option<bool>,
    /// Se o Prosa consegue saber qual trecho está selecionado em outro app.
    pub selection: bool,
}

/// Identidade acessível do campo e intervalo ativo, somente durante a entrega.
#[derive(Debug, PartialEq, Eq)]
pub struct EditField {
    pub id: String,
    pub start: usize,
    pub selected: String,
}

pub trait Platform: Send + Sync {
    /// Ausência de acesso seguro impede comandos locais. Nunca consultar o clipboard.
    fn editing_field(&self, _target: &Target) -> Option<EditField> {
        None
    }
    fn active_target(&self) -> Result<Target>;
    fn still_focused(&self, target: &Target) -> bool {
        self.active_target().is_ok_and(|t| t.id == target.id)
    }
    /// Texto selecionado na janela em foco. Não pode alterar a área de transferência. `None` diz
    /// que não há seleção; onde não dá para saber, é um erro.
    fn selected_text(&self, target: &Target) -> Result<Option<String>>;
    /// Texto atual do campo em foco, para comparar com o que foi inserido e aprender as
    /// correções. `None` onde o SO não permite ler.
    fn field_text(&self, _target: &Target) -> Result<Option<String>> {
        Ok(None)
    }
    /// Insere no destino se ele continuar em foco, preservando a área de transferência.
    /// Com `cancel` ligado logo antes da tecla de colar, devolve `Error::Cancelled` sem colar.
    fn insert(&self, target: &Target, text: &str, cancel: &AtomicBool) -> Result<Delivery> {
        self.insert_checked(target, text, cancel, None)
    }
    /// Conferir novamente o campo após preparar o clipboard e esperar as teclas modificadoras.
    fn insert_checked(
        &self,
        target: &Target,
        text: &str,
        cancel: &AtomicBool,
        expected: Option<&EditField>,
    ) -> Result<Delivery>;
    fn field_matches(&self, target: &Target, expected: Option<&EditField>) -> bool {
        expected.is_none_or(|field| {
            !field.id.is_empty()
                && self.editing_field(target).as_ref() == Some(field)
                && self.active_target().is_ok_and(|current| {
                    current.id == target.id
                        && current.app == target.app
                        && current.title == target.title
                        && !current.terminal
                        && current.editable != Some(false)
                })
        })
    }
    fn set_clipboard(&self, text: &str) -> Result<()>;
    /// Silencia os outros apps; soltar o guarda devolve o estado anterior de cada um.
    fn mute_others(&self) -> Result<Box<dyn Send>>;
    /// Chamado ao abrir: devolve o som dos apps que uma queda durante a gravação deixou mudos.
    /// Roda na thread que atende os atalhos: o que puder demorar segue em outra.
    fn recover_audio(&self) {}
    /// Escuta os atalhos sem capturar o teclado. No Hyprland é vazio: quem chama é o compositor.
    fn listen(
        &self,
        shortcuts: &Shortcuts,
        on: Box<dyn Fn(HotkeyEvent) + Send + Sync>,
    ) -> Result<Box<dyn Send>>;
    fn permissions(&self) -> Permissions;
    fn request_permissions(&self);
    fn open_url(&self, url: &str) -> Result<()>;
    fn set_autostart(&self, on: bool) -> Result<()>;
    /// Chamado uma vez ao sair: conclui o que estiver pendente e encerra processos auxiliares.
    fn shutdown(&self) {}
}
