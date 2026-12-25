//! O modelo residente e a transcrição enquanto a pessoa fala.
//!
//! Uma thread só cuida do modelo. Quem grava apenas entrega áudio numa fila, sem esperar por nada.
use crate::{
    decode::{Decoded, Failure, Hint, Whisper},
    device::{self, Device, DeviceChoice},
    ffi,
    segment::{Policy, Segmenter, Span, RATE},
    text,
    transcript::{Reading, Transcript},
    Error, Result,
};
use std::{
    collections::VecDeque,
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
/// Intervalo mínimo entre dois textos parciais durante a fala contínua.
const PARTIAL_EVERY: Duration = Duration::from_millis(900);
/// De quanto em quanto tempo uma espera confere se foi cancelada.
const POLL: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub device: DeviceChoice,
    /// Zero escolhe pelo processador.
    pub threads: usize,
    /// Solta a memória do modelo depois deste tempo sem uso. Ele volta sozinho no ditado seguinte.
    pub idle_unload: Option<Duration>,
    /// Só para testes: a placa falha depois de tantas leituras.
    #[doc(hidden)]
    pub break_gpu_after: Option<usize>,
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
    requests: Option<Sender<Request>>,
    worker: Option<JoinHandle<()>>,
    status: Arc<Status>,
}

struct Status {
    device: Mutex<Device>,
    loaded: AtomicBool,
    /// O motor está sendo solto: o ditado em andamento não pode segurá-lo.
    closing: AtomicBool,
}

impl Status {
    fn device(&self) -> MutexGuard<'_, Device> {
        self.device.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

enum Request {
    Warm(Sender<Result<Speed>>),
    Unload,
    Run(Job),
}

struct Job {
    settings: Settings,
    audio: Receiver<Audio>,
    cancel: Arc<AtomicBool>,
    partial: Option<OnPartial>,
    /// Áudio que já chegou inteiro: usa trechos longos e não adianta nada.
    whole: bool,
    reply: Sender<Result<String>>,
}

enum Audio {
    Samples(Vec<f32>),
    End,
}

struct Settings {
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
                let result = worker.open(None);
                let failed = result.is_err();
                let _ = ready.send(result.map(|()| Arc::clone(&worker.status)));
                if !failed {
                    worker.serve(&inbox);
                }
            })
            .map_err(|_| Error::Internal)?;
        let status = opened.recv().map_err(|_| Error::Internal)??;
        Ok(Self {
            requests: Some(requests),
            worker: Some(worker),
            status,
        })
    }

    /// Aparelho em uso. Pode virar o processador se a placa falhar no meio do caminho.
    pub fn device(&self) -> Device {
        self.status.device().clone()
    }

    /// O modelo está na memória agora?
    pub fn is_loaded(&self) -> bool {
        self.status.loaded.load(Ordering::Relaxed)
    }

    /// Prepara a placa e faz uma primeira volta, para que o primeiro ditado não espere por isso.
    /// Bloqueia; chame numa thread.
    pub fn warm_up(&self) -> Result<Speed> {
        let (reply, answer) = mpsc::channel();
        self.send(Request::Warm(reply))?;
        answer.recv().map_err(|_| Error::Internal)?
    }

    /// Solta a memória do modelo já.
    pub fn unload(&self) {
        let _ = self.send(Request::Unload);
    }

    /// Começa um ditado. Volta na hora, mesmo que o modelo ainda precise ser carregado.
    pub fn start_stream(&self, d: &Dictation, partial: Option<OnPartial>) -> Result<Stream> {
        self.start(d, partial, false)
    }

    /// Transcreve um áudio inteiro, de 16 kHz mono e qualquer duração. Bloqueia.
    pub fn transcribe(&self, pcm: &[f32], d: &Dictation, cancel: &AtomicBool) -> Result<String> {
        let stream = self.start(d, None, true)?;
        stream.push(pcm);
        stream.finish(cancel)
    }

    fn start(&self, d: &Dictation, partial: Option<OnPartial>, whole: bool) -> Result<Stream> {
        let settings = Settings::new(d);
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
        let requests = self.requests.as_ref().ok_or(Error::Internal)?;
        requests.send(request).map_err(|_| Error::Internal)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // Fechar a fila encerra a thread; esperar por ela garante que a memória já foi solta.
        self.status.closing.store(true, Ordering::Relaxed);
        self.requests = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Um ditado em andamento. Soltar o valor sem `finish` cancela.
pub struct Stream {
    audio: Sender<Audio>,
    cancel: Arc<AtomicBool>,
    answer: Receiver<Result<String>>,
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
        let _ = self.0.send(Audio::Samples(pcm.to_vec()));
    }
}

