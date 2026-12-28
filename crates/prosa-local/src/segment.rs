//! Onde a fala começa, onde pausa e onde dá para cortar sem partir uma palavra.
//!
//! As decisões dependem só do áudio, nunca da velocidade do computador: o mesmo ditado é cortado
//! nos mesmos lugares numa máquina rápida e numa lenta.

pub const RATE: usize = 16_000;
/// 20 ms, o mesmo passo que o Whisper usa por dentro.
pub const FRAME: usize = RATE / 50;
/// Silêncio mantido depois da fala: cobre o fim de palavra que se apaga abaixo do limiar.
const TAIL: usize = 8;
/// Áudio mantido antes da fala: um "s" ou "f" inicial começa abaixo do limiar.
const HEAD: usize = 10;
/// Quadros seguidos acima do limiar para contar como fala; menos que isso é clique ou batida.
const ONSET: usize = 3;
/// Janela em que o ruído do ambiente é medido.
const NOISE_WINDOW: usize = 500;

/// Quanta pausa basta para fechar um trecho, conforme o tamanho dele. Trecho curto dá pouco
/// contexto ao Whisper e trecho longo atrasa o texto final.
#[derive(Debug, Clone, Copy)]
pub struct Policy {
    /// Duração mínima entre o primeiro e o último quadro de fala, sem as margens.
    min_speech: usize,
    /// (tamanho mínimo do trecho em quadros, pausa em quadros), do menor ao maior.
    pub steps: [(usize, usize); 5],
    /// Sem pausa nenhuma, corta no ponto mais baixo ao chegar aqui.
    pub limit: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            min_speech: 0,
            steps: [(0, 60), (150, 35), (250, 20), (400, 12), (700, 8)],
            limit: 400,
        }
    }
}

impl Policy {
    fn needed(&self, frames: usize) -> usize {
        let step = self.steps.iter().rev().find(|s| frames >= s.0);
        step.map_or(usize::MAX, |s| s.1)
    }
}

/// Trecho com fala, em amostras desde o início da gravação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// Acompanha o som quadro a quadro.
pub struct Segmenter {
    policy: Policy,
    levels: Vec<f32>,
    /// Níveis anteriores ao áudio da janela, usados só para estimar o ruído.
    history: usize,
    /// Amostras do quadro que ainda não encheu.
    pending: Vec<f32>,
    /// Primeiro quadro que o próximo trecho pode usar.
    from: usize,
    /// Primeiro quadro de fala do trecho atual.
    first: Option<usize>,
    /// Último quadro de fala, mais um.
    last: usize,
    run: usize,
}

impl Segmenter {
    pub fn new() -> Self {
        Self {
            policy: Policy::default(),
            levels: vec![],
            history: 0,
            pending: Vec::with_capacity(FRAME),
            from: 0,
            first: None,
            last: 0,
            run: 0,
        }
    }

    pub(super) fn for_meeting() -> Self {
        // Cada trecho da reunião começa uma transcrição independente. Dar tempo para
        // completar a frase e não enviar estalos isolados de menos de 120 ms ao Whisper.
        Self {
            policy: Policy {
                min_speech: 6,
                steps: [(0, 80), (150, 60), (250, 45), (400, 30), (500, 18)],
                limit: 600,
            },
            ..Self::new()
        }
    }

    pub(super) fn for_review() -> Self {
        // Na revisão do Assistente a fala inteira já está disponível. Reunir frases
        // próximas permite que o Whisper releia o conjunto na janela de 28 s.
        Self {
            policy: Policy {
                min_speech: 0,
                steps: [(0, 95), (250, 75), (500, 55), (750, 30), (950, 16)],
                limit: 1100,
            },
            ..Self::new()
        }
    }

