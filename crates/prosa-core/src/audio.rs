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
    if from == TARGET_RATE || input.is_empty() || from == 0 {
        return input.to_vec();
    }
    let ratio = from as f64 / TARGET_RATE as f64;
    let len = (input.len() as f64 / ratio).floor() as usize;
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
}