struct Worker {
    path: PathBuf,
    options: Options,
    whisper: Option<Whisper>,
    status: Arc<Status>,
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
                closing: AtomicBool::new(false),
            }),
        }
    }

    /// Abre o modelo no primeiro aparelho que aceitar, pulando `broken`.
    fn open(&mut self, broken: Option<&Device>) -> Result<()> {
        self.close();
        let size = self.path.metadata().map_or(0, |m| m.len());
        let threads = match self.options.threads {
            0 => device::default_threads(),
            n => n,
        };
        let all = match self.options.device {
            // Sem perguntar pelas placas, o driver de vídeo nem é carregado.
            DeviceChoice::Cpu => vec![],
            _ => device::devices(),
        };
        for device in device::candidates(&self.options.device, all) {
            if Some(&device) == broken || !device.fits(size) {
                continue;
            }
            let whisper = Whisper::open(
                &self.path,
                device.index,
                threads,
                self.options.break_gpu_after,
            );
            if let Some(whisper) = whisper {
                self.whisper = Some(whisper);
                *self.status.device() = device;
                self.status.loaded.store(true, Ordering::Relaxed);
                return Ok(());
            }
        }
        Err(Error::BadModel)
    }

    fn close(&mut self) {
        self.whisper = None;
        self.status.loaded.store(false, Ordering::Relaxed);
    }

    fn serve(&mut self, inbox: &Receiver<Request>) {
        loop {
            let request = match self.options.idle_unload {
                Some(idle) if self.whisper.is_some() => match inbox.recv_timeout(idle) {
                    Err(RecvTimeoutError::Timeout) => {
                        self.close();
                        continue;
                    }
                    other => other.ok(),
                },
                _ => inbox.recv().ok(),
            };
            match request {
                None => return,
                Some(Request::Unload) => self.close(),
                Some(Request::Warm(reply)) => {
                    let _ = reply.send(self.warm());
                }
                Some(Request::Run(job)) => self.run(job),
            }
        }
    }

    fn ready(&mut self) -> Result<()> {
        match self.whisper {
            Some(_) => Ok(()),
            None => self.open(None),
        }
    }

    fn warm(&mut self) -> Result<Speed> {
        self.ready()?;
        loop {
            let whisper = self.whisper.as_mut().ok_or(Error::Internal)?;
            // A primeira volta compila os programas da placa; só a segunda mede.
            if whisper.warm().and_then(|_| whisper.warm()).is_ok() {
                let started = Instant::now();
                if whisper.warm().is_ok() {
                    let five_seconds = started.elapsed();
                    return Ok(Speed { five_seconds });
                }
            }
            self.give_up_on_device()?;
        }
    }

    /// A placa falhou com o modelo já aberto: passa para a próxima, ou para o processador.
    fn give_up_on_device(&mut self) -> Result<()> {
        let broken = self.status.device().clone();
        if broken.index.is_none() {
            return Err(Error::Internal);
        }
        self.options.device = DeviceChoice::Cpu;
        self.open(Some(&broken))
    }

    fn run(&mut self, job: Job) {
        let policy = if job.whole {
            Policy::WHOLE
        } else {
            Policy::default()
        };
        let mut live = Live {
            inbox: job.audio,
            cancel: job.cancel,
            status: Arc::clone(&self.status),
            audio: vec![],
            segmenter: Segmenter::new(policy),
            closed: VecDeque::new(),
            ended: false,
        };
        let mut dictated = Dictated {
            settings: job.settings,
            partial: job.partial,
            transcript: Transcript::default(),
            language: None,
            guess: None,
            shown: String::new(),
            looked: Instant::now(),
        };
        let result = self
            .ready()
            .and_then(|()| self.dictate(&mut live, &mut dictated, job.whole));
        let text = dictated.transcript.text();
        let _ = job.reply.send(match result {
            Ok(()) if text.is_empty() => Err(Error::NoSpeech),
            Ok(()) => Ok(text),
            Err(e) => Err(e),
        });
    }

    fn dictate(&mut self, live: &mut Live, out: &mut Dictated, whole: bool) -> Result<()> {
        loop {
            live.drain();
            if live.cancelled() {
                return Err(Error::Cancelled);
            }
            if let Some(span) = live.closed.pop_front() {
                self.commit(live, out, span)?;
                continue;
            }
            if live.ended {
                if let Some(span) = live.segmenter.open() {
                    self.commit(live, out, span)?;
                }
                return Ok(());
            }
            // Enquanto a pessoa volta a falar sobra tempo para reler o que ela já disse.
            let speaking = live.segmenter.open().is_some() && live.segmenter.quiet() == 0;
            if speaking && !whole {
                if let Some(reading) = out.transcript.revision() {
                    self.revise(live, out, &reading)?;
                    continue;
                }
            }
            let open = live.segmenter.open().filter(|_| !whole);
            if let Some(span) = open.filter(|&span| out.worth_a_guess(live, span)) {
                out.looked = Instant::now();
                let purpose = if live.segmenter.quiet() >= GUESS_AFTER {
                    Purpose::Guess(span)
                } else {
                    Purpose::Watch(span)
                };
                match self.read(live, out, &out.transcript.quick(span), purpose) {
                    Ok(done) => out.guess = Some((span, done)),
                    Err(Failure::Stopped) => {}
                    Err(Failure::Device) => self.give_up_on_device()?,
                }
                out.show();
                continue;
            }
            live.wait();
        }
    }

    /// Texto de um trecho fechado, aproveitando o palpite se ele já o cobria.
    fn commit(&mut self, live: &mut Live, out: &mut Dictated, span: Span) -> Result<()> {
        let done = match out.guess.take() {
            Some((guessed, done)) if guessed == span => done,
            _ => loop {
                match self.read(live, out, &out.transcript.quick(span), Purpose::Commit) {
                    Ok(done) => break done,
                    Err(Failure::Stopped) => return Err(Error::Cancelled),
                    Err(Failure::Device) => self.give_up_on_device()?,
                }
            },
        };
        if !done.text.is_empty() {
            out.language = done.language;
            out.transcript.add(span, done.text);
        }
        out.show();
        Ok(())
    }

    fn revise(&mut self, live: &mut Live, out: &mut Dictated, reading: &Reading) -> Result<()> {
        match self.read(live, out, reading, Purpose::Reread) {
            Ok(done) => out.transcript.revise(reading, done.text),
            Err(Failure::Stopped) if live.cancelled() => return Err(Error::Cancelled),
            Err(Failure::Stopped) => {}
            Err(Failure::Device) => self.give_up_on_device()?,
        }
        out.show();
        Ok(())
    }

    fn read(
        &mut self,
        live: &mut Live,
        out: &Dictated,
        reading: &Reading,
        purpose: Purpose,
    ) -> std::result::Result<Decoded, Failure> {
        let whisper = self.whisper.as_mut().ok_or(Failure::Device)?;
        let span = reading.span;
        let end = span.end.min(live.audio.len());
        let mut pcm = live.audio[span.start.min(end)..end].to_vec();
        pcm.resize(span.end - span.start, 0.0);
        let hint = Hint {
            words: &out.settings.words,
            before: &reading.before,
            languages: &out.settings.languages,
            language: out.language,
        };
        whisper.run(&pcm, &hint, &mut || {
            live.drain();
            // O que já não serve atrasaria o texto de verdade.
            live.cancelled()
                || match purpose {
                    Purpose::Commit => false,
                    Purpose::Guess(span) => live.next() != Some(span),
                    Purpose::Watch(span) => {
                        live.next() != Some(span) && (live.ended || !live.closed.is_empty())
                    }
                    Purpose::Reread => live.ended,
                }
        })
    }
}

