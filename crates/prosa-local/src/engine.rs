//! O modelo residente e a transcrição enquanto a pessoa fala.
//!
//! Uma thread só cuida do modelo. Quem grava apenas entrega áudio numa fila, sem esperar por nada.
use crate::{
    decode::{Decoded, Failure, Hint, Whisper},
    device::{self, Device, DeviceChoice},
    ffi, memory,
    model::plausible,
    segment::{Segmenter, Span, RATE},
    text,
    transcript::{Reading, Transcript},
    Error, Result,
};
use std::{
    collections::VecDeque,
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Silêncio, em quadros de 20 ms, que já vale adiantar o texto do trecho em aberto.
const GUESS_AFTER: usize = 3;
/// Intervalo mínimo entre duas leituras do trecho em aberto durante a fala contínua.
const GUESS_EVERY: Duration = Duration::from_millis(900);
/// De quanto em quanto tempo uma espera confere se foi cancelada.
const POLL: Duration = Duration::from_millis(20);
/// Espera até tentar de novo uma placa que falhou. Dobra a cada vez, até o limite de tentativas.
const RETRY_GPU: Duration = Duration::from_secs(300);
const MAX_RETRIES: u32 = 5;
/// Trechos à espera são lidos juntos até este tanto de amostras. Com o áudio inteiro à mão, menos:
/// quem lê a janela toda é a releitura, e trechos curtos mostram o que ela pular.
const TOGETHER: usize = 20 * RATE;
const TOGETHER_WHOLE: usize = 10 * RATE;
/// Demora no fim do ditado que vai para o registro, com o que o motor fez nela.
const NOTABLE: Duration = Duration::from_secs(2);

/// Limites de trabalho opcional. A leitura de um trecho fechado sempre termina,
/// a menos que a pessoa cancele o ditado ou o aparelho falhe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Profile {
    Fast,
    #[default]
    Balanced,
    Accurate,
}

impl Profile {
    fn budget(self) -> Duration {
        Duration::from_millis(match self {
            Self::Fast => 500,
            Self::Balanced => 1_000,
            Self::Accurate => 2_000,
        })
    }

    // Antes da primeira leitura, zero indica custo desconhecido. Até ter
    // uma medida, poupar a CPU e interromper o rascunho se a fala voltar.
    fn slow(self, estimate: Duration) -> bool {
        estimate.is_zero() || estimate > self.budget()
    }

    fn guess_due(
        self,
        estimate: Duration,
        samples: usize,
        quiet: usize,
        elapsed: Duration,
    ) -> bool {
        let slow = self.slow(estimate);
        if quiet >= GUESS_AFTER {
            return !slow || self != Self::Fast;
        }
        // Na fala contínua, usar no máximo um terço do tempo para adiantar o texto.
        !slow && samples >= RATE && elapsed >= GUESS_EVERY.max(estimate * 2)
    }

