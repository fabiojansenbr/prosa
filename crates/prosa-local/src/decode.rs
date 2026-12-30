//! De um trecho de áudio ao texto. Decodificação gulosa, sem marcas de tempo, com vigias contra
//! os dois defeitos conhecidos do Whisper: repetir em laço e inventar texto onde ninguém fala.
use crate::{
    ffi::Model,
    segment::{rms, FRAME, RATE},
    text, Profile,
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// O maior trecho que o Whisper lê de uma vez.
pub const WINDOW: usize = 30 * RATE;
/// Tokens de contexto que cabem antes da fala; o resto do espaço é da resposta.
const MAX_PROMPT: usize = 200;
/// Do contexto, quanto pode ser dicionário. O que já foi dito fica com o restante.
const MAX_WORDS: usize = 140;

/// Folga do codificador além do áudio, em quadros de 20 ms, e a menor leitura dele. Com menos, o
/// Whisper erra mais.
const MARGIN: usize = 100;
const FLOOR: usize = 288;
/// Chance de fim que já pede a segunda olhada, e a que nela decide.
const MAY_END: f32 = 0.005;
const ENDS: f32 = 0.2;
/// Abaixo desta nota de fala, vale reler com uma janela maior.
const UNSURE: f32 = 2.5;
/// A janela da segunda leitura, em quadros.
const WIDE: usize = 768;
const SHORT: usize = RATE * 6 / 5;
/// Caracteres por segundo que ninguém passa falando.
const FASTEST: f32 = 20.0;
/// Logaritmo da certeza que faz de uma palavra nova mais fala, e não fim. Se o texto ainda é curto
/// demais para tanta fala, em caracteres por segundo, qualquer certeza serve.
const GOES_ON: f32 = -0.7;
const SLOWEST: f32 = 7.0;
/// A nota que se exige das frases que o Whisper mais inventa.
const STOCK: f32 = 3.7;

/// O que o Whisper precisa saber além do áudio.
pub struct Hint<'a> {
    /// Releitura manual pelo Histórico, sem a pressa do ditado ao vivo.
    pub full_window: bool,
    /// Termos do dicionário, já separados por vírgula.
    pub words: &'a str,
    /// Fim do texto já reconhecido, de antes deste áudio.
    pub before: &'a str,
    /// Idiomas possíveis; vazio aceita qualquer um.
    pub languages: &'a [usize],
    /// Idioma do trecho anterior.
    pub language: Option<usize>,
    /// Quanto se aceita esperar por uma segunda leitura, quando a primeira deixa dúvida.
    pub patience: Duration,
    pub profile: Profile,
}

#[derive(Debug, Clone, Default)]
pub struct Decoded {
    pub text: String,
    pub language: Option<usize>,
    /// Média do logaritmo da probabilidade de cada token.
    pub confidence: f32,
    /// Logaritmo da chance de o som estar num dos idiomas esperados.
    pub familiar: f32,
    /// Probabilidade do primeiro token.
    pub opening: f32,
    pub tokens: Vec<i32>,
    /// Duração do áudio que deu este texto.
    pub seconds: f32,
    looped: bool,
    capped: bool,
    weak_word: bool,
    pub weak_terms: Vec<String>,
    /// Por que o trecho foi lido mais de uma vez, se foi.
    pub again: &'static str,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// Quem chamou pediu para parar.
    Stopped,
    /// A placa ou o modelo falhou.
    Device,
}

/// Uma única entrada por modelo. Nunca reter a fala anterior no cache.
#[derive(Default)]
struct WordTokens {
    words: String,
    tokens: Vec<i32>,
}

impl WordTokens {
    fn prompt(
        &mut self,
        words: &str,
        before: &str,
        mut encode: impl FnMut(&str) -> Vec<i32>,
    ) -> Vec<i32> {
        let mut out = Vec::new();
        if !words.is_empty() {
            if self.words != words {
                let mut tokens = encode(&format!(" {words}."));
                tokens.truncate(MAX_WORDS);
                words.clone_into(&mut self.words);
                self.tokens.clear();
                self.tokens.extend(tokens);
            }
            out.extend_from_slice(&self.tokens);
        }
        if !before.is_empty() {
            let context = encode(&format!(" {before}"));
            let room = MAX_PROMPT - out.len();
            out.extend_from_slice(&context[context.len().saturating_sub(room)..]);
        }
        out
    }
}

pub struct Whisper {
    dictionary: WordTokens,
    model: Model,
    pieces: Vec<Vec<u8>>,
    /// Tokens que nunca saem: controle, marcas de tempo e rótulos de som.
    muted: Vec<bool>,
    /// Tokens que terminam em ponto, interrogação ou exclamação.
    closers: Vec<bool>,
    languages: Vec<i32>,
    on_gpu: bool,
    threads: usize,
    /// Segundos de trabalho por quadro lido, medidos nas últimas leituras.
    cost: f32,
    /// Só para testes: a placa falha depois de tantas leituras.
    break_gpu_after: Option<usize>,
}

impl Whisper {
    pub fn open(
        path: &Path,
        gpu: Option<usize>,
        threads: usize,
        break_gpu_after: Option<usize>,
    ) -> Option<Self> {
        let mut model = Model::open(path, gpu)?;
        let s = model.special;
        let pieces: Vec<Vec<u8>> = (0..s.end).map(|t| model.piece(t)).collect();
        // `[Música]`, `(risos)`, `♪` e `*`: o Whisper usa estes sinais para o que não é fala.
        let label = |p: &Vec<u8>| {
            let p = String::from_utf8_lossy(p);
            p.contains([
                '[', ']', '(', ')', '{', '}', '♪', '♫', '♩', '♬', '*', '「', '」', '『', '』',
            ])
        };
        let mut muted: Vec<bool> = pieces.iter().map(label).collect();
        muted.resize(s.vocab, true);
        muted[s.end as usize] = false;
        let closes = |p: &Vec<u8>| matches!(p.last(), Some(b'.' | b'?' | b'!'));
        let closers = pieces.iter().map(closes).collect();
        // Um segundo de silêncio; o resto da janela de 30 s o próprio Whisper completa.
        if !model.keep_silence(&[0.0; RATE], threads) {
            return None;
        }
        let languages = (0..s.languages).map(|i| model.language_token(i)).collect();
        Some(Self {
            dictionary: WordTokens::default(),
            model,
            pieces,
            muted,
            closers,
            languages,
            on_gpu: gpu.is_some(),
            threads,
            cost: 0.0,
            break_gpu_after,
        })
    }

