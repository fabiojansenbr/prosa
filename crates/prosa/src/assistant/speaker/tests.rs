use super::*;

fn classify(voices: &mut Voices, samples: &[f32]) -> Option<usize> {
    features(samples).and_then(|f| voices.assign(f))
}

fn signal(hz: f32) -> Vec<f32> {
    (0..16000)
        .map(|i| {
            let t = i as f32 * std::f32::consts::TAU / 16000.;
            let phase = hz * t + 0.35 * (4. * t).sin();
            (0.24 + 0.06 * (3. * t).cos())
                * (phase.sin() + 0.32 * (2. * phase).sin() + 0.15 * (3. * phase).sin())
        })
        .collect()
}

fn mix(a: &[f32], b: &[f32], ratio: f32) -> Vec<f32> {
    let mut mixed = a.to_owned();
    let count = (mixed.len() as f32 * ratio) as usize;
    let start = (mixed.len() - count) / 2;
    for (x, y) in mixed[start..start + count].iter_mut().zip(&b[start..]) {
        *x += y;
    }
    mixed
}

#[derive(Default, Debug)]
struct Counts {
    correct: usize,
    confused: usize,
    extra: usize,
    abstained: usize,
}

impl Counts {
    fn add(&mut self, result: Option<usize>, expected: usize) {
        match result {
            None => self.abstained += 1,
            Some(n) if n == expected => self.correct += 1,
            Some(n) if n > 4 => self.extra += 1,
            _ => self.confused += 1,
        }
    }
}

#[test]
fn synthetic_confusions() {
    let hz = [101., 147., 211., 306.];
    let mut enrolled = Voices::default();
    for (i, f) in hz.iter().enumerate() {
        assert_eq!(classify(&mut enrolled, &signal(*f)), Some(i + 1));
    }
    // Cada ensaio recomeça nos mesmos quatro grupos, sem aprender com o anterior.
    let mut clean = Counts::default();
    let mut partial = Counts::default();
    let mut ambiguous = Counts::default();
    let mut cold = 0;
    for (i, f) in hz.iter().enumerate() {
        for change in [0.96, 1., 1.04] {
            let a = signal(f * change);
            let trial = |pcm: &[f32]| classify(&mut Voices(enrolled.0.clone()), pcm);
            clean.add(trial(&a), i + 1);
            for (j, g) in hz.iter().enumerate() {
                if j != i {
                    let b = signal(*g);
                    partial.add(trial(&mix(&a, &b, 0.4)), i + 1);
                    let mixture = mix(&a, &b, 1.);
                    ambiguous.add(trial(&mixture), 0);
                    cold += usize::from(classify(&mut Voices::default(), &mixture).is_some());
                }
            }
        }
    }
    println!(
        "isolated {clean:?}, partial {partial:?}, mixed {ambiguous:?}, cold assignments {cold}"
    );
    assert_eq!(clean.correct, 12);
    assert_eq!(partial.correct, 36);
    assert!(ambiguous.abstained >= 32);
    assert_eq!(ambiguous.extra, 0);
    assert!(cold <= 20);
}

#[test]
fn public_clips() {
    // Arquivos CC0 do repositório. A identidade de quem fala não foi anotada.
    let clips = [1, 2, 3, 4].map(|i| {
        let bytes = std::fs::read(format!(
            "{}/../prosa-local/tests/audio/fala{i}.wav",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        assert_eq!(&bytes[36..40], b"data");
        let mut pcm: Vec<_> = bytes[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b) as f32 / 32768.)
            .collect();
        let rms = (pcm.iter().map(|x| x * x).sum::<f32>() / pcm.len() as f32).sqrt();
        for x in &mut pcm {
            *x *= 0.08 / rms;
        }
        pcm
    });
    let mut voices = Voices::default();
    let labels = clips.each_ref().map(|clip| classify(&mut voices, clip));
    let repeated = clips.each_ref().map(|clip| {
        let quieter: Vec<_> = clip.iter().map(|x| x * 0.7).collect();
        classify(&mut voices, &quieter)
    });
    let mut mixed = vec![];
    for (i, a) in clips.iter().enumerate() {
        for b in &clips[i + 1..] {
            let len = a.len().min(b.len());
            mixed.push(classify(
                &mut Voices(voices.0.clone()),
                &mix(&a[..len], b, 1.),
            ));
        }
    }
    println!("clips {labels:?}, repeated {repeated:?}, mixed {mixed:?}");
    assert_eq!(labels, repeated);
    assert!(labels[0].is_some() && labels[2].is_some());
    assert_ne!(labels[0], labels[2]);
    assert!(mixed.iter().all(Option::is_none));
}

#[test]
fn ambiguous_frames_do_not_shift_groups() {
    let mut voices = Voices::default();
    let a = signal(120.);
    let b = signal(237.);
    assert_eq!(classify(&mut voices, &a), Some(1));
    assert_eq!(classify(&mut voices, &b), Some(2));
    let before = voices.0.clone();
    assert_eq!(classify(&mut voices, &mix(&a, &b, 1.)), None);
    let mut split = a.clone();
    split[8000..].copy_from_slice(&b[8000..]);
    assert_eq!(classify(&mut voices, &split), None);
    assert_eq!(voices.0.len(), before.len());
    for (old, new) in before.iter().zip(voices.0) {
        assert_eq!(old.pitch, new.pitch);
        assert_eq!(old.colour, new.colour);
    }
}

#[test]
fn no_ninth_group_or_noise_label() {
    let mut voices = Voices::default();
    for i in 1..=8 {
        assert_eq!(
            voices.assign(Features {
                pitch: i as f32,
                colour: Default::default()
            }),
            Some(i)
        );
    }
    assert_eq!(
        voices.assign(Features {
            pitch: 9.,
            colour: Default::default()
        }),
        None
    );
    let mut seed = 3_u32;
    let noise: Vec<_> = (0..16000)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed as f32 / u32::MAX as f32 - 0.5
        })
        .collect();
    assert!(features(&noise).is_none());
}

#[test]
fn neighbouring_pitches() {
    // Cada par representa duas fontes sintéticas distintas com o mesmo timbre.
    // Para intervalos pequenos a heurística ainda pode fundir as duas.
    for ratio in [1.05, 1.12, 1.25, 1.5] {
        let mut counts = Counts::default();
        for hz in [90., 120., 155., 195.] {
            let mut voices = Voices::default();
            assert_eq!(classify(&mut voices, &signal(hz)), Some(1));
            counts.add(classify(&mut voices, &signal(hz * ratio)), 2);
        }
        println!("ratio {ratio} {counts:?}");
        if ratio == 1.5 {
            assert_eq!(counts.correct, 4);
        }
    }
}

#[test]
fn balanced_turns_do_not_gain_a_majority_from_sampling() {
    for (first, second) in [(125., 250.), (250., 125.)] {
        for run in [13, 1] {
            let pcm: Vec<_> = (0..26 * 640)
                .map(|i| {
                    let hz = if i / (run * 640) % 2 == 0 {
                        first
                    } else {
                        second
                    };
                    (i as f32 * std::f32::consts::TAU * hz / 16000.).sin() * 0.3
                })
                .collect();
            let mut voices = Voices::default();
            assert_eq!(
                classify(&mut voices, &pcm),
                None,
                "{run} frames at {first} Hz"
            );
            assert!(voices.0.is_empty());
        }
    }
}