    fn patience(self, purpose: Purpose, ended: bool, full_window: bool) -> Duration {
        let whole = matches!(
            purpose,
            Purpose::Reread { whole: true } | Purpose::Commit { whole: true }
        );
        if full_window || (whole && self != Self::Fast) {
            Duration::MAX
        } else if ended || whole {
            self.budget()
        } else {
            self.budget() * 2
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub device: DeviceChoice,
    /// Zero escolhe pelo processador.
    pub threads: usize,
    /// Solta a memória do modelo depois deste tempo sem uso. Ele volta sozinho no ditado seguinte.
    pub idle_unload: Option<Duration>,
    /// Pode antecipar a descarga em função do uso recente e da pressão de memória.
    pub adaptive_idle: bool,
    /// Quanto trabalho extra aceitar enquanto há tempo.
    pub profile: Profile,
    /// Só para testes: a placa falha depois de tantas leituras, uma vez.
    #[doc(hidden)]
    pub break_gpu_after: Option<usize>,
    /// Só para testes: a primeira espera até tentar a placa de novo.
    #[doc(hidden)]
    pub retry_gpu_after: Option<Duration>,
}

/// O que muda de um ditado para outro.
#[derive(Debug, Clone, Default)]
pub struct Dictation {
    /// Códigos como `pt` ou `pt-BR`. Um fixa o idioma, vários limitam a escolha, nenhum deixa o
    /// Whisper detectar. Os que ele não conhece são ignorados.
    pub languages: Vec<String>,
    /// Nomes e termos do dicionário, os mais importantes primeiro.
    pub words: Vec<String>,
}

/// Recebe o texto até agora. Roda na thread do modelo: não demore nela.
pub type OnPartial = Box<dyn FnMut(&str) + Send>;

/// Quanto o aquecimento demorou, para comparar aparelhos e modelos.
#[derive(Debug, Clone, Copy)]
pub struct Speed {
    /// Tempo para o texto de uma fala de 5 s, com tudo já carregado.
    pub five_seconds: Duration,
}

/// Um modelo aberto. Soltar o valor fecha o modelo.
pub struct Engine {
    control: Arc<Control>,
}

/// Um ditado pode reter o motor anterior depois da troca nas preferências.
/// O grupo guarda só o controle da thread. Soltar o motor ainda a encerra,
/// inclusive quando a última referência é solta num callback da própria thread.
#[derive(Default)]
pub struct EngineGroup(Mutex<Vec<Arc<Control>>>);

impl EngineGroup {
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// O chamador serializa a abertura de modelos com o encerramento do grupo.
    pub fn track(&self, engine: &Engine) {
        let mut controls = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        controls.retain(|c| {
            !c.worker
                .try_lock()
                .is_ok_and(|slot| slot.as_ref().is_none_or(JoinHandle::is_finished))
        });
        controls.push(Arc::clone(&engine.control));
    }

    /// Cancelar também os ditados que ainda esperam áudio e aguardar o fim
    /// das threads antes de devolver as bibliotecas nativas ao sistema.
    pub fn shutdown(&self) {
        // Outro pedido de saída simultâneo também precisa aguardar as threads.
        let running = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for control in &running {
            control.stop();
        }
        for control in running {
            control.join();
        }
    }
}

struct Control {
    requests: Mutex<Option<Sender<Request>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    thread: thread::ThreadId,
    status: Arc<Status>,
}

impl Control {
    fn stop(&self) {
        // Fechar a fila sob a mesma trava do envio. Nenhum pedido novo
        // pode ser aceito depois que a thread ociosa acordar para sair.
        let mut requests = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
        self.status.closing.store(true, Ordering::Release);
        *requests = None;
    }

    fn join(&self) {
        // O callback de texto parcial pode soltar a última referência.
        if thread::current().id() == self.thread {
            return;
        }
        let mut slot = self.worker.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(worker) = slot.take() {
            let _ = worker.join();
        }
    }
}

struct Status {
    device: Mutex<Device>,
    loaded: AtomicBool,
    /// O processador está no lugar de uma placa que falhou ou não tinha memória livre.
    fallback: AtomicBool,
    /// O motor está sendo solto: o ditado em andamento não pode segurá-lo.
    closing: AtomicBool,
}

impl Status {
    fn device(&self) -> MutexGuard<'_, Device> {
        self.device.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

enum Request {
    Warm {
        waiting: fn() -> bool,
        reply: Sender<Result<Option<Speed>>>,
    },
    Unload,
    Run(Job),
}

/// O texto e as grafias que tiveram ao menos uma leitura local incerta.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Recognition {
    pub text: String,
    pub weak_terms: Vec<String>,
}

struct Job {
    settings: Settings,
    audio: Receiver<Audio>,
    cancel: Arc<AtomicBool>,
    partial: Option<OnPartial>,
    /// Áudio que já chegou inteiro: usa trechos longos e não adianta nada.
    whole: bool,
    reply: Sender<Result<Recognition>>,
}

enum Audio {
    Samples(Vec<f32>),
    End,
}

struct Settings {
    full_window: bool,
    languages: Vec<usize>,
    words: String,
}

impl Settings {
    fn new(d: &Dictation) -> Self {
        let mut languages = vec![];
        for code in &d.languages {
            let base = code.trim().split(['-', '_']).next().unwrap_or_default();
            // Um idioma que o Whisper não conhece não pode impedir o ditado.
            if let Some(id) = ffi::language_id(&base.to_lowercase()) {
                if !languages.contains(&id) {
                    languages.push(id);
                }
            }
        }
        let words: Vec<_> = d.words.iter().map(|w| w.trim()).collect();
        let words: Vec<_> = words.into_iter().filter(|w| !w.is_empty()).collect();
        Self {
            full_window: false,
            languages,
            words: words.join(", "),
        }
    }
}

impl Engine {
    /// Abre o modelo no melhor aparelho que funcionar. Bloqueia até ele estar na memória.
    pub fn load(model: &Path, options: Options) -> Result<Self> {
        if !model.is_file() {
            return Err(Error::MissingModel);
        }
        if !plausible(model) {
            return Err(Error::BadModel);
        }
        if !device::cpu_supported() {
            return Err(Error::OldProcessor);
        }
        let (requests, inbox) = mpsc::channel();
        let (ready, opened) = mpsc::channel();
        let model = model.to_owned();
        let worker = thread::Builder::new()
            .name("prosa-whisper".into())
            .spawn(move || {
                let mut worker = Worker::new(model, options);
                let result = worker.open();
                let failed = result.is_err();
                let _ = ready.send(result.map(|()| Arc::clone(&worker.status)));
                if !failed {
                    worker.serve(&inbox);
                }
            })
            .map_err(|_| Error::Internal)?;
        let status = match opened.recv().unwrap_or(Err(Error::Internal)) {
            Ok(status) => status,
            Err(error) => {
                let _ = worker.join();
                return Err(error);
            }
        };
        Ok(Self {
            control: Arc::new(Control {
                requests: Mutex::new(Some(requests)),
                thread: worker.thread().id(),
                worker: Mutex::new(Some(worker)),
                status,
            }),
        })
    }

    /// Aparelho em uso. Pode virar o processador se a placa falhar no meio do caminho.
    pub fn device(&self) -> Device {
        self.control.status.device().clone()
    }

    /// O processador está fazendo o trabalho de uma placa que falhou ou ficou sem memória? O motor
    /// tenta a placa de novo sozinho; até lá, um modelo pesado fica lento, e vale avisar a pessoa.
    pub fn is_fallback(&self) -> bool {
        self.control.status.fallback.load(Ordering::Relaxed)
    }

    /// O modelo está na memória agora?
    pub fn is_loaded(&self) -> bool {
        !self.control.status.closing.load(Ordering::Acquire)
            && self.control.status.loaded.load(Ordering::Relaxed)
    }

    /// Prepara a placa e faz uma primeira volta, para que o primeiro ditado não espere por isso.
    /// Bloqueia; chame numa thread.
    pub fn warm_up(&self) -> Result<Speed> {
        self.warm_up_until(|| false)?.ok_or(Error::Internal)
    }

    /// Aquece como em [Self::warm_up], mas libera a CPU primária antes de
    /// cada volta se já houver fala à espera. Nesse caso não há medição
    /// estável para comparar modelos. A consulta roda na thread do modelo,
    /// deve ser breve e não pode esperar pelo próprio motor.
    pub fn warm_up_until(&self, waiting: fn() -> bool) -> Result<Option<Speed>> {
        let (reply, answer) = mpsc::channel();
        self.send(Request::Warm { waiting, reply })?;
        answer.recv().map_err(|_| Error::Internal)?
    }

    /// Solta a memória do modelo já.
    pub fn unload(&self) {
        let _ = self.send(Request::Unload);
    }

    /// Começa um ditado. Volta na hora, mesmo que o modelo ainda precise ser carregado.
    pub fn start_stream(&self, d: &Dictation, partial: Option<OnPartial>) -> Result<Stream> {
        self.start(Settings::new(d), partial, false)
    }

    /// Transcreve um áudio inteiro, de 16 kHz mono e qualquer duração. Bloqueia.
    pub fn transcribe(&self, pcm: &[f32], d: &Dictation, cancel: &AtomicBool) -> Result<String> {
        let stream = self.start(Settings::new(d), None, true)?;
        stream.push(pcm);
        stream.finish(cancel)
    }

    /// Releitura manual do áudio salvo com a janela completa do Whisper.
    pub fn retranscribe(&self, pcm: &[f32], d: &Dictation, cancel: &AtomicBool) -> Result<String> {
        self.recognize(pcm, d, cancel, true).map(|r| r.text)
    }

    pub fn recognize(
        &self,
        pcm: &[f32],
        d: &Dictation,
        cancel: &AtomicBool,
        full_window: bool,
    ) -> Result<Recognition> {
        let settings = Settings {
            full_window,
            ..Settings::new(d)
        };
        let stream = self.start(settings, None, true)?;
        stream.push(pcm);
        stream.finish_with_terms(cancel)
    }

    fn start(&self, settings: Settings, partial: Option<OnPartial>, whole: bool) -> Result<Stream> {
        let (audio, inbox) = mpsc::channel();
        let (reply, answer) = mpsc::channel();
        let cancel = Arc::<AtomicBool>::default();
        self.send(Request::Run(Job {
            settings,
            audio: inbox,
            cancel: Arc::clone(&cancel),
            partial,
            whole,
            reply,
        }))?;
        Ok(Stream {
            audio,
            cancel,
            answer,
        })
    }

    fn send(&self, request: Request) -> Result<()> {
        self.control
            .requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .ok_or(Error::Cancelled)?
            .send(request)
            .map_err(|_| Error::Internal)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.control.stop();
        self.control.join();
    }
}

/// Um ditado em andamento. Soltar o valor sem `finish` cancela.
pub struct Stream {
    audio: Sender<Audio>,
    cancel: Arc<AtomicBool>,
    answer: Receiver<Result<Recognition>>,
}

impl Stream {
    /// Entrega áudio de 16 kHz mono, em blocos de qualquer tamanho. Não espera por nada: pode ser
    /// chamada na thread do microfone.
    pub fn push(&self, pcm: &[f32]) {
        let _ = self.audio.send(Audio::Samples(pcm.to_vec()));
    }

    /// Um segundo ponto de entrada de áudio, para a thread do microfone ficar com ele.
    pub fn feeder(&self) -> Feeder {
        Feeder(self.audio.clone())
    }

    /// Encerra e espera o texto final. `cancel` interrompe a espera.
    pub fn finish(self, cancel: &AtomicBool) -> Result<String> {
        self.finish_with_terms(cancel).map(|r| r.text)
    }

    pub fn finish_with_terms(self, cancel: &AtomicBool) -> Result<Recognition> {
        let _ = self.audio.send(Audio::End);
        loop {
            match self.answer.recv_timeout(POLL) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Timeout) if cancel.load(Ordering::Relaxed) => {
                    return Err(Error::Cancelled)
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Err(Error::Internal),
            }
        }
    }

    /// Descarta o ditado. Volta na hora; o modelo para no próximo passo.
    pub fn cancel(self) {}
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Entrega áudio ao ditado de onde foi criado. O que chega depois do fim é ignorado.
#[derive(Clone)]
pub struct Feeder(Sender<Audio>);

impl Feeder {
    pub fn push(&self, pcm: &[f32]) {
        self.push_owned(pcm.to_vec());
    }

    /// Transfere o bloco já preparado sem copiar as amostras outra vez.
    pub fn push_owned(&self, pcm: Vec<f32>) {
        let _ = self.0.send(Audio::Samples(pcm));
    }
}

// Whisper::open já passou o silêncio pelo codificador. Na CPU primária,
// a primeira leitura de fala também pode ensinar o custo ao motor.
// Uma volta iniciada sempre termina. A terceira mede o motor aquecido.
fn warm_passes(
    cpu: bool,
    waiting: impl Fn() -> bool,
    mut run: impl FnMut() -> std::result::Result<(), Failure>,
) -> std::result::Result<Option<Speed>, Failure> {
    if cpu && waiting() {
        return Ok(None);
    }
    for _ in 0..2 {
        run()?;
        if cpu && waiting() {
            return Ok(None);
        }
    }
    let started = Instant::now();
    run()?;
    Ok(Some(Speed {
        five_seconds: started.elapsed(),
    }))
}

struct Worker {
    path: PathBuf,
    options: Options,
    whisper: Option<Whisper>,
    status: Arc<Status>,
    /// Quando tentar de novo a placa que falhou, e quantas vezes isso já foi marcado.
    retry_at: Option<Instant>,
    retries: u32,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.status.loaded.store(false, Ordering::Release);
    }
}

impl Worker {
    fn new(path: PathBuf, options: Options) -> Self {
        let cpu = device::candidates(&DeviceChoice::Cpu, vec![]).remove(0);
        Self {
            path,
            options,
            whisper: None,
            status: Arc::new(Status {
                device: Mutex::new(cpu),
                loaded: AtomicBool::new(false),
                fallback: AtomicBool::new(false),
                closing: AtomicBool::new(false),
            }),
            retry_at: None,
            retries: 0,
        }
    }

