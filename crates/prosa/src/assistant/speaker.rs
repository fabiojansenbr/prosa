//! Agrupamento experimental por trecho. As características só vivem na sessão.
#[derive(Default)]
pub(super) struct Voices(Vec<Features>);

pub(super) const MAX_VOICES: usize = 8;
const LAGS: [usize; 12] = [1, 2, 4, 6, 9, 13, 18, 23, 29, 37, 47, 59];

#[derive(Clone, Copy)]
pub(super) struct Features {
    pitch: f32,
    colour: [f32; LAGS.len()],
}

fn correlation(frame: &[f32], lag: usize) -> f32 {
    let (mut ab, mut aa, mut bb) = (0., 0., 0.);
    for (&a, &b) in frame.iter().zip(&frame[lag..]) {
        ab += a * b;
        aa += a * a;
        bb += b * b;
    }
    ab / (aa * bb).sqrt().max(1e-8)
}

// Duas fontes podem sugerir um período comum. Exigir ao menos 1% da energia
// na frequência fundamental, projetando sobre um número inteiro de ciclos.
fn has_fundamental(frame: &[f32], period: usize) -> bool {
    let size = frame.len() / period * period;
    let (mut sin, mut cos, mut power) = (0., 0., 0.);
    for (i, &x) in frame[..size].iter().enumerate() {
        let (a, b) = (std::f32::consts::TAU * i as f32 / period as f32).sin_cos();
        sin += a * x;
        cos += b * x;
        power += x * x;
    }
    2. * (sin * sin + cos * cos) >= 0.01 * power * size as f32
}

pub(super) fn features(samples: &[f32]) -> Option<Features> {
    let mut voiced = Vec::with_capacity(24);
    let mut active = 0;
    // 40 ms a 8 kHz. No máximo 24 quadros distribuídos pela fala.
    let (frames, _) = samples.as_chunks::<640>();
    // Em trechos longos, amostrar pares a partir dos extremos impede que duas
    // falas de mesma duração ganhem pesos diferentes por arredondamento.
    let step = frames.len().div_ceil(24).max(1);
    let half = frames.len() / 2;
    let pairs = (0..half)
        .step_by(step)
        .flat_map(|i| [i, frames.len() - 1 - i]);
    let center = (step == 1 && frames.len() % 2 == 1).then_some(half);
    for i in pairs.chain(center) {
        let chunk = &frames[i];
        let mut frame = [0.; 320];
        for (x, [a, b]) in frame.iter_mut().zip(chunk.as_chunks::<2>().0) {
            *x = (a + b) * 0.5
        }
        let mean = frame.iter().sum::<f32>() / 320.;
        for v in &mut frame {
            *v -= mean
        }
        if frame.iter().map(|x| x * x).sum::<f32>() < 0.003 {
            continue;
        }
        active += 1;
        let mut best = 0.72;
        let mut period = 0;
        for lag in 23..110 {
            let c = correlation(&frame, lag);
            if c > best {
                period = lag;
                best = c + 0.015
            }
        }
        if period == 0 || !has_fundamental(&frame, period) {
            continue;
        }
        voiced.push(Features {
            pitch: (8000. / period as f32).ln(),
            colour: LAGS.map(|lag| correlation(&frame, lag)),
        });
    }
    if voiced.len() < 5 {
        return None;
    }
    // As partes limpas precisam dominar. Um trecho sem consenso não treina o grupo.
    voiced.sort_unstable_by(|a, b| a.pitch.total_cmp(&b.pitch));
    let pitch = voiced[voiced.len() / 2].pitch;
    voiced.retain(|frame| (frame.pitch - pitch).abs() < 0.20);
    if voiced.len() < 5 || voiced.len() * 2 <= active {
        return None;
    }
    // A mediana por atraso limita a influência de uma segunda voz passageira.
    let colour = std::array::from_fn(|i| {
        voiced.sort_unstable_by(|a, b| a.colour[i].total_cmp(&b.colour[i]));
        voiced[voiced.len() / 2].colour[i]
    });
    Some(Features { pitch, colour })
}

impl Features {
    fn difference(&self, other: &[f32; LAGS.len()]) -> f32 {
        let sum = self
            .colour
            .iter()
            .zip(other)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f32>();
        (sum / LAGS.len() as f32).sqrt()
    }
}

impl Voices {
    pub(super) fn assign(&mut self, f: Features) -> Option<usize> {
        let mut closest = (0, f32::MAX);
        let mut single = f32::MAX;
        for (i, v) in self.0.iter().enumerate() {
            let diff = f.difference(&v.colour);
            single = single.min(diff);
            let d = (v.pitch - f.pitch).abs() + 0.4 * diff;
            if d < closest.1 {
                closest = (i, d)
            }
        }
        // Com potências próximas, a autocorrelação de duas fontes independentes
        // se aproxima da média das duas. A altura sozinha pode sugerir um harmônico.
        for (i, a) in self.0.iter().enumerate() {
            for b in &self.0[..i] {
                let pair = std::array::from_fn(|j| (a.colour[j] + b.colour[j]) * 0.5);
                let diff = f.difference(&pair);
                if diff < 0.12 && diff < single * 0.60 {
                    return None;
                }
            }
        }
        if closest.1 < 0.27 {
            let v = &mut self.0[closest.0];
            v.pitch = 0.85 * v.pitch + 0.15 * f.pitch;
            for (a, b) in v.colour.iter_mut().zip(f.colour) {
                *a = 0.85 * *a + 0.15 * b
            }
            Some(closest.0 + 1)
        } else if closest.1 > 0.38 && self.0.len() < MAX_VOICES {
            self.0.push(f);
            Some(self.0.len())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_short_and_distinct_pitches() {
        assert!(features(&[0.; 16000]).is_none());
        assert!(features(&[0.3; 160]).is_none());
        let tone = |hz: f32| {
            features(
                &(0..16000)
                    .map(|i| (i as f32 * hz * std::f32::consts::TAU / 16000.).sin() * 0.3)
                    .collect::<Vec<_>>(),
            )
            .unwrap()
        };
        let mut voices = Voices::default();
        assert_eq!(voices.assign(tone(115.)), Some(1));
        assert_eq!(voices.assign(tone(230.)), Some(2));
        assert_eq!(voices.assign(tone(118.)), Some(1));
    }
}

#[cfg(test)]
#[path = "speaker/tests.rs"]
mod evaluation;
