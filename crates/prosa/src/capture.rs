//! Captura do microfone, aberta só durante a gravação. O áudio já fica em 16 kHz mono.
use crate::app::lock;
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    ErrorKind, FromSample, SampleFormat, SizedSample, I24, U24,
};
use prosa_core::{
    audio::{self, Resampler, TARGET_RATE},
    Error, Result,
};
use prosa_i18n::t;
use prosa_local::Feeder;
use serde::Serialize;
use std::{
    collections::VecDeque,
    env, fs,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc, Arc, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};

/// Modo de teste: um arquivo WAV toma o lugar do microfone, em tempo real.
const TEST_WAV: &str = "PROSA_TEST_WAV";

#[cfg(feature = "ensaio-microfones")]
pub mod ensaio;
pub(crate) mod gain;
use gain::LiveGain;

/// Blocos de 50 ms: curtos para o texto acompanhar a fala, longos para não falhar com a máquina cheia.
const BLOCKS_PER_SECOND: u32 = 20;

/// Prazo do teste em Ajustes e limiar para avisar sobre áudio perdido ao abrir.
const OPENING: Duration = Duration::from_millis(500);
/// Sem nenhum som depois disto, o microfone não vai responder.
const SILENT: Duration = Duration::from_secs(5);
/// Quanto esperar por um bloco. Se o sistema recusar blocos curtos, os do PipeWire podem ter 2 s.
const QUIET: Duration = Duration::from_millis(2500);
/// Pausa que separa um bloco de um monte deles entregue de uma vez, depois de um tranco.
const LULL: Duration = Duration::from_millis(8);
/// A mesma pausa enquanto só chegou o primeiro monte: ele pode vir em partes.
const FIRST_LULL: Duration = Duration::from_millis(80);
/// Atraso do aparelho que se aceita como verdadeiro. O tranco do sistema não entra aqui.
const LATENCY: Duration = Duration::from_millis(300);

fn seconds(samples: usize) -> Duration {
    Duration::from_secs_f64(samples as f64 / f64::from(TARGET_RATE))
}

/// Diz em que instante cada amostra foi dita, pela contagem de amostras. A hora de chegada não
/// serve: com a máquina cheia, um bloco pode chegar bem depois de gravado.
#[derive(Default)]
struct Clock {
    /// Chegada de cada bloco recente, o instante da amostra zero segundo ele e o atraso que o
    /// aparelho declarou.
    recent: VecDeque<(Instant, Instant, Duration)>,
    /// O menor atraso recente é o mais próximo da verdade.
    zero: Option<Instant>,
    /// Som que o sistema descartou: depois disso, a contagem fica para trás de vez.
    lost: Duration,
}

impl Clock {
    /// Um atraso maior que isto, que não se desfaz em `WINDOW`, é som perdido.
    const STEP: Duration = Duration::from_millis(40);
    const WINDOW: Duration = Duration::from_secs(4);
    /// O menor trecho de blocos que diz alguma coisa: um monte entregue de uma vez não diz.
    const SPAN: Duration = Duration::from_millis(200);

    /// Devolve se o bloco de `len` amostras, que termina em `end`, chegou no ritmo da fala.
    fn arrived(&mut self, len: usize, end: usize, at: Instant, latency: Duration) -> bool {
        let pace = self.last().is_some_and(|last| {
            let (gap, len) = (at.saturating_duration_since(last), seconds(len));
            gap >= len / 2 && gap <= len * 3 / 2
        });
        let zero = at.checked_sub(seconds(end)).unwrap_or(at);
        // No PulseAudio o primeiro bloco chega antes de o atraso ser medido.
        let latency = if self.zero.is_some() {
            latency
        } else {
            LATENCY
        };
        self.recent.push_back((at, zero, latency));
        while self
            .recent
            .front()
            .is_some_and(|(t, ..)| at.saturating_duration_since(*t) > Self::WINDOW)
        {
            self.recent.pop_front();
        }
        let now = self.recent.iter().map(|(_, z, _)| *z).min().unwrap_or(zero);
        // Para menos vale na hora: nada chega antes de ser dito.
        if self.zero.is_none_or(|before| now <= before) || self.spans(self.recent.len(), 2) {
            self.moved(now);
        }
        pace
    }

    /// Os últimos `n` blocos são ao menos `least` e cobrem `SPAN`?
    fn spans(&self, n: usize, least: usize) -> bool {
        let mut last = self.recent.iter().rev().take(n).map(|(at, ..)| *at);
        let end = last.next();
        let start = last.next_back();
        n >= least
            && matches!((start, end), (Some(a), Some(b)) if b.saturating_duration_since(a) >= Self::SPAN)
    }

    fn moved(&mut self, now: Instant) {
        if let Some(before) = self.zero {
            let (late, early) = (
                now.saturating_duration_since(before),
                before.saturating_duration_since(now),
            );
            if late > Self::STEP {
                self.lost += late;
            } else if early > Self::STEP {
                self.lost = self.lost.saturating_sub(early);
            }
        }
        self.zero = Some(now);
    }

    /// A fala acabou e não dá para esperar `WINDOW`: se os últimos blocos vêm todos com o mesmo
    /// atraso, no ritmo da fala, o que falta não está a caminho.
    fn trust_the_last(&mut self) {
        let Some(&(_, last, _)) = self.recent.back() else {
            return;
        };
        let (mut low, mut high, mut run) = (last, last, 0);
        for (_, zero, _) in self.recent.iter().rev() {
            let (l, h) = (low.min(*zero), high.max(*zero));
            if h.saturating_duration_since(l) > Self::STEP {
                break;
            }
            (low, high, run) = (l, h, run + 1);
        }
        let late = self
            .zero
            .is_some_and(|z| low.saturating_duration_since(z) > Self::STEP);
        if late && self.spans(run, 3) {
            self.recent.drain(..self.recent.len() - run);
            self.moved(low);
        }
    }

    /// Quantas amostras cabem até `at`.
    fn position(&self, at: Instant) -> Option<usize> {
        let elapsed = at.saturating_duration_since(self.zero?);
        Some((elapsed.as_secs_f64() * f64::from(TARGET_RATE)) as usize)
    }

    fn last(&self) -> Option<Instant> {
        self.recent.back().map(|(at, ..)| *at)
    }

    /// O menor atraso recente que o aparelho declarou entre ouvir e entregar.
    fn latency(&self) -> Duration {
        let known = self.recent.iter().filter(|_| self.recent.len() > 1);
        let least = known.map(|(.., l)| *l).min().unwrap_or_default();
        least.min(LATENCY)
    }

