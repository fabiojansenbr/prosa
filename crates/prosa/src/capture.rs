//! Captura do microfone, aberta só durante a gravação. O áudio já fica em 16 kHz mono.
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    ErrorKind, FromSample, Sample, SampleFormat, SizedSample,
};
use prosa_core::{
    audio::{self, Resampler, TARGET_RATE},
    Error, Result,
};
use serde::Serialize;
use std::{
    env, fs, mem,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

/// Modo de teste: um arquivo WAV toma o lugar do microfone, em tempo real.
const TEST_WAV: &str = "PROSA_TEST_WAV";

#[derive(Default)]
struct Shared {
    samples: Mutex<Vec<f32>>,
    level: AtomicU32,
    broken: AtomicBool,
}

impl Shared {
    fn samples(&self) -> MutexGuard<'_, Vec<f32>> {
        self.samples.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn push(&self, resampler: &mut Resampler, mono: &[f32]) {
        self.level
            .store(audio::rms(mono).to_bits(), Ordering::Relaxed);
        resampler.push(mono, &mut self.samples());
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

    pub fn finish(self) -> Vec<f32> {
        drop(self.source);
        mem::take(&mut self.shared.samples())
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
    let stream = match format {
        SampleFormat::F32 => listen::<f32>(&device, config, shared),
        SampleFormat::I32 => listen::<i32>(&device, config, shared),
        SampleFormat::I16 => listen::<i16>(&device, config, shared),
        SampleFormat::U16 => listen::<u16>(&device, config, shared),
        SampleFormat::U8 => listen::<u8>(&device, config, shared),
        _ => return Err(ErrorKind::UnsupportedConfig.into()),
    }?;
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
}
