//! O Whisper dentro do Prosa: um motor só, que fica aberto entre um ditado e outro.
use prosa_i18n::t;
pub mod calibration;
mod guard;
use crate::{
    config::{LocalProfile, SttConfig, SttKind},
    Error, Result,
};
use prosa_local::{
    model::{self, Model, MODELS},
    DeviceChoice, Dictation, Engine, Feeder, OnPartial, Options, Stream,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, OnceLock, PoisonError,
    },
    time::Duration,
};

static DIR: OnceLock<PathBuf> = OnceLock::new();
static OPEN: Mutex<Option<Open>> = Mutex::new(None);
static ENGINES: prosa_local::EngineGroup = prosa_local::EngineGroup::new();

/// A identidade do motor inclui apenas ajustes que mudam o carregamento.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Settings {
    path: PathBuf,
    device: DeviceChoice,
    idle_minutes: u32,
    adaptive_idle: bool,
    threads: usize,
    profile: LocalProfile,
}

impl Settings {
    fn new(cfg: &SttConfig) -> Result<Self> {
        Ok(Self {
            path: file(cfg)?,
            device: choice(cfg),
            idle_minutes: cfg.local_idle_minutes,
            adaptive_idle: cfg.local_idle_minutes > 0 && cfg.local_adaptive_idle,
            threads: cfg.local_threads.min(16),
            profile: cfg.local_profile,
        })
    }

    fn options(&self) -> Options {
        let idle = Duration::from_secs(60 * u64::from(self.idle_minutes));
        Options {
            device: self.device.clone(),
            threads: self.threads,
            idle_unload: (!idle.is_zero()).then_some(idle),
            adaptive_idle: self.adaptive_idle,
            profile: match self.profile {
                LocalProfile::Fast => prosa_local::Profile::Fast,
                LocalProfile::Balanced => prosa_local::Profile::Balanced,
                LocalProfile::Accurate => prosa_local::Profile::Accurate,
            },
            ..Options::default()
        }
    }
}

struct Open {
    settings: Settings,
    engine: Arc<Engine>,
    /// Modelo do catálogo, se não for um arquivo próprio.
    model: Option<&'static Model>,
    /// Sugestão que saiu do aquecimento.
    lighter: Option<&'static str>,
}

impl Open {
    /// Quando a placa falha e o processador assume, um modelo pesado fica lento até ela voltar.
    fn state(&self) -> State {
        let falling = self.engine.is_fallback().then_some(self.model).flatten();
        let lighter = falling.and_then(Model::lighter).map(|m| m.id);
        State {
            device: Some(self.engine.device().id),
            from: Some(self.settings.clone()),
            lighter: self.lighter.or(lighter),
            ..State::default()
        }
    }
}

impl From<prosa_local::Error> for Error {
    fn from(e: prosa_local::Error) -> Self {
        use prosa_local::Error as E;
        match e {
            E::NoSpeech => Self::NoSpeech,
            E::Cancelled => Self::Cancelled,
            E::MissingModel => Self::NotConfigured(
                t!("baixe um modelo em Modelos ou escolha um arquivo deste computador").into(),
            ),
            E::Network(_) => Self::Network(t!("o servidor dos modelos").into()),
            E::Storage(why) => Self::Storage(why),
            e => Self::Provider {
                provider: t!("O Whisper deste computador").into(),
                message: e.to_string(),
            },
        }
    }
}

/// Pasta dos modelos. O app diz qual é uma vez, ao abrir.
pub fn set_dir(dir: PathBuf, changed: impl Fn() + Send + Sync + 'static) {
    guard::init(dir.with_file_name("prosa-placa"));
    let _ = CHANGED.set(Box::new(changed));
    let _ = DIR.set(dir);
}

pub fn dir() -> &'static Path {
    DIR.get_or_init(|| std::env::temp_dir().join("prosa-modelos"))
}

/// O modelo que será usado: o escolhido ou, sem ele, o mais preciso já baixado.
pub fn chosen(cfg: &SttConfig) -> Option<&'static Model> {
    if !cfg.local_model_path.trim().is_empty() {
        return None;
    }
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

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

static CHANGED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static CLOSING: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<State> = Mutex::new(State {
    device: None,
    from: None,
    opening: false,
    lighter: None,
    error: None,
});
static DEVICES: OnceLock<Vec<prosa_local::Device>> = OnceLock::new();