    /// Deixa passar mais dois blocos, ao menos 50 ms, se a entrega é previsível.
    /// Uma pausa na entrega pode parecer silêncio mesmo com voz a caminho.
    fn short_tail(&self, stopped: Instant) -> Option<Duration> {
        const JITTER: Duration = Duration::from_millis(8);
        const LOW_LATENCY: Duration = Duration::from_millis(20);
        const BLOCK: Duration = Duration::from_millis(50);
        let (last, zero) = (self.last()?, self.zero?);
        let age = stopped.checked_duration_since(last)?;
        let mut previous: Option<Instant> = None;
        let (mut shortest, mut longest) = (Duration::MAX, Duration::ZERO);
        for &(at, origin, latency) in self.recent.iter().rev() {
            // O ritmo dos callbacks e o avanço das amostras devem concordar.
            if latency > LOW_LATENCY || origin.saturating_duration_since(zero) > JITTER {
                return None;
            }
            if let Some(newer) = previous {
                let gap = newer.checked_duration_since(at)?;
                shortest = shortest.min(gap);
                longest = longest.max(gap);
                if gap.is_zero() || longest > BLOCK + JITTER || longest - shortest > JITTER {
                    return None;
                }
            }
            if last.duration_since(at) >= Self::SPAN {
                return (age <= longest + JITTER && self.lost.is_zero())
                    .then_some((longest * 2).max(BLOCK));
            }
            previous = Some(at);
        }
        None
    }

    /// Quanto o microfone demorou a ouvir a primeira amostra.
    fn opening(&self, started: Instant) -> Duration {
        self.zero.map_or(Duration::ZERO, |zero| {
            zero.saturating_duration_since(started)
                .saturating_sub(self.lost + self.latency())
        })
    }
}

/// O que já foi gravado e quem mais precisa ouvir.
#[derive(Default)]
struct Heard {
    pcm: Vec<f32>,
    /// Primeira posição após a última amostra substituída por zero.
    valid_from: usize,
    feeder: Option<(Feeder, LiveGain)>,
    /// A abertura e a ligação do motor podem acontecer em qualquer ordem.
    /// Só o ganho de um perfil depende da confirmação da entrada escolhida.
    profiled: bool,
    input_matches: Option<bool>,
    /// Quanto de `pcm` quem transcreve já recebeu: isso não volta atrás.
    fed: usize,
    clock: Clock,
    /// Quanto de `pcm` chegou antes de a fala acabar: foi dito a tempo, sem dúvida nenhuma.
    sure: usize,
    /// Até onde vai a fala. O que for dito depois não entra.
    until: Option<Instant>,
    /// Voltar ao fim normal se o silêncio ou a regularidade não se confirmarem.
    fallback: Option<Instant>,
    closed: bool,
}

impl Heard {
    // Mais conservador que o limiar de voz: até um pico isolado retém a margem.
    fn quiet_since(&self, from: usize) -> bool {
        from >= self.valid_from && self.pcm[from..].iter().all(|s| s.abs() < 0.001)
    }

    /// Onde a fala acaba, em amostras.
    fn end(&self) -> Option<usize> {
        let end = self.clock.position(self.until? + self.clock.latency());
        end.map(|end| end.max(self.sure))
    }

    fn select_input(&mut self, requested: &str, found: bool) {
        self.input_matches
            .get_or_insert(requested.is_empty() || found);
    }

    fn gain_enabled(&self) -> bool {
        !self.profiled || self.input_matches == Some(true)
    }

    fn feed(&mut self) {
        let enabled = self.gain_enabled();
        if let Some((feeder, gain)) = &mut self.feeder {
            let pcm = &self.pcm[self.fed..];
            // O reforço só chega ao motor. A gravação permanece intacta.
            if enabled {
                feeder.push_owned(gain.apply(pcm).into_owned());
            } else {
                feeder.push(pcm);
            }
            self.fed = self.pcm.len();
        }
    }

    /// Encerra, se a fala já chegou inteira.
    fn close_if_whole(&mut self) {
        if !self.closed && self.end().is_some_and(|end| end <= self.pcm.len()) {
            self.close();
        }
    }

    fn close(&mut self) {
        if let Some(end) = self.end() {
            self.pcm.truncate(end.max(self.fed));
        }
        self.feed();
        self.feeder = None;
        self.closed = true;
    }
}

#[derive(Default)]
struct Shared {
    #[cfg(feature = "ensaio-microfones")]
    reference: Option<Arc<Shared>>,
    #[cfg(feature = "ensaio-microfones")]
    near_limit: AtomicU32,
    samples: Mutex<Heard>,
    level: AtomicU32,
    broken: AtomicBool,
    /// Por que o microfone não abriu.
    refused: Mutex<Option<Error>>,
}

impl Shared {
    fn samples(&self) -> MutexGuard<'_, Heard> {
        lock(&self.samples)
    }

    /// `latency`: quanto o aparelho diz que o som demorou até aqui.
    fn push(&self, resampler: &mut Resampler, mono: &[f32], at: Instant, latency: Duration) {
        let mut heard = self.samples();
        if heard.closed {
            return;
        }
        let before = heard.pcm.len();
        resampler.push(mono, &mut heard.pcm);
        let Heard {
            pcm, valid_from, ..
        } = &mut *heard;
        for (index, sample) in pcm[before..].iter_mut().enumerate() {
            if !sample.is_finite() {
                *sample = 0.0;
                *valid_from = before + index + 1;
            }
        }
        self.level.store(
            audio::rms(&heard.pcm[before..]).to_bits(),
            Ordering::Relaxed,
        );
        let end = heard.pcm.len();
        let pace = heard.clock.arrived(end - before, end, at, latency);
        if heard.fallback.is_some()
            && (!pace || !heard.quiet_since(before) || heard.clock.short_tail(at).is_none())
        {
            heard.until = heard.fallback.take();
        }
        if heard.until.is_none_or(|until| at <= until) {
            heard.sure = end;
        }
        let Some(until) = heard.until else {
            heard.feed();
            return;
        };
        // Daqui em diante quem transcreve espera o fim certo, para não ouvir o que ficou de fora.
        if at >= until {
            heard.clock.trust_the_last();
        }
        // No meio de um monte de blocos atrasados ainda não se sabe onde a fala acaba.
        if pace {
            heard.close_if_whole();
        }
    }

    /// Espera a fala chegar inteira até o instante pedido em `until`. Um microfone que parou não
    /// pode prender o ditado: sem blocos novos por `quiet`, desiste.
    fn settle(&self, quiet: Duration) {
        let began = Instant::now();
        loop {
            {
                let mut heard = self.samples();
                let last = heard.clock.last();
                let lull = if heard.clock.spans(heard.clock.recent.len(), 2) {
                    LULL
                } else {
                    FIRST_LULL
                };
                if last.is_some_and(|t| t.elapsed() >= lull) || began.elapsed() > quiet / 2 {
                    heard.close_if_whole();
                }
                let last = last.map_or(began, |t| t.max(began));
                if heard.closed || last.elapsed() > quiet || began.elapsed() > quiet * 2 {
                    return;
                }
            }
            if self.broken.load(Ordering::Relaxed) || lock(&self.refused).is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(3));
        }
    }
}