    fn candidates(&self) -> Vec<Device> {
        let all = match self.options.device {
            // Sem perguntar pelas placas, o driver de vídeo nem é carregado.
            DeviceChoice::Cpu => vec![],
            _ => device::devices(),
        };
        device::candidates(&self.options.device, all)
    }

    fn fits(&self, device: &Device) -> bool {
        device.fits(self.path.metadata().map_or(0, |m| m.len()))
    }

    /// Abre o modelo no primeiro aparelho que aceitar. Enquanto a placa que falhou descansa, só no
    /// processador.
    fn open(&mut self) -> Result<()> {
        self.close();
        let threads = match self.options.threads {
            0 => device::default_threads(),
            n => n,
        };
        let resting = self.retry_at.is_some_and(|at| at > Instant::now());
        for (i, device) in self.candidates().into_iter().enumerate() {
            let card = device.index.is_some();
            if card && resting || !self.fits(&device) {
                continue;
            }
            let broken = self.options.break_gpu_after.take_if(|_| card);
            if let Some(whisper) = Whisper::open(&self.path, device.index, threads, broken) {
                self.whisper = Some(whisper);
                self.status.loaded.store(true, Ordering::Relaxed);
                self.status.fallback.store(i > 0, Ordering::Relaxed);
                *self.status.device() = device;
                match i {
                    0 => self.retry_at = None,
                    _ if !resting => self.rest_card(),
                    _ => {}
                }
                return Ok(());
            }
        }
        Err(Error::BadModel)
    }