/// A interface nunca espera a abertura nem chama o driver.
#[derive(Default, Clone, PartialEq)]
pub struct State {
    pub device: Option<String>,
    /// O arquivo e o aparelho pedidos quando este modelo foi aberto.
    from: Option<Settings>,
    pub opening: bool,
    pub lighter: Option<&'static str>,
    pub error: Option<String>,
}

fn changed() {
    if CLOSING.load(Ordering::Acquire) {
        return;
    }
    if let Some(f) = CHANGED.get() {
        f();
    }
}

fn publish(state: State) {
    let mut old = lock(&STATE);
    if *old != state {
        *old = state;
        drop(old);
        changed();
    }
}

pub fn state() -> State {
    lock(&STATE).clone()
}

/// O que está aberto é o que `cfg` pede? Durante um ditado, a troca de modelo fica esperando.
pub fn serves(state: &State, cfg: &SttConfig) -> bool {
    let wanted = Settings::new(cfg).ok();
    cfg.kind == SttKind::Local && wanted.is_some() && state.from == wanted
}

/// A tela de boas-vindas pode pedir a lista antes de a pessoa escolher o provedor.
pub fn request_devices(cfg: &SttConfig) {
    static REQUESTED: AtomicBool = AtomicBool::new(false);
    if DEVICES.get().is_none()
        && choice(cfg) != DeviceChoice::Cpu
        && !REQUESTED.swap(true, Ordering::AcqRel)
    {
        std::thread::spawn(|| {
            let _open = lock(&OPEN);
            if !CLOSING.load(Ordering::Acquire) {
                if let Err(e) = detect() {
                    eprintln!("prosa: placa de vídeo: {e}");
                }
            }
        });
    }
}

pub fn devices() -> &'static [prosa_local::Device] {
    DEVICES.get().map_or(&[], Vec::as_slice)
}

pub fn fell_back() -> bool {
    guard::failed()
}

pub fn retry_gpu() -> Result<()> {
    guard::retry()?;
    changed();
    Ok(())
}

fn choice(cfg: &SttConfig) -> DeviceChoice {
    if fell_back() {
        DeviceChoice::Cpu
    } else {
        DeviceChoice::parse(&cfg.local_device)
    }
}

fn detect() -> Result<()> {
    if DEVICES.get().is_none() {
        let _guard = guard::protect(true)?;
        DEVICES.get_or_init(prosa_local::devices);
        changed();
    }
    Ok(())
}

/// Uma reserva cobre também a espera pelo modelo e a segunda tentativa com o WAV.
static USERS: Mutex<usize> = Mutex::new(0);
pub struct Reservation;

pub fn reserve(cfg: &mut SttConfig) -> Option<Reservation> {
    if cfg.kind != SttKind::Local {
        return None;
    }
    *lock(&USERS) += 1;
    calibration::cancel();
    if let Some(model) = chosen(cfg) {
        cfg.model = model.id.into();
    }
    Some(Reservation)
}

impl Drop for Reservation {
    fn drop(&mut self) {
        *lock(&USERS) -= 1;
    }
}

pub fn delete(model: &Model) -> Result<()> {
    let busy =
        || Error::Storage(t!("aguarde o fim da transcrição ou da abertura do modelo").into());
    let mut open = OPEN.try_lock().map_err(|_| busy())?;
    let users = lock(&USERS);
    if *users != 0 {
        return Err(busy());
    }
    let path = dir().join(model.file);
    if open.as_ref().is_some_and(|o| o.settings.path == path) {
        *open = None;
        publish(State::default());
    }
    fs::remove_file(path).map_err(|e| Error::Storage(e.to_string()))
}

/// Chamado fora da thread da interface. Se há um ditado, a troca fica para depois.
pub fn prepare(cfg: &SttConfig) -> bool {
    let mut open = lock(&OPEN);
    if CLOSING.load(Ordering::Acquire) {
        return true;
    }
    if *lock(&USERS) != 0 {
        return false;
    }
    if cfg.kind != SttKind::Local || file(cfg).is_err() {
        *open = None;
        publish(State::default());
        if cfg.kind == SttKind::Local && choice(cfg) != DeviceChoice::Cpu {
            if let Err(e) = detect() {
                publish(State {
                    error: Some(e.to_string()),
                    ..State::default()
                });
            }
        }
    } else {
        let _ = ensure(&mut open, cfg);
    }
    true
}

/// O motor pode soltar a memória por conta própria ou trocar de aparelho durante a fala.
pub fn refresh() {
    let Ok(open) = OPEN.try_lock() else { return };
    if let Some(o) = open.as_ref() {
        if o.engine.is_loaded() {
            publish(o.state());
        } else {
            publish(State::default());
        }
    }
}

