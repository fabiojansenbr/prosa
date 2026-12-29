//! Adaptação opcional durante a sessão. Guarda somente medidas por entrada
//! selecionada. A entrada padrão do sistema é uma única escolha.
use crate::{app::lock, pipeline::TAIL};
use prosa_core::{audio, config::Config, session::Mode};
use std::{collections::VecDeque, sync::Mutex, time::Duration};

#[derive(Clone, Copy)]
pub struct Tuning {
    generation: u64,
    pub gain: f32,
    pub tail: Duration,
}

#[derive(Default)]
struct State {
    generation: u64,
    inputs: VecDeque<(String, Tuning)>,
}

#[derive(Default)]
pub struct Profiles(Mutex<State>);

impl Profiles {
    pub fn clear(&self) {
        let mut state = lock(&self.0);
        state.generation = state.generation.wrapping_add(1);
        state.inputs.clear();
    }

    pub fn begin(&self, cfg: &Config, mode: Mode) -> Option<Tuning> {
        if !cfg.voice_profile || mode != Mode::Dictate {
            return None;
        }
        let state = lock(&self.0);
        let mut tuning = state
            .inputs
            .iter()
            .find(|(id, _)| *id == cfg.microphone)
            .map_or(
                Tuning {
                    generation: state.generation,
                    gain: 1.0,
                    tail: TAIL,
                },
                |(_, t)| *t,
            );
        if !cfg.whisper_boost {
            tuning.gain = 1.0;
        }
        Some(tuning)
    }