    fn close(&mut self) {
        self.whisper = None;
        self.status.loaded.store(false, Ordering::Relaxed);
    }

    /// Marca a próxima tentativa com a placa. Depois de muitas, desiste até o app abrir de novo.
    fn rest_card(&mut self) {
        let first = self.options.retry_gpu_after.unwrap_or(RETRY_GPU);
        let wait = first * 2u32.pow(self.retries.min(MAX_RETRIES));
        let never = Duration::from_secs(365 * 24 * 3600);
        let tired = self.retries >= MAX_RETRIES;
        self.retry_at = Some(Instant::now() + if tired { never } else { wait });
        self.retries += 1;
    }

    /// Ninguém está ditando: hora boa para voltar à placa.
    fn try_card_again(&mut self) {
        if self.status.closing.load(Ordering::Acquire) {
            return;
        }
        if self.candidates().first().is_some_and(|d| self.fits(d)) {
            // A primeira volta prepara a placa, para o próximo ditado não esperar por isso.
            let _ = self.open().and_then(|()| self.warm(|| false));
        } else {
            self.rest_card();
        }
    }

    fn serve(&mut self, inbox: &Receiver<Request>) {
        let mut usage = memory::Usage::new(Instant::now());
        loop {
            let open = self.whisper.is_some() && !self.status.closing.load(Ordering::Acquire);
            let idle = if open {
                usage.deadline(&self.options, memory::pressure)
            } else {
                None
            };
            let next = [idle, self.retry_at].into_iter().flatten().min();
            let request = match next.filter(|_| open) {
                Some(at) => {
                    let remaining = at.saturating_duration_since(Instant::now());
                    let wait = if self.options.adaptive_idle && idle.is_some() {
                        remaining.min(memory::CHECK)
                    } else {
                        remaining
                    };
                    match inbox.recv_timeout(wait) {
                        // Reavaliar a memória sem reiniciar o relógio de ociosidade.
                        Err(RecvTimeoutError::Timeout) if wait < remaining => continue,
                        Err(RecvTimeoutError::Timeout) if idle == Some(at) => {
                            self.close();
                            continue;
                        }
                        Err(RecvTimeoutError::Timeout) => {
                            self.guard(Self::try_card_again);
                            continue;
                        }
                        other => other.ok(),
                    }
                }
                None => inbox.recv().ok(),
            };
            let Some(request) = request else { return };
            if self.status.closing.load(Ordering::Acquire) {
                match request {
                    Request::Warm { reply, .. } => {
                        let _ = reply.send(Err(Error::Cancelled));
                    }
                    Request::Run(job) => {
                        let _ = job.reply.send(Err(Error::Cancelled));
                    }
                    Request::Unload => {}
                }
                continue;
            }
            let dictated = matches!(request, Request::Run(_));
            self.guard(|worker| match request {
                Request::Unload => worker.close(),
                Request::Warm { waiting, reply } => {
                    let _ = reply.send(worker.warm(waiting));
                }
                Request::Run(job) => worker.run(job),
            });
            usage.finished(Instant::now(), dictated);
        }
    }

    /// Um pânico perde o ditado, que recebe `Error::Internal`, e não o motor.
    fn guard(&mut self, work: impl FnOnce(&mut Self)) {
        if catch_unwind(AssertUnwindSafe(|| work(self))).is_err() {
            self.close();
        }
    }

    fn ready(&mut self) -> Result<()> {
        match self.whisper {
            Some(_) => Ok(()),
            None => self.open(),
        }
    }

    fn warm(&mut self, waiting: fn() -> bool) -> Result<Option<Speed>> {
        self.ready()?;
        loop {
            let cpu = self.status.device().index.is_none()
                && !self.status.fallback.load(Ordering::Relaxed);
            let whisper = self.whisper.as_mut().ok_or(Error::Internal)?;
            if let Ok(speed) = warm_passes(cpu, waiting, || whisper.warm()) {
                return Ok(speed);
            }
            self.give_up_on_device()?;
        }
    }