/// O fim da sessão pode dar pouco tempo ao app para sair.
pub fn closing() {
    CLOSING.store(true, Ordering::Release);
    calibration::cancel();
    guard::close();
}

pub fn shutdown() {
    closing();
    // A destruição das bibliotecas do sistema não pode coincidir com Engine::load.
    let last = lock(&OPEN).take();
    ENGINES.shutdown();
    drop(last);
}

fn suggestion(model: Option<&Model>, elapsed: Duration) -> Option<&'static str> {
    if elapsed > Duration::from_millis(700) {
        Some(model?.lighter()?.id)
    } else {
        None
    }
}

fn engine(cfg: &SttConfig, cancel: &AtomicBool) -> Result<Arc<Engine>> {
    let mut open = lock(&OPEN);
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    let engine = ensure(&mut open, cfg)?;
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    Ok(engine)
}

fn ensure(open: &mut Option<Open>, cfg: &SttConfig) -> Result<Arc<Engine>> {
    if CLOSING.load(Ordering::Acquire) {
        return Err(Error::Cancelled);
    }
    let settings = Settings::new(cfg)?;
    if let Some(o) = open.as_ref() {
        if o.settings == settings && o.engine.is_loaded() {
            return Ok(Arc::clone(&o.engine));
        }
    }
    publish(State {
        opening: true,
        ..State::default()
    });
    *open = None;
    let load = || -> Result<_> {
        let path = &settings.path;
        if !path.is_file() {
            return Err(Error::NotConfigured(
                t!("não encontrei o arquivo do modelo. Escolha outro em Modelos").into(),
            ));
        }
        let gpu = settings.device != DeviceChoice::Cpu;
        if gpu {
            detect()?;
        }
        let _guard = guard::protect(gpu && devices().iter().any(|d| d.id != "cpu"))?;
        let options = settings.options();
        let model = chosen(cfg);
        if let Some(model) = model.filter(|_| fell_back()) {
            // O Prosa caiu com o modelo em uso: a causa também pode ser o arquivo.
            prosa_local::verify(model, dir())?;
        }
        let engine = Engine::load(path, options).inspect_err(|e| {
            if let (prosa_local::Error::BadModel, Some(model)) = (e, model) {
                // Se estiver danificado, é apagado, e a tela oferece baixar de novo.
                let _ = prosa_local::verify(model, dir());
            }
        });
        let engine = Arc::new(engine?);
        // OPEN fica reservado até o fim desta função. Se um ditado chegar
        // enquanto o modelo abre, não o prender às voltas de medição na CPU.
        let speed = engine.warm_up_until(|| *lock(&USERS) != 0)?;
        Ok((engine, speed))
    };
    let (engine, speed) = load().inspect_err(|e| {
        publish(State {
            error: Some(e.to_string()),
            ..State::default()
        });
    })?;
    let model = chosen(cfg);
    ENGINES.track(&engine);
    let now = Open {
        settings,
        engine: Arc::clone(&engine),
        model,
        lighter: speed.and_then(|s| suggestion(model, s.five_seconds)),
    };
    publish(now.state());
    *open = Some(now);
    Ok(engine)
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
    _guard: Option<guard::Use>,
}

impl Live {
    pub fn start(
        cfg: &SttConfig,
        words: &[String],
        partial: Option<OnPartial>,
        cancel: &AtomicBool,
    ) -> Result<Self> {
        let engine = engine(cfg, cancel)?;
        let guard = guard::protect(engine.device().id != "cpu")?;
        let stream = engine.start_stream(&dictation(&cfg.languages, words), partial)?;
        Ok(Self {
            stream,
            _engine: engine,
            _guard: guard,
        })
    }

    pub fn feeder(&self) -> Feeder {
        self.stream.feeder()
    }

    pub fn finish(self, cancel: &AtomicBool) -> Result<String> {
        Ok(self.stream.finish(cancel)?)
    }

    pub(crate) fn finish_with_terms(self, cancel: &AtomicBool) -> Result<prosa_local::Recognition> {
        Ok(self.stream.finish_with_terms(cancel)?)
    }
}

