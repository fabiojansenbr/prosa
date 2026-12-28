//! Agrupamento experimental por trecho. As características só vivem na sessão.
#[derive(Default)]
pub(super) struct Voices(Vec<Features>);

#[derive(Clone, Copy)]
pub(super) struct Features {
    pitch: f32,
    colour: [f32; 6],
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

pub(super) fn features(samples: &[f32]) -> Option<Features> {
    let mut pitches = vec![];
    let mut colour = [0.; 6];
    // 40 ms a 8 kHz. No máximo 24 quadros distribuídos pela fala.
    let (frames, _) = samples.as_chunks::<640>();
    let step = frames.len().div_ceil(24).max(1);
    for chunk in frames.iter().step_by(step) {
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
        let mut best = 0.54;
        let mut period = 0;
        for lag in 23..110 {
            let c = correlation(&frame, lag);
            if c > best {
                period = lag;
                best = c + 0.015
            }
        }
        if period == 0 {
            continue;
        }
        pitches.push((8000. / period as f32).ln());
        for (value, lag) in colour.iter_mut().zip([1, 2, 4, 6, 9, 13]) {
            *value += correlation(&frame, lag);
        }
    }
    if pitches.len() < 5 {
        return None;
    }
    pitches.sort_by(f32::total_cmp);
    let pitch = pitches[pitches.len() / 2];
    if pitches[3 * pitches.len() / 4] - pitches[pitches.len() / 4] > 0.32 {
        return None;
    }
    for value in &mut colour {
        *value /= pitches.len() as f32
    }
    Some(Features { pitch, colour })
}

impl Voices {
    pub(super) fn assign(&mut self, f: Features) -> Option<usize> {
        let mut closest = (0, f32::MAX);
        for (i, v) in self.0.iter().enumerate() {
            let diff = v
                .colour
                .iter()
                .zip(f.colour)
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f32>()
                / 6.;
            let d = (v.pitch - f.pitch).abs() + 0.4 * diff.sqrt();
            if d < closest.1 {
                closest = (i, d)
            }
        }
        if closest.1 < 0.27 {
            let v = &mut self.0[closest.0];
            v.pitch = 0.85 * v.pitch + 0.15 * f.pitch;
            for (a, b) in v.colour.iter_mut().zip(f.colour) {
                *a = 0.85 * *a + 0.15 * b
            }
            Some(closest.0 + 1)
        } else if closest.1 > 0.38 && self.0.len() < 8 {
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
