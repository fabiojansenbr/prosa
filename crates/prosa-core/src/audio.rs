//! Tratamento do áudio capturado antes do envio para a transcrição.

/// Taxa esperada pelos modelos de transcrição.
pub const TARGET_RATE: u32 = 16_000;
const FRAME: usize = (TARGET_RATE / 50) as usize; // 20 ms

/// Mistura canais intercalados em mono.
pub fn to_mono(samples: &[f32], channels: u16) -> Vec<f32> {
    let ch = channels.max(1) as usize;
    if ch == 1 {
        return samples.to_vec();
    }
    samples
        .chunks_exact(ch)
        .map(|f| f.iter().sum::<f32>() / ch as f32)
        .collect()
}

/// Reamostra para 16 kHz. Ao reduzir a taxa, cada saída é a média da janela de
/// entrada correspondente, o que atenua o aliasing sem custo relevante.
pub fn resample(input: &[f32], from: u32) -> Vec<f32> {
    resample_to(input, from, TARGET_RATE)
}

/// Converte áudio mono entre a taxa do modelo e a do dispositivo de som.
pub fn resample_to(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() || from == 0 || to == 0 {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    // A folga evita perder a última amostra por arredondamento.
    let len = (input.len() as f64 / ratio + 1e-6).floor() as usize;
    let last = input.len() - 1;
    (0..len)
        .map(|i| {
            let start = i as f64 * ratio;
            if ratio > 1.0 {
                let a = start as usize;
                let b = (((i + 1) as f64 * ratio) as usize).clamp(a + 1, input.len());
                input[a..b].iter().sum::<f32>() / (b - a) as f32
            } else {
                let a = start as usize;
                let t = (start - a as f64) as f32;
                input[a.min(last)] * (1.0 - t) + input[(a + 1).min(last)] * t
            }
        })
        .collect()
}

/// Reamostra um fluxo em blocos que cabem um número inteiro de vezes nas duas taxas, para que
/// a gravação já fique na memória em 16 kHz.
pub struct Resampler {
    rate: u32,
    block: usize,
    pending: Vec<f32>,
}

impl Resampler {
    pub fn new(rate: u32) -> Self {
        let gcd = |mut a: u32, mut b: u32| {
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a.max(1)
        };
        Self {
            rate,
            block: (rate / gcd(rate, TARGET_RATE)).max(1) as usize,
            pending: vec![],
        }
    }

    pub fn push(&mut self, mono: &[f32], out: &mut Vec<f32>) {
        self.pending.extend_from_slice(mono);
        let ready = self.pending.len() / self.block * self.block;
        out.extend(resample(&self.pending[..ready], self.rate));
        self.pending.drain(..ready);
    }
}

pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Remove o silêncio das pontas, com folga de 200 ms. Retorna `None` quando não
/// há fala, para não gastar uma chamada nem receber texto inventado pelo modelo.
pub fn trim_silence(samples: &[f32], threshold: f32) -> Option<&[f32]> {
    let loud: Vec<bool> = samples.chunks(FRAME).map(|f| rms(f) >= threshold).collect();
    // Três quadros seguidos (60 ms) descartam cliques de teclado isolados.
    let first = loud.windows(3).position(|w| w.iter().all(|&l| l))?;
    let last = loud.windows(3).rposition(|w| w.iter().all(|&l| l))? + 2;
    let pad = 10;
    let start = first.saturating_sub(pad) * FRAME;
    let end = ((last + 1 + pad) * FRAME).min(samples.len());
    Some(&samples[start..end])
}

/// Nível de cada quadro, do mais baixo ao mais alto.
fn sorted_levels(samples: &[f32]) -> Vec<f32> {
    let mut levels: Vec<f32> = samples.chunks(FRAME).map(rms).collect();
    levels.sort_by(f32::total_cmp);
    levels
}

/// O som quase não varia, como o de um ventilador. A fala, mesmo mais baixa que o ruído, sobe
/// acima dele por ao menos 60 ms. Medido sem os graves (abaixo de uns 300 Hz), onde o ronco de
/// um motor oscila bastante e a fala tem pouco a perder.
fn is_steady(samples: &[f32]) -> bool {
    const OVER_NOISE: f32 = 1.5;
    let mut low = 0.0;
    let treble: Vec<f32> = samples
        .iter()
        .map(|s| {
            low += (s - low) * 0.11;
            s - low
        })
        .collect();
    let levels = sorted_levels(&treble);
    let noise = levels[levels.len() / 10];
    trim_silence(&treble, noise * OVER_NOISE).is_none()
}

/// Só a fala, sem o silêncio das pontas. O limiar acompanha o ruído do ambiente, para que um
/// sussurro não passe por silêncio. Com `boost`, fala baixa é amplificada.
pub fn speech(samples: &[f32], boost: bool) -> Option<Vec<f32>> {
    speech_with_gain(samples, boost).map(|(pcm, _)| pcm)
}

/// O ditado precisa da fala e do ganho aplicado para decidir se aproveita
/// a leitura ao vivo. Obter os dois sem filtrar e ordenar os níveis duas vezes.
pub fn speech_with_gain(samples: &[f32], boost: bool) -> Option<(Vec<f32>, f32)> {
    let (mut out, gain) = measured(samples)?;
    let applied = if boost { gain.max(1.0) } else { 1.0 };
    if applied > 1.0 {
        out.iter_mut().for_each(|s| *s *= applied);
    }
    Some((out, applied))
}

/// Quanto falta para a fala ficar num volume bom; 1 se já está, ou se não há fala.
pub fn missing_gain(samples: &[f32]) -> f32 {
    measured(samples).map_or(1.0, |(_, gain)| gain.max(1.0))
}

fn measured(samples: &[f32]) -> Option<(Vec<f32>, f32)> {
    const LOUD_ENOUGH: f32 = 0.05;
    const MAX_GAIN: f32 = 12.0;
    if samples.is_empty() {
        return None;
    }
    let levels = sorted_levels(samples);
    let noise = levels[levels.len() / 10];
    // Ventilador e ar-condicionado passam do teto do limiar. Num trecho curto a fala pode ser
    // uma vogal só, tão constante quanto eles, e aí a regra não vale.
    let long = samples.len() >= TARGET_RATE as usize;
    if long && is_steady(samples) {
        return None;
    }
    let threshold = (noise * 2.5).clamp(0.0015, 0.01);
    let out = trim_silence(samples, threshold)?.to_vec();
    let spoken = &levels[levels.partition_point(|l| *l < threshold)..];
    let level = rms(spoken);
    let peak = out.iter().fold(0f32, |m, s| m.max(s.abs()));
    let gain = (LOUD_ENOUGH / level).min(MAX_GAIN).min(0.95 / peak);
    Some((out, gain))
}

/// Lê um WAV PCM de 16 bits e devolve mono em 16 kHz.
pub fn decode_wav(wav: &[u8]) -> Option<Vec<f32>> {
    if wav.get(..4)? != b"RIFF" || wav.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut format) = (12, None);
    loop {
        let size = u32::from_le_bytes(wav.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        let body = &wav[at + 8..(at + 8).saturating_add(size).min(wav.len())];
        let short = |i: usize| Some(u16::from_le_bytes(body.get(i..i + 2)?.try_into().ok()?));
        match &wav[at..at + 4] {
            b"fmt " => {
                let rate = u32::from_le_bytes(body.get(4..8)?.try_into().ok()?);
                format = (short(0)? == 1 && short(14)? == 16).then_some((short(2)?, rate));
            }
            b"data" => {
                let (channels, rate) = format?;
                let samples: Vec<f32> = body
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes(*b) as f32 / 32_768.0)
                    .collect();
                return Some(resample(&to_mono(&samples, channels), rate));
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
}

/// Codifica em WAV PCM de 16 bits, mono, 16 kHz.
pub fn encode_wav(samples: &[f32]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&TARGET_RATE.to_le_bytes());
    out.extend_from_slice(&(TARGET_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, ms: u32) -> Vec<f32> {
        (0..rate * ms / 1000)
            .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5)
            .collect()
    }

    #[test]
    fn mixes_stereo() {
        assert_eq!(to_mono(&[1.0, 0.0, 0.5, 0.5], 2), vec![0.5, 0.5]);
    }

    #[test]
    fn resample_keeps_duration_and_energy() {
        for rate in [8_000, 44_100, 48_000] {
            let out = resample(&tone(rate, 1000), rate);
            assert!(
                (out.len() as i32 - 16_000).abs() <= 1,
                "{rate}: {}",
                out.len()
            );
            assert!((rms(&out) - 0.3535).abs() < 0.02, "{rate}: {}", rms(&out));
        }
    }

    #[test]
    fn silence_and_clicks_are_not_speech() {
        let mut s = vec![0.0; 16_000];
        assert!(trim_silence(&s, 0.01).is_none());
        s[8_000..8_100].fill(0.9);
        assert!(trim_silence(&s, 0.01).is_none());
        assert!(trim_silence(&[], 0.01).is_none());
    }

    #[test]
    fn trims_edges_with_padding() {
        let mut s = vec![0.0; 16_000];
        s.extend(tone(TARGET_RATE, 1000));
        s.extend(vec![0.0; 16_000]);
        let t = trim_silence(&s, 0.01).unwrap();
        assert!(
            t.len() >= 16_000 + 6_000 && t.len() <= 16_000 + 7_100,
            "{}",
            t.len()
        );
    }

    #[test]
    fn wav_header_matches_data() {
        let w = encode_wav(&[0.0, 1.0, -1.0, 2.0]);
        assert_eq!(w.len(), 52);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 8);
        assert_eq!(i16::from_le_bytes(w[50..52].try_into().unwrap()), i16::MAX);
    }

    #[test]
    fn replay_keeps_the_end_and_the_duration_at_the_speaker_rate() {
        let mut input = vec![0.0; 16_000];
        input[15_999] = 0.75;
        for rate in [16_000, 44_100, 48_000] {
            let out = resample_to(&input, TARGET_RATE, rate);
            assert_eq!(out.len(), rate as usize);
            assert_eq!(out.last(), Some(&0.75));
        }
    }

    #[test]
    fn stream_resampling_matches_the_duration() {
        for rate in [8_000, 11_025, 44_100, 48_000] {
            let (mut r, mut out) = (Resampler::new(rate), vec![]);
            for chunk in tone(rate, 2000).chunks(473) {
                r.push(chunk, &mut out);
            }
            assert!(
                (out.len() as i32 - 32_000).abs() < 700,
                "{rate}: {}",
                out.len()
            );
            assert!((rms(&out) - 0.3535).abs() < 0.02, "{rate}: {}", rms(&out));
        }
    }

    #[test]
    fn single_measurement_preserves_trim_gain_and_wav() {
        let audio = decode_wav(include_bytes!("../../prosa-local/tests/audio/fala3.wav")).unwrap();
        let whisper = audio.iter().map(|x| x * 0.1).collect::<Vec<_>>();
        assert!(missing_gain(&whisper) > 1.0);
        for samples in [&audio, &whisper, &vec![0.0; 16000], &fan(2, 0.01), &vec![]] {
            for boost in [false, true] {
                let reference = measured(samples).map(|(mut pcm, gain)| {
                    if boost && gain > 1.0 {
                        pcm.iter_mut().for_each(|x| *x *= gain);
                    }
                    (
                        encode_wav(&pcm),
                        pcm,
                        if boost { missing_gain(samples) } else { 1.0 },
                    )
                });
                let combined = speech_with_gain(samples, boost)
                    .map(|(pcm, gain)| (encode_wav(&pcm), pcm, gain));
                assert!(
                    combined == reference,
                    "boost={boost}, amostras={}",
                    samples.len()
                );
            }
        }
    }

    #[test]
    fn whisper_is_found_and_boosted_but_noise_is_not_speech() {
        let quiet = |gain: f32| -> Vec<f32> {
            let mut s = vec![0.0002; 16_000];
            s.extend(tone(TARGET_RATE, 1000).iter().map(|v| v * gain));
            s.extend(vec![0.0002; 16_000]);
            s
        };
        let whisper = speech(&quiet(0.01), true).unwrap();
        assert!(rms(&whisper) > 0.03, "{}", rms(&whisper));
        assert!(rms(&speech(&quiet(0.01), false).unwrap()) < 0.004);
        // Fala em volume normal não muda.
        let normal = speech(&quiet(1.0), true).unwrap();
        assert!(normal.iter().all(|s| s.abs() <= 0.5));
        assert!(speech(&vec![0.001; 32_000], true).is_none());
        assert!(speech(&[], true).is_none());
    }

    /// Ruído de ventilador: passa-baixa de um polo, como o que o Whisper transcreveu.
    fn fan(secs: usize, level: f32) -> Vec<f32> {
        let (mut seed, mut low) = (0x2545_f491_4f6c_dd1du64, 0.0);
        let noise: Vec<f32> = (0..secs * TARGET_RATE as usize)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                low += ((seed >> 40) as f32 / 8_388_608.0 - 1.0 - low) * 0.1;
                low
            })
            .collect();
        let gain = level / rms(&noise);
        noise.iter().map(|v| v * gain).collect()
    }

    #[test]
    fn steady_noise_is_not_speech_but_speech_over_it_is() {
        for (secs, level) in [(1, 0.015), (5, 0.004), (5, 0.015), (60, 0.1)] {
            assert!(speech(&fan(secs, level), true).is_none(), "{secs} {level}");
        }
        // Sílabas da mesma altura do ruído, no meio de um minuto dele.
        let mut noisy = fan(60, 0.015);
        for syllable in 0..8 {
            let at = 480_000 + syllable * 4_000;
            for (s, t) in noisy[at..].iter_mut().zip(tone(TARGET_RATE, 150)) {
                *s += t * 0.06;
            }
        }
        assert!(speech(&noisy, true).is_some());
        // Uma palavra curta pode ser uma vogal só.
        assert!(speech(&tone(TARGET_RATE, 600), true).is_some());
    }

    #[test]
    fn wav_round_trip() {
        let samples = tone(TARGET_RATE, 100);
        let back = decode_wav(&encode_wav(&samples)).unwrap();
        assert_eq!(back.len(), samples.len());
        assert!(back
            .iter()
            .zip(&samples)
            .all(|(a, b)| (a - b).abs() < 0.001));
        assert!(decode_wav(b"RIFF").is_none());
        assert!(decode_wav(&encode_wav(&[])[..40]).is_none());
    }
}
