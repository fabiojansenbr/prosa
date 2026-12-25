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

    /// Conserta o fim do que já se leu, cortado no meio da fala, e o começo de `next`, que vem em
    /// seguida; ver [`text::mend`].
    pub fn mend(&mut self, longer: &str, next: &mut String) {
        let last = match self.recent.last_mut() {
            Some((_, text)) => text,
            None => &mut self.revised,
        };
        if let Some((before, after)) = text::mend(last, longer, next) {
            (*last, *next) = (before, after);
        }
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
        if last.end - start > WINDOW {
            // Ninguém teve tempo de reler: fica como está.
            self.settled = self.text();
            self.revised.clear();
            self.recent.clear();
            return None;
        }
        Some(Reading {
            span: Span {
                start,
                end: last.end,
            },
            before: self.settled.clone(),
        })
    }

    /// Troca o texto da janela pelo revisado, sem perder a fala que ele tenha pulado.
    pub fn revise(&mut self, reading: &Reading, text: &str) {
        let mut known = vec![(self.window, self.revised.as_str())];
        known.extend(
            self.recent
                .iter()
                .map(|(span, heard)| (Some(*span), heard.as_str())),
        );
        // Um trecho que passa do começo do seguinte foi cortado no meio da fala.
        let next = known.iter().skip(1).map(|k| k.0).chain([None]);
        let cut =
            |(a, b): (Option<Span>, Option<Span>)| a.zip(b).is_some_and(|(a, b)| a.end > b.start);
        let parts: Vec<_> = known
            .iter()
            .zip(next)
            .map(|(k, next)| (k.1, cut((k.0, next))))
            .collect();
        self.revised = text::merge(&parts, text);
        self.recent.clear();
        self.window = Some(reading.span);
    }

    /// Com mais este trecho, os que esperam revisão não caberiam numa janela só?
    pub fn is_full(&self, next: Span) -> bool {
        let first = self.recent.first();
        first.is_some_and(|(first, _)| next.end - first.start > WINDOW)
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
        t.revise(&r, "Eu fui ao mercado ontem.");
        assert_eq!(t.text(), "Eu fui ao mercado ontem.");
        assert_eq!(t.revision(), None, "nada novo");

        t.add(span(810, 1_100), "Voltei.".into());
        let r = t.revision().unwrap();
        assert_eq!(r.span, span(0, 1_100));
        t.revise(&r, "Eu fui ao mercado ontem. Voltei.");
        // A janela encheu: a próxima começa depois dela, com o texto pronto como contexto.
        t.add(span(1_110, 1_300), "Dormi.".into());
        assert_eq!(t.revision(), None);
        t.add(span(1_310, 1_500), "Acordei.".into());
        let r = t.revision().unwrap();
        assert_eq!(r.span, span(1_110, 1_500));
        assert_eq!(r.before, "Eu fui ao mercado ontem. Voltei.");
        t.revise(&r, "Dormi e acordei.");
        assert_eq!(
            t.text(),
            "Eu fui ao mercado ontem. Voltei. Dormi e acordei."
        );
    }

    #[test]
    fn a_reading_that_skipped_speech_does_not_erase_it() {
        let mut t = Transcript::default();
        t.add(span(0, 400), "Um dois três quatro.".into());
        t.add(span(410, 800), "Cinco seis sete oito.".into());
        let r = t.revision().unwrap();
        t.revise(&r, "Um dois três quatro.");
        assert_eq!(t.text(), "Um dois três quatro. Cinco seis sete oito.");
    }
}
