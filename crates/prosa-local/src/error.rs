/// O texto é mostrado ao usuário.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("Não ouvi nenhuma fala")]
    NoSpeech,
    #[error("Cancelado")]
    Cancelled,
    #[error("O arquivo do modelo não foi encontrado")]
    MissingModel,
    #[error("Não consegui abrir o modelo; baixe-o de novo")]
    BadModel,
    #[error("Este processador não tem as instruções que a transcrição local usa (AVX2)")]
    OldProcessor,
    #[error("A transcrição local falhou")]
    Internal,
    #[error("Sem conexão para baixar o modelo: {0}")]
    Network(String),
    #[error("O arquivo baixado não confere com o original; tente de novo")]
    Checksum,
    #[error("Falta espaço em disco ou permissão para guardar o modelo: {0}")]
    Storage(String),
}

pub type Result<T> = std::result::Result<T, Error>;