    /// O aparelho falhou com o modelo já aberto. A placa descansa e o processador assume; se foi ele
    /// que falhou, o modelo é aberto de novo no próximo ditado.
    fn give_up_on_device(&mut self) -> Result<()> {
        if self.status.device().index.is_none() {
            self.close();
            return Err(Error::Internal);
        }
        self.rest_card();
        self.open()
    }

    fn run(&mut self, job: Job) {
        let mut live = Live {
            inbox: job.audio,
            cancel: job.cancel,
            status: Arc::clone(&self.status),
            audio: vec![],
            segmenter: Segmenter::new(),
            closed: VecDeque::new(),
            ended: None,
        };
        let mut dictated = Dictated {
            settings: job.settings,
            partial: job.partial,
            transcript: Transcript::default(),
            language: None,
            guess: None,
            draft: None,
            beyond: None,
            shown: String::new(),
            looked: Instant::now(),
            reads: vec![],
            weak_terms: vec![],
        };
        let result = self
            .ready()
            .and_then(|()| self.dictate(&mut live, &mut dictated, job.whole));
        if result.is_ok() && !self.status.fallback.load(Ordering::Relaxed) {
            self.retries = 0;
        }
        dictated.report(&live, job.whole);
        let text = dictated.transcript.text();
        let _ = job.reply.send(match result {
            Ok(()) if text.is_empty() => Err(Error::NoSpeech),
            Ok(()) => Ok(Recognition {
                text,
                weak_terms: dictated.weak_terms,
            }),
            Err(e) => Err(e),
        });
    }

    fn dictate(&mut self, live: &mut Live, out: &mut Dictated, whole: bool) -> Result<()> {
        loop {
            live.drain();
            if live.cancelled() {
                return Err(Error::Cancelled);
            }
            if !live.closed.is_empty() {
                Self::catch_up(live, out, whole);
                let span = live.closed.pop_front().ok_or(Error::Internal)?;
                // Com o áudio inteiro à mão, cada janela é relida quando enche.
                if whole && out.transcript.is_full(span) {
                    self.revise(live, out, whole)?;
                }
                self.commit(live, out, span, whole)?;
                continue;
            }
            if live.ended.is_some() {
                if whole {
                    self.revise(live, out, whole)?;
                }
                return Ok(());
            }
            if !whole {
                // Enquanto a pessoa volta a falar sobra tempo para reler o que ela já disse.
                let speaking = live.segmenter.open().is_some() && live.segmenter.quiet() == 0;
                if speaking && self.revise(live, out, whole)? {
                    continue;
                }
                if let Some(span) = live.segmenter.open() {
                    if self.worth_a_guess(live, out, span) {
                        self.guess(live, out, span)?;
                        continue;
                    }
                }
            }
            live.wait();
        }
    }

    /// Trechos que se acumularam custam menos lidos de uma vez, e o Whisper acerta mais.
    fn catch_up(live: &mut Live, out: &Dictated, whole: bool) {
        let limit = if whole { TOGETHER_WHOLE } else { TOGETHER };
        let ready = out.guess.as_ref().is_some_and(|g| live.next() == Some(g.0));
        while !ready && live.closed.len() > 1 {
            let both = Span {
                start: live.closed[0].start,
                end: live.closed[1].end,
            };
            if both.end - both.start > limit {
                return;
            }
            live.closed.pop_front();
            live.closed[0] = both;
        }
    }

    fn is_slow(&self, span: Span) -> bool {
        let whisper = self.whisper.as_ref();
        whisper.is_some_and(|w| self.options.profile.slow(w.estimate(span.end - span.start)))
    }

    /// Adiantar o texto do trecho em aberto: numa pausa ele pode já ser o final, e no meio da fala
    /// serve de rascunho para a leitura final, que assim sai em bem menos tempo.
    fn worth_a_guess(&self, live: &Live, out: &Dictated, span: Span) -> bool {
        if out.guess.as_ref().is_some_and(|g| g.0 == span) {
            return false;
        }
        let Some(whisper) = &self.whisper else {
            return false;
        };
        let long = span.end - span.start;
        self.options.profile.guess_due(
            whisper.estimate(long),
            long,
            live.segmenter.quiet(),
            out.looked.elapsed(),
        )
    }

    fn guess(&mut self, live: &mut Live, out: &mut Dictated, span: Span) -> Result<()> {
        let slow = self.is_slow(span);
        match self.read(
            live,
            out,
            &out.transcript.quick(span),
            Purpose::Guess { slow },
        ) {
            Ok(done) => out.guess = Some((span, done)),
            Err(Failure::Stopped) => {}
            Err(Failure::Device) => self.give_up_on_device()?,
        }
        out.looked = Instant::now();
        out.show();
        Ok(())
    }

    /// Texto de um trecho fechado, aproveitando o palpite se ele já o cobria.
    fn commit(
        &mut self,
        live: &mut Live,
        out: &mut Dictated,
        span: Span,
        whole: bool,
    ) -> Result<()> {
        let mut done = match out.guess.take() {
            Some((guessed, done)) if guessed == span => done,
            _ => loop {
                match self.read(
                    live,
                    out,
                    &out.transcript.quick(span),
                    Purpose::Commit { whole },
                ) {
                    Ok(done) => break done,
                    Err(Failure::Stopped) => return Err(Error::Cancelled),
                    Err(Failure::Device) => self.give_up_on_device()?,
                }
            },
        };
        if let Some(longer) = out.beyond.take() {
            out.transcript.mend(&longer, &mut done.text);
        }
        let ahead = |(of, _): &(Span, Decoded)| of.start == span.start && of.end > span.end;
        out.beyond = out.draft.take_if(|d| ahead(d)).map(|(_, done)| done.text);
        if !done.text.is_empty() {
            out.language = done.language;
            out.remember(done.weak_terms);
            out.transcript.add(span, done.text);
        }
        out.show();
        Ok(())
    }