    /// Quanto deve demorar ler este tanto de amostras. Zero antes da primeira leitura.
    pub fn estimate(&self, samples: usize) -> Duration {
        Duration::from_secs_f32(self.cost * self.frames(samples) as f32)
    }

    /// Quadros de 20 ms que o codificador lê para este tanto de áudio.
    fn frames(&self, samples: usize) -> usize {
        (samples.div_ceil(FRAME) + MARGIN)
            .max(FLOOR)
            .next_multiple_of(32)
            .min(self.model.special.audio_ctx)
    }

    fn learn(&mut self, frames: usize, took: Duration) {
        let cost = took.as_secs_f32() / frames as f32;
        self.cost = if self.cost == 0.0 {
            cost
        } else {
            (self.cost + cost) / 2.0
        };
    }

    /// Transcreve um trecho de até 30 s. `stop` é consultado entre um token e outro.
    pub fn run(
        &mut self,
        pcm: &[f32],
        hint: &Hint,
        draft: &[i32],
        stop: &mut dyn FnMut() -> bool,
    ) -> Result<Decoded, Failure> {
        let pcm = &pcm[..pcm.len().min(WINDOW)];
        if pcm.len() < RATE / 10 || is_steady(pcm) {
            return Ok(Decoded::default());
        }
        let pcm = &louder(pcm);
        // O cantonês só existe nos modelos maiores.
        let place = match (hint.before, hint.languages) {
            ("", []) if hint.language.is_none() => Place::Unknown,
            ("", _) => Place::Start,
            _ => Place::After,
        };
        let known = |l: &usize| *l < self.languages.len();
        let languages: Vec<usize> = hint.languages.iter().copied().filter(known).collect();
        let hint = &Hint {
            languages: &languages,
            ..*hint
        };
        let full = self.model.special.audio_ctx;
        let ctx = if hint.full_window {
            full
        } else {
            self.frames(pcm.len())
        };
        let started = Instant::now();
        self.encode(pcm, ctx, stop)?;
        let mut best = self.attempt(pcm.len(), hint, draft, stop)?;
        // A leitura manual não deve alterar a estimativa de tempo do ditado ao vivo.
        if !hint.full_window {
            self.learn(ctx, started.elapsed());
        }
        let bare = Hint {
            words: "",
            before: "",
            ..*hint
        };
        let prompted = !(hint.words.is_empty() && hint.before.is_empty());
        let only_words = text::is_only(&best.text, hint.words);
        if prompted && (best.suspicious() || only_words || text::is_echo(&best.text, hint.before)) {
            // O contexto é a causa mais comum de laço e de eco, e tirá-lo não repete o codificador.
            let second = self.attempt(pcm.len(), &bare, &[], stop)?;
            best = if only_words && text::sounds_like(&best.text, &second.text) {
                // Quem ditou só um nome do dicionário: sem ele, o Whisper ouve quase o mesmo.
                best
            } else if best.suspicious() {
                better(best, second)
            } else {
                second
            };
            best.again = "e de novo sem contexto";
        }
        let window = Window {
            ctx,
            full,
            large: self.model.special.languages >= 100,
            cost: self.cost,
        };
        if let Some(retry) = best.retry_window(pcm.len(), window, place, hint) {
            // Uma palavra incerta não invalida o dicionário ou o idioma da frase.
            let (wide, context) = match retry {
                Retry::Code => (full, &bare),
                Retry::Rescue(n) => (n, &bare),
                Retry::Word(n) => (n, hint),
            };
            self.encode(pcm, wide, stop)?;
            let next = self.attempt(pcm.len(), context, &[], stop)?;
            if retry == Retry::Code {
                if best.confirms_code(&next, place) {
                    best = next;
                }
            } else if matches!(retry, Retry::Rescue(_))
                || (next.language == best.language
                    && !next.is_silence(place)
                    && !text::is_echo(&next.text, hint.before)
                    && !text::is_only(&next.text, hint.words))
            {
                best = better(best, next);
            }
            best.again = match retry {
                Retry::Code => "e de novo por código repetido",
                Retry::Word(_) => "e de novo por palavra incerta",
                Retry::Rescue(_) => "e de novo com janela maior",
            };
        }
        if best.is_silence(place) {
            best.text.clear();
        }
        Ok(best)
    }

    /// Uma volta completa sobre 5 s de áudio e vinte tokens, só para ocupar o aparelho.
    pub fn warm(&mut self) -> Result<(), Failure> {
        let started = Instant::now();
        self.encode(&vec![0.0; 5 * RATE], FLOOR, &mut || false)?;
        let tokens = [self.model.special.start; 8];
        for past in 0..20 {
            let tokens = if past == 0 { &tokens[..] } else { &tokens[..1] };
            let past = if past == 0 { 0 } else { past + 7 };
            self.decode(tokens, past, 1)?;
        }
        self.learn(FLOOR, started.elapsed());
        Ok(())
    }

    fn encode(
        &mut self,
        pcm: &[f32],
        ctx: usize,
        stop: &mut dyn FnMut() -> bool,
    ) -> Result<(), Failure> {
        if self.on_gpu {
            match &mut self.break_gpu_after {
                Some(0) => return Err(Failure::Device),
                Some(left) => *left -= 1,
                None => {}
            }
        }
        match self.model.encode(pcm, self.threads, ctx, stop) {
            Some(true) => Ok(()),
            Some(false) => Err(Failure::Stopped),
            None => Err(Failure::Device),
        }
    }

    /// Contexto do trecho: o dicionário e, mais perto da fala, o que acabou de ser dito.
    fn prompt(&mut self, hint: &Hint) -> Vec<i32> {
        self.dictionary
            .prompt(hint.words, hint.before, |text| self.model.tokenize(text))
    }

