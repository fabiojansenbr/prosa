//! Uma fonte explícita. Nunca recorrer à entrada padrão se a saída sumir.
use crate::capture::{Microphone, INPUT};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use prosa_core::audio::{self, Resampler};
use prosa_i18n::t;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::SyncSender,
    Arc,
};

#[derive(Clone)]
pub(super) struct Sink {
    pub tx: SyncSender<(bool, Vec<f32>)>,
    pub mic: bool,
    pub broken: Arc<AtomicBool>,
    pub gap: Arc<AtomicBool>,
}

impl Sink {
    pub fn push(&self, samples: Vec<f32>) {
        if self.tx.try_send((self.mic, samples)).is_err() {
            self.gap.store(true, Ordering::Release);
        }
    }
}

pub(super) fn outputs() -> Vec<Microphone> {
    if std::env::var_os("PROSA_TEST_WAV").is_some() {
        return vec![Microphone {
            id: "test".into(),
            name: "WAV".into(),
        }];
    }
    let host = INPUT.host();
    let Ok(devices) = host.input_devices() else {
        return vec![];
    };
    devices
        .filter_map(|d| {
            let id = d.id().ok()?.to_string();
            (cfg!(target_os = "linux") && id.ends_with(".monitor")).then(|| Microphone {
                id,
                name: d
                    .description()
                    .map(|v| v.name().to_owned())
                    .unwrap_or_default(),
            })
        })
        .collect()
}

pub(super) enum Source {
    Stream { _stream: cpal::Stream },
    File(std::vec::IntoIter<f32>),
}
impl Source {
    pub fn tick(&mut self, sink: &Sink) {
        if let Self::File(samples) = self {
            sink.push((0..800).map(|_| samples.next().unwrap_or(0.)).collect());
        }
    }
}

pub(super) fn open(id: &str, sink: Sink) -> Result<Source, String> {
    let unavailable = t!("Saída de áudio indisponível. Confira o dispositivo e as permissões.");
    if !outputs().iter().any(|d| d.id == id) {
        return Err(unavailable.into());
    }
    if id == "test" {
        let wav = std::env::var_os("PROSA_TEST_WAV")
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|data| audio::decode_wav(&data))
            .ok_or(unavailable)?;
        return Ok(Source::File(wav.into_iter()));
    }
    let host = INPUT.host();
    let device = host
        .device_by_id(&id.parse().map_err(|_| unavailable)?)
        .ok_or(unavailable)?;
    let config = device.default_input_config().map_err(|_| unavailable)?;
    capture(&device, config, sink).map_err(|_| unavailable.into())
}

pub fn microphone(id: &str, sink: Sink) -> Result<Source, String> {
    let host = INPUT.host();
    let failure = t!("Microfone indisponível. Verifique as permissões e o dispositivo.");
    let device = if id.is_empty() {
        host.default_input_device()
    } else {
        host.device_by_id(&id.parse().map_err(|_| failure)?)
    }
    .ok_or(failure)?;
    if device
        .id()
        .map_err(|_| failure)?
        .to_string()
        .ends_with(".monitor")
    {
        return Err(failure.into());
    }
    let config = device.default_input_config().map_err(|_| failure)?;
    capture(&device, config, sink).map_err(|_| failure.into())
}

fn capture(
    device: &cpal::Device,
    config: cpal::SupportedStreamConfig,
    sink: Sink,
) -> Result<Source, cpal::Error> {
    use cpal::SampleFormat as F;
    let cfg = config.config();
    match config.sample_format() {
        _ if cfg!(target_os = "linux") => stream::<f32>(device, cfg, sink),
        F::F32 => stream::<f32>(device, cfg, sink),
        F::I16 => stream::<i16>(device, cfg, sink),
        F::I24 => stream::<cpal::I24>(device, cfg, sink),
        F::I32 => stream::<i32>(device, cfg, sink),
        F::F64 => stream::<f64>(device, cfg, sink),
        F::U16 => stream::<u16>(device, cfg, sink),
        _ => Err(cpal::ErrorKind::UnsupportedConfig.into()),
    }
}

fn stream<T: cpal::SizedSample + 'static>(
    device: &cpal::Device,
    mut cfg: cpal::StreamConfig,
    sink: Sink,
) -> Result<Source, cpal::Error>
where
    f32: cpal::FromSample<T>,
{
    if cfg!(target_os = "linux") {
        cfg.buffer_size = cpal::BufferSize::Fixed(cfg.sample_rate / 20);
    }
    let mut resampler = Resampler::new(cfg.sample_rate);
    let channels = cfg.channels;
    let broken = sink.broken.clone();
    let stream = device.build_input_stream(
        cfg,
        move |data: &[T], _| {
            let data: Vec<f32> = data
                .iter()
                .map(|x| <f32 as cpal::FromSample<T>>::from_sample_(*x))
                .collect();
            let mut samples = Vec::new();
            resampler.push(&audio::to_mono(&data, channels), &mut samples);
            sink.push(samples);
        },
        move |e| {
            if e.kind() != cpal::ErrorKind::RealtimeDenied {
                broken.store(true, Ordering::Release)
            }
        },
        Some(std::time::Duration::from_secs(3)),
    )?;
    stream.play()?;
    Ok(Source::Stream { _stream: stream })
}
