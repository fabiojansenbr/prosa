//! Transcrição nesta máquina com o Whisper, sem outro programa nem outro processo.
//!
//! O texto sai enquanto a pessoa fala: cada pausa fecha um trecho, e no fim só falta o último.
//!
//! ```no_run
//! use prosa_local::{Dictation, Engine, Options};
//! use std::{path::Path, sync::atomic::AtomicBool};
//!
//! # fn main() -> prosa_local::Result<()> {
//! let engine = Engine::load(Path::new("ggml-large-v3-turbo-q8_0.bin"), Options::default())?;
//! engine.warm_up()?;
//! let stream = engine.start_stream(&Dictation::default(), None)?;
//! stream.push(&[0.0; 320]); // na thread do microfone, a cada bloco
//! let text = stream.finish(&AtomicBool::new(false))?;
//! # Ok(()) }
//! ```
mod decode;
mod device;
mod download;
mod engine;
mod error;
mod ffi;
mod memory;
pub mod model;
mod segment;
mod text;
mod transcript;

pub use decode::review_term;
pub use device::{default_threads, devices, Backend, Device, DeviceChoice};
pub use download::{download, verify};
pub use engine::{
    Dictation, Engine, EngineGroup, Feeder, OnPartial, Options, Profile, Recognition, Speed, Stream,
};
pub use error::{Error, Result};
pub mod window;
