//! Núcleo do Prosa, independente de interface e de sistema operacional.
pub mod audio;
pub mod config;
pub mod error;
pub mod llm;
pub mod local;
pub mod platform;
pub mod project_words;
pub mod session;
pub mod store;
pub mod stt;
pub mod text;

pub use error::{Error, Result};
pub mod assistant;
