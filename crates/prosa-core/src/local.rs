//! O Whisper dentro do Prosa: um motor só, que fica aberto entre um ditado e outro.
use crate::{config::SttConfig, Error, Result};
use prosa_local::{
    model::{self, Model, MODELS},
    DeviceChoice, Dictation, Engine, Feeder, OnPartial, Options, Stream,
};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::Duration,
};

static DIR: OnceLock<PathBuf> = OnceLock::new();
static OPEN: Mutex<Option<Open>> = Mutex::new(None);

/// O motor aberto e as preferências com que foi aberto.
struct Open {
    path: PathBuf,
    device: String,
    idle_minutes: u32,
    engine: Arc<Engine>,
}

impl From<prosa_local::Error> for Error {
    fn from(e: prosa_local::Error) -> Self {
        use prosa_local::Error as E;
        match e {
            E::NoSpeech => Self::NoSpeech,
            E::Cancelled => Self::Cancelled,
            E::MissingModel | E::BadModel => {
                Self::NotConfigured("o modelo de transcrição, em Modelos".into())
            }
            E::Network(_) => Self::Network("o servidor dos modelos".into()),
            E::Storage(why) => Self::Storage(why),
            e => Self::Provider {
                provider: "O Whisper deste computador".into(),
                message: e.to_string(),
            },
        }
    }
}

/// Pasta dos modelos. O app diz qual é uma vez, ao abrir.
pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
}

pub fn dir() -> &'static Path {
    DIR.get_or_init(|| std::env::temp_dir().join("prosa-modelos"))
}

/// O modelo que será usado: o escolhido ou, sem ele, o mais preciso já baixado.
pub fn chosen(cfg: &SttConfig) -> Option<&'static Model> {
    let ready = |m: &&Model| m.installed(dir());
    // `model` pode ter sobrado de outro provedor.
    let picked = model::by_id(cfg.model.trim()).filter(ready);
    picked.or_else(|| MODELS.iter().find(ready))
}

fn file(cfg: &SttConfig) -> Result<PathBuf> {
    let own = cfg.local_model_path.trim();
    if !own.is_empty() {
        return Ok(own.into());
    }
    let model = chosen(cfg).ok_or(prosa_local::Error::MissingModel)?;
    Ok(dir().join(model.file))
}

fn lock() -> MutexGuard<'static, Option<Open>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// O motor das preferências atuais. Bloqueia enquanto o modelo abre, da primeira vez.
pub fn engine(cfg: &SttConfig) -> Result<Arc<Engine>> {
    let path = file(cfg)?;
    let mut open = lock();
    if let Some(o) = &*open {
        if o.path == path
            && o.device == cfg.local_device
            && o.idle_minutes == cfg.local_idle_minutes
        {
            return Ok(Arc::clone(&o.engine));
        }
    }
    // Primeiro solta o antigo: dois modelos abertos não cabem em toda placa.
    *open = None;
    let idle = Duration::from_secs(60 * u64::from(cfg.local_idle_minutes));
    let options = Options {
        device: DeviceChoice::parse(&cfg.local_device),
        idle_unload: (!idle.is_zero()).then_some(idle),
        ..Options::default()
    };
    let engine = Arc::new(Engine::load(&path, options)?);
    *open = Some(Open {
        path,
        device: cfg.local_device.clone(),
        idle_minutes: cfg.local_idle_minutes,
        engine: Arc::clone(&engine),
    });
    Ok(engine)
}

/// O motor já aberto, para mostrar o aparelho em uso.
pub fn current() -> Option<Arc<Engine>> {
    lock().as_ref().map(|o| Arc::clone(&o.engine))
}

/// Devolve a memória ao sistema. O próximo ditado abre o modelo de novo.
pub fn release() {
    *lock() = None;
}

fn dictation(languages: &[String], words: &[String]) -> Dictation {
    Dictation {
        languages: languages.to_vec(),
        words: words.to_vec(),
    }
}

/// Transcrição que acompanha a gravação.
pub struct Live {
    stream: Stream,
    /// Trocar de modelo no meio do ditado não pode derrubar o motor dele.
    _engine: Arc<Engine>,
}

impl Live {
    pub fn start(cfg: &SttConfig, words: &[String], partial: Option<OnPartial>) -> Result<Self> {
        let engine = engine(cfg)?;
        let stream = engine.start_stream(&dictation(&cfg.languages, words), partial)?;
        Ok(Self {
            stream,
            _engine: engine,
        })
    }

    pub fn feeder(&self) -> Feeder {
        self.stream.feeder()
    }

    pub fn finish(self, cancel: &AtomicBool) -> Result<String> {
        Ok(self.stream.finish(cancel)?)
    }
}

/// Um áudio já gravado inteiro.
pub(crate) fn transcribe(
    cfg: &SttConfig,
    pcm: &[f32],
    words: &[String],
    languages: &[String],
    cancel: &AtomicBool,
) -> Result<String> {
    Ok(engine(cfg)?.transcribe(pcm, &dictation(languages, words), cancel)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_model_it_asks_for_one() {
        let cfg = SttConfig {
            local_model_path: "/nao/existe.bin".into(),
            ..SttConfig::default()
        };
        let err = engine(&cfg).err().unwrap();
        assert!(matches!(err, Error::NotConfigured(_)), "{err}");
    }
}
