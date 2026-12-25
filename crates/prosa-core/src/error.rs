/// Erros que a interface sabe explicar. O texto é mostrado ao usuário.
#[derive(Debug, Clone, thiserror::Error, serde::Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Error {
    #[error("Microfone indisponível: {0}")]
    Microphone(String),
    #[error("Não ouvi nenhuma fala")]
    NoSpeech,
    #[error("Falta configurar: {0}")]
    NotConfigured(String),
    #[error("Chave ou login recusado por {0}")]
    Auth(String),
    #[error("Limite de uso atingido em {0}")]
    RateLimited(String),
    #[error("Sem conexão com {0}")]
    Network(String),
    #[error("{provider} respondeu com erro: {message}")]
    Provider { provider: String, message: String },
    #[error("Não foi possível inserir o texto: {0}")]
    Insert(String),
    #[error("Falha ao gravar dados: {0}")]
    Storage(String),
    #[error("O Prosa teve um erro interno")]
    Internal,
    #[error("Cancelado")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;
