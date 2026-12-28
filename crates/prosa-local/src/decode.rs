//! De um trecho de áudio ao texto. Decodificação gulosa, sem marcas de tempo, com vigias contra
//! os dois defeitos conhecidos do Whisper: repetir em laço e inventar texto onde ninguém fala.
use crate::{
    ffi::Model,
    segment::{rms, FRAME, RATE},
    text,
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

pub struct Whisper {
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
        // Uma palavra solta e som ruim ganham com uma janela maior; nos modelos menores, só a
        // palavra solta. Um som curto depois da fala costuma ser a própria tecla: não vale a espera.
        let short = pcm.len() < SHORT;
        let alone = short && hint.before.is_empty();
        let large = self.model.special.languages >= 100;
        let wide = if ctx < WIDE { WIDE.min(full) } else { full };
        let unsure = best.unsure()
            && (alone || large && !short && ctx < WIDE)
            && self.cost * wide as f32 <= hint.patience.as_secs_f32();
        if ctx < wide && (best.suspicious() || unsure) {
            self.encode(pcm, wide, stop)?;
            let third = self.attempt(pcm.len(), &bare, &[], stop)?;
            best = better(best, third);
            best.again = "e de novo com janela maior";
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
        let mut out = vec![];
        if !hint.words.is_empty() {
            out = self.model.tokenize(&format!(" {}.", hint.words));
            out.truncate(MAX_WORDS);
        }
        if !hint.before.is_empty() {
            let before = self.model.tokenize(&format!(" {}", hint.before));
            let room = MAX_PROMPT - out.len();
            out.extend(&before[before.len().saturating_sub(room)..]);
        }
        out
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
            let logits = self.model.row(row);
            row += 1;
            if let Some((_, t)) = ban {
                self.muted[t as usize] = true;
            }
            let (mut token, mut log) = best_token(logits, &self.muted);
            if let Some((_, t)) = ban {
                self.muted[t as usize] = false;
            }
            let ended = said.last().is_some_and(|&t| self.closers[t as usize]);
            let may_end = ended || softmax_of(logits, s.end as usize) > MAY_END;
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
        let bytes: Vec<u8> = said
            .iter()
            .flat_map(|&t| self.pieces[t as usize].iter().copied())
            .collect();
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
        let logits = self.model.row(0);
        let ends = softmax_of(logits, end as usize) > ENDS;
        Ok(ends.then(|| best_token(logits, &self.muted)))
    }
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

impl Decoded {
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

fn softmax_of(logits: &[f32], index: usize) -> f32 {
    (logits[index] - log_sum(logits)).exp()
}

/// Token mais provável entre os permitidos e o logaritmo da probabilidade dele.
fn best_token(logits: &[f32], muted: &[bool]) -> (i32, f32) {
    let mut best = (0, f32::MIN);
    for (i, (&l, &m)) in logits.iter().zip(muted).enumerate() {
        if !m && l > best.1 {
            best = (i as i32, l);
        }
    }
    (best.0, best.1 - log_sum(logits))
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