    fn attempt(
        &mut self,
        samples: usize,
        hint: &Hint,
        draft: &[i32],
        stop: &mut dyn FnMut() -> bool,
    ) -> Result<Decoded, Failure> {
        let s = self.model.special;
        let mut out = Decoded {
            seconds: samples as f32 / RATE as f32,
            ..Decoded::default()
        };

        let prompt = self.prompt(hint);
        let mut tokens = vec![];
        if !prompt.is_empty() {
            tokens.push(s.previous);
            tokens.extend(prompt);
        }
        tokens.push(s.start);
        // O idioma vem do áudio. Um dicionário com termos em inglês pode levar o
        // Whisper a traduzir uma fala curta. Nesse caso, deixe o contexto para
        // a primeira leitura do texto, que recomeça na posição zero.
        let past = if s.multilingual && hint.languages.len() != 1 && tokens.len() > 1 {
            self.decode(&[s.start], 0, 1)?;
            0
        } else {
            self.decode(&tokens, 0, 1)?;
            let n = tokens.len();
            tokens.clear();
            n
        };
        if s.multilingual {
            let logits = self.model.row(0);
            let language = pick_language(logits, &self.languages, hint);
            // Sem idiomas escolhidos, o esperado é o que já se ouviu neste ditado.
            let expected = match (hint.languages, &hint.language) {
                ([], Some(heard)) => std::slice::from_ref(heard),
                (some, _) => some,
            };
            out.familiar = familiar(logits, &self.languages, expected);
            out.language = Some(language);
            tokens.extend([self.languages[language], s.transcribe]);
        }
        tokens.push(s.no_timestamps);
        // Posição do primeiro token do texto.
        let start = past + tokens.len();

        // Quem fala muito rápido passa pouco de oito tokens por segundo.
        let cap = (20 + samples * 12 / RATE).min(s.text_ctx - start - 8);
        let mut said: Vec<i32> = vec![];
        let mut logs: Vec<f32> = vec![];
        // Linhas de notas já calculadas e a próxima a usar.
        let (mut rows, mut row) = (0, 0);
        let mut banned = None;
        let mut loops = 0;
        let replay_pt = hint.full_window
            && out.language.is_some()
            && out.language == crate::ffi::language_id("pt");
        loop {
            if stop() {
                return Err(Failure::Stopped);
            }
            if row == rows {
                // O rascunho vai junto e poupa um passo por token onde o Whisper concorda com ele.
                let ahead = draft.strip_prefix(&said[..]).unwrap_or_default();
                let ahead = &ahead[..ahead.len().min(cap - said.len())];
                let past = start + said.len() - tokens.len();
                tokens.extend(ahead);
                (rows, row) = (1 + ahead.len(), 0);
                self.decode(&tokens, past, rows)?;
                tokens.clear();
            }
            let ban = banned.take_if(|b: &mut (usize, i32)| b.0 == said.len());
            let scores = TokenScores::new(self.model.row(row));
            row += 1;
            if let Some((_, t)) = ban {
                self.muted[t as usize] = true;
            }
            let (mut token, mut log) = scores.best_token(&self.muted);
            if replay_pt {
                (token, log) = scores.replay_number((token, log), &self.muted, &self.pieces);
            }
            if let Some((_, t)) = ban {
                self.muted[t as usize] = false;
            }
            let ended = said.last().is_some_and(|&t| self.closers[t as usize]);
            let may_end = ended || scores.probability(s.end as usize) > MAY_END;
            if token != s.end && !said.is_empty() && may_end {
                let last = [said[said.len() - 1]];
                if let Some(sure) = self.second_look(&last, start + said.len() - 1)? {
                    // Quem repete volta ao começo da frase. Uma palavra nova é mais fala, depois de
                    // uma pausa ou de um "Dr.".
                    let missing =
                        out.seconds >= 2.0 && (self.chars(&said) as f32) < SLOWEST * out.seconds;
                    let goes_on =
                        sure.0 == s.end && (log > GOES_ON || missing) && self.is_new(token, &said);
                    if !goes_on {
                        (token, log) = sure;
                    }
                }
                rows = row;
            }
            logs.push(log);
            if said.is_empty() {
                out.opening = log.exp();
            }
            if token == s.end {
                break;
            }
            if draft.get(said.len()) != Some(&token) {
                rows = row;
            }
            said.push(token);
            tokens = vec![token];
            if row < rows {
                tokens.clear();
            }
            if let Some((size, times)) = text::repeats(&said) {
                if self.chars(&said) as f32 > FASTEST * out.seconds {
                    out.looped = true;
                    loops += 1;
                    let keep = said.len() - size * (times - 1);
                    let next = said[keep];
                    said.truncate(keep);
                    logs.truncate(keep);
                    if loops > 3 {
                        break;
                    }
                    // Volta ao fim da primeira cópia e segue por outro caminho: depois da repetição
                    // ainda pode haver fala.
                    banned = Some((keep, next));
                    tokens = vec![said[keep - 1]];
                    rows = row;
                }
            }
            if said.len() >= cap {
                out.capped = true;
                break;
            }
        }
        out.confidence = logs.iter().sum::<f32>() / (said.len() + 1) as f32;
        out.weak_word = weak_word(&said, &logs, &self.pieces);
        let bytes: Vec<u8> = said
            .iter()
            .flat_map(|&t| self.pieces[t as usize].iter().copied())
            .collect();
        if logs.iter().skip(1).any(|&log| log < MARK_LOG) {
            out.weak_terms = weak_terms(&said, &logs, &self.pieces, &bytes);
        }
        out.text = String::from_utf8_lossy(&bytes).trim().to_owned();
        out.tokens = said;
        if out.text.chars().count() as f32 > FASTEST * out.seconds {
            text::undouble(&mut out.text);
        }
        Ok(out)
    }

    fn decode(&mut self, tokens: &[i32], past: usize, last: usize) -> Result<(), Failure> {
        let done = self.model.decode(tokens, past, last, self.threads);
        done.ok_or(Failure::Device)
    }

    /// Começo de uma palavra que ainda não apareceu em `said`.
    fn is_new(&self, token: i32, said: &[i32]) -> bool {
        let piece =
            |t: i32| std::str::from_utf8(&self.pieces[t as usize]).map(|p| p.trim().to_lowercase());
        // Noutros alfabetos o token pode ser só parte de uma letra, e não dá para comparar.
        let Ok(word) = piece(token) else { return true };
        let repeated = said.iter().any(|&t| piece(t).is_ok_and(|p| p == word));
        word.starts_with(char::is_alphanumeric) && !repeated
    }

    fn chars(&self, tokens: &[i32]) -> usize {
        // Só o primeiro byte de cada caractere conta.
        let bytes = tokens.iter().flat_map(|&t| &self.pieces[t as usize]);
        bytes.filter(|&&b| b & 0xc0 != 0x80).count()
    }

    /// O codificador só leu a fala, sem o silêncio que costuma vir depois dela, e é nele que o
    /// Whisper se apoia para saber que acabou: sem isso, repete a frase inteira. Onde o texto pode
    /// ter terminado, o mesmo passo é refeito com um silêncio pronto depois da fala. Esse silêncio
    /// não fica ligado o tempo todo porque, numa fala curta, o Whisper presta mais atenção a ele.
    fn second_look(&mut self, last: &[i32], past: usize) -> Result<Option<(i32, f32)>, Failure> {
        let (end, all) = (self.model.special.end, self.model.special.audio_ctx);
        self.model.use_silence(all);
        let done = self.decode(last, past, 1);
        self.model.use_silence(0);
        done?;
        let scores = TokenScores::new(self.model.row(0));
        let ends = scores.probability(end as usize) > ENDS;
        Ok(ends.then(|| scores.best_token(&self.muted)))
    }
}

