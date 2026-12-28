//! Janela de áudio contínuo. O segmentador decide as pausas e cortes, mas seu histórico
//! de níveis e as amostras são reciclados mesmo após horas sem nenhuma pausa.
use crate::segment::{Segmenter, Span, FRAME, RATE};

pub struct Window {
    detector: Segmenter,
    pcm: Vec<f32>,
    last_preview: usize,
}
impl Default for Window {
    fn default() -> Self {
        Self {
            detector: Segmenter::new(),
            pcm: Vec::new(),
            last_preview: 0,
        }
    }
}

pub struct Excerpt {
    pub pcm: Vec<f32>,
    pub provisional: bool,
    /// Distância entre o começo do trecho e o último bloco recebido.
    pub ago_ms: u64,
}
impl Window {
    pub fn for_meeting() -> Self {
        Self {
            detector: Segmenter::for_meeting(),
            ..Self::default()
        }
    }

    pub fn for_review() -> Self {
        Self {
            detector: Segmenter::for_review(),
            ..Self::default()
        }
    }

    fn excerpt(&self, span: Span, provisional: bool) -> Excerpt {
        Excerpt {
            pcm: self.pcm[span.start..span.end.min(self.pcm.len())].to_vec(),
            provisional,
            ago_ms: ((self.pcm.len() - span.start) * 1000 / RATE) as u64,
        }
    }

    fn retain(&mut self, from: usize) {
        self.pcm.drain(..from);
        self.detector.restart_at(from);
        self.detector.push(&self.pcm);
        self.last_preview = 0;
    }

    pub fn push(&mut self, block: &[f32], preview: bool) -> Vec<Excerpt> {
        self.push_at_interval(block, preview, 2 * RATE)
    }

    pub fn captions(&mut self, block: &[f32], preview: bool) -> Vec<Excerpt> {
        self.push_at_interval(block, preview, RATE * 9 / 10)
    }

    fn push_at_interval(&mut self, block: &[f32], preview: bool, interval: usize) -> Vec<Excerpt> {
        let mut out = vec![];
        for frame in block.chunks(FRAME) {
            self.pcm.extend_from_slice(frame);
            if let Some(span) = self.detector.push(frame).first().copied() {
                out.push(self.excerpt(span, false));
                // Na fala contínua o corte pode sair alguns segundos antes do fim.
                self.retain(span.end.min(self.pcm.len()));
            } else if self.pcm.len() > 12 * RATE && self.detector.open().is_none() {
                self.retain(self.pcm.len() - RATE / 4);
            }
        }
        if preview {
            if let Some(span) = self.detector.open() {
                if self.pcm.len() - self.last_preview.max(span.start) >= interval {
                    out.push(self.excerpt(span, true));
                    self.last_preview = self.pcm.len();
                }
            }
        }
        out
    }

    pub fn finish(&self) -> Option<Excerpt> {
        self.detector.open().map(|s| self.excerpt(s, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meeting_keeps_a_paused_question_together() {
        let mut w = Window::for_meeting();
        for _ in 0..2 {
            assert!(w.push(&[0.15; RATE * 3], false).is_empty());
            assert!(w.push(&[0.; RATE], false).is_empty());
            assert!(w.push(&[0.12; RATE], false).is_empty());
            let out = w.push(&[0.; RATE * 2], false);
            assert_eq!(out.len(), 1);
            assert!(out[0].pcm.len() >= RATE * 5);
            assert!(w.finish().is_none());
        }
    }

    #[test]
    fn meeting_ignores_an_isolated_bump_but_keeps_a_short_reply() {
        let mut w = Window::for_meeting();
        assert!(w.push(&[0.15; FRAME * 4], true).is_empty());
        assert!(w.finish().is_none());
        assert!(w.push(&[0.; RATE * 2], true).is_empty());
        w.push(&[0.12; RATE / 4], false);
        assert!(w.finish().is_some());
    }

    #[test]
    fn a_pause_does_not_turn_background_noise_into_a_new_utterance() {
        // Com o limiar reiniciado, o ruído no fim de fala2.wav virava uma quinta fala.
        let mut w = Window::for_meeting();
        let mut clips = vec![];
        for wav in [
            &include_bytes!("../tests/audio/fala1.wav")[..],
            &include_bytes!("../tests/audio/fala2.wav")[..],
            &include_bytes!("../tests/audio/fala3.wav")[..],
            &include_bytes!("../tests/audio/fala4.wav")[..],
        ] {
            let pcm: Vec<_> = wav[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&b| i16::from_le_bytes(b) as f32 / 32768.)
                .collect();
            for block in pcm.chunks(800) {
                clips.extend(w.push(block, false));
            }
            clips.extend(w.push(&[0.; RATE * 4 / 5], false));
        }
        clips.extend(w.finish());
        assert_eq!(clips.len(), 4);
        assert!(clips.iter().all(|clip| clip.pcm.len() > RATE * 2));
    }

    #[test]
    fn review_keeps_context_across_short_pauses_and_after_reset() {
        let mut w = Window::for_review();
        for _ in 0..2 {
            assert!(w.push(&[0.15; RATE * 4], false).is_empty());
            assert!(w.push(&[0.; RATE], false).is_empty());
            assert!(w.push(&[0.15; RATE * 3], false).is_empty());
            let out = w.push(&[0.; RATE * 2], false);
            assert_eq!(out.len(), 1);
            assert!(out[0].pcm.len() >= RATE * 8);
        }
    }
    #[test]
    fn captions_preview_before_one_second() {
        let mut w = Window::default();
        assert!(w.captions(&[0.12; RATE], true)[0].provisional);
        assert!(w
            .captions(&[0.; RATE], false)
            .iter()
            .all(|e| !e.provisional));
    }
    #[test]
    fn silence_then_speech_then_stop() {
        let mut w = Window::default();
        for _ in 0..80 {
            assert!(w.push(&[0.; RATE], true).is_empty());
            assert!(w.pcm.len() <= 12 * RATE)
        }
        assert!(w.finish().is_none());
        assert!(w.push(&[0.12; RATE * 3], true)[0].provisional);
        assert!(!w.finish().unwrap().provisional);
        assert_eq!(w.push(&[0.; RATE * 2], true).len(), 1);
        assert!(w.finish().is_none());
    }
    #[test]
    #[ignore = "simulação de duas horas"]
    fn two_hours() {
        let mut w = Window::default();
        let mut count = 0;
        for second in 0..7200 {
            let amplitude = if second % 60 < 12 { 0. } else { 0.15 };
            count += w.push(&[amplitude; RATE], false).len();
            assert!(w.pcm.len() < 21 * RATE);
            assert!(w.detector.open().is_none() || amplitude > 0. || second % 60 < 2);
        }
        assert!(count > 600);
    }
    #[test]
    fn continuous_audio_is_bounded() {
        let mut w = Window::default();
        let mut count = 0;
        for _ in 0..120 {
            count += w.push(&[0.15; RATE], false).len();
            assert!(w.pcm.len() < 10 * RATE)
        }
        assert!(count >= 14);
    }
}