    /// Relê com mais contexto o que já tem texto. Devolve se havia o que reler.
    fn revise(&mut self, live: &mut Live, out: &mut Dictated, whole: bool) -> Result<bool> {
        let Some(reading) = out.transcript.revision() else {
            return Ok(false);
        };
        let slow = self.is_slow(reading.span);
        if slow && !whole {
            return Ok(false);
        }
        match self.read(live, out, &reading, Purpose::Reread { whole }) {
            Ok(done) => {
                if !done.text.is_empty() {
                    out.remember(done.weak_terms);
                }
                out.transcript.revise(&reading, &done.text);
            }
            Err(Failure::Stopped) if live.cancelled() => return Err(Error::Cancelled),
            Err(Failure::Stopped) => {}
            Err(Failure::Device) => self.give_up_on_device()?,
        }
        out.show();
        Ok(true)
    }

    fn read(
        &mut self,
        live: &mut Live,
        out: &mut Dictated,
        reading: &Reading,
        purpose: Purpose,
    ) -> std::result::Result<Decoded, Failure> {
        let whisper = self.whisper.as_mut().ok_or(Failure::Device)?;
        let started = Instant::now();
        let span = reading.span;
        let end = span.end.min(live.audio.len());
        let mut pcm = live.audio[span.start.min(end)..end].to_vec();
        pcm.resize(span.end - span.start, 0.0);
        let hint = Hint {
            full_window: out.settings.full_window,
            words: &out.settings.words,
            before: &reading.before,
            languages: &out.settings.languages,
            language: out.language,
            profile: self.options.profile,
            patience: self.options.profile.patience(
                purpose,
                live.ended.is_some(),
                out.settings.full_window,
            ),
        };
        let draft = match (&out.draft, purpose) {
            (_, Purpose::Reread { .. }) => &[],
            (Some((of, done)), _) if of.start == span.start => &done.tokens[..],
            _ => &[],
        };
        let result = whisper.run(&pcm, &hint, draft, &mut || {
            live.drain();
            // O que já não serve atrasaria o texto de verdade.
            live.cancelled()
                || match purpose {
                    Purpose::Commit { .. } => false,
                    Purpose::Guess { slow } => {
                        let paused = live.segmenter.quiet() >= GUESS_AFTER;
                        let waiting = live.ended.is_some() || !live.closed.is_empty();
                        live.next() != Some(span) && (waiting || paused || slow)
                    }
                    Purpose::Reread { whole } => live.ended.is_some() && !whole,
                }
        });
        if let (Ok(done), Purpose::Guess { .. }) = (&result, purpose) {
            out.draft = Some((span, done.clone()));
        }
        out.reads.push(Read {
            purpose,
            sound: Duration::from_secs_f32(pcm.len() as f32 / RATE as f32),
            took: started.elapsed(),
            at: started,
            again: result.as_ref().map_or("parou no meio", |d| d.again),
        });
        result
    }
}

/// Para que serve uma leitura, o que decide quando ela pode ser largada.
#[derive(Debug, Clone, Copy)]
enum Purpose {
    /// Trecho fechado: vai até o fim.
    Commit { whole: bool },
    /// Trecho em aberto. Se a fala continua, ainda serve de rascunho; num aparelho lento, não.
    Guess { slow: bool },
    /// Releitura do que já tem texto.
    Reread { whole: bool },
}

/// O que se guarda de cada leitura, sem o texto, para explicar uma demora.
struct Read {
    purpose: Purpose,
    sound: Duration,
    took: Duration,
    at: Instant,
    again: &'static str,
}

/// O lado do áudio de um ditado.
struct Live {
    inbox: Receiver<Audio>,
    cancel: Arc<AtomicBool>,
    status: Arc<Status>,
    audio: Vec<f32>,
    segmenter: Segmenter,
    closed: VecDeque<Span>,
    ended: Option<Instant>,
}

impl Live {
    fn take(&mut self, audio: Audio) {
        match audio {
            Audio::Samples(mut pcm) if self.ended.is_none() => {
                for s in &mut pcm {
                    // Um microfone com defeito pode mandar lixo, e ele estragaria também as contas
                    // dos ditados seguintes.
                    *s = if s.is_finite() {
                        s.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    };
                }
                self.closed.extend(self.segmenter.push(&pcm));
                self.audio.extend_from_slice(&pcm);
            }
            Audio::Samples(_) => {}
            Audio::End => self.end(),
        }
    }

    fn end(&mut self) {
        if self.ended.is_none() {
            self.closed.extend(self.segmenter.open());
            self.ended = Some(Instant::now());
        }
    }

    fn drain(&mut self) {
        while self.ended.is_none() && !self.cancelled() {
            match self.inbox.try_recv() {
                Ok(audio) => self.take(audio),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.end(),
            }
        }
    }

    fn wait(&mut self) {
        match self.inbox.recv_timeout(POLL) {
            Ok(audio) => self.take(audio),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => self.end(),
        }
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed) || self.status.closing.load(Ordering::Relaxed)
    }

    /// O próximo trecho a virar texto: um que já fechou, ou o que está em aberto.
    fn next(&self) -> Option<Span> {
        self.closed.front().copied().or(self.segmenter.open())
    }
}