/// Liga à gravação quem transcreve enquanto a pessoa fala.
pub struct Tap(Arc<Shared>);

impl Tap {
    /// Entrega o que já foi gravado e, daí em diante, cada bloco novo. O modelo pode ter demorado a
    /// abrir: nada do começo se perde, nem se a gravação já acabou.
    pub fn attach(self, feeder: Feeder, gain: f32) {
        let mut heard = self.0.samples();
        (heard.feeder, heard.fed) = (Some((feeder, LiveGain::new(gain))), 0);
        if heard.closed {
            heard.feed();
            heard.feeder = None;
        } else if heard.until.is_none() {
            heard.feed();
        }
    }

    /// Espera o microfone entregar o primeiro som. `false` se isso não vai acontecer.
    pub fn wait_open(&self, cancel: &AtomicBool) -> bool {
        let began = Instant::now();
        loop {
            let heard = self.0.samples();
            // Antes de tudo: o motor conta com o aviso se o microfone já abriu.
            if heard.clock.last().is_some() {
                return true;
            }
            if cancel.load(Ordering::Relaxed)
                || began.elapsed() > SILENT
                || heard.closed
                || lock(&self.0.refused).is_some()
            {
                return false;
            }
            drop(heard);
            thread::sleep(Duration::from_millis(3));
        }
    }
}

/// O microfone, que abre e fecha fora do motor: o serviço de áudio pode não responder.
#[derive(Default)]
struct Slot {
    stream: Option<cpal::Stream>,
    closed: bool,
}

enum Source {
    Microphone(Arc<Mutex<Slot>>),
    File(Arc<AtomicBool>),
}

impl Drop for Source {
    fn drop(&mut self) {
        match self {
            Self::File(stop) => stop.store(true, Ordering::Relaxed),
            Self::Microphone(slot) => {
                let mut slot = lock(slot);
                slot.closed = true;
                if let Some(stream) = slot.stream.take() {
                    let _ = thread::Builder::new().spawn(move || drop(stream));
                }
            }
        }
    }
}

/// O que ficou de uma gravação encerrada.
pub struct Take {
    pub opening: Duration,
    pub samples: Vec<f32>,
    /// Fala que não chegou: o sistema descartou ou o microfone parou antes da hora.
    pub lost: Duration,
    /// O microfone nunca entregou som.
    pub refused: Option<Error>,
}

pub struct Capture {
    source: Source,
    shared: Arc<Shared>,
    started: Instant,
}

impl Capture {
    /// O atalho não espera pelo serviço de áudio para mostrar a cápsula. O motor
    /// consulta `opened` e `refused` a cada batida, inclusive durante a abertura.
    pub fn start(microphone: &str) -> Result<Self> {
        Self::start_with_timeout(microphone, Duration::ZERO)
    }

    /// Em Ajustes, devolve erros de abertura ao próprio botão de teste.
    pub fn test(microphone: &str) -> Result<Self> {
        Self::start_with_timeout(microphone, OPENING)
    }

    fn start_with_timeout(microphone: &str, patience: Duration) -> Result<Self> {
        let shared = Arc::<Shared>::default();
        let started = Instant::now();
        let source = match env::var_os(TEST_WAV) {
            Some(path) => {
                let samples = fs::read(path)
                    .ok()
                    .and_then(|wav| audio::decode_wav(&wav))
                    .ok_or_else(|| Error::Microphone(format!("{TEST_WAV} não é um WAV PCM")))?;
                play_file(samples, Arc::clone(&shared))
            }
            None => {
                let (id, heard) = (microphone.to_owned(), Arc::clone(&shared));
                Source::Microphone(connect(&shared, patience, move || open(&id, &heard))?)
            }
        };
        Ok(Self {
            source,
            shared,
            started,
        })
    }

    /// Volume do último bloco recebido.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }

    /// O microfone foi desconectado ou o sistema fechou a captura.
    pub fn broken(&self) -> bool {
        self.shared.broken.load(Ordering::Relaxed)
    }

    /// Já chegou algum som, nem que seja silêncio.
    pub fn opened(&self) -> bool {
        self.shared.samples().clock.last().is_some()
    }

    /// O microfone não abriu, ou abriu e não entrega nada.
    pub fn refused(&self) -> Option<Error> {
        let why = lock(&self.shared.refused).clone();
        why.or_else(|| (!self.opened() && self.started.elapsed() > SILENT).then(no_answer))
    }

    pub fn tap(&self) -> Tap {
        Tap(Arc::clone(&self.shared))
    }

    pub fn live_tap(&self, profiled: bool) -> Tap {
        self.shared.samples().profiled = profiled;
        self.tap()
    }

    /// Se a tecla subir antes de identificar a entrada, manter o ganho
    /// neutro até o fim e não treinar um perfil com a entrada incerta.
    pub fn confirm_input(&self) -> bool {
        *self.shared.samples().input_matches.get_or_insert(false)
    }

    /// Só encurta a margem com 200 ms de silêncio recente. A latência do
    /// aparelho continua sendo compensada uma única vez, em `Heard::end`.
    pub fn end_at(&self, stopped: Instant, tail: Duration) {
        let mut heard = self.shared.samples();
        let quiet = TARGET_RATE as usize / 5;
        let normal = stopped + tail;
        heard.until = Some(normal);
        if !self.broken() && heard.pcm.len() >= quiet && heard.quiet_since(heard.pcm.len() - quiet)
        {
            if let Some(wait) = heard.clock.short_tail(stopped).filter(|wait| *wait < tail) {
                heard.until = Some(stopped + wait);
                heard.fallback = Some(normal);
            }
        }
    }

    /// Só feche o microfone depois disto, ou o fim da fala se perde.
    pub fn settle(&self) {
        self.shared.settle(QUIET);
    }

    pub fn finish(self) -> Take {
        drop(self.source);
        let mut heard = self.shared.samples();
        let mut lost = heard.clock.lost;
        let mut mute = heard.clock.last().is_none().then(no_answer);
        if !heard.closed {
            let missing = heard.end().unwrap_or(0).saturating_sub(heard.pcm.len());
            lost += seconds(missing);
            heard.close();
        }
        let opening = heard.clock.opening(self.started);
        if opening > OPENING {
            // Quem não esperou o aviso já estava falando quando o microfone abriu.
            let first = &heard.pcm[..heard.pcm.len().min(TARGET_RATE as usize / 5)];
            if audio::speech(first, false).is_some() {
                lost += opening;
            }
            if heard.pcm.is_empty() {
                mute = Some(Error::Microphone(
                    t!("ele demorou a abrir; espere o aviso sonoro para falar").into(),
                ));
            }
        }
        let refused = lock(&self.shared.refused).take();
        Take {
            // Quem ainda vai ligar um ouvinte precisa do áudio; por isso ele não sai daqui.
            samples: heard.pcm.clone(),
            opening,
            lost,
            refused: refused.or(mute),
        }
    }
}