    /// A cauda após o corte será processada de novo. Sem o histórico, um ruído
    /// antes ignorado pode virar uma nova fala quando o limiar volta ao inicial.
    pub(super) fn restart_at(&mut self, samples: usize) {
        self.levels.truncate(self.history + samples / FRAME);
        self.levels
            .drain(..self.levels.len().saturating_sub(NOISE_WINDOW));
        *self = Self {
            history: self.levels.len(),
            levels: std::mem::take(&mut self.levels),
            policy: self.policy,
            ..Self::new()
        };
    }

    /// Recebe áudio e devolve os trechos que ele fechou.
    pub fn push(&mut self, mut pcm: &[f32]) -> Vec<Span> {
        let mut closed = vec![];
        while !pcm.is_empty() {
            let take = (FRAME - self.pending.len()).min(pcm.len());
            self.pending.extend_from_slice(&pcm[..take]);
            pcm = &pcm[take..];
            if self.pending.len() == FRAME {
                self.levels.push(rms(&self.pending));
                self.pending.clear();
                closed.extend(self.step());
            }
        }
        closed
    }

    fn step(&mut self) -> Option<Span> {
        let now = self.levels.len() - self.history;
        if self.levels[self.levels.len() - 1] >= self.threshold() {
            self.run += 1;
            if self.run >= ONSET {
                self.first.get_or_insert(now - self.run);
                self.last = now;
            }
        } else {
            self.run = 0;
        }
        let first = self.first?;
        let quiet = now - self.last;
        if quiet > 0 && quiet >= self.policy.needed(self.last - first) {
            return self.close(now);
        }
        if now - first >= self.policy.limit {
            return self.split();
        }
        None
    }

    /// Fecha o trecho na pausa atual. O próximo começa do meio dela em diante.
    fn close(&mut self, now: usize) -> Option<Span> {
        let span = self.open();
        self.from = self.last + (now - self.last) / 2;
        self.first = None;
        span
    }

    /// Fala sem pausa: corta no ponto mais baixo da segunda metade, com folga dos dois lados.
    fn split(&mut self) -> Option<Span> {
        let now = self.levels.len() - self.history;
        let first = self.first?;
        let middle = first + (now - first) / 2;
        let cut = (middle..now - 10)
            .min_by(|&a, &b| self.around(a).total_cmp(&self.around(b)))
            .unwrap_or(now);
        let start = first.saturating_sub(HEAD).max(self.from);
        self.from = cut;
        // Sem fala depois do corte, o próximo trecho começa quando ela voltar.
        self.first = (cut < self.last).then_some(cut);
        Some(Span {
            start: start * FRAME,
            end: (cut + 1) * FRAME,
        })
    }

    /// Volume médio de 100 ms em volta do quadro.
    fn around(&self, i: usize) -> f32 {
        let i = self.history + i;
        let w = &self.levels[i.saturating_sub(2)..(i + 3).min(self.levels.len())];
        w.iter().sum::<f32>() / w.len() as f32
    }

    /// Trecho em aberto, do começo da fala ao fim do que já se ouviu dela.
    pub fn open(&self) -> Option<Span> {
        let first = self.first?;
        if self.last - first < self.policy.min_speech {
            return None;
        }
        Some(Span {
            start: first.saturating_sub(HEAD).max(self.from) * FRAME,
            end: (self.last + TAIL) * FRAME,
        })
    }

    /// Há quanto tempo, em quadros, ninguém fala.
    pub fn quiet(&self) -> usize {
        self.levels.len() - self.history - self.last
    }

    /// Volume que separa fala de fundo: acompanha o ruído do ambiente, e num ambiente quieto a
    /// própria voz, para que o eco dela não emende duas frases.
    fn threshold(&self) -> f32 {
        let recent = &self.levels[self.levels.len().saturating_sub(NOISE_WINDOW)..];
        if recent.len() < 25 {
            return 0.004;
        }
        let mut sorted = recent.to_vec();
        let at = |s: &mut Vec<f32>, q: usize| {
            let i = (s.len() - 1) * q / 100;
            *s.select_nth_unstable_by(i, f32::total_cmp).1
        };
        let (noise, voice) = (at(&mut sorted, 10), at(&mut sorted, 95));
        (noise * 2.5).max(voice * 0.08).clamp(0.0015, 0.03)
    }
}

