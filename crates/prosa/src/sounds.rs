//! Avisos sonoros sintetizados: duas notas que sobem ao começar e descem ao encerrar.
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SizedSample,
};
use std::{f32::consts::TAU, thread, time::Duration};

const LOW: f32 = 587.33; // ré
const HIGH: f32 = 880.0; // lá
const NOTE: f32 = 0.075;
const TAIL: f32 = 0.09;
const VOLUME: f32 = 0.11;

/// Separada da do microfone: tocar um aviso não pode atrasar a gravação.
static OUTPUT: crate::capture::Sound = crate::capture::Sound::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Start,
    Stop,
}

/// Cada nota ataca em 4 ms e decai como uma tecla de madeira; a oitava some antes.
fn render(sound: Sound, rate: u32) -> Vec<f32> {
    let notes = match sound {
        Sound::Start => [LOW, HIGH],
        Sound::Stop => [HIGH, LOW],
    };
    let rate = rate as f32;
    let len = ((2.0 * NOTE + TAIL) * rate) as usize;
    (0..len)
        .map(|i| {
            let t = i as f32 / rate;
            let voice = |start: f32, pitch: f32| {
                let t = t - start;
                if t < 0.0 {
                    return 0.0;
                }
                let attack = (t / 0.004).min(1.0);
                let body = (TAU * pitch * t).sin() * (-t * 26.0).exp();
                let bright = (TAU * 2.0 * pitch * t).sin() * (-t * 60.0).exp();
                attack * (body + 0.3 * bright)
            };
            let end = ((len - i) as f32 / (0.02 * rate)).min(1.0);
            VOLUME * end * (voice(0.0, notes[0]) + voice(NOTE, notes[1]))
        })
        .collect()
}

/// Toca e espera acabar. Sem saída de áudio, não faz nada: o som é só um aviso.
pub fn play(sound: Sound) {
    let host = OUTPUT.host();
    let Some(device) = host.default_output_device() else {
        return;
    };
    let Ok(config) = device.default_output_config() else {
        return;
    };
    let samples = render(sound, config.sample_rate());
    let length = Duration::from_secs_f32(samples.len() as f32 / config.sample_rate() as f32);
    let (format, config) = (config.sample_format(), config.config());
    let stream = match format {
        SampleFormat::F32 => open::<f32>(&device, config, samples),
        SampleFormat::I32 => open::<i32>(&device, config, samples),
        SampleFormat::I16 => open::<i16>(&device, config, samples),
        SampleFormat::U16 => open::<u16>(&device, config, samples),
        _ => None,
    };
    if let Some(stream) = stream.filter(|s| s.play().is_ok()) {
        // O fim ainda atravessa os buffers do sistema depois da última amostra entregue.
        thread::sleep(length + Duration::from_millis(120));
        drop(stream);
    }
}

fn open<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    samples: Vec<f32>,
) -> Option<cpal::Stream> {
    let channels = config.channels.max(1) as usize;
    let mut samples = samples.into_iter();
    device
        .build_output_stream(
            config,
            move |out: &mut [T], _| {
                for frame in out.chunks_mut(channels) {
                    frame.fill(T::from_sample(samples.next().unwrap_or(0.0)));
                }
            },
            |_| {},
            Some(Duration::from_secs(1)),
        )
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_short_quiet_and_end_in_silence() {
        for sound in [Sound::Start, Sound::Stop] {
            let s = render(sound, 48_000);
            assert!(s.len() < 48_000 * 3 / 10);
            let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!((0.05..0.25).contains(&peak), "{peak}");
            assert!(s[0].abs() < 0.001 && s[s.len() - 1].abs() < 0.005);
        }
        assert_ne!(render(Sound::Start, 8_000), render(Sound::Stop, 8_000));
    }
}