    /// Usar apenas a fala recortada, com o ganho que o ditado realmente aplicou.
    pub fn observe(&self, previous: Tuning, cfg: &Config, pcm: &[f32], gain: f32, words: u32) {
        if !cfg.voice_profile || words < 3 || pcm.len() < audio::TARGET_RATE as usize {
            return;
        }
        // A folga de até 200 ms em cada ponta não faz parte do ritmo.
        // Só somar uma pausa à duração quando a voz voltar.
        let frame = audio::TARGET_RATE as usize / 50;
        let mut span = 0;
        let (mut speech, mut gap, mut pause) = (0, 0, 0);
        for block in pcm.chunks(frame) {
            if audio::rms(block) < 0.003 {
                gap += 1;
            } else {
                if speech > 0 {
                    pause = pause.max(gap);
                    span += gap * frame;
                }
                span += block.len();
                speech += 1;
                gap = 0;
            }
        }
        if speech < 20 {
            return;
        }
        let seconds = span as f32 / audio::TARGET_RATE as f32;
        let slow = words as f32 / seconds < 1.8;
        // A adaptação só amplia a proteção em até 70 ms. A decisão de
        // encurtar em silêncio confirmado continua com o relógio da captura.
        let extra = if slow { 35 } else { 0 } + if pause >= 20 { 35 } else { 0 };
        let mut next = Tuning {
            gain: if cfg.whisper_boost {
                gain.clamp(1.0, 12.0)
            } else {
                1.0
            },
            tail: TAIL + Duration::from_millis(extra),
            ..previous
        };
        let mut state = lock(&self.0);
        if previous.generation != state.generation {
            return;
        }
        if let Some(index) = state
            .inputs
            .iter()
            .position(|(id, _)| *id == cfg.microphone)
        {
            let (_, prior) = state.inputs.remove(index).unwrap();
            next.tail = (prior.tail + next.tail) / 2;
            next.gain = (prior.gain + next.gain) / 2.0;
        }
        state.inputs.push_front((cfg.microphone.clone(), next));
        state.inputs.truncate(8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(input: &str) -> Config {
        Config {
            microphone: input.into(),
            voice_profile: true,
            ..Config::default()
        }
    }

    #[test]
    fn opt_in_microphone_profiles_follow_voice_pace_and_reject_late_samples() {
        let voices = Profiles::default();
        let mut headset = cfg("fone");
        let desk = cfg("mesa");
        let long_pause = [[0.2; 16000], [0.0; 16000], [0.2; 16000]].concat();
        let begin = |cfg: &Config| voices.begin(cfg, Mode::Dictate).unwrap();
        let first = begin(&headset);
        assert_eq!(first.gain, 1.0);
        assert_eq!(first.tail, TAIL);
        voices.observe(first, &headset, &long_pause, 4.0, 4);
        assert_eq!(begin(&headset).gain, 4.0);
        assert!(begin(&headset).tail > TAIL);
        assert_eq!(begin(&desk).gain, 1.0);
        voices.observe(begin(&desk), &desk, &[0.2; 32000], 2.0, 8);
        assert_eq!(begin(&desk).tail, TAIL);
        assert_eq!(begin(&desk).gain, 2.0);
        headset.whisper_boost = false;
        assert_eq!(begin(&headset).gain, 1.0);
        let pending = begin(&desk);
        voices.clear();
        voices.observe(pending, &desk, &long_pause, 4.0, 4);
        assert_eq!(begin(&desk).gain, 1.0);
        assert_eq!(begin(&headset).tail, TAIL);
        assert!(voices.begin(&desk, Mode::Ask).is_none());
        assert!(voices.begin(&Config::default(), Mode::Dictate).is_none());
    }

    #[test]
    fn pause_and_pace_add_independent_margins() {
        let voices = Profiles::default();
        let continuous = [0.2; 48000];
        let paused = [[0.2; 16000], [0.0; 16000], [0.2; 16000]].concat();
        for (input, pcm, words, extra) in [
            ("rápido", continuous.as_slice(), 9, 0),
            ("rápido com pausa", paused.as_slice(), 9, 35),
            ("lento", continuous.as_slice(), 4, 35),
            ("lento com pausa", paused.as_slice(), 4, 70),
        ] {
            let cfg = cfg(input);
            let begin = || voices.begin(&cfg, Mode::Dictate).unwrap();
            voices.observe(begin(), &cfg, pcm, 1.0, words);
            assert_eq!(begin().tail, TAIL + Duration::from_millis(extra), "{input}");
        }
    }

    #[test]
    fn silence_at_the_edges_does_not_slow_down_the_voice_profile() {
        // Três palavras em 1,5 s. O recorte pode manter 200 ms de cada lado.
        let voice = [0.2; 24_000];
        for (before, after) in [(0, 0), (3200, 0), (0, 3200), (3200, 3200)] {
            let mut pcm = vec![0.0; before];
            pcm.extend_from_slice(&voice);
            pcm.resize(pcm.len() + after, 0.0);
            let profiles = Profiles::default();
            let cfg = cfg("fone");
            let begin = || profiles.begin(&cfg, Mode::Dictate).unwrap();
            profiles.observe(begin(), &cfg, &pcm, 3.0, 3);
            assert_eq!(begin().gain, 3.0);
            assert_eq!(begin().tail, TAIL, "{before}, {after}");
        }
        // Os mesmos 200 ms entre duas palavras contam no ritmo, mesmo
        // abaixo dos 400 ms que acionam a margem por pausa longa.
        let mut pcm = voice.to_vec();
        pcm[9_600..12_800].fill(0.0);
        pcm.extend_from_slice(&[0.2; 3200]);
        let profiles = Profiles::default();
        let cfg = cfg("fone");
        let begin = || profiles.begin(&cfg, Mode::Dictate).unwrap();
        profiles.observe(begin(), &cfg, &pcm, 3.0, 3);
        assert_eq!(begin().tail, TAIL + Duration::from_millis(35));
    }

    #[test]
    fn a_breath_or_uncertain_reading_does_not_calibrate_the_microphone() {
        let voices = Profiles::default();
        let cfg = cfg("mesa");
        let begin = || voices.begin(&cfg, Mode::Dictate).unwrap();
        for (pcm, words) in [
            (vec![0.0; 32000], 10),
            (vec![0.1; 1600], 4),
            (vec![0.3; 32000], 1),
        ] {
            voices.observe(begin(), &cfg, &pcm, 6.0, words);
            assert_eq!(begin().gain, 1.0);
        }
        voices.observe(begin(), &cfg, &[0.2; 64000], 3.0, 4);
        assert!(begin().tail > TAIL);
    }
}