/// A média pode esconder uma escolha de menos de 8% no meio de uma frase clara.
/// A abertura já pesa na nota de fala e o fim não faz parte de `said`.
const WEAK_LOG: f32 = -2.53;
fn weak_word(said: &[i32], logs: &[f32], pieces: &[Vec<u8>]) -> bool {
    said.iter().zip(logs).skip(1).any(|(&token, &log)| {
        log < WEAK_LOG
            && std::str::from_utf8(&pieces[token as usize])
                .is_ok_and(|s| s.contains(char::is_alphanumeric))
    })
}

// Abaixo de cerca de 30% pode valer a pena conferir o texto sem
// gastar outra leitura. WEAK_LOG continua decidindo a releitura.
const MARK_LOG: f32 = -1.20;

/// Retira apenas delimitadores de frase. Conservar os prefixos de
/// identificadores, como @alice e .env, no áudio e na revisão.
pub fn review_term(s: &str) -> &str {
    s.trim_start_matches(['"', '“', '(', '«', '¿', '¡'])
        .trim_end_matches(['.', ',', ';', ':', '!', '?', '…', '"', '”', ')', '»'])
}

// Os tokens podem representar só um pedaço de uma palavra. Mapear por
// bytes do texto original antes de retirar espaços, sem recortar um UTF-8.
fn weak_terms(said: &[i32], logs: &[f32], pieces: &[Vec<u8>], bytes: &[u8]) -> Vec<String> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return vec![];
    };
    let mut offset = 0;
    let mut terms = Vec::new();
    for (i, (&token, &log)) in said.iter().zip(logs).enumerate() {
        let part = &pieces[token as usize];
        let start = offset;
        offset += part.len();
        if i == 0 || log >= MARK_LOG {
            continue;
        }
        let Some(mid) = std::str::from_utf8(part)
            .ok()
            .and_then(|s| s.find(char::is_alphanumeric))
        else {
            continue;
        };
        let at = start + mid;
        let left = text[..at]
            .split_whitespace()
            .next_back()
            .filter(|_| !text[..at].ends_with(char::is_whitespace))
            .map_or(0, str::len);
        let right = text[at..]
            .find(char::is_whitespace)
            .unwrap_or(text.len() - at);
        let term = review_term(&text[at - left..at + right]);
        if !term.starts_with(char::is_alphabetic) {
            continue;
        }
        if term.len() <= 128 && !terms.iter().any(|t| t == term) {
            terms.push(term.to_owned());
            if terms.len() == 16 {
                break;
            }
        }
    }
    terms
}

#[test]
fn low_token_marks_the_whole_spelling_and_skips_opening_and_punctuation() {
    let pieces = [" Diga", " a", " Sic", "ília", ",", " agora"].map(|s| s.as_bytes().to_vec());
    let logs = [-4.0, -0.2, -0.1, -3.1, -4.1, -0.1];
    let ids = [0, 1, 2, 3, 4, 5];
    assert_eq!(
        weak_terms(&ids, &logs, &pieces, &pieces.concat()),
        ["Sicília"]
    );
    assert!(weak_terms(&ids, &[-0.1; 6], &pieces, &pieces.concat()).is_empty());
}

#[test]
fn low_token_in_a_protected_name_never_marks_a_later_word() {
    let pieces = [" Confira", " @", "alice", " e", " alice"].map(|s| s.as_bytes().to_vec());
    let logs = [-0.1, -0.1, -3.1, -0.1, -0.1];
    let ids = [0, 1, 2, 3, 4];
    assert!(weak_terms(&ids, &logs, &pieces, &pieces.concat()).is_empty());
}

#[test]
fn low_token_can_be_marked_without_scheduling_a_second_read() {
    let pieces = [" Diga", " a", " Sic", "ília", ",", " agora"].map(|s| s.as_bytes().to_vec());
    let logs = [-0.1, -0.1, -0.1, -1.5, -0.1, -0.1];
    let ids = [0, 1, 2, 3, 4, 5];
    assert!(!weak_word(&ids, &logs, &pieces));
    assert_eq!(
        weak_terms(&ids, &logs, &pieces, &pieces.concat()),
        ["Sicília"]
    );
}

/// O que se sabe antes de ler um trecho, e que muda o quanto se desconfia dele.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// Começo do ditado, sem saber nem o idioma.
    Unknown,
    /// Começo do ditado.
    Start,
    /// Alguém já falou neste ditado.
    After,
}

struct Window {
    ctx: usize,
    full: usize,
    large: bool,
    cost: f32,
}

#[derive(Debug, PartialEq, Eq)]
enum Retry {
    Code,
    Rescue(usize),
    Word(usize),
}

/// Só um ditado formado inteiramente por "código N", uma ou mais vezes.
/// Preserva a grafia dos dígitos, inclusive zeros, e não descarta sinais ou sufixos.
fn code_run(text: &str) -> Option<(&str, usize)> {
    let mut words = text.split(' ').filter(|word| !word.is_empty());
    let mut code = None;
    let mut count = 0;
    while let Some(label) = words.next() {
        if !matches!(label, "código" | "Código" | "CÓDIGO") {
            return None;
        }
        let word = words.next()?;
        let digits = word.strip_suffix(['.', ',']).unwrap_or(word);
        if !(4..=6).contains(&digits.len())
            || !digits.bytes().all(|b| b.is_ascii_digit())
            || code.is_some_and(|first| first != digits)
        {
            return None;
        }
        code = Some(digits);
        count += 1;
    }
    code.map(|digits| (digits, count))
}

impl Decoded {
    /// Não corte uma repetição só pelo texto. A leitura sem contexto precisa
    /// confirmar todos os algarismos e ouvir menos ocorrências do mesmo código.
    fn confirms_code(&self, other: &Self, place: Place) -> bool {
        self.language == other.language
            && !other.suspicious()
            && !other.is_silence(place)
            && matches!((code_run(&self.text), code_run(&other.text)),
                (Some((a, n)), Some((b, m))) if a == b && m < n)
    }

