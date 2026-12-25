//! O texto de um ditado enquanto ele cresce.
//!
//! Cada trecho é lido na pausa, sozinho, para o texto existir logo. Quando a pessoa volta a falar,
//! ele é relido junto com os trechos de antes: com a frase inteira à vista o Whisper acerta mais
//! palavras e pontua melhor, e a emenda entre trechos desaparece.
use crate::{
    segment::{Span, FRAME},
    text,
};

/// Uma janela de revisão não passa disto, e a partir de `FULL` a próxima começa outra.
const WINDOW: usize = 1_400 * FRAME;
const FULL: usize = 1_000 * FRAME;

#[derive(Default)]
pub struct Transcript {
    /// Texto que não muda mais.
    settled: String,
    /// Texto revisado da janela atual, e o áudio que ele cobre.
    revised: String,
    window: Option<Span>,
    /// Trechos lidos depois da última revisão.
    recent: Vec<(Span, String)>,
}

/// O que ler, e o texto que veio antes.
#[derive(Debug, PartialEq)]
pub struct Reading {
    pub span: Span,
    pub before: String,
}

impl Transcript {
    /// Leitura de um trecho novo.
    pub fn quick(&self, span: Span) -> Reading {
        Reading {
            span,
            before: self.text(),
        }
    }

    pub fn add(&mut self, span: Span, text: String) {
        self.recent.push((span, text));
    }

    /// Áudio a reler, se houver trecho ainda não revisado.
    pub fn revision(&mut self) -> Option<Reading> {
        let first = self.recent.first()?.0;
        let last = self.recent.last()?.0;
        if let Some(window) = self.window {
            let len = window.end - window.start;
            if len >= FULL || last.end - window.start > WINDOW {
                text::join(&mut self.settled, &self.revised);
                self.revised.clear();
                self.window = None;
            }
        }
        if self.window.is_none() && self.recent.len() == 1 {
            // Seria a mesma leitura outra vez.
            return None;
        }
        let start = self.window.map_or(first.start, |w| w.start);
        Some(Reading {
            span: Span {
                start,
                end: last.end,
            },
            before: self.settled.clone(),
        })
    }

    /// Troca o texto da janela pelo revisado, a não ser que ele tenha perdido parte da fala.
    pub fn revise(&mut self, reading: &Reading, text: String) {
        let mut known = std::mem::take(&mut self.revised);
        for (_, heard) in self.recent.drain(..) {
            text::join(&mut known, &heard);
        }
        let words = |s: &str| s.split_whitespace().count();
        let lost = words(&text) * 10 < words(&known) * 7;
        self.revised = if lost { known } else { text };
        self.window = Some(reading.span);
    }

    pub fn text(&self) -> String {
        let mut out = self.settled.clone();
        text::join(&mut out, &self.revised);
        for (_, text) in &self.recent {
            text::join(&mut out, text);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: usize, end: usize) -> Span {
        Span {
            start: start * FRAME,
            end: end * FRAME,
        }
    }

    #[test]
    fn rereading_replaces_the_window_and_long_windows_settle() {
        let mut t = Transcript::default();
        t.add(span(0, 400), "Eu fui ao.".into());
        assert_eq!(t.revision(), None, "seria a mesma leitura");
        t.add(span(410, 800), "Mercado ontem.".into());
        let r = t.revision().unwrap();
        assert_eq!((r.span, r.before.as_str()), (span(0, 800), ""));
        t.revise(&r, "Eu fui ao mercado ontem.".into());
        assert_eq!(t.text(), "Eu fui ao mercado ontem.");
        assert_eq!(t.revision(), None, "nada novo");

        t.add(span(810, 1_100), "Voltei.".into());
        let r = t.revision().unwrap();
        assert_eq!(r.span, span(0, 1_100));
        t.revise(&r, "Eu fui ao mercado ontem. Voltei.".into());
        // A janela encheu: a próxima começa depois dela, com o texto pronto como contexto.
        t.add(span(1_110, 1_300), "Dormi.".into());
        assert_eq!(t.revision(), None);
        t.add(span(1_310, 1_500), "Acordei.".into());
        let r = t.revision().unwrap();
        assert_eq!(r.span, span(1_110, 1_500));
        assert_eq!(r.before, "Eu fui ao mercado ontem. Voltei.");
        t.revise(&r, "Dormi e acordei.".into());
        assert_eq!(
            t.text(),
            "Eu fui ao mercado ontem. Voltei. Dormi e acordei."
        );
    }

    #[test]
    fn a_reading_that_lost_words_is_refused() {
        let mut t = Transcript::default();
        t.add(span(0, 400), "Um dois três quatro.".into());
        t.add(span(410, 800), "Cinco seis sete oito.".into());
        let r = t.revision().unwrap();
        t.revise(&r, "Um dois.".into());
        assert_eq!(t.text(), "Um dois três quatro. Cinco seis sete oito.");
    }
}