pub fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Voz de mentira: um tom que treme um pouco. Volume zero é silêncio com um chiado leve.
    fn sound(parts: &[(f32, f32)]) -> Vec<f32> {
        let mut out = vec![];
        for &(seconds, volume) in parts {
            for _ in 0..(seconds * RATE as f32) as usize {
                let t = out.len() as f32 / RATE as f32;
                let voice = (t * 1300.0).sin() * (1.0 + 0.2 * (t * 25.0).sin()) * volume;
                out.push(voice + (t * 9000.0).sin() * 0.0005);
            }
        }
        out
    }

    fn cut(pcm: &[f32], block: usize) -> Vec<Span> {
        let mut s = Segmenter::new();
        let mut spans: Vec<Span> = pcm.chunks(block).flat_map(|b| s.push(b)).collect();
        spans.extend(s.open());
        spans
    }

    #[test]
    fn silence_and_clicks_have_no_speech() {
        assert_eq!(cut(&sound(&[(5.0, 0.0)]), 320), []);
        assert_eq!(cut(&sound(&[(1.0, 0.0), (0.02, 0.5), (2.0, 0.0)]), 320), []);
    }

    #[test]
    fn a_pause_closes_and_no_speech_is_left_out() {
        let pcm = sound(&[(0.5, 0.0), (4.0, 0.2), (1.0, 0.0), (3.0, 0.2), (0.5, 0.0)]);
        let spans = cut(&pcm, 320);
        assert_eq!(spans.len(), 2, "{spans:?}");
        let second = |s: f32| (s * RATE as f32) as usize;
        assert!(spans[0].start <= second(0.5) && spans[0].end >= second(4.5));
        assert!(spans[1].start <= second(5.5) && spans[1].end >= second(8.5));
        // A pausa fica de fora, e os trechos não se sobrepõem.
        assert!(spans[0].end < second(5.0) && spans[0].end <= spans[1].start);
    }

    #[test]
    fn the_cuts_do_not_depend_on_the_block_size() {
        let pcm = sound(&[(3.5, 0.1), (0.8, 0.0), (6.0, 0.3), (0.5, 0.0), (12.0, 0.1)]);
        let small = cut(&pcm, 97);
        assert!(small.len() >= 3);
        assert_eq!(small, cut(&pcm, pcm.len()));
    }

    #[test]
    fn speech_without_pauses_is_split_at_the_quietest_point() {
        let limit = Policy::default().limit * FRAME;
        let dip = limit as f32 / RATE as f32 * 0.8;
        let spans = cut(&sound(&[(dip, 0.2), (0.06, 0.03), (dip, 0.2)]), 320);
        assert_eq!(spans.len(), 2, "{spans:?}");
        let at = spans[1].start as f32 / RATE as f32;
        assert!((at - dip).abs() < 0.1, "{at} {dip}");
        assert!(spans[0].end >= spans[1].start);
    }

    #[test]
    fn a_single_word_closes_after_a_long_pause() {
        let spans = cut(
            &sound(&[(0.5, 0.0), (0.4, 0.2), (30.0, 0.0), (0.4, 0.2), (1.0, 0.0)]),
            320,
        );
        assert_eq!(spans.len(), 2, "{spans:?}");
        assert!(spans.iter().all(|s| s.end - s.start < RATE), "{spans:?}");
    }

    #[test]
    fn a_quiet_voice_in_a_quiet_room_is_heard() {
        assert_eq!(
            cut(&sound(&[(1.0, 0.0), (3.0, 0.01), (1.0, 0.0)]), 320).len(),
            1
        );
    }
}
