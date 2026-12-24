//! Núcleo do Prosa, independente de interface e de sistema operacional.
pub mod audio;
pub mod config;
pub mod error;
pub mod platform;
pub mod session;

pub use error::{Error, Result};