    fn retry_window(
        &self,
        samples: usize,
        window: Window,
        place: Place,
        hint: &Hint,
    ) -> Option<Retry> {
        let Window {
            ctx,
            full,
            large,
            cost,
        } = window;
        let wide = if ctx < WIDE { WIDE.min(full) } else { full };
        if ctx >= wide {
            return None;
        }
        // No Preciso, a janela curta às vezes repete um código inteiro.
        // Use a janela de Repetir no lugar da segunda leitura usual.
        if large
            && hint.before.is_empty()
            && cost * full as f32 <= hint.patience.as_secs_f32()
            && code_run(&self.text).is_some_and(|(_, n)| n > 1)
            && !self.is_silence(place)
        {
            return Some(Retry::Code);
        }
        // Uma palavra solta e som ruim ganham com uma janela maior; nos modelos menores, só a
        // palavra solta. Um som curto depois da fala costuma ser a própria tecla: não vale a espera.
        let short = samples < SHORT;
        let alone = short && hint.before.is_empty();
        let estimate = cost * wide as f32;
        let unsure = self.unsure()
            && (alone || large && !short && ctx < WIDE)
            && estimate <= hint.patience.as_secs_f32();
        if self.suspicious() || unsure {
            return Some(Retry::Rescue(wide));
        }
        (!short
            && ctx < WIDE
            && self.retry_weak_word(
                place,
                Duration::from_secs_f32(estimate),
                hint.patience,
                hint.profile,
            ))
        .then_some(Retry::Word(wide))
    }

    fn retry_weak_word(
        &self,
        place: Place,
        estimate: Duration,
        patience: Duration,
        profile: Profile,
    ) -> bool {
        // Uma dúvida isolada só justifica uma releitura barata, mesmo se houver mais tempo.
        let budget = Duration::from_millis(match profile {
            Profile::Fast => 75,
            Profile::Balanced => 150,
            Profile::Accurate => 300,
        });
        self.weak_word
            && self.again.is_empty()
            && estimate <= patience.min(budget)
            && !self.is_silence(place)
    }

    fn suspicious(&self) -> bool {
        self.looped || self.capped || self.confidence < -1.0
    }

    fn unsure(&self) -> bool {
        self.speech_score()
            < if text::is_stock(&self.text) {
                STOCK
            } else {
                UNSURE
            }
    }

    /// Texto inventado sobre ruído ou música. As frases que o Whisper mais inventa são também
    /// coisas que se dizem, então elas só caem quando a gravação não soa como fala nítida.
    fn is_silence(&self, place: Place) -> bool {
        let limit = match place {
            _ if !text::is_stock(&self.text) => match place {
                Place::Unknown => 1.0,
                _ => -1.0,
            },
            // Depois da fala, despedida é o mais comum, e o ruído quase nunca vira uma.
            Place::After if text::is_farewell(&self.text) => -1.0,
            Place::After => 1.5,
            _ => STOCK,
        };
        // Sem saber o idioma, o ruído vira a mesma sílaba sem fim, muitas vezes noutro alfabeto.
        let endless = place == Place::Unknown && self.capped;
        endless || text::is_artifact(&self.text) || self.speech_score() < limit
    }

    /// Quanto a leitura parece vir de alguém falando: idioma reconhecido, começo decidido, tokens
    /// seguros e palavras num ritmo de fala. Os pesos saíram de uma regressão sobre 580 trechos, de
    /// fala e de ruído; ver INTEGRACAO.md.
    fn speech_score(&self) -> f32 {
        let words = self.text.split_whitespace().count() as f32;
        let pace = (words / self.seconds.max(0.1)).min(2.5);
        // Uma frase clara em outro idioma é fala: o ruído não passa de poucas palavras hesitantes.
        let clear = self.opening >= 0.2 && text::variety(&self.text) >= 4;
        let familiar = self.familiar.max(if clear { -2.0 } else { f32::MIN });
        0.5 * familiar + 6.0 * self.opening + 1.5 * self.confidence + 1.7 * pace - 2.2
    }
}

fn better(a: Decoded, b: Decoded) -> Decoded {
    let rank = |d: &Decoded| (!(d.looped || d.capped), d.confidence);
    if rank(&b).partial_cmp(&rank(&a)).is_some_and(|o| o.is_ge()) {
        b
    } else {
        a
    }
}

/// O idioma de um trecho curto engana: trocar o do trecho anterior exige vantagem clara.
fn pick_language(logits: &[f32], tokens: &[i32], hint: &Hint) -> usize {
    const STICK: f32 = 3.0;
    let score = |id: usize| {
        logits[tokens[id] as usize]
            + if hint.language == Some(id) {
                STICK
            } else {
                0.0
            }
    };
    let best = |ids: &mut dyn Iterator<Item = usize>| {
        ids.max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap_or(0)
    };
    match hint.languages {
        [] => best(&mut (0..tokens.len())),
        [one] => *one,
        many => best(&mut many.iter().copied()),
    }
}

/// Quanto da certeza do Whisper sobre o idioma cai nos que se espera ouvir. Ruído e música espalham
/// essa certeza ou vão parar no inglês.
fn familiar(logits: &[f32], tokens: &[i32], expected: &[usize]) -> f32 {
    let all: Vec<f32> = tokens.iter().map(|&t| logits[t as usize]).collect();
    let best = match expected {
        [] => all.iter().copied().fold(f32::MIN, f32::max),
        some => log_sum(&some.iter().map(|&i| all[i]).collect::<Vec<_>>()),
    };
    best - log_sum(&all)
}

fn log_sum(logits: &[f32]) -> f32 {
    let max = logits.iter().copied().fold(f32::MIN, f32::max);
    max + logits.iter().map(|l| (l - max).exp()).sum::<f32>().ln()
}

/// A máscara só limita a escolha. O token escolhido e o de fim usam a mesma
/// normalização da linha inteira, inclusive dos tokens silenciados.
struct TokenScores<'a> {
    logits: &'a [f32],
    log_sum: f32,
}

impl<'a> TokenScores<'a> {
    fn new(logits: &'a [f32]) -> Self {
        Self {
            logits,
            log_sum: log_sum(logits),
        }
    }

    fn probability(&self, index: usize) -> f32 {
        (self.logits[index] - self.log_sum).exp()
    }

