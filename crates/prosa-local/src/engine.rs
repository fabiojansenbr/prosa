//! O modelo residente e a transcrição enquanto a pessoa fala.
//!
//! Uma thread só cuida do modelo. Quem grava apenas entrega áudio numa fila, sem esperar por nada.
use crate::{
    decode::{Decoded, Failure, Hint, Whisper},
    device::{self, Device, DeviceChoice},
    ffi,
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
/// Uma leitura mais demorada que isto atrasa as outras: só se faz a que não dá para evitar.
const SLOW: Duration = Duration::from_millis(1_000);
/// Demora no fim do ditado que vai para o registro, com o que o motor fez nela.
const NOTABLE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub device: DeviceChoice,
    /// Zero escolhe pelo processador.
    pub threads: usize,
    /// Solta a memória do modelo depois deste tempo sem uso. Ele volta sozinho no ditado seguinte.
    pub idle_unload: Option<Duration>,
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
    requests: Option<Sender<Request>>,
    worker: Option<JoinHandle<()>>,
    status: Arc<Status>,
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

    /// O processador está fazendo o trabalho de uma placa que falhou ou ficou sem memória? O motor
    /// tenta a placa de novo sozinho; até lá, um modelo pesado fica lento, e vale avisar a pessoa.
    pub fn is_fallback(&self) -> bool {
        self.status.fallback.load(Ordering::Relaxed)
    }

    /// O modelo está na memória agora?
    pub fn is_loaded(&self) -> bool {
        let alive = self.worker.as_ref().is_some_and(|w| !w.is_finished());
        alive && self.status.loaded.load(Ordering::Relaxed)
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
        let settings = Settings {
            full_window: true,
            ..Settings::new(d)
        };
        let stream = self.start(settings, None, true)?;
        stream.push(pcm);
        stream.finish(cancel)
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
    /// Quando tentar de novo a placa que falhou, e quantas vezes isso já foi marcado.
    retry_at: Option<Instant>,
    retries: u32,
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
        if self.candidates().first().is_some_and(|d| self.fits(d)) {
            // A primeira volta prepara a placa, para o próximo ditado não esperar por isso.
            let _ = self.open().and_then(|()| self.warm());
        } else {
            self.rest_card();
        }
    }

    fn serve(&mut self, inbox: &Receiver<Request>) {
        let mut used = Instant::now();
        loop {
            let open = self.whisper.is_some();
            let idle = self.options.idle_unload.map(|idle| used + idle);
            let next = [idle, self.retry_at].into_iter().flatten().min();
            let request = match next.filter(|_| open) {
                Some(at) => {
                    match inbox.recv_timeout(at.saturating_duration_since(Instant::now())) {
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
            self.guard(|worker| match request {
                Request::Unload => worker.close(),
                Request::Warm(reply) => {
                    let _ = reply.send(worker.warm());
                }
                Request::Run(job) => worker.run(job),
            });
            used = Instant::now();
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
        whisper.is_some_and(|w| w.estimate(span.end - span.start) > SLOW)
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
        // No máximo um terço do tempo, para não esquentar o computador à toa.
        let rest = GUESS_EVERY.max(whisper.estimate(long) * 2);
        let due = out.looked.elapsed() >= rest && long >= RATE && !self.is_slow(span);
        live.segmenter.quiet() >= GUESS_AFTER || due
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
            Ok(done) => out.transcript.revise(&reading, &done.text),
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
            patience: match purpose {
                Purpose::Reread { whole: true } | Purpose::Commit { whole: true } => Duration::MAX,
                _ if live.ended.is_none() => SLOW * 2,
                _ => SLOW,
            },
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
        while self.ended.is_none() {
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
}

impl Dictated {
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
