use prosa_i18n::t;

/// Erros que a interface sabe explicar. O texto é mostrado ao usuário.
#[derive(Debug, Clone, thiserror::Error, serde::Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Error {
    #[error("{}", t!("Microfone indisponível: {detalhe}", detalhe = .0))]
    Microphone(String),
    #[error("{}", t!("Não ouvi nenhuma fala"))]
    NoSpeech,
    #[error("{}", t!("Falta configurar: {detalhe}", detalhe = .0))]
    NotConfigured(String),
    #[error("{}", t!("Chave ou login recusado por {detalhe}", detalhe = .0))]
    Auth(String),
    #[error("{}", t!("Limite de uso atingido em {detalhe}", detalhe = .0))]
    RateLimited(String),
    #[error("{}", t!("Sem conexão com {detalhe}", detalhe = .0))]
    Network(String),
    #[error("{}", t!("{quem} respondeu com erro: {motivo}", quem = .provider, motivo = .message))]
    Provider { provider: String, message: String },
    #[error("{}", t!("Não foi possível inserir o texto: {detalhe}", detalhe = .0))]
    Insert(String),
    #[error("{}", t!("Falha ao gravar dados: {detalhe}", detalhe = .0))]
    Storage(String),
    #[error("{}", t!("Não consegui atualizar: {detalhe}", detalhe = .0))]
    Update(String),
    #[error("{}", t!("O Prosa teve um erro interno"))]
    Internal,
    #[error("{}", t!("Cancelado"))]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;