    /// Na releitura, uma diferença de arredondamento na grafia de um número
    /// pode mudar inclusive a pontuação dos tokens seguintes. Só desempatar
    /// duas grafias do mesmo valor quando ambas concentram quase toda a massa.
    fn replay_number(&self, best: (i32, f32), muted: &[bool], pieces: &[Vec<u8>]) -> (i32, f32) {
        let Some(piece) = pieces.get(best.0 as usize) else {
            return best;
        };
        // "um" e "uma" podem ser artigos. Exigir o espaço inicial nos dois
        // tokens exclui sufixos e dígitos no interior de uma sequência.
        let digit = match std::str::from_utf8(piece).unwrap_or_default() {
            " zero" => b'0',
            " dois" | " duas" => b'2',
            " três" => b'3',
            " quatro" => b'4',
            " cinco" => b'5',
            " seis" => b'6',
            " sete" => b'7',
            " oito" => b'8',
            " nove" => b'9',
            _ => return best,
        };
        let Some(i) = pieces.iter().position(|p| p.as_slice() == [b' ', digit]) else {
            return best;
        };
        // Até ~5% de vantagem relativa. A confiança continua sendo a do
        // token escolhido, inclusive para o filtro de silêncio.
        if !muted[i]
            && self.logits[best.0 as usize] - self.logits[i] <= 0.05
            && self.probability(i) >= 0.45
        {
            (i as i32, self.logits[i] - self.log_sum)
        } else {
            best
        }
    }

    /// Token mais provável entre os permitidos e o logaritmo da probabilidade dele.
    fn best_token(&self, muted: &[bool]) -> (i32, f32) {
        let mut best = (0, f32::MIN);
        for (i, (&l, &m)) in self.logits.iter().zip(muted).enumerate() {
            if !m && l > best.1 {
                best = (i as i32, l);
            }
        }
        (best.0, best.1 - self.log_sum)
    }
}

#[test]
fn replay_numbers_break_only_close_ties_for_the_same_value() {
    let pairs = [
        (" zero", " 0"),
        (" dois", " 2"),
        (" duas", " 2"),
        (" três", " 3"),
        (" quatro", " 4"),
        (" cinco", " 5"),
        (" seis", " 6"),
        (" sete", " 7"),
        (" oito", " 8"),
        (" nove", " 9"),
    ];
    for (word, digit) in pairs {
        let pieces = [word, digit].map(|s| s.as_bytes().to_vec());
        for logits in [[20.256895, 20.233986], [20., 20.], [20., 20.03]] {
            let scores = TokenScores::new(&logits);
            let mask = [false; 2];
            let pick = scores.replay_number(scores.best_token(&mask), &mask, &pieces);
            assert_eq!(pick, (1, logits[1] - scores.log_sum));
        }
    }
}

#[test]
fn replay_numbers_respect_masks_articles_boundaries_and_uncertainty() {
    for (word, digit, blocked, logits) in [
        (" quatro", " 4", true, [1., 1.02, -9.]),
        (" quatro", " 4", false, [1., 0.94, -9.]),
        (" quatro", " 4", false, [1., 0.99, 0.98]),
        (" quatro", " 5", false, [1., 0.99, -9.]),
        (" quatro", " 04", false, [1., 0.99, -9.]),
        (" quatro", "4", false, [1., 0.99, -9.]),
        ("quatro", " 4", false, [1., 0.99, -9.]),
        (" um", " 1", false, [1., 0.99, -9.]),
        (" uma", " 1", false, [1., 0.99, -9.]),
        (".", "?", false, [1., 0.99, -9.]),
    ] {
        let pieces = [word, digit].map(|s| s.as_bytes().to_vec());
        let scores = TokenScores::new(&logits);
        let mask = [false, blocked, false];
        let best = scores.best_token(&mask);
        assert_eq!(scores.replay_number(best, &mask, &pieces), best);
        assert_eq!(scores.replay_number((2, -1.), &mask, &pieces), (2, -1.));
    }
}

#[test]
fn shared_scores_keep_masked_logits_and_choose_the_first_allowed_tie() {
    let logits = [9.0, 3.25, 3.25, -2.0, f32::NEG_INFINITY];
    let scores = TokenScores::new(&logits);
    let mut muted = [false; 5];
    // A proibição temporária muda a escolha, sem retirar o máximo da soma.
    for (ban, expected) in [(0, 1), (1, 2), (2, 3)] {
        muted[ban] = true;
        let (token, log) = scores.best_token(&muted);
        assert_eq!(token, expected as i32);
        assert_eq!(
            log.to_bits(),
            (logits[expected] - log_sum(&logits)).to_bits()
        );
        for (i, &value) in logits.iter().enumerate() {
            let original = (value - log_sum(&logits)).exp();
            assert_eq!(scores.probability(i).to_bits(), original.to_bits());
        }
    }
    muted[0] = false;
    let (token, log) = scores.best_token(&muted);
    assert_eq!(token, 0);
    assert_eq!(log.to_bits(), (logits[0] - log_sum(&logits)).to_bits());
    assert_eq!(scores.best_token(&[true; 5]), (0, f32::MIN));
}

#[test]
fn shared_scores_match_separate_sums_at_both_end_thresholds() {
    for (limit, count) in [(MAY_END, 200), (ENDS, 5)] {
        for n in [count - 1, count, count + 1] {
            let logits = vec![0.0; n];
            let scores = TokenScores::new(&logits);
            let original = (logits[n - 1] - log_sum(&logits)).exp();
            assert_eq!(scores.probability(n - 1).to_bits(), original.to_bits());
            assert_eq!(scores.probability(n - 1) > limit, original > limit);
            let (token, log) = scores.best_token(&vec![false; n]);
            assert_eq!(token, 0);
            assert_eq!(log.to_bits(), (logits[0] - log_sum(&logits)).to_bits());
        }
    }
}

#[test]
fn shared_scores_match_separate_sums_across_a_full_vocabulary() {
    let mut logits: Vec<_> = (0..51_865)
        .map(|i| (i % 367) as f32 * 0.125 - 40.0)
        .collect();
    let end = 50_257;
    logits[end] = 10.0;
    logits[42] = 11.0;
    let mut muted = vec![false; logits.len()];
    muted[42] = true;
    let scores = TokenScores::new(&logits);
    let original = (logits[end] - log_sum(&logits)).exp();
    assert_eq!(scores.probability(end).to_bits(), original.to_bits());
    let (token, log) = scores.best_token(&muted);
    assert_eq!(token, end as i32);
    assert_eq!(log.to_bits(), (logits[end] - log_sum(&logits)).to_bits());
}

