use prosa_i18n::t;

/// O texto é mostrado ao usuário.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("{}", t!("Não ouvi nenhuma fala"))]
    NoSpeech,
    #[error("{}", t!("Cancelado"))]
    Cancelled,
    #[error("{}", t!("O arquivo do modelo não foi encontrado"))]
    MissingModel,
    #[error("{}", t!("Não consegui abrir o modelo; baixe-o de novo"))]
    BadModel,
    #[error("{}", t!("Este processador não tem as instruções que a transcrição local usa (AVX2)"))]
    OldProcessor,
    #[error("{}", t!("A transcrição local falhou"))]
    Internal,
    #[error("{}", t!("Sem conexão para baixar o modelo: {detalhe}", detalhe = .0))]
    Network(String),
    #[error("{}", t!("O arquivo baixado não confere com o original; tente de novo"))]
    Checksum,
    #[error("{}", t!("Falta espaço em disco ou permissão para guardar o modelo: {detalhe}", detalhe = .0))]
    Storage(String),
}

pub type Result<T> = std::result::Result<T, Error>;
