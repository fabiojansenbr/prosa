//! Ganho do fluxo mono de 16 kHz. A decisão depende das amostras anteriores,
//! não do tamanho dos blocos ou de quando o reconhecedor ficou pronto.
use std::borrow::Cow;

const HEADROOM: f32 = 0.95;
// Preserva a margem entre picos próximos. Depois, o ganho dobra a cada 0,5 s.
const HOLD: usize = 1_600;
const RELEASE: f32 = 1.0000867; // 2^(1/8000)

pub(super) struct LiveGain {
    requested: f32,
    current: f32,
    hold: usize,
}

impl LiveGain {
    pub(super) fn new(gain: f32) -> Self {
        let requested = if gain.is_finite() { gain.max(1.0) } else { 1.0 };
        Self {
            requested,
            current: requested,
            hold: 0,
        }
    }

    /// A captura já trocou amostras não finitas por silêncio. Nunca reduzir
    /// abaixo do volume original. Um pico de entrada já alto dispensa reforço.
    pub(super) fn apply<'a>(&mut self, samples: &'a [f32]) -> Cow<'a, [f32]> {
        if self.requested == 1.0 || samples.is_empty() {
            return Cow::Borrowed(samples);
        }
        let mut out = Vec::with_capacity(samples.len());
        for &sample in samples {
            if self.hold > 0 {
                self.hold -= 1;
            } else if self.current < self.requested {
                self.current = (self.current * RELEASE).min(self.requested);
            }
            let value = sample * self.current;
            if value.abs() >= 1.0 {
                self.current = (HEADROOM / sample.abs()).max(1.0);
                self.hold = HOLD;
                out.push((sample * self.current).clamp(-1.0, 1.0));
            } else {
                out.push(value);
            }
        }
        Cow::Owned(out)
    }
}

/// O modelo pode abrir depois de a captura terminar. A decisão sobre a
/// leitura final independe de quanto o motor já recebeu.
pub(crate) fn would_clip(samples: &[f32], gain: f32) -> bool {
    gain > 1.0 && samples.iter().any(|s| (s * gain).abs() >= 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_and_invalid_requests_borrow_the_original() {
        let raw = [-1.0, -0.2, 0.0, 0.99, 1.0];
        for gain in [0.0, 0.9, 1.0, f32::INFINITY, f32::NAN] {
            let out = LiveGain::new(gain).apply(&raw);
            assert!(matches!(out, Cow::Borrowed(_)));
            assert_eq!(out.as_ref(), raw);
        }
    }

    #[test]
    fn ordinary_boost_matches_the_previous_linear_signal() {
        let raw = [-0.49, -0.2, 0.0, 0.49];
        assert!(!would_clip(&raw, 2.0));
        assert_eq!(
            LiveGain::new(2.0).apply(&raw).as_ref(),
            raw.map(|x| x * 2.0)
        );
        assert!(would_clip(&[0.5], 2.0));
        assert!(would_clip(&[-0.51], 2.0));
        assert!(!would_clip(&[1.0], 1.0));
        assert!(!would_clip(&[], 12.0));
    }

    #[test]
    fn holds_after_a_peak_then_recovers_without_exceeding_the_request() {
        let mut gain = LiveGain::new(4.0);
        let raw = [0.1, -0.99, 0.98, 1.0, -1.0];
        assert_eq!(gain.apply(&raw).as_ref(), &[0.4, -0.99, 0.98, 1.0, -1.0]);
        assert!(gain.apply(&[]).is_empty());
        assert_eq!(gain.apply(&[0.1; HOLD]).as_ref(), &[0.1; HOLD]);
        let quiet = vec![0.1; 17_000];
        let out = gain.apply(&quiet);
        assert!(out.windows(2).all(|s| s[0] <= s[1]));
        assert!((out[7999] - 0.2).abs() < 0.001);
        assert_eq!(out.last(), Some(&0.4));
    }

    #[test]
    fn same_speech_with_any_block_size_and_no_extra_clipping() {
        let wav = include_bytes!("../../../prosa-local/tests/audio/fala3.wav");
        let raw = prosa_core::audio::decode_wav(wav).unwrap();
        for gain in [2.05, 3.1, 5.2] {
            let expected = LiveGain::new(gain).apply(&raw);
            assert!(raw.iter().any(|s| (s * gain).abs() > 1.0));
            assert_eq!(expected.len(), raw.len());
            for (&sample, &value) in raw.iter().zip(expected.iter()) {
                assert!(value.abs() < 1.0);
                assert!(value.abs() >= sample.abs());
                assert!(value.abs() <= sample.abs() * gain);
                assert!(value * sample >= 0.0);
            }
            for chunk in [1, 319, 320, 321, 800] {
                let mut live = LiveGain::new(gain);
                for (input, output) in raw.chunks(chunk).zip(expected.chunks(chunk)) {
                    assert_eq!(live.apply(input).as_ref(), output);
                }
            }
        }
    }
}
