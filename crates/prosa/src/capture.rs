//! Captura do microfone, aberta só durante a gravação. O áudio já fica em 16 kHz mono.
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    ErrorKind, FromSample, Sample, SampleFormat, SizedSample,
};
use prosa_core::{
    audio::{self, Resampler, TARGET_RATE},
    Error, Result,
};
use prosa_local::Feeder;
use serde::Serialize;
use std::{
    env, fs,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

/// Modo de teste: um arquivo WAV toma o lugar do microfone, em tempo real.
const TEST_WAV: &str = "PROSA_TEST_WAV";

/// Blocos de 50 ms: curtos para o texto acompanhar a fala, longos para não falhar com a máquina cheia.
const BLOCKS_PER_SECOND: u32 = 20;

/// O que já foi gravado e quem mais precisa ouvir.
#[derive(Default)]
struct Heard {
    pcm: Vec<f32>,
    feeder: Option<Feeder>,
    closed: bool,
}

#[derive(Default)]
struct Shared {
    samples: Mutex<Heard>,
    level: AtomicU32,
    /// Blocos recebidos, para saber quando chegou o que foi dito por último.
    blocks: AtomicU32,
    broken: AtomicBool,
}

impl Shared {
    fn samples(&self) -> MutexGuard<'_, Heard> {
        self.samples.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn push(&self, resampler: &mut Resampler, mono: &[f32]) {
        let mut heard = self.samples();
        if heard.closed {
            return;
        }
        let before = heard.pcm.len();
        resampler.push(mono, &mut heard.pcm);
        for sample in &mut heard.pcm[before..] {
            if !sample.is_finite() {
                *sample = 0.0;
            }
        }
        self.level.store(
            audio::rms(&heard.pcm[before..]).to_bits(),
            Ordering::Relaxed,
        );
        if let Some(feeder) = &heard.feeder {
            feeder.push(&heard.pcm[before..]);
        }
        drop(heard);
        self.blocks.fetch_add(1, Ordering::Release);
    }

    /// Espera o próximo bloco: o som chega depois de dito, e só ele traz o que já foi falado até
    /// aqui. Um microfone que parou não pode prender o ditado, por isso há um limite.
    fn settle(&self, limit: Duration) {
        let (before, since) = (self.blocks.load(Ordering::Acquire), Instant::now());
        while self.blocks.load(Ordering::Acquire) == before
            && !self.broken.load(Ordering::Relaxed)
            && since.elapsed() < limit
        {
            thread::sleep(Duration::from_millis(3));
        }
    }
}

/// Liga à gravação quem transcreve enquanto a pessoa fala.
pub struct Tap(Arc<Shared>);

impl Tap {
    /// Entrega o que já foi gravado e, daí em diante, cada bloco novo. O modelo pode ter demorado a
    /// abrir: nada do começo se perde, nem se a gravação já acabou.
    pub fn attach(self, feeder: Feeder) {
        let mut heard = self.0.samples();
        feeder.push(&heard.pcm);
        if !heard.closed {
            heard.feeder = Some(feeder);
        }
    }
}

enum Source {
    Microphone { _stream: cpal::Stream },
    File(Arc<AtomicBool>),
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Self::File(stop) = self {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

pub struct Capture {
    source: Source,
    shared: Arc<Shared>,
}

impl Capture {
    /// Vazio usa o microfone padrão, e também o usa se o escolhido não estiver conectado.
    pub fn start(microphone: &str) -> Result<Self> {
        let shared = Arc::<Shared>::default();
        let source = match env::var_os(TEST_WAV) {
            Some(path) => {
                let samples = fs::read(path)
                    .ok()
                    .and_then(|wav| audio::decode_wav(&wav))
                    .ok_or_else(|| Error::Microphone(format!("{TEST_WAV} não é um WAV PCM")))?;
                play_file(samples, Arc::clone(&shared))
            }
            None => Source::Microphone {
                _stream: open(microphone, &shared).map_err(explain)?,
            },
        };
        Ok(Self { source, shared })
    }

    /// Volume do último bloco recebido.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }

    /// O microfone foi desconectado ou o sistema fechou a captura.
    pub fn broken(&self) -> bool {
        self.shared.broken.load(Ordering::Relaxed)
    }

    pub fn tap(&self) -> Tap {
        Tap(Arc::clone(&self.shared))
    }

    /// Garante que o fim da fala já chegou. Só então se pode fechar o microfone.
    pub fn settle(&self) {
        // Se o sistema recusar blocos curtos, os do PipeWire podem ter 2 s.
        self.shared.settle(Duration::from_millis(2500));
    }

    pub fn finish(self) -> Vec<f32> {
        drop(self.source);
        let mut heard = self.shared.samples();
        heard.closed = true;
        heard.feeder = None;
        // Quem ainda vai ligar um ouvinte precisa do áudio; por isso ele não sai daqui.
        heard.pcm.clone()
    }
}

/// O texto do sistema vem em inglês e cheio de códigos: fica só no terminal, para diagnóstico.
fn explain(e: cpal::Error) -> Error {
    eprintln!("prosa: microfone: {e}");
    Error::Microphone(reason(e.kind()).into())
}

fn reason(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::DeviceNotAvailable => "nenhum está conectado",
        ErrorKind::DeviceBusy => "outro programa está usando",
        ErrorKind::PermissionDenied => "falta a permissão do sistema",
        ErrorKind::HostUnavailable => "o serviço de áudio não está rodando",
        ErrorKind::UnsupportedConfig => {
            "o Prosa não entende o formato de som dele; escolha outro em Ajustes"
        }
        _ => "o sistema não conseguiu abrir; reconecte-o ou escolha outro em Ajustes",
    }
}

fn open(microphone: &str, shared: &Arc<Shared>) -> std::result::Result<cpal::Stream, cpal::Error> {
    let host = cpal::default_host();
    let chosen = microphone
        .parse()
        .ok()
        .and_then(|id| host.device_by_id(&id));
    let device = chosen
        .or_else(|| host.default_input_device())
        .ok_or(ErrorKind::DeviceNotAvailable)?;
    let config = device.default_input_config()?;
    let (format, config) = (config.sample_format(), config.config());
    let build = |config| match format {
        SampleFormat::F32 => listen::<f32>(&device, config, shared),
        SampleFormat::I32 => listen::<i32>(&device, config, shared),
        SampleFormat::I16 => listen::<i16>(&device, config, shared),
        SampleFormat::U16 => listen::<u16>(&device, config, shared),
        SampleFormat::U8 => listen::<u8>(&device, config, shared),
        _ => Err(ErrorKind::UnsupportedConfig.into()),
    };
    // No Linux, sem pedir, o PipeWire pode entregar o som de 2 em 2 segundos.
    let short = cpal::StreamConfig {
        buffer_size: cpal::BufferSize::Fixed(config.sample_rate / BLOCKS_PER_SECOND),
        ..config
    };
    let stream = if cfg!(target_os = "linux") {
        build(short).or_else(|_| build(config))?
    } else {
        build(config)?
    };
    stream.play()?;
    Ok(stream)
}

fn listen<T: SizedSample>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: &Arc<Shared>,
) -> std::result::Result<cpal::Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let mut resampler = Resampler::new(config.sample_rate);
    let channels = config.channels;
    let (audio, status) = (Arc::clone(shared), Arc::clone(shared));
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            let samples: Vec<f32> = data.iter().map(|s| f32::from_sample(*s)).collect();
            audio.push(&mut resampler, &audio::to_mono(&samples, channels));
        },
        move |e| {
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
            shared.push(&mut resampler, &block);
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
    let devices = cpal::default_host().input_devices().map_err(explain)?;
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

    #[test]
    fn ignora_amostras_invalidas_e_blocos_depois_do_fim() {
        let shared = Shared::default();
        let mut rate = Resampler::new(TARGET_RATE);
        shared.push(
            &mut rate,
            &[0.2, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.5],
        );
        shared.samples().closed = true;
        shared.push(&mut rate, &[0.7]);
        assert_eq!(shared.samples().pcm, [0.2, 0.0, 0.0, 0.0, -0.5]);
        assert!(f32::from_bits(shared.level.load(Ordering::Relaxed)).is_finite());
    }
    #[test]
    fn o_fim_da_fala_chega_antes_de_fechar_o_microfone() {
        let shared = Arc::<Shared>::default();
        let late = Arc::clone(&shared);
        let mic = thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            late.push(&mut Resampler::new(TARGET_RATE), &[0.5]);
        });
        shared.settle(Duration::from_secs(5));
        assert_eq!(shared.samples().pcm, [0.5]);
        mic.join().unwrap();

        // Microfone parado ou desconectado: a espera acaba.
        shared.settle(Duration::from_millis(20));
        shared.broken.store(true, Ordering::Relaxed);
        let since = Instant::now();
        shared.settle(Duration::from_secs(5));
        assert!(since.elapsed() < Duration::from_secs(1));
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
        for late in [0.0, seconds / 2.0, seconds + 0.2] {
            let shared = Arc::<Shared>::default();
            let source = play_file(speech.clone(), Arc::clone(&shared));
            let capture = Capture { source, shared };
            let tap = capture.tap();
            let opening = {
                let cfg = cfg.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_secs_f32(late));
                    let live = Live::start(&cfg, &[], None, &AtomicBool::new(false)).unwrap();
                    tap.attach(live.feeder());
                    live
                })
            };
            thread::sleep(Duration::from_secs_f32(seconds));
            assert!(capture.finish().len() >= speech.len());
            let live = opening.join().unwrap();
            let text = live.finish(&AtomicBool::new(false)).unwrap();
            let text = text.to_lowercase();
            assert!(text.contains("maior ilha do mar"), "{late}: {text}");
        }
    }
}