/// O som quase não varia, como o de um ventilador: a fala sobe acima dele por ao menos 60 ms. Sem
/// os graves, onde o ronco de um motor oscila bastante. Vale a partir de 1 s: uma palavra curta
/// pode ser uma vogal só.
fn is_steady(pcm: &[f32]) -> bool {
    if pcm.len() < RATE {
        return false;
    }
    let mut low = 0.0;
    let treble: Vec<f32> = pcm
        .iter()
        .map(|s| {
            low += (s - low) * 0.11;
            s - low
        })
        .collect();
    let levels: Vec<f32> = treble.chunks(FRAME).map(rms).collect();
    let mut sorted = levels.clone();
    sorted.sort_by(f32::total_cmp);
    let over = sorted[sorted.len() / 10] * 1.5;
    !levels.windows(3).any(|w| w.iter().all(|&l| l >= over))
}

/// Fala baixa é amplificada: o Whisper erra mais com um sussurro.
fn louder(pcm: &[f32]) -> Vec<f32> {
    const LOUD_ENOUGH: f32 = 0.05;
    const MAX_GAIN: f32 = 12.0;
    let mut levels: Vec<f32> = pcm.chunks(FRAME).map(rms).collect();
    levels.sort_by(f32::total_cmp);
    let level = rms(&levels[levels.len() / 2..]).max(1e-6);
    let peak = pcm.iter().fold(1e-6f32, |m, s| m.max(s.abs()));
    let gain = (LOUD_ENOUGH / level)
        .min(MAX_GAIN)
        .min(0.95 / peak)
        .max(1.0);
    pcm.iter().map(|s| s * gain).collect()
}

#[test]
fn only_widen_a_long_enough_segment_with_a_weak_lexical_token() {
    let pieces = [" Fale", " com", " a", " Bia", " hoje", "."].map(|s| s.as_bytes().to_vec());
    let hint = Hint {
        full_window: false,
        words: "",
        before: "",
        languages: &[],
        language: None,
        patience: Duration::from_millis(100),
        profile: Profile::default(),
    };
    let retry = |samples: usize, log: f32, ctx: usize, text: &str| {
        let logs = [-0.05, -0.05, -0.05, log, -0.05, -0.05, -0.05];
        let reading = Decoded {
            text: text.into(),
            seconds: samples as f32 / RATE as f32,
            opening: logs[0].exp(),
            confidence: logs.iter().sum::<f32>() / logs.len() as f32,
            weak_word: weak_word(&[0, 1, 2, 3, 4, 5], &logs, &pieces),
            ..Default::default()
        };
        let window = Window {
            ctx,
            full: 1_500,
            large: false,
            cost: 0.05 / 768.0,
        };
        reading.retry_window(samples, window, Place::Unknown, &hint)
    };
    let phrase = "Fale com a Bia hoje.";
    let samples = 60 * FRAME; // 1,2 s
    assert_eq!(retry(samples, -2.54, 288, phrase), Some(Retry::Word(768)));
    assert_eq!(retry(samples - FRAME, -2.54, 288, phrase), None);
    assert_eq!(retry(samples, -2.53, 288, phrase), None);
    assert_eq!(retry(samples, -2.54, 768, phrase), None);
    assert_eq!(retry(samples, -2.54, 1_500, phrase), None);
    assert_eq!(retry(samples, -2.54, 288, ""), None);
    assert_eq!(retry(samples, -2.54, 288, "[Música]"), None);
}

#[test]
fn a_weak_word_hidden_by_the_average_justifies_a_bounded_retry() {
    let pieces = [" Fale", " com", " a", " Bia", " hoje", "."].map(|s| s.as_bytes().to_vec());
    let said = [0, 1, 2, 3, 4, 5];
    let retry = |weak: usize, cost: u64, budget: u64| {
        let mut logs = [-0.05_f32; 7];
        logs[weak] = -3.0;
        let reading = Decoded {
            text: "Fale com a Bia hoje.".into(),
            seconds: 2.0,
            opening: logs[0].exp(),
            confidence: logs.iter().sum::<f32>() / logs.len() as f32,
            weak_word: weak_word(&said, &logs, &pieces),
            ..Default::default()
        };
        assert!(!reading.suspicious() && !reading.unsure());
        reading.retry_weak_word(
            Place::Start,
            Duration::from_millis(cost),
            Duration::from_millis(budget),
            Profile::default(),
        )
    };
    assert!(retry(3, 100, 100));
    assert!(retry(3, 150, 1_000));
    assert!(!retry(3, 101, 100));
    assert!(!retry(3, 151, 1_000));
    assert!(!retry(5, 50, 100)); // Só a pontuação.
    assert!(!retry(6, 50, 100)); // Só o token de fim.
    assert!(!weak_word(&said, &[-0.05; 7], &pieces));
    assert!(!weak_word(
        &said,
        &[-3.0, -0.05, -0.05, -0.05, -0.05, -0.05],
        &pieces
    ));
}

#[test]
fn a_weak_word_does_not_resurrect_noise_or_trigger_a_third_attempt() {
    let mut reading = Decoded {
        weak_word: true,
        seconds: 3.0,
        text: "Fale com a Bia hoje.".into(),
        opening: 0.8,
        ..Default::default()
    };
    let retry = |d: &Decoded| {
        d.retry_weak_word(
            Place::Unknown,
            Duration::from_millis(50),
            Duration::MAX,
            Profile::default(),
        )
    };
    assert!(retry(&reading));
    reading.again = "e de novo sem contexto";
    assert!(!retry(&reading));
    reading.again = "";
    reading.opening = 0.01;
    assert!(!retry(&reading));
}

#[test]
#[ignore = "precisa de modelo"]
fn dictionary_does_not_change_the_detected_language() {
    let model = std::env::var_os("PROSA_TEST_MODEL").unwrap();
    let mut whisper = Whisper::open(Path::new(&model), None, 4, None).unwrap();
    let wav = include_bytes!("../tests/audio/fala4.wav");
    let (samples, _) = wav[44..].as_chunks();
    let pcm: Vec<_> = samples
        .iter()
        .map(|&b| i16::from_le_bytes(b) as f32 / 32768.0)
        .collect();
    let pt = crate::ffi::language_id("pt").unwrap();
    let en = crate::ffi::language_id("en").unwrap();
    whisper
        .encode(&pcm, whisper.frames(pcm.len()), &mut || false)
        .unwrap();
    for languages in [&[][..], &[pt, en][..]] {
        let mut read = |words| {
            let hint = Hint {
                full_window: false,
                words,
                before: "",
                languages,
                language: None,
                patience: Duration::MAX,
                profile: Profile::default(),
            };
            whisper
                .attempt(pcm.len(), &hint, &[], &mut || false)
                .unwrap()
        };
        let plain = read("");
        let technical =
            read("Pull Request, Code Review, GitHub, Windows, User Interface, Release Notes");
        assert_eq!(plain.language, Some(pt), "{}", plain.text);
        assert_eq!(technical.language, plain.language, "{}", technical.text);
        assert_eq!(technical.familiar, plain.familiar);
    }
}