/// O lado do texto.
struct Dictated {
    settings: Settings,
    partial: Option<OnPartial>,
    transcript: Transcript,
    language: Option<usize>,
    /// Texto adiantado do trecho em aberto.
    guess: Option<(Span, Decoded)>,
    /// A última leitura do trecho em aberto.
    draft: Option<(Span, Decoded)>,
    /// O que se leu além do fim do último trecho, quando ele foi cortado no meio da fala.
    beyond: Option<String>,
    shown: String,
    looked: Instant,
    reads: Vec<Read>,
    weak_terms: Vec<String>,
}

impl Dictated {
    fn remember(&mut self, terms: Vec<String>) {
        for term in terms {
            if self.weak_terms.len() >= 32 {
                break;
            }
            if !self.weak_terms.contains(&term) {
                self.weak_terms.push(term);
            }
        }
    }

    fn show(&mut self) {
        let Some(partial) = &mut self.partial else {
            return;
        };
        let mut text = self.transcript.text();
        if let Some((_, done)) = &self.guess {
            text::join(&mut text, &done.text);
        }
        if text == self.shown {
            return;
        }
        // Um defeito na tela não pode custar o ditado.
        if catch_unwind(AssertUnwindSafe(|| partial(&text))).is_err() {
            self.partial = None;
        }
        self.shown = text;
    }