fn no_answer() -> Error {
    Error::Microphone(t!("ele não respondeu; reconecte-o ou escolha outro em Ajustes").into())
}

/// Abre o microfone noutra thread e espera por ela até `patience`.
fn connect(
    shared: &Arc<Shared>,
    patience: Duration,
    open: impl FnOnce() -> std::result::Result<cpal::Stream, cpal::Error> + Send + 'static,
) -> Result<Arc<Mutex<Slot>>> {
    let slot = Arc::<Mutex<Slot>>::default();
    let (tell, opened) = mpsc::channel();
    let (ours, status) = (Arc::clone(&slot), Arc::clone(shared));
    thread::spawn(move || {
        let result = open().map_err(explain).map(|stream| {
            let mut slot = lock(&ours);
            // Quem pediu já desistiu: `stream` fecha ao sair daqui.
            if !slot.closed {
                slot.stream = Some(stream);
            }
        });
        if let Err(e) = &result {
            *lock(&status.refused) = Some(e.clone());
        }
        let _ = tell.send(result);
    });
    if patience.is_zero() {
        return Ok(slot);
    }
    match opened.recv_timeout(patience) {
        Ok(Err(e)) => Err(e),
        _ => Ok(slot),
    }
}

/// O texto do sistema vem em inglês e cheio de códigos: fica só no terminal, para diagnóstico.
fn explain(e: cpal::Error) -> Error {
    eprintln!("prosa: microfone: {e}");
    Error::Microphone(reason(e.kind()).into())
}

fn reason(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::DeviceNotAvailable => t!("nenhum está conectado"),
        ErrorKind::DeviceBusy => t!("outro programa está usando"),
        ErrorKind::PermissionDenied => t!("falta a permissão do sistema"),
        ErrorKind::HostUnavailable => t!("o serviço de áudio não está rodando"),
        ErrorKind::UnsupportedConfig => {
            t!("o Prosa não entende o formato de som dele; escolha outro em Ajustes")
        }
        _ => t!("o sistema não conseguiu abrir; reconecte-o ou escolha outro em Ajustes"),
    }
}

/// Conexão com o serviço de som, uma para a vida toda. No PulseAudio e no PipeWire, a biblioteca só
/// encerra uma conexão quando o servidor manda algo, e cada consulta deixaria uma thread, três
/// descritores e um cliente abertos.
pub struct Sound(Mutex<Option<Arc<cpal::Host>>>);

impl Sound {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    pub fn host(&self) -> Arc<cpal::Host> {
        let kept = lock(&self.0).clone();
        // O serviço pode ter reiniciado desde a última vez.
        if let Some(host) = kept.filter(|host| host.devices().is_ok()) {
            return host;
        }
        let host = Arc::new(cpal::default_host());
        // Sem o PulseAudio vale o ALSA, mas só até ele aparecer.
        #[cfg(target_os = "linux")]
        let keep = host.id() == cpal::HostId::PulseAudio;
        #[cfg(not(target_os = "linux"))]
        let keep = false;
        *lock(&self.0) = keep.then(|| Arc::clone(&host));
        host
    }
}

pub(crate) static INPUT: Sound = Sound::new();

fn open(microphone: &str, shared: &Arc<Shared>) -> std::result::Result<cpal::Stream, cpal::Error> {
    let host = INPUT.host();
    let chosen = microphone
        .parse()
        .ok()
        .and_then(|id| host.device_by_id(&id));
    shared.samples().select_input(microphone, chosen.is_some());
    #[cfg(feature = "ensaio-microfones")]
    if shared.reference.is_some() && chosen.is_none() {
        // No ensaio, nunca abrir outra entrada que não seja a escolhida.
        return Err(ErrorKind::DeviceNotAvailable.into());
    }
    let device = chosen
        .or_else(|| host.default_input_device())
        .ok_or(ErrorKind::DeviceNotAvailable)?;
    let config = device.default_input_config()?;
    let (format, config) = (config.sample_format(), config.config());
    // No Linux o servidor de som converte: pedir sempre o mesmo formato serve para todo microfone.
    let formats = match cfg!(target_os = "linux") {
        true => vec![SampleFormat::F32, format],
        false => vec![format],
    };
    // No Linux, sem pedir, o PipeWire pode entregar o som de 2 em 2 segundos.
    let short = cpal::StreamConfig {
        buffer_size: cpal::BufferSize::Fixed(config.sample_rate / BLOCKS_PER_SECOND),
        ..config
    };
    let sizes = match cfg!(target_os = "linux") {
        true => vec![short, config],
        false => vec![config],
    };
    let mut opened = Err(ErrorKind::UnsupportedConfig.into());
    for (format, config) in formats
        .iter()
        .flat_map(|format| sizes.iter().map(move |size| (*format, *size)))
    {
        opened = listen_as(format, &device, config, shared);
        // Um servidor que não responde não vai responder a outro pedido.
        let gone = |e: &cpal::Error| e.kind() == ErrorKind::DeviceNotAvailable;
        if opened.as_ref().err().is_none_or(gone) {
            break;
        }
        if let Err(e) = &opened {
            eprintln!("prosa: microfone em {format}, {config:?}: {e}");
        }
    }
    let stream = opened?;
    stream.play()?;
    Ok(stream)
}

fn listen_as(
    format: SampleFormat,
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: &Arc<Shared>,
) -> std::result::Result<cpal::Stream, cpal::Error> {
    fn plain<T>(sample: T) -> f32
    where
        f32: FromSample<T>,
    {
        f32::from_sample_(sample)
    }
    match format {
        SampleFormat::I8 => listen(device, config, shared, plain::<i8>),
        SampleFormat::I16 => listen(device, config, shared, plain::<i16>),
        SampleFormat::I24 => listen(device, config, shared, from_i24),
        SampleFormat::I32 => listen(device, config, shared, plain::<i32>),
        SampleFormat::I64 => listen(device, config, shared, plain::<i64>),
        SampleFormat::U8 => listen(device, config, shared, plain::<u8>),
        SampleFormat::U16 => listen(device, config, shared, plain::<u16>),
        SampleFormat::U24 => listen(device, config, shared, from_u24),
        SampleFormat::U32 => listen(device, config, shared, plain::<u32>),
        SampleFormat::U64 => listen(device, config, shared, plain::<u64>),
        SampleFormat::F32 => listen(device, config, shared, plain::<f32>),
        SampleFormat::F64 => listen(device, config, shared, plain::<f64>),
        _ => Err(ErrorKind::UnsupportedConfig.into()),
    }
}

/// São 24 bits guardados em 32, e o sistema pode deixar lixo ou zero nos oito de cima, onde
/// estaria o sinal.
fn from_i24(sample: I24) -> f32 {
    (sample.inner() << 8) as f32 / 2_147_483_648.0
}

fn from_u24(sample: U24) -> f32 {
    ((sample.inner() & 0xff_ffff) - 0x80_0000) as f32 / 8_388_608.0
}