#[test]
fn dictionary_tokens_are_scoped_to_one_model_and_never_include_previous_speech() {
    let mut cache = WordTokens::default();
    let mut calls = Vec::new();
    let mut encode = |s: &str| {
        calls.push(s.to_owned());
        match s {
            " Sara, Lara." => vec![1, 2],
            " Lara, Sara." => vec![2, 1],
            " Sara." => vec![1],
            " hoje" => vec![3],
            " ontem" => vec![4],
            _ => panic!("entrada inesperada {s}"),
        }
    };
    assert_eq!(cache.prompt("Sara, Lara", "hoje", &mut encode), [1, 2, 3]);
    assert_eq!(cache.prompt("Sara, Lara", "ontem", &mut encode), [1, 2, 4]);
    assert_eq!(cache.prompt("Lara, Sara", "", &mut encode), [2, 1]);
    assert_eq!(cache.prompt("Sara", "", &mut encode), [1]);
    assert_eq!(cache.prompt("", "hoje", &mut encode), [3]);
    assert_eq!(
        calls,
        [
            " Sara, Lara.",
            " hoje",
            " ontem",
            " Lara, Sara.",
            " Sara.",
            " hoje"
        ]
    );
    let mut next = WordTokens::default();
    assert_eq!(next.prompt("Sara", "", |_| vec![9]), [9]);
}

#[test]
fn cached_dictionary_respects_both_token_limits_and_keeps_recent_context() {
    let mut cache = WordTokens::default();
    for i in 0..2 {
        let tokens = cache.prompt("nome", "contexto", |s| match s {
            " nome." if i == 0 => vec![7; MAX_WORDS + 1],
            " contexto" => (0..MAX_PROMPT as i32).collect(),
            _ => panic!("o dicionário foi tokenizado de novo"),
        });
        assert_eq!(tokens.len(), MAX_PROMPT);
        assert_eq!(&tokens[..MAX_WORDS], &[7; MAX_WORDS]);
        assert_eq!(tokens[MAX_WORDS], MAX_WORDS as i32);
        assert_eq!(tokens.last(), Some(&(MAX_PROMPT as i32 - 1)));
    }
}

#[test]
fn profiles_limit_only_optional_word_retries() {
    let reading = Decoded {
        weak_word: true,
        seconds: 3.0,
        text: "Fale com a Bia hoje.".into(),
        opening: 0.8,
        ..Default::default()
    };
    let check = |profile, estimate: u64| {
        let hint = Hint {
            full_window: false,
            words: "",
            before: "",
            languages: &[],
            language: None,
            patience: Duration::MAX,
            profile,
        };
        let window = Window {
            ctx: 288,
            full: 1_500,
            large: false,
            cost: estimate as f32 / (1000.0 * WIDE as f32),
        };
        reading.retry_window(3 * RATE, window, Place::Start, &hint)
    };
    for (profile, ms) in [
        (Profile::Fast, 75),
        (Profile::Balanced, 150),
        (Profile::Accurate, 300),
    ] {
        assert_eq!(check(profile, ms - 1), Some(Retry::Word(768)));
        assert_eq!(check(profile, ms + 1), None);
    }
}

#[test]
fn only_whole_runs_of_the_same_spoken_code_qualify() {
    assert_eq!(code_run("Código 0001."), Some(("0001", 1)));
    assert_eq!(code_run("código 12345, Código 12345."), Some(("12345", 2)));
    assert_eq!(
        code_run("CÓDIGO 000000 código 000000 código 000000."),
        Some(("000000", 3))
    );
    for text in [
        "",
        "código",
        "0123 0123",
        "Código 123. Código 123.",
        "código 1234567 código 1234567",
        "Código 0123. Código 1230.",
        "código -0012 código -0012",
        "Código 1234% Código 1234%",
        "Código 1234.\nCódigo 1234.",
        "Código 1234\u{2028}Código 1234",
        "Código 1234. Código 1234. Agora",
        "Código 1234, digo, código 1234.",
        "Código 1234. Código 1234. Código",
        "Código 1234,50 Código 1234,50",
        "Código １２３４ Código １２３４",
        "código 0001. código 0001..",
        "Use código 1234 código 1234",
        "sim sim",
        "Não, não, não.",
    ] {
        assert_eq!(code_run(text), None, "{text}");
    }
}

#[test]
fn repeated_codes_need_time_and_an_independent_reading_of_the_same_digits() {
    let reading = |text: &str| Decoded {
        text: text.into(),
        opening: 0.85,
        seconds: 2.0,
        language: Some(6),
        ..Default::default()
    };
    let first = reading("código 0001. Código 0001.");
    let retry = |d: &Decoded, budget, large, ctx, before| {
        let hint = Hint {
            full_window: ctx == 1500,
            words: "",
            before,
            languages: &[6],
            language: None,
            patience: Duration::from_millis(budget),
            profile: Profile::Balanced,
        };
        let window = Window {
            ctx,
            full: 1500,
            large,
            cost: 0.5 / 1500.0,
        };
        d.retry_window(2 * RATE, window, Place::Start, &hint)
    };
    assert_eq!(retry(&first, 500, true, 288, ""), Some(Retry::Code));
    assert_eq!(retry(&first, 499, true, 288, ""), None);
    assert_eq!(retry(&first, 500, true, 1500, ""), None);
    assert_eq!(retry(&first, 500, true, 288, "algo"), None);
    assert_eq!(retry(&first, 500, false, 288, ""), None);
    assert_eq!(retry(&reading("Código 0001."), 500, true, 288, ""), None);

    let single = reading("Código 0001.");
    assert!(first.confirms_code(&single, Place::Start));
    assert!(!first.confirms_code(&first, Place::Start));
    assert!(!single.confirms_code(&first, Place::Start));
    for text in [
        "",
        "código 0002",
        "Código 00001.",
        "Código 0001 e 0002",
        "Código 0001?",
    ] {
        assert!(!first.confirms_code(&reading(text), Place::Start), "{text}");
    }
    for bad in [
        Decoded {
            language: Some(7),
            ..single.clone()
        },
        Decoded {
            capped: true,
            ..single.clone()
        },
        Decoded {
            looped: true,
            ..single.clone()
        },
        Decoded {
            confidence: -1.01,
            ..single.clone()
        },
        Decoded {
            opening: 0.01,
            familiar: -15.0,
            ..single.clone()
        },
    ] {
        assert!(!first.confirms_code(&bad, Place::Start));
    }
}
