//! Uma fonte explícita. Nunca recorrer à entrada padrão se a saída sumir.
use crate::capture::INPUT;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use prosa_core::audio::{self, Resampler};
use prosa_i18n::t;

mod queue;
pub(super) use queue::{Access, Sink};

#[derive(serde::Serialize)]
pub struct Output {
    id: String,
    name: String,
    active: bool,
    preferred: bool,
}

pub fn outputs() -> Vec<Output> {
    if std::env::var_os("PROSA_TEST_WAV").is_some() {
        return vec![Output {
            id: "test".into(),
            name: "WAV".into(),
            active: false,
            preferred: true,
        }];
    }
    available()
}

pub fn applications() -> Vec<Output> {
    #[cfg(target_os = "macos")]
    if std::env::var_os("PROSA_TEST_WAV").is_none() {
        return super::macos::applications()
            .into_iter()
            .map(|app| Output {
                id: app.id(),
                name: app.name,
                active: false,
                preferred: false,
            })
            .collect();
    }
    Vec::new()
}

#[cfg(target_os = "macos")]
fn available() -> Vec<Output> {
    vec![Output {
        id: "sck".into(),
        name: t!("Áudio do sistema").into(),
        active: false,
        preferred: true,
    }]
}

// PipeWire pode rotear uma chamada para uma saída diferente da padrão.
// Sem pactl, continua valendo a saída padrão informada pelo CPAL.
#[cfg(target_os = "linux")]
fn playing() -> Vec<String> {
    std::process::Command::new("timeout")
        .args(["1", "pactl", "list", "short", "sinks"])
        .env("LC_ALL", "C")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| running(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

#[cfg(any(target_os = "linux", test))]
fn running(table: &str) -> Vec<String> {
    table
        .lines()
        .filter_map(|row| {
            let mut fields = row.split_whitespace();
            let sink = fields.nth(1)?;
            (fields.next_back()? == "RUNNING").then(|| format!("{sink}.monitor"))
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn available() -> Vec<Output> {
    let host = INPUT.host();
    let default = host.default_output_device().and_then(|d| d.id().ok());
    #[cfg(windows)]
    let list = host.output_devices();
    #[cfg(target_os = "linux")]
    let list = host.input_devices();
    let Ok(devices) = list else { return vec![] };
    #[cfg(target_os = "linux")]
    let default = default.map(|id| format!("{id}.monitor"));
    #[cfg(windows)]
    let default = default.map(|id| id.to_string());
    #[cfg(target_os = "linux")]
    let active = playing();
    devices
        .filter_map(|d| {
            let device = d.id().ok()?;
            let id = device.to_string();
            if cfg!(target_os = "linux") && !id.ends_with(".monitor") {
                return None;
            }
            Some(Output {
                preferred: default.as_ref() == Some(&id),
                #[cfg(target_os = "linux")]
                active: active.iter().any(|name| name == device.id()),
                #[cfg(windows)]
                active: false,
                name: d
                    .description()
                    .map(|v| v.name().to_owned())
                    .unwrap_or_else(|_| device.id().to_owned()),
                id,
            })
        })
        .collect()
}

#[test]
fn running_only_lists_playback() {
    assert_eq!(running("42\talsa_output.hdmi\tPipeWire\ts32le 2ch 48000Hz\tIDLE\n45\tbluez_output.soundcore\tPipeWire\ts16le 2ch 48000Hz\tRUNNING\n"), ["bluez_output.soundcore.monitor"]);
}

pub(super) enum Source {
    Stream {
        _stream: cpal::Stream,
    },
    File(std::vec::IntoIter<f32>),
    #[cfg(target_os = "macos")]
    System(super::macos::System),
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
    if let Some(path) = std::env::var_os("PROSA_TEST_WAV") {
        if id != "test" {
            return Err(unavailable.into());
        }
        let wav = std::fs::read(path)
            .ok()
            .and_then(|data| audio::decode_wav(&data))
            .ok_or(unavailable)?;
        return Ok(Source::File(wav.into_iter()));
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::System::open(id, sink).map(Source::System)
    }
    #[cfg(not(target_os = "macos"))]
    {
        if !outputs().iter().any(|d| d.id == id) {
            return Err(unavailable.into());
        }
        let host = INPUT.host();
        let device = host
            .device_by_id(&id.parse().map_err(|_| unavailable)?)
            .ok_or(unavailable)?;
        #[cfg(target_os = "linux")]
        let config = device.default_input_config().map_err(|_| unavailable)?;
        // CPAL ativa WASAPI loopback ao abrir um fluxo de entrada no dispositivo de reprodução.
        #[cfg(windows)]
        let config = device.default_output_config().map_err(|_| unavailable)?;
        capture(&device, config, sink).map_err(|_| unavailable.into())
    }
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

fn stream_error(sink: Sink) -> impl Fn(cpal::Error) {
    move |error| {
        if error.kind() != cpal::ErrorKind::RealtimeDenied {
            sink.fail();
        }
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
    let on_error = stream_error(sink.clone());
    let stream = device.build_input_stream(
        cfg,
        move |data: &[T], _| {
            if !sink.active() {
                return;
            }
            let data: Vec<f32> = data
                .iter()
                .map(|x| <f32 as cpal::FromSample<T>>::from_sample_(*x))
                .collect();
            let mut samples = Vec::new();
            resampler.push(&audio::to_mono(&data, channels), &mut samples);
            sink.push(samples);
        },
        on_error,
        Some(std::time::Duration::from_secs(3)),
    )?;
    stream.play()?;
    Ok(Source::Stream { _stream: stream })
}

#[test]
fn cpal_errors_respect_the_source_and_its_current_permission() {
    use cpal::ErrorKind::{DeviceNotAvailable, RealtimeDenied};
    use std::sync::{mpsc, Arc};

    let (tx, _rx) = mpsc::sync_channel(2);
    let access = Arc::<Access>::default();
    let sink = Sink::new(tx, access.clone());
    let mic_error = stream_error(sink.microphone());
    let output_error = stream_error(sink.clone());
    mic_error(RealtimeDenied.into());
    output_error(RealtimeDenied.into());
    assert!(sink.active() && sink.microphone().active());
    mic_error(DeviceNotAvailable.into());
    assert!(sink.microphone_failed());
    access.mute();
    mic_error(DeviceNotAvailable.into());
    assert!(!sink.microphone_failed());
    assert!(sink.active());
    output_error(DeviceNotAvailable.into());
    assert!(!sink.active());
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;
    #[test]
    #[ignore = "requer HDMI padrão em silêncio e bluez_output.P30i tocando"]
    fn identifies_active_bluetooth_even_when_hdmi_is_default() {
        let list = outputs();
        assert!(list
            .iter()
            .any(|d| d.preferred && !d.active && d.id.ends_with("alsa_output.hdmi.monitor")));
        assert!(list
            .iter()
            .any(|d| d.active && !d.preferred && d.id.ends_with("bluez_output.P30i.monitor")));
    }

    #[test]
    #[ignore = "requer um monitor PipeWire de teste chamado prosa_qa.monitor"]
    fn monitor_captures_playback_without_a_microphone() {
        use std::{
            sync::mpsc,
            time::{Duration, Instant},
        };
        let device = outputs()
            .into_iter()
            .find(|d| d.id.ends_with("prosa_qa.monitor"))
            .unwrap();
        let (tx, rx) = mpsc::sync_channel(128);
        let sink = Sink::new(tx, Default::default());
        let _source = open(&device.id, sink.clone()).unwrap();
        let mut player = std::process::Command::new("paplay")
            .arg("--device=prosa_qa")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/teste.wav"))
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(7);
        let mut peak = 0.0f32;
        while Instant::now() < end {
            if let Ok((mic, pcm)) = rx.recv_timeout(Duration::from_millis(200)) {
                assert!(!mic);
                peak = peak.max(audio::rms(&pcm));
            }
        }
        assert!(player.wait().unwrap().success());
        assert!(!sink.broken.load(Ordering::Acquire));
        assert!(peak > 0.005, "rms={peak}");
    }
}