fn listen<T: SizedSample + 'static>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: &Arc<Shared>,
    convert: fn(T) -> f32,
) -> std::result::Result<cpal::Stream, cpal::Error> {
    let (rate, channels) = (config.sample_rate, config.channels);
    let mut resampler = Resampler::new(rate);
    let (audio, status) = (Arc::clone(shared), Arc::clone(shared));
    #[cfg(feature = "ensaio-microfones")]
    let mut reference = shared
        .reference
        .as_ref()
        .map(|r| (Arc::clone(r), Resampler::new(rate)));
    device.build_input_stream(
        config,
        move |data: &[T], info| {
            let at = Instant::now();
            // `capture` é o instante da primeira amostra; o que passa da duração do bloco é atraso.
            let (stamp, frames) = (info.timestamp(), data.len() / usize::from(channels.max(1)));
            let spoken = Duration::from_secs_f64(frames as f64 / f64::from(rate));
            let latency = (stamp.callback - stamp.capture).saturating_sub(spoken);
            let samples: Vec<f32> = data.iter().map(|s| convert(*s)).collect();
            #[cfg(feature = "ensaio-microfones")]
            if reference.is_some() {
                audio
                    .near_limit
                    .fetch_add(ensaio::near_limit(&samples), Ordering::Relaxed);
            }
            let mono = audio::to_mono(&samples, channels);
            audio.push(&mut resampler, &mono, at, latency);
            #[cfg(feature = "ensaio-microfones")]
            if let Some((control, rate)) = &mut reference {
                control.push(rate, &mono, at, latency);
            }
        },
        move |e| {
            #[cfg(feature = "ensaio-microfones")]
            if status.reference.is_some()
                && matches!(e.kind(), ErrorKind::Xrun | ErrorKind::DeviceChanged)
            {
                status.broken.store(true, Ordering::Relaxed);
                return;
            }
            let harmless = matches!(
                e.kind(),
                ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
            );
            if !harmless {
                status.broken.store(true, Ordering::Relaxed);
            }
        },
        Some(Duration::from_secs(3)),
    )
}

fn play_file(samples: Vec<f32>, shared: Arc<Shared>) -> Source {
    const STEP: usize = TARGET_RATE as usize / 50;
    shared.samples().select_input("", true);
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    thread::spawn(move || {
        let started = Instant::now();
        let mut resampler = Resampler::new(TARGET_RATE);
        for i in 0.. {
            thread::sleep((Duration::from_millis(20) * i).saturating_sub(started.elapsed()));
            if stopped.load(Ordering::Relaxed) {
                break;
            }
            // Depois do fim do arquivo vem silêncio, como num microfone.
            let at = (i as usize * STEP).min(samples.len());
            let mut block = samples[at..(at + STEP).min(samples.len())].to_vec();
            block.resize(STEP, 0.0);
            shared.push(&mut resampler, &block, Instant::now(), Duration::ZERO);
        }
    });
    Source::File(stop)
}

#[derive(Debug, Serialize)]
pub struct Microphone {
    pub id: String,
    pub name: String,
}