/// Um áudio já gravado inteiro.
pub(crate) fn transcribe(
    cfg: &SttConfig,
    pcm: &[f32],
    words: &[String],
    languages: &[String],
    cancel: &AtomicBool,
    replay: bool,
) -> Result<prosa_local::Recognition> {
    let engine = engine(cfg, cancel)?;
    let _guard = guard::protect(engine.device().id != "cpu")?;
    let d = dictation(languages, words);
    Ok(engine.recognize(pcm, &d, cancel, replay)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_sugere_um_modelo_mais_leve_acima_de_700_ms() {
        assert_eq!(
            suggestion(Some(&MODELS[0]), Duration::from_millis(700)),
            None
        );
        assert_eq!(
            suggestion(Some(&MODELS[0]), Duration::from_millis(701)),
            Some(MODELS[2].id)
        );
        assert_eq!(suggestion(Some(&MODELS[4]), Duration::from_secs(2)), None);
    }

    #[test]
    fn o_modelo_de_antes_nao_passa_pelo_escolhido_agora() {
        let cfg = |path: &str, device: &str| SttConfig {
            local_model_path: path.into(),
            local_device: device.into(),
            ..SttConfig::default()
        };
        let state = State {
            device: Some("cpu".into()),
            from: Some(Settings::new(&cfg("/a.bin", "cpu")).unwrap()),
            ..State::default()
        };
        assert!(serves(&state, &cfg("/a.bin", "cpu")));
        assert!(!serves(&state, &cfg("/b.bin", "cpu")));
        assert!(!serves(&state, &cfg("/a.bin", "")));
        let cloud = SttConfig {
            kind: SttKind::Groq,
            ..cfg("/a.bin", "cpu")
        };
        assert!(!serves(&state, &cloud));
    }

    #[test]
    fn preferred_threads_profile_and_memory_invalidate_open_model() {
        let cfg = SttConfig {
            local_model_path: "/modelo.bin".into(),
            local_device: "cpu".into(),
            ..SttConfig::default()
        };
        let state = State {
            from: Some(Settings::new(&cfg).unwrap()),
            ..State::default()
        };
        for different in [
            SttConfig {
                local_threads: 3,
                ..cfg.clone()
            },
            SttConfig {
                local_profile: LocalProfile::Fast,
                ..cfg.clone()
            },
            SttConfig {
                local_adaptive_idle: true,
                ..cfg.clone()
            },
            SttConfig {
                local_idle_minutes: 0,
                ..cfg.clone()
            },
        ] {
            assert!(!serves(&state, &different));
        }
        let settings = Settings::new(&SttConfig {
            local_threads: usize::MAX,
            local_idle_minutes: 0,
            local_adaptive_idle: true,
            local_profile: LocalProfile::Accurate,
            ..cfg
        })
        .unwrap();
        let opts = settings.options();
        assert_eq!(opts.threads, 16);
        assert_eq!(opts.profile, prosa_local::Profile::Accurate);
        assert!(!opts.adaptive_idle);
        assert_eq!(opts.idle_unload, None);
    }

    #[test]
    fn estado_nao_espera_a_abertura() {
        let _opening = lock(&OPEN);
        let _ = state();
        refresh();
        let _ = devices();
    }

    #[test]
    fn reserva_impede_apagar_e_trocar_durante_o_ditado() {
        let cloud = SttConfig {
            kind: SttKind::Groq,
            ..SttConfig::default()
        };
        let mut cfg = cloud.clone();
        assert!(reserve(&mut cfg).is_none());
        cfg.kind = SttKind::Local;
        cfg.local_model_path = "arquivo.bin".into();
        let reservation = reserve(&mut cfg).unwrap();
        assert!(delete(&MODELS[0])
            .unwrap_err()
            .to_string()
            .contains("aguarde"));
        assert!(!prepare(&cloud));
        drop(reservation);
        assert!(prepare(&cloud));
    }

    #[test]
    fn preferencias_antigas_mantem_o_arquivo_e_ignoram_o_endereco() {
        let cfg: SttConfig = serde_json::from_str(r#"{"kind":"local","local_model_path":"/modelo.bin","base_url":"http://localhost:8080","model":"large-v3-turbo"}"#).unwrap();
        assert_eq!(file(&cfg).unwrap(), PathBuf::from("/modelo.bin"));
        assert!(chosen(&cfg).is_none());
        assert_eq!(cfg.local_idle_minutes, 30);
        assert_eq!(choice(&cfg), DeviceChoice::Auto);
    }

    #[test]
    fn without_a_model_it_asks_for_one() {
        let cfg = SttConfig {
            local_device: "cpu".into(),
            local_model_path: "/nao/existe.bin".into(),
            ..SttConfig::default()
        };
        let err = engine(&cfg, &AtomicBool::new(false)).err().unwrap();
        assert!(matches!(err, Error::NotConfigured(_)), "{err}");
    }
}