/// Para que serve uma leitura, o que decide quando ela pode ser largada.
#[derive(Clone, Copy)]
enum Purpose {
    /// Trecho fechado: vai até o fim.
    Commit,
    /// Trecho em aberto, adiantado numa pausa: só vale se ninguém voltar a falar.
    Guess(Span),
    /// Trecho em aberto, só para mostrar o texto durante a fala.
    Watch(Span),
    /// Releitura do que já tem texto.
    Reread,
}

/// O lado do áudio de um ditado.
struct Live {
    inbox: Receiver<Audio>,
    cancel: Arc<AtomicBool>,
    status: Arc<Status>,
    audio: Vec<f32>,
    segmenter: Segmenter,
    closed: VecDeque<Span>,
    ended: bool,
}

impl Live {
    fn take(&mut self, audio: Audio) {
        match audio {
            Audio::Samples(pcm) if !self.ended => {
                self.closed.extend(self.segmenter.push(&pcm));
                self.audio.extend_from_slice(&pcm);
            }
            Audio::Samples(_) => {}
            Audio::End => self.ended = true,
        }
    }

    fn drain(&mut self) {
        while !self.ended {
            match self.inbox.try_recv() {
                Ok(audio) => self.take(audio),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.ended = true,
            }
        }
    }

    fn wait(&mut self) {
        match self.inbox.recv_timeout(POLL) {
            Ok(audio) => self.take(audio),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => self.ended = true,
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
    shown: String,
    looked: Instant,
}

impl Dictated {
    fn worth_a_guess(&self, live: &Live, span: Span) -> bool {
        if self.guess.as_ref().is_some_and(|g| g.0 == span) {
            return false;
        }
        let paused = live.segmenter.quiet() >= GUESS_AFTER;
        let watching = self.partial.is_some()
            && self.looked.elapsed() >= PARTIAL_EVERY
            && span.end - span.start >= RATE;
        paused || watching
    }

    fn show(&mut self) {
        let Some(partial) = &mut self.partial else {
            return;
        };
        let mut text = self.transcript.text();
        if let Some((_, done)) = &self.guess {
            text::join(&mut text, &done.text);
        }
        if text != self.shown {
            partial(&text);
            self.shown = text;
        }
    }
}