pub fn microphones() -> Result<Vec<Microphone>> {
    let devices = INPUT.host().input_devices().map_err(explain)?;
    Ok(devices
        .filter_map(|d| {
            Some(Microphone {
                id: d.id().ok()?.to_string(),
                name: d.description().ok()?.name().to_owned(),
            })
        })
        // Saídas de som também aparecem como entradas no PulseAudio.
        .filter(|m| !m.id.ends_with(".monitor"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: usize = 800; // 50 ms

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Fala de volume `value` gravada até `end` amostras, que chega em `at`.
    fn block(shared: &Shared, value: f32, len: usize, at: Instant) {
        let mut rate = Resampler::new(TARGET_RATE);
        shared.push(&mut rate, &vec![value; len], at, Duration::ZERO);
    }

    fn take(shared: Arc<Shared>) -> Take {
        finished(shared, Instant::now())
    }

    fn finished(shared: Arc<Shared>, started: Instant) -> Take {
        let source = Source::File(Arc::default());
        Capture {
            source,
            shared,
            started,
        }
        .finish()
    }

    #[test]
    fn ignora_amostras_invalidas_e_blocos_depois_do_fim() {
        let shared = Shared::default();
        let mut rate = Resampler::new(TARGET_RATE);
        let odd = [0.2, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.5];
        shared.push(&mut rate, &odd, Instant::now(), Duration::ZERO);
        shared.samples().closed = true;
        shared.push(&mut rate, &[0.7], Instant::now(), Duration::ZERO);
        assert_eq!(shared.samples().pcm, [0.2, 0.0, 0.0, 0.0, -0.5]);
        assert!(f32::from_bits(shared.level.load(Ordering::Relaxed)).is_finite());
    }

    fn microphone(started: Instant) -> Capture {
        Capture {
            source: Source::File(Arc::default()),
            shared: Arc::default(),
            started,
        }
    }

    #[test]
    fn zeros_de_amostras_invalidas_nao_confirmam_silencio() {
        for (invalid_ms, tail_ms, expected_ms) in [
            (300, 150, 550), // 200 ms válidos depois da falha
            (310, 150, 650), // falha ainda na janela de silêncio
            (490, 220, 720), // preservar também a margem aprendida
            (530, 150, 650), // falha depois de soltar o atalho
        ] {
            let start = Instant::now();
            let capture = microphone(start);
            for t in (10..=750).step_by(10) {
                let value = if t == invalid_ms { f32::NAN } else { 0.0 };
                block(&capture.shared, value, 160, start + ms(t));
                if t == 500 {
                    capture.end_at(start + ms(t), ms(tail_ms));
                }
            }
            let take = capture.finish();
            assert_eq!(take.samples.len(), expected_ms * 16, "{invalid_ms}");
            assert!(take.samples.iter().all(|&value| value == 0.0));
            assert_eq!(take.lost, Duration::ZERO);
        }
    }

    #[test]
    fn entrada_padrao_nao_herda_o_perfil_do_microfone_ausente() {
        for (requested, found, matches) in [
            ("fone", false, false),
            ("fone", true, true),
            ("", false, true),
        ] {
            let capture = microphone(Instant::now());
            let _tap = capture.live_tap(true);
            capture.shared.samples().select_input(requested, found);
            assert_eq!(capture.shared.samples().gain_enabled(), matches);
            assert_eq!(capture.confirm_input(), matches);
        }
        // Se a confirmação chega tarde, o ganho continua neutro.
        let late = microphone(Instant::now());
        let _tap = late.live_tap(true);
        assert!(!late.confirm_input());
        late.shared.samples().select_input("fone", true);
        assert!(!late.shared.samples().gain_enabled());

        let normal = microphone(Instant::now());
        normal.shared.samples().select_input("fone", false);
        let _tap = normal.live_tap(false);
        assert!(normal.shared.samples().gain_enabled());
    }

    #[test]
    fn so_encurta_com_silencio_continuo_blocos_regulares_e_baixa_latencia() {
        let start = Instant::now();
        let tail = crate::pipeline::TAIL;
        assert_eq!(tail, ms(150));
        let wait = |count: u64, block_ms: u64, level, jitter, age, latency| {
            let capture = microphone(start);
            let mut rate = Resampler::new(TARGET_RATE);
            for n in 1..=count {
                let delay = if n + 1 == count { jitter } else { 0 };
                let at = start + ms(n * block_ms + delay + latency);
                // Um bloco quieto depois da voz não basta para encurtar o fim.
                let volume = if n + 1 == count { level } else { 0.0 };
                capture.shared.push(
                    &mut rate,
                    &vec![volume; block_ms as usize * 16],
                    at,
                    ms(latency),
                );
            }
            let stopped = start + ms(count * block_ms + latency + age);
            capture.end_at(stopped, tail);
            let until = capture.shared.samples().until.unwrap();
            until.duration_since(stopped)
        };
        assert_eq!(wait(30, 10, 0.0, 0, 0, 0), ms(50));
        assert_eq!(wait(10, 50, 0.0, 0, 0, 0), ms(100));
        assert_eq!(wait(10, 50, 0.1, 0, 0, 0), tail);
        assert_eq!(wait(10, 50, 0.0015, 0, 0, 0), tail);
        assert_eq!(wait(10, 50, 0.0, 15, 0, 0), tail);
        assert_eq!(wait(10, 50, 0.0, 0, 65, 0), tail);
        assert_eq!(wait(10, 50, 0.0, 0, 0, 20), ms(100));
        assert_eq!(wait(10, 50, 0.0, 0, 0, 21), tail);
        assert_eq!(wait(10, 100, 0.0, 0, 0, 0), tail);
        assert_eq!(wait(3, 50, 0.0, 0, 0, 0), tail);
        assert_eq!(wait(0, 50, 0.0, 0, 0, 0), tail);
    }

    #[test]
    fn compensa_uma_vez_e_restaura_a_margem_se_a_voz_ou_um_atraso_aparecem() {
        for (voice, stall, wanted) in [(false, 0, 550), (true, 0, 650), (false, 85, 650)] {
            let start = Instant::now();
            let capture = microphone(start);
            let mut rate = Resampler::new(TARGET_RATE);
            // Cada bloco demora 10 ms além do tempo que o microfone levou para ouvi-lo.
            for t in (10..=700).step_by(10) {
                let sample = match t {
                    0..=200 => 0.1,
                    530 if voice => 0.02,
                    610..=650 => 0.3,
                    _ => 0.0,
                };
                let at = start + ms(t + 10 + if t > 490 { stall } else { 0 });
                capture.shared.push(&mut rate, &[sample; 160], at, ms(10));
                if t == 490 {
                    capture.end_at(start + ms(500), crate::pipeline::TAIL);
                    assert_eq!(capture.shared.samples().until, Some(start + ms(550)));
                }
            }
            let take = capture.finish();
            assert_eq!(take.lost, Duration::ZERO);
            assert_eq!(take.samples.len(), wanted * 16);
            assert_eq!(
                take.samples.last(),
                Some(if wanted == 650 { &0.3 } else { &0.0 })
            );
        }
    }

    #[test]
    fn preserva_a_ultima_silaba_e_so_encurta_depois_do_silencio() {
        let mediterraneo = include_bytes!("../../prosa-local/tests/audio/fala3.wav");
        let cidade = include_bytes!("../../prosa-local/tests/audio/fala4.wav");
        for (wav, release, delay, end) in [
            // Solta durante a última sílaba. Os blocos seguintes atrasam 100 ms.
            (mediterraneo.as_slice(), 3850, 100, 4000),
            // A fala já terminou e o microfone continua entregando blocos de 50 ms.
            (cidade.as_slice(), 3800, 0, 3900),
        ] {
            let speech = audio::decode_wav(wav).unwrap();
            let start = Instant::now();
            let capture = microphone(start);
            let mut rate = Resampler::new(TARGET_RATE);
            for (i, block) in speech.chunks(BLOCK).enumerate() {
                let t = (i as u64 + 1) * 50;
                let at = start + ms(t + if t > release { delay } else { 0 });
                capture.shared.push(&mut rate, block, at, Duration::ZERO);
                if t == release {
                    capture.end_at(start + ms(t), crate::pipeline::TAIL);
                }
            }
            let take = capture.finish();
            if delay != 0 {
                assert!(audio::rms(&speech[3850 * 16..3950 * 16]) > 0.01);
            }
            assert_eq!(take.samples.len(), end * 16);
            assert!(take.samples == speech[..end * 16]);
            assert_eq!(take.lost, Duration::ZERO);
        }
    }

    fn compara_corte(pcm: &[f32], block: usize, stop: usize, delay: usize, wait: usize) {
        let case = format!("bloco={block} soltura={stop} atraso={delay}");
        let start = Instant::now();
        let capture = microphone(start);
        let mut rate = Resampler::new(TARGET_RATE);
        for (i, samples) in pcm.chunks_exact(block * 16).enumerate() {
            let t = (i + 1) * block;
            let arrival = t + if t > stop { delay } else { 0 };
            capture.shared.push(
                &mut rate,
                samples,
                start + ms(arrival as u64),
                Duration::ZERO,
            );
            if t <= stop && stop < t + block {
                capture.end_at(start + ms(stop as u64), crate::pipeline::TAIL);
            }
            if capture.shared.samples().closed {
                assert_eq!(t, (stop + wait).div_ceil(block) * block, "{case}");
                break;
            }
        }
        assert!(capture.shared.samples().closed, "{case}");
        let take = capture.finish();
        let reference = &pcm[..(stop + wait) * 16];
        assert_eq!(take.samples.len(), reference.len(), "{case}");
        assert!(take.samples == reference, "{case}");
        assert_eq!(take.lost, Duration::ZERO, "{case}");
    }

    #[test]
    fn compara_falas_com_a_margem_fixa_em_diferentes_ritmos_de_entrega() {
        // Instantes em ms escolhidos pelo sinal do WAV, sem consultar o relógio da captura.
        // O segundo instante vem após pelo menos 200 ms de silêncio digital acrescentado.
        for (wav, voice, quiet) in [
            (
                include_bytes!("../../prosa-local/tests/audio/fala1.wav").as_slice(),
                3300,
                5100,
            ),
            (
                include_bytes!("../../prosa-local/tests/audio/fala2.wav").as_slice(),
                5500,
                6000,
            ),
            (
                include_bytes!("../../prosa-local/tests/audio/fala3.wav").as_slice(),
                3800,
                5500,
            ),
            (
                include_bytes!("../../prosa-local/tests/audio/fala4.wav").as_slice(),
                3100,
                4800,
            ),
        ] {
            let mut pcm = audio::decode_wav(wav).unwrap();
            assert!(pcm.len() <= (quiet - 200) * 16);
            // Os 50 ms finais da margem de referência ainda têm som após soltar a tecla.
            assert!(audio::rms(&pcm[(voice + 100) * 16..(voice + 150) * 16]) > 0.005);
            pcm.resize((quiet + 200) * 16, 0.0);
            for (block, short) in [(10, 50), (20, 50), (50, 100)] {
                // Soltura no limite do bloco e entre duas entregas.
                for offset in [0, 7] {
                    compara_corte(&pcm, block, voice + offset, 0, 150);
                    compara_corte(&pcm, block, voice + offset, 100, 150);
                    compara_corte(&pcm, block, quiet + offset, 0, short);
                    compara_corte(&pcm, block, quiet + offset, 100, 150);
                }
            }
        }
    }

    #[test]
    fn o_fim_atrasado_da_fala_nao_se_perde() {
        let shared = Arc::<Shared>::default();
        let start = Instant::now();
        for i in 1..=10 {
            block(&shared, 0.1, BLOCK, start + ms(50 * i));
        }
        // A tecla é solta aos 500 ms; a fala vale até 600. Os dois últimos blocos atrasam.
        shared.samples().until = Some(start + ms(600));
        block(&shared, 0.2, BLOCK, start + ms(710));
        assert!(!shared.samples().closed, "ainda falta um bloco");
        block(&shared, 0.3, BLOCK, start + ms(760));
        assert!(shared.samples().closed);
        let take = take(shared);
        assert_eq!(take.samples.len(), 12 * BLOCK);
        assert_eq!(take.samples.last(), Some(&0.3));
        assert_eq!(take.lost, Duration::ZERO);
        assert!(take.refused.is_none());
    }

    #[test]
    fn o_que_se_diz_depois_de_soltar_a_tecla_fica_fora() {
        let shared = Arc::<Shared>::default();
        let start = Instant::now() - ms(3000);
        // Um bloco de 2 s que termina 400 ms depois do fim da fala.
        shared.samples().until = Some(start + ms(1600));
        block(&shared, 0.1, 2 * TARGET_RATE as usize, start + ms(2000));
        shared.settle(QUIET);
        assert!(shared.samples().closed);
        assert_eq!(take(shared).samples.len(), 16 * TARGET_RATE as usize / 10);
    }

    #[test]
    fn conta_o_som_que_o_sistema_descartou_mas_nao_o_atraso() {
        let start = Instant::now();
        // Por 10 s: um tranco de 300 ms sem perda aos 2 s.
        let late = Shared::default();
        for i in 1..=200u64 {
            let delay = if (40..46).contains(&i) { 300 } else { i % 7 };
            block(&late, 0.1, BLOCK, start + ms(50 * i + delay));
        }
        assert_eq!(late.samples().clock.lost, Duration::ZERO);
        // O mesmo tempo, com 300 ms de som que nunca chegou.
        let gap = Shared::default();
        for i in (1..=200u64).filter(|i| !(40..46).contains(i)) {
            block(&gap, 0.1, BLOCK, start + ms(50 * i + i % 7));
        }
        let lost = gap.samples().clock.lost;
        assert!((ms(290)..ms(310)).contains(&lost), "{lost:?}");
    }

    /// Uma fala em que cada bloco traz, em amostras, o instante em que foi dito.
    fn told(shared: &Shared, from: u64, to: u64, len_ms: u64, arrives: impl Fn(u64) -> Instant) {
        for end in (from + len_ms..=to).step_by(len_ms as usize) {
            let value = (end as f32) / 100_000.0;
            block(shared, value, (len_ms * 16) as usize, arrives(end));
        }
    }

    fn last_told(take: &Take) -> u64 {
        (take.samples.last().unwrap() * 100_000.0).round() as u64
    }

    #[test]
    fn som_perdido_pouco_antes_de_soltar_e_contado_e_nao_estica_a_gravacao() {
        for len in [10, 50] {
            for (gap, until) in [(1000, 3150), (8000, 10_150), (500, 1900)] {
                let shared = Arc::<Shared>::default();
                let start = Instant::now() - ms(20_000);
                told(&shared, 0, gap, len, |t| start + ms(t));
                shared.samples().until = Some(start + ms(until));
                // Um segundo nunca chega, e a pessoa segue falando depois de soltar.
                told(&shared, gap + 1000, until + 2000, len, |t| start + ms(t));
                assert!(shared.samples().closed);
                let take = take(shared);
                assert!((ms(980)..ms(1020)).contains(&take.lost), "{:?}", take.lost);
                // Pode sobrar o trecho que mostrou que o som se perdeu, nunca o segundo inteiro.
                let last = last_told(&take);
                assert!((until..until + 60).contains(&last), "{len} {gap}: {last}");
            }
        }
    }

    #[test]
    fn falha_bem_na_hora_de_soltar_nao_apaga_o_que_ja_chegou() {
        let shared = Arc::<Shared>::default();
        let start = Instant::now() - ms(20_000);
        told(&shared, 0, 8350, 50, |t| start + ms(t));
        shared.samples().until = Some(start + ms(8400));
        told(&shared, 9300, 11_000, 50, |t| start + ms(t));
        assert!(shared.samples().closed);
        let take = take(shared);
        assert!(take.samples.len() >= 8350 * 16, "{}", take.samples.len());
        assert!(take.samples.len() <= 8450 * 16, "{}", take.samples.len());
    }

    #[test]
    fn trocar_de_modo_com_o_microfone_aberto_mantem_o_aviso() {
        let shared = Arc::<Shared>::default();
        let cancel = AtomicBool::new(true);
        assert!(!Tap(Arc::clone(&shared)).wait_open(&cancel));
        block(&shared, 0.1, BLOCK, Instant::now());
        assert!(Tap(shared).wait_open(&cancel));
    }

    #[test]
    fn tudo_entregue_de_uma_vez_depois_do_fim_nao_se_perde() {
        for len in [10, 50] {
            let shared = Arc::<Shared>::default();
            let start = Instant::now() - ms(1300);
            shared.samples().until = Some(start + ms(1150));
            told(&shared, 0, 1300, len, |_| start + ms(1300));
            shared.settle(QUIET);
            let take = take(shared);
            assert_eq!(take.samples.len(), 1150 * 16, "{len}");
            assert_eq!(take.lost, Duration::ZERO);
        }
    }

    #[test]
    fn tranco_longo_sem_perda_nao_vira_aviso() {
        for len in [10, 50] {
            let shared = Arc::<Shared>::default();
            let start = Instant::now() - ms(20_000);
            told(&shared, 0, 2000, len, |t| start + ms(t));
            told(&shared, 2000, 7000, len, |_| start + ms(7000));
            shared.samples().until = Some(start + ms(9000));
            told(&shared, 7000, 9500, len, |t| start + ms(t));
            let take = take(shared);
            assert_eq!(take.lost, Duration::ZERO);
            assert_eq!(take.samples.len(), 9000 * 16);
        }
    }

    #[test]
    fn atraso_que_o_aparelho_declara_entra_na_conta() {
        let shared = Arc::<Shared>::default();
        let start = Instant::now() - ms(5000);
        shared.samples().until = Some(start + ms(2150));
        for i in 1..=60u64 {
            let mut rate = Resampler::new(TARGET_RATE);
            let at = start + ms(50 * i + 250);
            // O primeiro bloco chega antes de o PulseAudio medir.
            let declared = if i == 1 { 0 } else { 250 + i % 3 * 30 };
            shared.push(&mut rate, &[0.1; BLOCK], at, ms(declared));
        }
        assert_eq!(take(shared).samples.len(), 2150 * 16);
    }

    #[test]
    fn microfone_que_demorou_a_abrir_e_avisado() {
        let started = Instant::now() - ms(10_000);
        let late = |opens: u64, until: u64| {
            let shared = Arc::<Shared>::default();
            shared.samples().until = Some(started + ms(until));
            told(&shared, opens, until + 2000, 50, |t| started + ms(t));
            finished(shared, started)
        };
        let quick = late(200, 6150);
        assert_eq!(quick.lost, Duration::ZERO);
        let slow = late(2000, 6150);
        assert_eq!((slow.lost, slow.samples.len()), (ms(2000), 4150 * 16));
        assert!(slow.refused.is_none());
        // Quem esperou o aviso não perdeu nada: o começo é silêncio.
        let shared = Arc::<Shared>::default();
        for i in 1..=60 {
            let volume = if i < 10 { 0.0 } else { 0.1 };
            block(&shared, volume, BLOCK, started + ms(2000 + 50 * i));
        }
        assert_eq!(finished(shared, started).lost, Duration::ZERO);
        let never = late(1200, 1150);
        assert!(never.samples.is_empty() && never.refused.is_some());
    }

    #[test]
    fn microfone_que_parou_nao_prende_o_ditado() {
        let shared = Arc::<Shared>::default();
        let start = Instant::now();
        block(&shared, 0.1, BLOCK, start);
        shared.samples().until = Some(start + ms(1000));
        shared.settle(ms(20));
        shared.broken.store(true, Ordering::Relaxed);
        shared.settle(Duration::from_secs(5));
        assert!(start.elapsed() < Duration::from_secs(1));
        let take = take(shared);
        assert!(take.lost > ms(900), "{:?}", take.lost);
        assert!(take.refused.is_none());
    }

    #[test]
    fn microfone_que_nao_responde_nao_trava_o_motor() {
        let shared = Arc::<Shared>::default();
        let (release, wait) = mpsc::channel::<()>();
        let since = Instant::now();
        let slot = connect(&shared, Duration::ZERO, move || {
            let _ = wait.recv_timeout(Duration::from_secs(2));
            Err(ErrorKind::DeviceBusy.into())
        })
        .unwrap();
        assert!(since.elapsed() < ms(500));
        drop(Source::Microphone(slot));
        assert!(matches!(
            take(Arc::clone(&shared)).refused,
            Some(Error::Microphone(_))
        ));
        // A resposta que chega tarde ainda é contada a quem estiver ouvindo.
        drop(release);
        shared.settle(Duration::from_secs(5));
        let deadline = Instant::now() + Duration::from_secs(2);
        while lock(&shared.refused).is_none() {
            assert!(Instant::now() < deadline);
            thread::sleep(ms(1));
        }

        let refused = connect(&shared, Duration::from_secs(5), || {
            Err(ErrorKind::DeviceBusy.into())
        });
        assert!(refused.is_err());
    }

    #[test]
    fn som_de_24_bits_vale_com_e_sem_o_sinal_nos_bits_de_cima() {
        for (raw, wanted) in [
            (0, 0.0),
            (0x40_0000, 0.5),
            (-0x40_0000, -0.5),
            (0xc0_0000, -0.5),
            (0x7f00_0000 | 0x40_0000, 0.5),
        ] {
            assert_eq!(from_i24(I24::new_unchecked(raw)), wanted, "{raw:x}");
        }
        for (raw, wanted) in [(0, -1.0), (0x80_0000, 0.0), (0xc0_0000, 0.5)] {
            assert_eq!(from_u24(U24::new_unchecked(raw)), wanted, "{raw:x}");
        }
    }

    #[test]
    fn microphone_failures_hide_the_system_text() {
        const RAW: &str = "ALSA lib pcm.c:2721 (snd_pcm_open_noupdate) Unknown PCM";
        for kind in [
            ErrorKind::BackendError,
            ErrorKind::DeviceBusy,
            ErrorKind::InvalidInput,
            ErrorKind::PermissionDenied,
            ErrorKind::UnsupportedConfig,
        ] {
            let shown = explain(cpal::Error::with_message(kind, RAW)).to_string();
            assert!(shown.starts_with("Microfone indisponível: "), "{shown}");
            assert!(!shown.contains("ALSA") && !shown.contains('('), "{shown}");
        }
    }

    /// PROSA_TEST_MODEL=ggml-small-q8_0.bin cargo test -p prosa -- --ignored microphone
    #[test]
    #[ignore = "precisa de modelo"]
    fn what_the_microphone_hears_reaches_the_model_even_if_it_opens_late() {
        use prosa_core::{config::SttConfig, local::Live};
        let cfg = SttConfig {
            local_device: "cpu".into(),
            local_model_path: env::var("PROSA_TEST_MODEL").expect("defina PROSA_TEST_MODEL"),
            languages: vec!["pt-BR".into()],
            ..SttConfig::default()
        };
        let wav = include_bytes!("../../prosa-local/tests/audio/fala3.wav");
        let speech = audio::decode_wav(wav).unwrap();
        let seconds = speech.len() as f32 / TARGET_RATE as f32 + 0.3;
        for (late, gain) in [0.0, seconds / 2.0, seconds + 0.2]
            .into_iter()
            .flat_map(|late| [(late, 1.0), (late, 3.1)])
        {
            let shared = Arc::<Shared>::default();
            let source = play_file(speech.clone(), Arc::clone(&shared));
            let started = Instant::now();
            let capture = Capture {
                source,
                shared,
                started,
            };
            let tap = capture.tap();
            let opening = {
                let cfg = cfg.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_secs_f32(late));
                    let live = Live::start(&cfg, &[], None, &AtomicBool::new(false)).unwrap();
                    tap.attach(live.feeder(), gain);
                    live
                })
            };
            thread::sleep(Duration::from_secs_f32(seconds));
            assert!(capture.finish().samples.starts_with(&speech));
            let live = opening.join().unwrap();
            let text = live.finish(&AtomicBool::new(false)).unwrap();
            let text = text.to_lowercase();
            assert!(
                text.contains("maior ilha do mar"),
                "{late}, {gain}×: {text}"
            );
        }
    }
}