    /// Uma demora rara só se explica com o que o motor fez nela. Nada do que foi dito vai junto.
    fn report(&self, live: &Live, whole: bool) {
        let Some(ended) = live.ended else { return };
        let waited = ended.elapsed();
        if whole || live.cancelled() || waited < NOTABLE && !ffi::verbose() {
            return;
        }
        eprintln!("prosa-local: o texto demorou {waited:.0?} depois da fala; leituras:");
        for r in self.reads.iter().filter(|r| r.at + r.took >= ended) {
            let Read {
                purpose,
                sound,
                took,
                again,
                ..
            } = r;
            eprintln!("  {purpose:?}: {sound:.1?} de som em {took:.0?} {again}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepared_audio_keeps_its_allocation_until_consumed() {
        let (tx, rx) = std::sync::mpsc::channel();
        let feeder = Feeder(tx);
        let pcm = vec![0.2, -0.3, 0.7];
        let storage = pcm.as_ptr();
        feeder.push_owned(pcm);
        let Audio::Samples(received) = rx.recv().unwrap() else {
            panic!("expected samples")
        };
        assert_eq!(received.as_ptr(), storage);
        assert_eq!(received, [0.2, -0.3, 0.7]);
        drop(rx);
        feeder.push_owned(received);
    }

    #[test]
    fn startup_checks_for_speech_before_each_primary_cpu_pass() {
        use std::cell::Cell;
        for (cpu, requested_at, expected) in [
            (true, 0, 0),
            (true, 1, 1),
            (true, 2, 2),
            (true, 3, 3),
            (false, 0, 3),
        ] {
            let done = Cell::new(0);
            let measured = warm_passes(
                cpu,
                || done.get() >= requested_at,
                || {
                    done.set(done.get() + 1);
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(done.get(), expected);
            assert_eq!(measured.is_some(), expected == 3);
        }
    }

    #[test]
    fn speech_arriving_during_a_pass_does_not_mask_a_device_failure() {
        use std::cell::Cell;
        for cpu in [true, false] {
            let waiting = Cell::new(false);
            let failed = warm_passes(
                cpu,
                || waiting.get(),
                || {
                    waiting.set(true);
                    Err(Failure::Device)
                },
            );
            assert!(matches!(failed, Err(Failure::Device)));
        }
    }

    #[test]
    fn cold_engine_waits_for_a_pause_before_speculating() {
        for profile in [Profile::Fast, Profile::Balanced, Profile::Accurate] {
            let due = |quiet| profile.guess_due(Duration::ZERO, RATE, quiet, GUESS_EVERY);
            assert!(!due(0));
            assert_eq!(due(GUESS_AFTER), profile != Profile::Fast);
        }
    }

    #[test]
    fn shutdown_waits_for_retained_engines_and_does_not_keep_old_ones_alive() {
        let group = EngineGroup::new();
        let start = || {
            let mut engine = Worker::new(PathBuf::new(), Options::default());
            let status = Arc::clone(&engine.status);
            let (requests, inbox) = mpsc::channel();
            let (done, finished) = mpsc::channel();
            let worker = thread::spawn(move || {
                engine.serve(&inbox);
                drop(engine);
                done.send(()).unwrap();
            });
            let engine = Engine {
                control: Arc::new(Control {
                    requests: Mutex::new(Some(requests)),
                    thread: worker.thread().id(),
                    worker: Mutex::new(Some(worker)),
                    status,
                }),
            };
            group.track(&engine);
            (Arc::new(engine), finished)
        };
        let (old, released) = start();
        drop(old);
        assert_eq!(released.try_recv(), Ok(()));
        let (first, ended) = start();
        let (second, also_ended) = start();
        assert_eq!(group.0.lock().unwrap().len(), 2);
        group.shutdown();
        assert_eq!(ended.try_recv(), Ok(()));
        assert_eq!(also_ended.try_recv(), Ok(()));
        assert_eq!(first.warm_up().unwrap_err(), Error::Cancelled);
        assert_eq!(second.warm_up().unwrap_err(), Error::Cancelled);
        group.shutdown();
    }

    fn phrase() -> Vec<f32> {
        include_bytes!("../tests/audio/fala3.wav")[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&bytes| f32::from(i16::from_le_bytes(bytes)) / 32_768.0)
            .collect()
    }

    #[test]
    #[ignore = "requer PROSA_TEST_MODEL com o modelo small-q8_0"]
    fn pending_cpu_dictation_learns_cost_from_real_speech() {
        let path = std::env::var_os("PROSA_TEST_MODEL").unwrap();
        let options = Options {
            device: DeviceChoice::Cpu,
            threads: 2,
            ..Options::default()
        };
        let mut worker = Worker::new(path.into(), options);
        assert!(worker.warm(|| true).unwrap().is_none());
        let estimate = |w: &Worker| w.whisper.as_ref().unwrap().estimate(RATE);
        assert!(estimate(&worker).is_zero());
        let dictate = |w: &mut Worker, pcm| {
            let (tx, audio) = mpsc::channel();
            let (reply, result) = mpsc::channel();
            tx.send(Audio::Samples(pcm)).unwrap();
            tx.send(Audio::End).unwrap();
            w.run(Job {
                settings: Settings::new(&Dictation {
                    languages: vec!["pt".into()],
                    ..Dictation::default()
                }),
                audio,
                cancel: Arc::default(),
                partial: None,
                whole: false,
                reply,
            });
            result.recv().unwrap()
        };
        assert_eq!(dictate(&mut worker, vec![0.; RATE]), Err(Error::NoSpeech));
        assert!(estimate(&worker).is_zero());
        let result = dictate(&mut worker, phrase()).unwrap();
        assert!(result.text.contains("maior ilha do mar"), "{result:?}");
        assert!(!estimate(&worker).is_zero());
        assert!(worker.warm(|| false).unwrap().is_some());
    }

    #[test]
    #[ignore = "requer PROSA_TEST_MODEL com o modelo small-q8_0"]
    fn profiles_keep_speech_and_the_same_manual_replay_after_cancellation() {
        let path = std::env::var_os("PROSA_TEST_MODEL").unwrap();
        let audio = phrase();
        let dictation = Dictation {
            languages: vec!["pt".into()],
            words: vec!["Sicília".into(), "Mediterrâneo".into()],
        };
        let mut reference = None;
        for profile in [Profile::Balanced, Profile::Fast, Profile::Accurate] {
            let options = Options {
                device: DeviceChoice::Cpu,
                profile,
                adaptive_idle: true,
                idle_unload: Some(Duration::from_secs(120)),
                ..Options::default()
            };
            let engine = Engine::load(Path::new(&path), options).unwrap();
            engine.warm_up().unwrap();
            let (shown, partial) = mpsc::channel();
            let mut stream = engine
                .start_stream(
                    &dictation,
                    Some(Box::new(move |text| {
                        if !text.is_empty() {
                            let _ = shown.send(());
                        }
                    })),
                )
                .unwrap();
            // Esperar uma leitura real e manter o canal de áudio aberto. Assim só
            // o cancelamento pode encerrar este ditado, não a queda do último emissor.
            let feeder = stream.feeder();
            stream.push(&audio);
            stream.push(&vec![0.0; RATE * 2]);
            let timeout = Duration::from_secs(90);
            partial
                .recv_timeout(timeout)
                .expect("o ditado precisa estar em andamento");
            // cancel consome o stream. Conservar a resposta do próprio motor para conferi-la.
            let answer = std::mem::replace(&mut stream.answer, mpsc::channel().1);
            stream.cancel();
            assert_eq!(
                answer.recv_timeout(timeout),
                Ok(Err(Error::Cancelled)),
                "{profile:?}"
            );
            drop(feeder);
            let stop = AtomicBool::new(false);
            let raw = engine.transcribe(&audio, &dictation, &stop).unwrap();
            assert!(raw.contains("maior ilha do mar"), "{profile:?}: {raw}");
            let replay = engine.retranscribe(&audio, &dictation, &stop).unwrap();
            assert!(
                replay.contains("maior ilha do mar"),
                "{profile:?}: {replay}"
            );
            assert_eq!(&replay, reference.get_or_insert_with(|| replay.clone()));
        }
    }

    #[test]
    fn profiles_gate_drafts_but_leave_closed_audio_and_history_available() {
        use Profile::*;
        assert_eq!(Options::default().profile, Balanced);
        assert!(!Options::default().adaptive_idle);
        let ms = Duration::from_millis;
        let due = |profile: Profile, estimate| profile.guess_due(ms(estimate), RATE, 0, ms(5000));
        assert!(due(Fast, 500));
        assert!(!due(Fast, 501));
        assert!(due(Balanced, 501));
        assert!(due(Balanced, 1000));
        assert!(!due(Balanced, 1001));
        assert!(due(Accurate, 2000));
        assert!(!due(Accurate, 2001));
        assert!(!Balanced.guess_due(ms(100), RATE, 0, ms(899)));
        assert!(Balanced.guess_due(ms(100), RATE, 0, ms(900)));
        assert!(!Balanced.guess_due(ms(700), RATE, 0, ms(1399)));
        assert!(Balanced.guess_due(ms(700), RATE, 0, ms(1400)));
        assert!(Balanced.guess_due(ms(1500), RATE, 3, ms(0)));
        assert!(!Fast.guess_due(ms(1500), RATE, 3, ms(0)));
        let live = Purpose::Commit { whole: false };
        let wav = Purpose::Commit { whole: true };
        for (profile, limit) in [(Fast, 500), (Balanced, 1000), (Accurate, 2000)] {
            assert_eq!(profile.patience(live, false, false), ms(limit * 2));
            assert_eq!(profile.patience(live, true, false), ms(limit));
            assert_eq!(profile.patience(wav, true, true), Duration::MAX);
            assert_eq!(
                profile.patience(Purpose::Reread { whole: true }, true, true),
                Duration::MAX
            );
        }
        assert_eq!(Balanced.patience(wav, true, false), Duration::MAX);
        assert_eq!(Fast.patience(wav, true, false), ms(500));
    }
}
